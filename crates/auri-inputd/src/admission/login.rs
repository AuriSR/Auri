//! The real admission: the kernel says who is at the other end of the
//! socket, the login manager which session that program belongs to and
//! whether it is in front, and the policy kit whether the machine's policy
//! allows it. All three are asked on the system bus, for each connection in
//! a task of its own, so that a slow answer holds up nobody's keys.

use super::bus::{pair, Bus, Unanswered, LOGIN_BUS, LOGIN_PATH, MANAGER, PROPERTIES};
use super::console::{self, Console};
use super::sandbox::sandbox_of;
use super::sleep::watch_sleep;
use super::{judge, start_time, Admission, Notice, Peer, SessionFacts, SEAT};
use crate::core::{Answer, ConnId};
use auri_inputd_proto::POLKIT_ACTION;
use futures_util::StreamExt;
use std::collections::{BTreeMap, HashMap};
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::{info, warn};
use zbus::message::Type;
use zbus::{MatchRule, MessageStream, OwnedObjectPath, OwnedVariant, Variant};

const SESSION: &str = "org.freedesktop.login1.Session";
const USER: &str = "org.freedesktop.login1.User";
const SEATS: &str = "org.freedesktop.login1.Seat";
const POLICY_BUS: &str = "org.freedesktop.PolicyKit1";
const POLICY_PATH: &str = "/org/freedesktop/PolicyKit1/Authority";
const POLICY: &str = "org.freedesktop.PolicyKit1.Authority";

/// How often a session is looked at again without a signal: the signal is
/// what is acted on, this is for the day one is lost.
const LOOK_AGAIN: Duration = Duration::from_secs(2);
/// The notices that may wait for the server.
const NOTICES_WAITING: usize = 64;

/// Why a connection is not served.
enum No {
    /// It may not be.
    Refused(String),
    /// Nobody could be asked.
    Failed(String),
}

impl From<Unanswered> for No {
    fn from(unanswered: Unanswered) -> No {
        match unanswered {
            Unanswered::Said(name) => No::Failed(format!("the system answered {name}")),
            Unanswered::Broken(why) => No::Failed(why),
        }
    }
}

/// The admission that asks the system.
pub struct Login {
    bus: Bus,
    tell: mpsc::Sender<Notice>,
    notices: mpsc::Receiver<Notice>,
    following: BTreeMap<ConnId, JoinHandle<()>>,
    sleep: JoinHandle<()>,
    console: Console,
}

impl Login {
    /// Must be called on the runtime the server runs on.
    pub fn new() -> Login {
        let bus = Bus::default();
        let (tell, notices) = mpsc::channel(NOTICES_WAITING);
        let sleep = tokio::spawn(watch_sleep(bus.clone(), tell.clone()));
        Login { bus, tell, notices, following: BTreeMap::new(), sleep, console: console::watch() }
    }
}

impl Default for Login {
    fn default() -> Self {
        Login::new()
    }
}

impl Drop for Login {
    fn drop(&mut self) {
        self.sleep.abort();
        for task in self.following.values() {
            task.abort();
        }
    }
}

impl Admission for Login {
    fn admit(&mut self, conn: ConnId, peer: Peer) {
        let task = tokio::spawn(follow(conn, peer, self.bus.clone(), self.console.clone(), self.tell.clone()));
        if let Some(old) = self.following.insert(conn, task) {
            old.abort();
        }
    }

    fn forget(&mut self, conn: ConnId) {
        if let Some(task) = self.following.remove(&conn) {
            task.abort();
        }
    }

    fn poll_notice(&mut self, cx: &mut Context<'_>) -> Poll<Notice> {
        match self.notices.poll_recv(cx) {
            Poll::Ready(Some(notice)) => Poll::Ready(notice),
            Poll::Ready(None) | Poll::Pending => Poll::Pending,
        }
    }

    fn front_user(&self) -> Option<u32> {
        // What the login manager writes of the seat for its own library to
        // read: a file on a memory file system, read without waiting.
        front_user_of(&std::fs::read_to_string(format!("/run/systemd/seats/{SEAT}")).ok()?)
    }
}

