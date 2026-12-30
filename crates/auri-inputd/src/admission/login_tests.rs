//! Whom the admission lets in, asked of a stand-in for the login manager and
//! the policy kit on a bus of the test's own. Needs `dbus-daemon`; without it
//! each test says so and passes.
use super::super::bus_of_a_test::PrivateBus;
use super::*;
use std::sync::{Arc, Mutex};
use tokio::sync::{watch, Notify};
use zbus::object_server::SignalEmitter;
use zbus::{fdo, interface, Connection};

/// The user the tests run as.
fn uid() -> u32 {
    rustix::process::getuid().as_raw()
}

fn path(of: &str) -> OwnedObjectPath {
    OwnedObjectPath::try_from(format!("/org/freedesktop/login1/{of}")).unwrap()
}

/// What the login manager knows, as the test sets it.
#[derive(Clone, Default)]
struct Known {
    /// The session of the asking process, if it is in one.
    of_process: Option<&'static str>,
    /// The graphical session of the user; empty for none.
    display: &'static str,
    /// The session in front on the seat.
    front: &'static str,
}

struct Manager(Arc<Mutex<Known>>);

#[interface(name = "org.freedesktop.login1.Manager")]
impl Manager {
    #[zbus(name = "GetSessionByPID")]
    fn session_by_pid(&self, _pid: u32) -> Result<OwnedObjectPath, LoginError> {
        self.0.lock().unwrap().of_process.map(path).ok_or_else(|| LoginError::NoSessionForPID("not in a session".into()))
    }
    fn get_user(&self, _uid: u32) -> OwnedObjectPath {
        path("user")
    }
    fn get_seat(&self, name: &str) -> fdo::Result<OwnedObjectPath> {
        if name == SEAT {
            Ok(path("seat"))
        } else {
            Err(fdo::Error::Failed("no such seat".into()))
        }
    }
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop.login1")]
enum LoginError {
    #[zbus(error)]
    ZBus(zbus::Error),
    NoSessionForPID(String),
}

fn named(session: &str) -> (String, OwnedObjectPath) {
    (session.to_string(), path(if session.is_empty() { "none" } else { session }))
}

struct User(Arc<Mutex<Known>>);

#[interface(name = "org.freedesktop.login1.User")]
impl User {
    #[zbus(property)]
    fn display(&self) -> (String, OwnedObjectPath) {
        named(self.0.lock().unwrap().display)
    }
}

struct Seat(Arc<Mutex<Known>>);

#[interface(name = "org.freedesktop.login1.Seat")]
impl Seat {
    #[zbus(property)]
    fn active_session(&self) -> (String, OwnedObjectPath) {
        named(self.0.lock().unwrap().front)
    }
}

struct Session(SessionFacts, Arc<Answers>);

/// Whether the login manager answers what it is asked about its sessions.
struct Answers {
    given: watch::Sender<bool>,
    /// It was asked while it gave none.
    kept_waiting: Notify,
}

#[interface(name = "org.freedesktop.login1.Session")]
impl Session {
    #[zbus(property)]
    async fn active(&self) -> bool {
        if !*self.1.given.borrow() {
            self.1.kept_waiting.notify_one();
            let _ = self.1.given.subscribe().wait_for(|given| *given).await;
        }
        self.0.active
    }
    #[zbus(property)]
    fn remote(&self) -> bool {
        self.0.remote
    }
    #[zbus(property)]
    fn class(&self) -> String {
        self.0.class.clone()
    }
    #[zbus(property)]
    fn seat(&self) -> (String, OwnedObjectPath) {
        (self.0.seat.clone(), path("seat"))
    }
    #[zbus(property)]
    fn user(&self) -> (u32, OwnedObjectPath) {
        (self.0.uid, path("user"))
    }
    #[zbus(property, name = "VTNr")]
    fn console(&self) -> u32 {
        self.0.console
    }
}

struct Policy;

#[interface(name = "org.freedesktop.PolicyKit1.Authority")]
impl Policy {
    fn check_authorization(
        &self,
        _subject: (String, HashMap<String, OwnedVariant>),
        action: &str,
        _details: HashMap<String, String>,
        _flags: u32,
        _cancel: &str,
    ) -> (bool, bool, HashMap<String, String>) {
        (action == POLKIT_ACTION, false, HashMap::new())
    }
}

/// The user's own session in front on the seat, on the second console.
fn mine() -> SessionFacts {
    SessionFacts { active: true, seat: SEAT.into(), class: "user".into(), remote: false, uid: uid(), console: 2 }
}

/// A machine with these sessions.
struct Machine {
    known: Arc<Mutex<Known>>,
    answers: Arc<Answers>,
    system: Connection,
    bus: Bus,
    _daemon: PrivateBus,
}

impl Machine {
    async fn with(sessions: &[(&str, SessionFacts)]) -> Option<Machine> {
        let Some(daemon) = PrivateBus::start() else {
            eprintln!("no dbus-daemon: not tested");
            return None;
        };
        let known = Arc::new(Mutex::new(Known::default()));
        let system = daemon.connect().await;
        let objects = system.object_server();
        objects.at(LOGIN_PATH, Manager(known.clone())).await.unwrap();
        objects.at(path("user"), User(known.clone())).await.unwrap();
        objects.at(path("seat"), Seat(known.clone())).await.unwrap();
        objects.at(POLICY_PATH, Policy).await.unwrap();
        let answers = Arc::new(Answers { given: watch::Sender::new(true), kept_waiting: Notify::new() });
        for (name, facts) in sessions {
            objects.at(path(name), Session(facts.clone(), answers.clone())).await.unwrap();
        }
        system.request_name(LOGIN_BUS).await.unwrap();
        system.request_name(POLICY_BUS).await.unwrap();
        let bus = Bus(Arc::new(tokio::sync::Mutex::new(Some(daemon.connect().await))));
        Some(Machine { known, answers, system, bus, _daemon: daemon })
    }

