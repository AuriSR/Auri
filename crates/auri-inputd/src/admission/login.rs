//! The real admission: the kernel says who is at the other end of the
//! socket, the login manager which session that program belongs to and
//! whether it is in front, and the policy kit whether the machine's policy
//! allows it. All three are asked on the system bus, for each connection in
//! a task of its own, so that a slow answer holds up nobody's keys.

use super::{judge, start_time, Admission, Notice, Peer, SessionFacts, SleepHold, SEAT};
use crate::core::{Answer, ConnId};
use auri_inputd_proto::POLKIT_ACTION;
use futures_util::StreamExt;
use std::collections::{BTreeMap, HashMap};
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::{debug, info, warn};
use zbus::message::Type;
use zbus::{Connection, DBusError, MatchRule, MessageStream, OwnedFd, OwnedObjectPath, OwnedVariant, Variant};

const LOGIN_BUS: &str = "org.freedesktop.login1";
const LOGIN_PATH: &str = "/org/freedesktop/login1";
const MANAGER: &str = "org.freedesktop.login1.Manager";
const SESSION: &str = "org.freedesktop.login1.Session";
const USER: &str = "org.freedesktop.login1.User";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const POLICY_BUS: &str = "org.freedesktop.PolicyKit1";
const POLICY_PATH: &str = "/org/freedesktop/PolicyKit1/Authority";
const POLICY: &str = "org.freedesktop.PolicyKit1.Authority";
const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";

/// The time the system has to answer one question. A connection that is
/// asked about is answered for within a small multiple of it.
const ANSWER_TIME: Duration = Duration::from_secs(3);
/// How often a session is looked at again without a signal: the signal is
/// what is acted on, this is for the day one is lost.
const LOOK_AGAIN: Duration = Duration::from_secs(2);
/// The notices that may wait for the server.
const NOTICES_WAITING: usize = 64;

/// Why a question to the system got no answer that can be used.
enum Unanswered {
    /// The service answered with an error of its own: its name.
    Said(String),
    /// The bus, or the service, could not be reached.
    Broken(String),
}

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

/// The connection to the system bus, made when it is first needed and
/// again after it broke.
#[derive(Clone, Default)]
struct Bus(Arc<tokio::sync::Mutex<Option<Connection>>>);

impl Bus {
    async fn get(&self) -> Result<Connection, Unanswered> {
        let mut slot = self.0.lock().await;
        if let Some(bus) = &*slot {
            return Ok(bus.clone());
        }
        let bus = Connection::system().await.map_err(|e| Unanswered::Broken(format!("no system bus: {e}")))?;
        *slot = Some(bus.clone());
        Ok(bus)
    }

    /// Asks a service something, and reads its answer as `R`.
    async fn ask<B, R>(&self, service: &str, path: &str, interface: &str, method: &str, body: &B) -> Result<R, Unanswered>
    where
        B: zbus::export::serde::Serialize + zbus::wire::DynamicType,
        R: for<'d> zbus::wire::DynamicDeserialize<'d>,
    {
        let bus = self.get().await?;
        let call = bus.call_method(Some(service), path, Some(interface), method, body);
        match tokio::time::timeout(ANSWER_TIME, call).await {
            Ok(Ok(reply)) => reply.body().deserialize::<R>().map_err(|e| Unanswered::Broken(format!("{method}: {e}"))),
            Ok(Err(zbus::Error::MethodError(name, said, _))) => {
                debug!("{method}: {name}: {}", said.as_deref().unwrap_or(""));
                Err(Unanswered::Said(name.to_string()))
            }
            // The errors the D-Bus specification names.
            Ok(Err(zbus::Error::FDO(e))) => {
                debug!("{method}: {e}");
                Err(Unanswered::Said(e.name().to_string()))
            }
            Ok(Err(e)) => {
                // The connection may be dead: the next question makes a new one.
                *self.0.lock().await = None;
                Err(Unanswered::Broken(format!("{method}: {e}")))
            }
            Err(_) => Err(Unanswered::Broken(format!("{method}: no answer"))),
        }
    }

    async fn property(&self, path: &str, interface: &str, name: &str) -> Result<OwnedVariant, Unanswered> {
        self.ask(LOGIN_BUS, path, PROPERTIES, "Get", &(interface, name)).await
    }
}

/// The admission that asks the system.
pub struct Login {
    bus: Bus,
    tell: mpsc::Sender<Notice>,
    notices: mpsc::Receiver<Notice>,
    following: BTreeMap<ConnId, JoinHandle<()>>,
    sleep: JoinHandle<()>,
}