/// The user of the session in front, from the login manager's file of a seat.
fn front_user_of(seat: &str) -> Option<u32> {
    seat.lines().find_map(|line| line.strip_prefix("ACTIVE_UID="))?.trim().parse().ok()
}

/// Answers for one connection, and then follows its session for as long as
/// the connection lasts (the server ends this task with the connection).
async fn follow(conn: ConnId, peer: Peer, bus: Bus, mut console: Console, tell: mpsc::Sender<Notice>) {
    let (answer, session) = match admit(&bus, peer, POLKIT_ACTION).await {
        Ok(found) => (Answer::Admitted { front: true }, Some(found)),
        Err(No::Refused(why)) => (Answer::Refused(why), None),
        Err(No::Failed(why)) => (Answer::Failed(why), None),
    };
    match &answer {
        Answer::Admitted { .. } => info!("user {} is served", peer.uid),
        Answer::Refused(why) => info!("user {} is not served: {why}", peer.uid),
        Answer::Failed(why) => warn!("user {} could not be asked about: {why}", peer.uid),
    }
    if tell.send(Notice::Answer { conn, answer }).await.is_err() {
        return;
    }
    let Some((session, facts)) = session else { return };
    let mut front = true;
    let mut changes = None;
    loop {
        // Another console is in front: the kernel says so before the login
        // manager does, and nobody has to be asked.
        let now = if console.is_elsewhere(facts.console) {
            false
        } else {
            tokio::select! {
                biased;
                // The answer may be long in coming, and is no longer the
                // right one.
                () = console.changed() => continue,
                now = in_front(&bus, &session, peer.uid, &mut changes) => now,
            }
        };
        if now != front {
            front = now;
            if tell.send(Notice::Session { conn, front }).await.is_err() {
                return;
            }
        }
        let signal = async {
            match &mut changes {
                Some(stream) => matches!(stream.next().await, None | Some(Err(_))),
                None => std::future::pending().await,
            }
        };
        let lost = tokio::select! {
            lost = signal => lost,
            () = console.changed() => false,
            () = tokio::time::sleep(LOOK_AGAIN) => false,
        };
        if lost {
            changes = None;
        }
    }
}

/// Whether the session is in front, by the login manager, whose signals of a
/// change are listened for first. What cannot be known is not in front: the
/// keyboards are given back until the login manager can be asked again.
async fn in_front(bus: &Bus, session: &OwnedObjectPath, uid: u32, changes: &mut Option<MessageStream>) -> bool {
    if changes.is_none() {
        *changes = changes_of(bus, session).await;
    }
    matches!(facts_of(bus, session).await, Ok(facts) if judge(&facts, uid).is_ok())
}

