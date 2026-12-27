//! Orca's service on the isolated session bus: messages said, interrupts,
//! what is Orca's own refused, and the names given to an Orca that starts.
//! The Orca is a stand-in, a script named `orca`, as Orca's own is.
use super::*;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::Duration;
use tokio::sync::mpsc;

/// Only inside the isolated session (e2e/harness/session.sh): never on the user's own bus.
fn isolated() -> bool {
    std::env::var_os("AURI_E2E_ROOT").is_some()
}

/// One service on the bus at a time: each test's ends with its runtime.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn call<R: serde::de::DeserializeOwned + zbus::zvariant::Type>(c: &Connection, name: &str, path: &str, interface: &str, method: &str, body: &(impl serde::Serialize + zbus::zvariant::DynamicType)) -> zbus::Result<R> {
    c.call_method(Some(name), path, Some(interface), method, body).await?.body().deserialize::<R>()
}

async fn next(rx: &mut mpsc::UnboundedReceiver<HostNews>) -> Option<HostNews> {
    tokio::time::timeout(Duration::from_secs(5), rx.recv()).await.ok().flatten()
}

/// Wait until `name` has an owner that is (or is not) this process's service.
async fn owner_is(c: &Connection, name: &str, ours: bool) {
    let bus = DBusProxy::new(c).await.unwrap();
    for _ in 0..100 {
        if let Ok(owner) = bus.get_name_owner(BusName::try_from(name).unwrap()).await {
            let pid = bus.get_connection_unix_process_id(BusName::from(owner)).await.unwrap_or(0);
            if (pid == std::process::id()) == ours {
                return;
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{name} never had {} owner", if ours { "Auri as" } else { "another" });
}

/// The stand-in Orca: connects, waits `delay`, asks for `name` as Orca does,
/// and serves it. What it prints is read blocking: the tests that use it run
/// the service on another thread.
struct Orca {
    child: Child,
    lines: BufReader<ChildStdout>,
}

impl Orca {
    fn start(name: &str, path: &str, delay: f32) -> Orca {
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/orca");
        let mut child = Command::new("python3")
            .args([script, name, path, &delay.to_string()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("python3 runs the stand-in Orca");
        let lines = BufReader::new(child.stdout.take().unwrap());
        Orca { child, lines }
    }
    fn line(&mut self) -> String {
        let mut line = String::new();
        self.lines.read_line(&mut line).unwrap();
        line.trim().to_string()
    }
    fn stop(mut self) {
        drop(self.child.stdin.take().map(|mut s| s.write_all(b"")));
        let _ = self.child.wait();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn messages_are_said_interrupts_stop_speech_and_what_is_orca_s_own_is_refused() {
    if !isolated() {
        return;
    }
    let _one = ONE_AT_A_TIME.lock().await;
    let (tx, mut rx) = mpsc::unbounded_channel();
    tokio::spawn(serve(tx, None));
    let c = Connection::session().await.unwrap();
    owner_is(&c, BUS_NAME, true).await;
    owner_is(&c, ORCA1_BUS_NAME, true).await;
    let said: bool = call(&c, BUS_NAME, OBJECT_PATH, BUS_NAME, "PresentMessage", &("Build finished",)).await.unwrap();
    assert!(said);
    assert_eq!(next(&mut rx).await, Some(HostNews::Message("Build finished".into())));
    // Orca 51's name: both of its methods speak.
    for method in ["PresentMessage", "SpeakMessage"] {
        let said: bool = call(&c, ORCA1_BUS_NAME, ORCA1_OBJECT_PATH, ORCA1_BUS_NAME, method, &(method,)).await.unwrap();
        assert!(said);
        assert_eq!(next(&mut rx).await, Some(HostNews::Message(method.into())));
    }
    // An empty message is answered and says nothing; a very long one is cut.
    let _: bool = call(&c, BUS_NAME, OBJECT_PATH, BUS_NAME, "PresentMessage", &("",)).await.unwrap();
    let _: bool = call(&c, BUS_NAME, OBJECT_PATH, BUS_NAME, "PresentMessage", &("ş".repeat(MAX_MESSAGE_LENGTH + 5),)).await.unwrap();
    assert_eq!(next(&mut rx).await, Some(HostNews::Message("ş".repeat(MAX_MESSAGE_LENGTH))));
    // Interrupting, both ways.
    let stopped: bool = call(&c, ORCA1_BUS_NAME, SPEECH_MANAGER_PATH, "org.gnome.Orca1.SpeechManager", "InterruptSpeech", &(false,)).await.unwrap();
    assert!(stopped);
    assert_eq!(next(&mut rx).await, Some(HostNews::Interrupt));
    let stopped: bool = call(&c, BUS_NAME, MODULE_PATH, "org.gnome.Orca.Module", "ExecuteCommand", &(INTERRUPT_COMMAND, false)).await.unwrap();
    assert!(stopped);
    assert_eq!(next(&mut rx).await, Some(HostNews::Interrupt));
    let other: bool = call(&c, BUS_NAME, MODULE_PATH, "org.gnome.Orca.Module", "ExecuteCommand", &("ToggleSpeech", false)).await.unwrap();
    assert!(!other);
    // What Orca does itself is refused, Quit above all.
    for (name, path) in [(BUS_NAME, OBJECT_PATH), (ORCA1_BUS_NAME, ORCA1_OBJECT_PATH)] {
        let quit = call::<bool>(&c, name, path, name, "Quit", &()).await;
        assert!(matches!(quit, Err(zbus::Error::MethodError(ref e, _, _)) if e.as_str() == "org.freedesktop.DBus.Error.NotSupported"), "{quit:?}");
    }
    let version: String = call(&c, BUS_NAME, OBJECT_PATH, BUS_NAME, "GetVersion", &()).await.unwrap();
    assert_eq!(version, env!("CARGO_PKG_VERSION"));
    assert!(rx.try_recv().is_err(), "nothing else was told");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_orca_that_starts_is_given_its_name_and_auri_answers_again_once_it_has_gone() {
    if !isolated() {
        return;
    }
    let _one = ONE_AT_A_TIME.lock().await;
    let (tx, mut rx) = mpsc::unbounded_channel();
    tokio::spawn(serve(tx, None));
    let c = Connection::session().await.unwrap();
    owner_is(&c, BUS_NAME, true).await;
    owner_is(&c, ORCA1_BUS_NAME, true).await;
    // Orca before 51 starts: Auri gives both names up, Orca takes its own,
    // and Auri answers Orca 51's name again, which that Orca leaves alone.
    let mut orca = Orca::start(BUS_NAME, OBJECT_PATH, 0.5);
    assert_eq!(orca.line(), "reply 1");
    let _: bool = call(&c, BUS_NAME, OBJECT_PATH, BUS_NAME, "PresentMessage", &("for Orca",)).await.unwrap();
    assert_eq!(orca.line(), "heard for Orca");
    owner_is(&c, ORCA1_BUS_NAME, true).await;
    let _: bool = call(&c, ORCA1_BUS_NAME, ORCA1_OBJECT_PATH, ORCA1_BUS_NAME, "PresentMessage", &("for Auri",)).await.unwrap();
    assert_eq!(next(&mut rx).await, Some(HostNews::Message("for Auri".into())));
    // Orca quits: Auri, waiting behind it, answers its name again.
    orca.stop();
    owner_is(&c, BUS_NAME, true).await;
    let _: bool = call(&c, BUS_NAME, OBJECT_PATH, BUS_NAME, "PresentMessage", &("back",)).await.unwrap();
    assert_eq!(next(&mut rx).await, Some(HostNews::Message("back".into())));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn orca_51_is_given_its_name_the_old_one_still_speaks_and_in_wayland_both_readers_are_said_once() {
    if !isolated() {
        return;
    }
    let _one = ONE_AT_A_TIME.lock().await;
    let (tx, mut rx) = mpsc::unbounded_channel();
    tokio::spawn(serve(tx, Some(Some("Super+Alt+S"))));
    let c = Connection::session().await.unwrap();
    owner_is(&c, BUS_NAME, true).await;
    owner_is(&c, ORCA1_BUS_NAME, true).await;
    let mut orca = Orca::start(ORCA1_BUS_NAME, ORCA1_OBJECT_PATH, 0.5);
    assert_eq!(orca.line(), "reply 1");
    assert_eq!(next(&mut rx).await, Some(HostNews::OrcaAlongside { switch: Some("Super+Alt+S") }));
    let _: bool = call(&c, ORCA1_BUS_NAME, ORCA1_OBJECT_PATH, ORCA1_BUS_NAME, "SpeakMessage", &("for Orca",)).await.unwrap();
    assert_eq!(orca.line(), "heard for Orca");
    // Auri gave both names up while it could not tell which this Orca serves, and has the old one again.
    owner_is(&c, BUS_NAME, true).await;
    let _: bool = call(&c, BUS_NAME, OBJECT_PATH, BUS_NAME, "PresentMessage", &("for Auri",)).await.unwrap();
    assert_eq!(next(&mut rx).await, Some(HostNews::Message("for Auri".into())));
    orca.stop();
    owner_is(&c, ORCA1_BUS_NAME, true).await;
    let _: bool = call(&c, ORCA1_BUS_NAME, ORCA1_OBJECT_PATH, ORCA1_BUS_NAME, "PresentMessage", &("back",)).await.unwrap();
    assert_eq!(next(&mut rx).await, Some(HostNews::Message("back".into())));
    // Said once in a run.
    let mut again = Orca::start(ORCA1_BUS_NAME, ORCA1_OBJECT_PATH, 0.5);
    assert_eq!(again.line(), "reply 1");
    again.stop();
    owner_is(&c, ORCA1_BUS_NAME, true).await;
    assert!(rx.try_recv().is_err(), "nothing more was told");
}

#[test]
fn orca_is_known_by_the_program_in_its_command_line() {
    let waiting = |arguments: &[&str]| Command::new("python3").args(arguments).stdin(Stdio::piped()).spawn().expect("python3 runs");
    let mut orca = waiting(&[concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/orca"), "--wait"]);
    let mut other = waiting(&["-c", "import sys; sys.stdin.read()"]);
    // On a busy computer the program is a moment away from being the one started.
    let known = (0..100).any(|_| is_orca(orca.id()) || { std::thread::sleep(std::time::Duration::from_millis(20)); false });
    assert!(known);
    assert!(!is_orca(other.id()));
    assert!(!is_orca(u32::MAX), "no such process");
    for child in [&mut orca, &mut other] {
        drop(child.stdin.take());
        let _ = child.wait();
    }
}