impl Login {
    /// Must be called on the runtime the server runs on.
    pub fn new() -> Login {
        let bus = Bus::default();
        let (tell, notices) = mpsc::channel(NOTICES_WAITING);
        let sleep = tokio::spawn(watch_sleep(bus.clone(), tell.clone()));
        Login { bus, tell, notices, following: BTreeMap::new(), sleep }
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
        let task = tokio::spawn(follow(conn, peer, self.bus.clone(), self.tell.clone()));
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
async fn follow(conn: ConnId, peer: Peer, bus: Bus, tell: mpsc::Sender<Notice>) {
    let (answer, session) = match admit(&bus, peer, POLKIT_ACTION).await {
        Ok(session) => (Answer::Admitted { front: true }, Some(session)),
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
    let Some(session) = session else { return };
    let mut front = true;
    let mut changes = None;
    loop {
        if changes.is_none() {
            changes = changes_of(&bus, &session).await;
        }
        let lost = match &mut changes {
            Some(stream) => matches!(tokio::time::timeout(LOOK_AGAIN, stream.next()).await, Ok(None | Some(Err(_)))),
            None => {
                tokio::time::sleep(LOOK_AGAIN).await;
                false
            }
        };
        if lost {
            changes = None;
        }
        // What cannot be known is not in front: the keyboards are given
        // back until the login manager can be asked again.
        let now = matches!(facts_of(&bus, &session).await, Ok(facts) if judge(&facts, peer.uid).is_ok());
        if now != front {
            front = now;
            if tell.send(Notice::Session { conn, front }).await.is_err() {
                return;
            }
        }
    }
}

/// Whether the peer may be served, by the policy for `action`: the session
/// it belongs to, if so.
async fn admit(bus: &Bus, peer: Peer, action: &str) -> Result<OwnedObjectPath, No> {
    let pid = peer.pid.and_then(|pid| u32::try_from(pid).ok()).ok_or_else(|| No::Refused("the kernel does not say which process this is".into()))?;
    let born = started(pid).ok_or_else(|| No::Refused("the process is gone".into()))?;
    let session = match bus.ask::<_, OwnedObjectPath>(LOGIN_BUS, LOGIN_PATH, MANAGER, "GetSessionByPID", &(pid,)).await {
        Ok(session) => session,
        // A program that the user's service manager started, as the
        // desktops start theirs, is in no session: it is taken to belong
        // to the user's graphical session, and that one is judged.
        Err(Unanswered::Said(name)) if name == "org.freedesktop.login1.NoSessionForPID" => display_session(bus, peer.uid).await?,
        Err(other) => return Err(other.into()),
    };
    let facts = facts_of(bus, &session).await?;
    judge(&facts, peer.uid).map_err(|why| No::Refused(why.into()))?;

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
    Ok(session)
}

fn started(pid: u32) -> Option<u64> {
    start_time(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
}

/// The graphical session of a user.
async fn display_session(bus: &Bus, uid: u32) -> Result<OwnedObjectPath, No> {
    let none = || No::Refused("the user has no session at this machine".into());
    let user = match bus.ask::<_, OwnedObjectPath>(LOGIN_BUS, LOGIN_PATH, MANAGER, "GetUser", &(uid,)).await {
        Ok(user) => user,
        Err(Unanswered::Said(_)) => return Err(none()),
        Err(other) => return Err(other.into()),
    };
    let display = bus.property(user.as_str(), USER, "Display").await?;
    match pair(&display) {
        Some((Variant::Str(id), Variant::ObjectPath(path))) if !id.as_str().is_empty() => Ok(path.clone().into()),
        _ => Err(none()),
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
    Ok(SessionFacts { active: flag("Active")?, remote: flag("Remote")?, seat, class, uid })
}

/// The two parts of a property that is a pair.
fn pair<'v>(value: &'v Variant<'v>) -> Option<(&'v Variant<'v>, &'v Variant<'v>)> {
    match value {
        Variant::Structure(pair) => match pair.fields() {
            [first, second] => Some((first, second)),
            _ => None,
        },
        _ => None,
    }
}

/// The signals that say a property of the session changed.
async fn changes_of(bus: &Bus, session: &OwnedObjectPath) -> Option<MessageStream> {
    let bus = bus.get().await.ok()?;
    let rule = MatchRule::builder().msg_type(Type::Signal).sender(LOGIN_BUS).interface(PROPERTIES);
    let rule = rule.member("PropertiesChanged").path(session.as_str()).build().ok()?;
    MessageStream::for_match_rule(rule, &bus, NonZeroUsize::new(8)).await.ok()
}

/// Tells the server when the machine is about to sleep and when it has
/// woken, for ever. While the machine is awake a lock is held that makes
/// the login manager wait with the sleep until the server has let go.
async fn watch_sleep(bus: Bus, tell: mpsc::Sender<Notice>) {
    loop {
        if let Err(why) = watch_sleep_once(&bus, &tell).await {
            debug!("the login manager is not heard about sleep: {why}");
        }
        if tell.is_closed() {
            return;
        }
        tokio::time::sleep(LOOK_AGAIN).await;
    }
}

async fn watch_sleep_once(bus: &Bus, tell: &mpsc::Sender<Notice>) -> Result<(), String> {
    let broken = |e: Unanswered| match e {
        Unanswered::Said(why) | Unanswered::Broken(why) => why,
    };
    let system = bus.get().await.map_err(broken)?;
    let rule = MatchRule::builder().msg_type(Type::Signal).sender(LOGIN_BUS).interface(MANAGER).member("PrepareForSleep");
    let rule = rule.build().map_err(|e| e.to_string())?;
    let signals = MessageStream::for_match_rule(rule, &system, NonZeroUsize::new(8)).await.map_err(|e| e.to_string())?;
    // What was missed while nobody listened: the state as it is now.
    let coming = matches!(&*bus.property(LOGIN_PATH, MANAGER, "PreparingForSleep").await.map_err(broken)?, Variant::Bool(true));
    let lock = if coming { None } else { delay_sleep(bus).await };
    let _ = tell.send(Notice::Sleep { coming, hold: SleepHold::none() }).await;
    hear_sleep(bus, signals, lock, tell).await
}

/// Tells the server of each PrepareForSleep the login manager sends on
/// `signals`, giving it `lock` with the sleep and taking a new one after it.
async fn hear_sleep(bus: &Bus, mut signals: MessageStream, mut lock: Option<OwnedFd>, tell: &mpsc::Sender<Notice>) -> Result<(), String> {
    let mut manager = None;
    while let Some(signal) = signals.next().await {
        let signal = signal.map_err(|e| e.to_string())?;
        if !sent_by_login_manager(bus, &signal, &mut manager).await {
            debug!("a PrepareForSleep the login manager did not broadcast is ignored");
            continue;
        }
        let coming: bool = signal.body().deserialize().map_err(|e| e.to_string())?;
        let hold = match lock.take() {
            Some(lock) if coming => SleepHold::of(lock),
            _ => SleepHold::none(),
        };
        if tell.send(Notice::Sleep { coming, hold }).await.is_err() {
            return Ok(());
        }
        if !coming {
            lock = delay_sleep(bus).await;
        }
    }
    Err("the system bus closed".into())
}

/// Whether the login manager sent `signal`: broadcast, as it sends its
/// signals, by the present owner of its name (`manager`, asked again when
/// another sent it, for the login manager may have been started again). The
/// bus holds a signal to the sender the match rule names only when it is
/// broadcast, and zbus does not compare a sender with a well-known name: a
/// signal sent straight to the helper may come from any user of the bus.
async fn sent_by_login_manager(bus: &Bus, signal: &zbus::Message, manager: &mut Option<String>) -> bool {
    let header = signal.header();
    let Some(sender) = header.sender().filter(|_| header.destination().is_none()) else { return false };
    if manager.as_deref() == Some(sender.as_str()) {
        return true;
    }
    *manager = bus.ask::<_, String>(DBUS, DBUS_PATH, DBUS, "GetNameOwner", &(LOGIN_BUS,)).await.ok();
    manager.as_deref() == Some(sender.as_str())
}

/// A lock that delays the sleep of the machine until it is dropped.
async fn delay_sleep(bus: &Bus) -> Option<OwnedFd> {
    let reason = ("sleep", "auri-inputd", "The keyboards are given back before the machine sleeps", "delay");
    match bus.ask::<_, OwnedFd>(LOGIN_BUS, LOGIN_PATH, MANAGER, "Inhibit", &reason).await {
        Ok(lock) => Some(lock),
        Err(Unanswered::Said(why) | Unanswered::Broken(why)) => {
            // Without it the keyboards are still given back on the signal,
            // only not for certain before the machine is asleep.
            debug!("the sleep of the machine cannot be delayed: {why}");
            None
        }
    }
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
        let session = match admit(&bus, me, known).await {
            Ok(session) => session,
            Err(No::Refused(why) | No::Failed(why)) => panic!("not admitted: {why}"),
        };
        let facts = facts_of(&bus, &session).await.unwrap_or_else(|_| panic!("the session has no facts"));
        assert_eq!(judge(&facts, me.uid), Ok(()), "{facts:?}");
        // An action that nobody registered is nobody's to be allowed.
        assert!(matches!(admit(&bus, me, "org.auri.inputd.no-such-action").await, Err(No::Failed(_))));
        // Another user's process is not this session's.
        let other = Peer { pid: me.pid, uid: me.uid + 1 };
        assert!(matches!(admit(&bus, other, known).await, Err(No::Refused(_))));
        // The lock that delays sleep is given, and the signals can be waited for.
        assert!(delay_sleep(&bus).await.is_some());
        assert!(changes_of(&bus, &session).await.is_some());
    }
}

#[cfg(test)]
#[path = "login_bus_tests.rs"]
mod bus_tests;