/// Whether the peer may be served, by the policy for `action`: the session
/// it belongs to, if so, and what that is.
async fn admit(bus: &Bus, peer: Peer, action: &str) -> Result<(OwnedObjectPath, SessionFacts), No> {
    let pid = peer.pid.and_then(|pid| u32::try_from(pid).ok()).ok_or_else(|| No::Refused("the kernel does not say which process this is".into()))?;
    let born = started(pid).ok_or_else(|| No::Refused("the process is gone".into()))?;
    // A program in a sandbox was given what it may reach, and the keyboard
    // is not among it. Where nobody can say, the answer is no.
    let groups = std::fs::read_to_string(format!("/proc/{pid}/cgroup")).map_err(|_| No::Refused("the process is gone".into()))?;
    if let Some(sandbox) = sandbox_of(&groups) {
        return Err(No::Refused(format!("the program runs in a sandbox of {sandbox}")));
    }
    let found = match bus.ask::<_, OwnedObjectPath>(LOGIN_BUS, LOGIN_PATH, MANAGER, "GetSessionByPID", &(pid,)).await {
        Ok(session) => {
            let facts = facts_of(bus, &session).await?;
            judge(&facts, peer.uid).map_err(|why| No::Refused(why.into()))?;
            (session, facts)
        }
        // A program that the user's service manager started, as the
        // desktops start theirs, is in no session: it is taken to belong
        // to the session the user sits at.
        Err(Unanswered::Said(name)) if name == "org.freedesktop.login1.NoSessionForPID" => session_of_user(bus, peer.uid).await?,
        Err(other) => return Err(other.into()),
    };

    // The process is named with the time it was started at: the policy kit
    // refuses a number that has been given to another process meanwhile.
    let mut subject: HashMap<&str, Variant<'_>> = HashMap::new();
    subject.insert("pid", Variant::U32(pid));
    subject.insert("start-time", Variant::U64(born));
    subject.insert("uid", Variant::I32(i32::try_from(peer.uid).map_err(|_| No::Refused("no user of this machine".into()))?));
    let details: HashMap<&str, &str> = HashMap::new();
    // No flags: nobody is asked for a password on the client's behalf.
    let question = (("unix-process", subject), action, details, 0u32, "");
    let answer: Result<(bool, bool, HashMap<String, String>), _> = bus.ask(POLICY_BUS, POLICY_PATH, POLICY, "CheckAuthorization", &question).await;
    let (allowed, _, _) = answer.map_err(|unanswered| match unanswered {
        // What it most often is: the policy was never installed, and the
        // policy kit does not know what it is asked about.
        Unanswered::Said(name) => No::Failed(format!("the policy kit answered {name}: is the policy of the helper installed?")),
        broken => broken.into(),
    })?;
    if !allowed {
        return Err(No::Refused("the policy of this machine does not allow it".into()));
    }
    if started(pid) != Some(born) {
        return Err(No::Refused("the process is gone".into()));
    }
    Ok(found)
}