    fn knows(&self, known: Known) {
        *self.known.lock().unwrap() = known;
    }

    /// The session this test process is let in with, or why it is not.
    async fn admits(&self) -> Result<String, String> {
        let me = Peer { pid: i32::try_from(std::process::id()).ok(), uid: uid() };
        match admit(&self.bus, me, POLKIT_ACTION).await {
            Ok((session, _)) => Ok(session.as_str().rsplit('/').next().unwrap_or("").to_string()),
            Err(No::Refused(why)) => Err(why),
            Err(No::Failed(why)) => panic!("nobody could be asked: {why}"),
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_program_in_no_session_belongs_to_the_one_its_user_sits_at() {
    let stale = SessionFacts { active: false, ..mine() };
    let Some(machine) = Machine::with(&[("good", mine()), ("stale", stale)]).await else { return };
    // The graphical session of the user, as long as it is one that is served; and the one in front on the seat when the
    // login manager names none, one that is over, or one in the background.
    for display in ["good", "", "over", "stale"] {
        machine.knows(Known { display, front: "good", ..Known::default() });
        assert_eq!(machine.admits().await.as_deref(), Ok("good"), "{display:?}");
    }
    // The session of the process itself, where it has one, counts alone.
    machine.knows(Known { of_process: Some("stale"), display: "good", front: "good" });
    assert_eq!(machine.admits().await, Err("the session is not in front".into()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_login_screen_or_another_user_in_front_is_never_taken_for_the_user_s_session() {
    let greeter = SessionFacts { class: "greeter".into(), ..mine() };
    let theirs = SessionFacts { uid: uid() + 1, ..mine() };
    let stale = SessionFacts { active: false, ..mine() };
    let Some(machine) = Machine::with(&[("greeter", greeter), ("theirs", theirs), ("stale", stale)]).await else { return };
    machine.knows(Known { front: "greeter", ..Known::default() });
    assert_eq!(machine.admits().await, Err("the session is no user's own session".into()));
    machine.knows(Known { front: "theirs", ..Known::default() });
    assert_eq!(machine.admits().await, Err("the user has no session at this machine".into()));
    machine.knows(Known { display: "stale", front: "theirs", ..Known::default() });
    assert_eq!(machine.admits().await, Err("the session is not in front".into()));
    machine.knows(Known::default());
    assert_eq!(machine.admits().await, Err("the user has no session at this machine".into()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_keyboards_are_let_go_of_the_moment_another_console_is_in_front() {
    let Some(machine) = Machine::with(&[("good", mine())]).await else { return };
    machine.knows(Known { of_process: Some("good"), ..Known::default() });
    let (kernel, console) = Console::of_a_test(2);
    let (tell, mut notices) = mpsc::channel(8);
    let me = Peer { pid: i32::try_from(std::process::id()).ok(), uid: uid() };
    let following = tokio::spawn(follow(7, me, machine.bus.clone(), console, tell));
    let mut next = async || match tokio::time::timeout(Duration::from_secs(10), notices.recv()).await {
        Ok(Some(Notice::Answer { conn: 7, answer: Answer::Admitted { front } })) => front,
        Ok(Some(Notice::Session { conn: 7, front })) => front,
        other => panic!("{other:?}"),
    };
    assert!(next().await, "let in, and in front");
    // The login manager still has the session in front, and is not waited for.
    kernel.send_replace(Some(3));
    assert!(!next().await);
    kernel.send_replace(Some(2));
    assert!(next().await);
    // Nor while it is being asked and does not answer.
    machine.answers.given.send_replace(false);
    tokio::time::timeout(Duration::from_secs(10), machine.answers.kept_waiting.notified()).await.expect("it is asked again and again");
    let switched = std::time::Instant::now();
    kernel.send_replace(Some(3));
    assert!(!next().await);
    assert!(switched.elapsed() < Duration::from_secs(1));
    machine.answers.given.send_replace(true);
    kernel.send_replace(Some(2));
    assert!(next().await);
    // And without a word of the kernel, by the login manager's.
    let at = path("good");
    let session = machine.system.object_server().interface::<_, Session>(&at).await.unwrap();
    session.get_mut().await.0.active = false;
    let emitter: &SignalEmitter<'_> = session.signal_emitter();
    session.get().await.active_changed(emitter).await.unwrap();
    assert!(!next().await);
    following.abort();
}