fn started(pid: u32) -> Option<u64> {
    start_time(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
}

/// The session a user sits at, for a program that is in none: the graphical
/// session the login manager names for the user, or, when that is none that
/// can be served (it names none after a session that ended badly, or one
/// that is over, or one on another console), the one in front on the seat.
/// Either is judged as any other.
async fn session_of_user(bus: &Bus, uid: u32) -> Result<(OwnedObjectPath, SessionFacts), No> {
    let mut why = "the user has no session at this machine";
    for session in [display_session(bus, uid).await?, session_in_front(bus).await?].into_iter().flatten() {
        // A session that is over is not known any more: its path answers with an error.
        let facts = match facts_of(bus, &session).await {
            Ok(facts) => facts,
            Err(Unanswered::Said(_)) => continue,
            Err(broken) => return Err(broken.into()),
        };
        match judge(&facts, uid) {
            Ok(()) => return Ok((session, facts)),
            // Of somebody else's session in front there is nothing to say.
            Err(no) if facts.uid == uid => why = no,
            Err(_) => {}
        }
    }
    Err(No::Refused(why.into()))
}

/// The graphical session the login manager names for a user.
async fn display_session(bus: &Bus, uid: u32) -> Result<Option<OwnedObjectPath>, No> {
    match bus.ask::<_, OwnedObjectPath>(LOGIN_BUS, LOGIN_PATH, MANAGER, "GetUser", &(uid,)).await {
        Ok(user) => Ok(session_named(&bus.property(user.as_str(), USER, "Display").await?)),
        Err(Unanswered::Said(_)) => Ok(None),
        Err(broken) => Err(broken.into()),
    }
}

/// The session in front on the seat, whoever's it is.
async fn session_in_front(bus: &Bus) -> Result<Option<OwnedObjectPath>, No> {
    match bus.ask::<_, OwnedObjectPath>(LOGIN_BUS, LOGIN_PATH, MANAGER, "GetSeat", &(SEAT,)).await {
        Ok(seat) => Ok(session_named(&bus.property(seat.as_str(), SEATS, "ActiveSession").await?)),
        Err(Unanswered::Said(_)) => Ok(None),
        Err(broken) => Err(broken.into()),
    }
}

/// The session in a property that names one by its number and its path. No
/// session has an empty number.
fn session_named(property: &OwnedVariant) -> Option<OwnedObjectPath> {
    match pair(property) {
        Some((Variant::Str(id), Variant::ObjectPath(path))) if !id.as_str().is_empty() => Some(path.clone().into()),
        _ => None,
    }
}

async fn facts_of(bus: &Bus, session: &OwnedObjectPath) -> Result<SessionFacts, Unanswered> {
    let all: HashMap<String, OwnedVariant> = bus.ask(LOGIN_BUS, session.as_str(), PROPERTIES, "GetAll", &(SESSION,)).await?;
    let missing = |name: &str| Unanswered::Broken(format!("the login manager does not say {name}"));
    let flag = |name: &str| match all.get(name).map(|v| &**v) {
        Some(Variant::Bool(flag)) => Ok(*flag),
        _ => Err(missing(name)),
    };
    let class = match all.get("Class").map(|v| &**v) {
        Some(Variant::Str(class)) => class.to_string(),
        _ => return Err(missing("Class")),
    };
    let seat = match all.get("Seat").and_then(|v| pair(v)) {
        Some((Variant::Str(seat), _)) => seat.to_string(),
        _ => return Err(missing("Seat")),
    };
    let uid = match all.get("User").and_then(|v| pair(v)) {
        Some((Variant::U32(uid), _)) => *uid,
        _ => return Err(missing("User")),
    };
    // A session without a console, or a login manager that does not say, has number 0.
    let console = match all.get("VTNr").map(|v| &**v) {
        Some(Variant::U32(number)) => *number,
        _ => 0,
    };
    Ok(SessionFacts { active: flag("Active")?, remote: flag("Remote")?, seat, class, uid, console })
}

/// The signals that say a property of the session changed.
async fn changes_of(bus: &Bus, session: &OwnedObjectPath) -> Option<MessageStream> {
    let rule = MatchRule::builder().msg_type(Type::Signal).sender(LOGIN_BUS).interface(PROPERTIES);
    let rule = rule.member("PropertiesChanged").path(session.as_str()).build().ok()?;
    bus.signals(rule).await.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_in_front_is_read_from_the_seat_file() {
        let seat = "# This is private data. Do not parse.\nACTIVE=2\nACTIVE_UID=1000\nSESSIONS=2 c1\nUIDS=1000 120\n";
        assert_eq!(front_user_of(seat), Some(1000));
        assert_eq!(front_user_of("ACTIVE=c1\nSESSIONS=c1\n"), None, "nobody in front");
        assert_eq!(front_user_of("ACTIVE_UID=\n"), None);
    }

    /// Asks the login manager and the policy kit of the machine the tests
    /// run on about the test process itself, so that what this file sends
    /// and reads is checked against the real services and not only against
    /// what their documents say. It needs a session in front on the seat,
    /// which a build machine has not: it is run by hand, with `--ignored`.
    #[tokio::test]
    #[ignore = "needs the login manager, the policy kit, and a session in front"]
    async fn the_system_answers_about_the_process_that_asks() {
        let bus = Bus::default();
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let uid =
            status.lines().find_map(|line| line.strip_prefix("Uid:")).and_then(|ids| ids.split_ascii_whitespace().next()?.parse().ok()).unwrap();
        let me = Peer { pid: i32::try_from(std::process::id()).ok(), uid };
        // An action every machine with a login manager has, and allows the
        // user in front: the helper's own is there only once it is installed.
        let known = "org.freedesktop.login1.inhibit-delay-sleep";
        let (session, facts) = match admit(&bus, me, known).await {
            Ok(found) => found,
            Err(No::Refused(why) | No::Failed(why)) => panic!("not admitted: {why}"),
        };
        assert_eq!(judge(&facts, me.uid), Ok(()), "{facts:?}");
        // An action that nobody registered is nobody's to be allowed.
        assert!(matches!(admit(&bus, me, "org.auri.inputd.no-such-action").await, Err(No::Failed(_))));
        // Another user's process is not this session's.
        let other = Peer { pid: me.pid, uid: me.uid + 1 };
        assert!(matches!(admit(&bus, other, known).await, Err(No::Refused(_))));
        // The lock that delays sleep is given, and the signals can be waited for.
        assert!(super::super::sleep::delay_sleep(&bus).await.is_some());
        assert!(changes_of(&bus, &session).await.is_some());
    }
}

#[cfg(test)]
#[path = "login_tests.rs"]
mod on_a_bus;
