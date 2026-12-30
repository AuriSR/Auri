//! A stand-in for logind on a bus of the test's own. Needs `dbus-daemon`;
//! without it each test says so and passes.
use super::*;
use crate::private_bus::PrivateBus;
use tokio::sync::mpsc;

const GREETER: &str = "/org/freedesktop/login1/session/c1";
const SIGNED_IN: &str = "/org/freedesktop/login1/session/_32";
const MANAGER: &str = "/org/freedesktop/login1/session/c2";
const OTHER: &str = "/org/freedesktop/login1/session/c3";
const UID: u32 = 60578;

/// The sessions of logind: the user, the path.
struct Sessions(Vec<(u32, &'static str)>);

#[zbus::interface(name = "org.freedesktop.login1.Manager")]
impl Sessions {
    fn list_sessions(&self) -> Vec<(String, u32, String, String, OwnedObjectPath)> {
        let listed =
            |(uid, path): &(u32, &'static str)| ("1".into(), *uid, "someone".into(), "seat0".into(), OwnedObjectPath::try_from(*path).unwrap());
        self.0.iter().map(listed).collect()
    }
}

struct Session {
    class: &'static str,
    active: bool,
}

#[zbus::interface(name = "org.freedesktop.login1.Session")]
impl Session {
    #[zbus(property)]
    fn class(&self) -> String {
        self.class.into()
    }
    #[zbus(property)]
    fn state(&self) -> String {
        if self.active { "active" } else { "online" }.into()
    }
    #[zbus(property)]
    fn active(&self) -> bool {
        self.active
    }
    #[zbus(property, name = "VTNr")]
    fn vt_nr(&self) -> u32 {
        1
    }
}

/// logind with these sessions of the login screen's user, all in front.
async fn logind(bus: &PrivateBus, sessions: &[(&'static str, &'static str)]) -> Connection {
    let logind = bus.connect().await;
    let objects = logind.object_server();
    // Somebody else's comes first in the list.
    let listed = std::iter::once((1000, SIGNED_IN)).chain(sessions.iter().map(|(path, _)| (UID, *path))).collect();
    objects.at(LOGIND_PATH, Sessions(listed)).await.unwrap();
    for (path, class) in sessions {
        objects.at(*path, Session { class, active: true }).await.unwrap();
    }
    logind.request_name(LOGIND).await.unwrap();
    logind
}

async fn activate(logind: &Connection, path: &str, active: bool) {
    let session = logind.object_server().interface::<_, Session>(path).await.unwrap();
    session.get_mut().await.active = active;
    session.get().await.active_changed(session.signal_emitter()).await.unwrap();
}

async fn next(told: &mut mpsc::UnboundedReceiver<bool>) -> Option<bool> {
    tokio::time::timeout(Duration::from_secs(5), told.recv()).await.ok().flatten()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_session_of_the_login_screen_is_found_among_those_of_its_user() {
    let Some(bus) = PrivateBus::start("login-look") else { return };
    // GDM of old has one user for all its sessions, whatever they are.
    let _logind = logind(&bus, &[(MANAGER, "manager"), (OTHER, "user"), (GREETER, "greeter")]).await;
    let own = look(&bus.connect().await, UID).await.unwrap();
    assert_eq!((own.path.as_str(), own.of_a_user, own.front, own.terminal), (GREETER, false, true, Some(1)));
    assert_eq!(look(&bus.connect().await, 1234).await, None, "a user with no session");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_somebody_signed_in_to_is_told_from_a_login_screens() {
    let Some(bus) = PrivateBus::start("login-user") else { return };
    let _logind = logind(&bus, &[(MANAGER, "manager"), (GREETER, "user")]).await;
    assert!(look(&bus.connect().await, UID).await.unwrap().of_a_user);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn it_is_told_when_another_session_is_in_front_when_it_is_back_and_when_it_has_ended() {
    let Some(bus) = PrivateBus::start("login-follow") else { return };
    let logind = logind(&bus, &[(GREETER, "greeter")]).await;
    let auri = bus.connect().await;
    let own = look(&auri, UID).await;
    let (tx, mut told) = mpsc::unbounded_channel();
    let following = tokio::spawn(follow(auri.clone(), UID, own, move |front| {
        let _ = tx.send(front);
    }));
    activate(&logind, GREETER, false).await;
    assert_eq!(next(&mut told).await, Some(false));
    // Another user of the bus says it is in front: logind is asked, and it is not.
    let other = bus.connect().await;
    let changed = HashMap::from([("Active", zbus::Variant::from(true))]);
    let me = auri.unique_name().unwrap().to_string();
    other.emit_signal(Some(me.as_str()), GREETER, PROPERTIES, "PropertiesChanged", &(LOGIND_SESSION, changed, Vec::<String>::new())).await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(told.try_recv().is_err(), "only logind says who is in front");
    activate(&logind, GREETER, true).await;
    assert_eq!(next(&mut told).await, Some(true));
    // It ends: what goes on for a moment longer says nothing.
    logind.object_server().remove::<Session, _>(GREETER).await.unwrap();
    other
        .emit_signal(
            Some(me.as_str()),
            GREETER,
            PROPERTIES,
            "PropertiesChanged",
            &(LOGIND_SESSION, HashMap::<&str, zbus::Variant<'_>>::new(), Vec::<String>::new()),
        )
        .await
        .unwrap();
    assert_eq!(next(&mut told).await, Some(false));
    tokio::time::timeout(Duration::from_secs(5), following).await.expect("nothing is followed any more").map(|of_a_user| assert!(!of_a_user)).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_logind_calls_somebodys_only_later_is_silent_and_followed_no_more() {
    let Some(bus) = PrivateBus::start("login-late") else { return };
    let auri = bus.connect().await;
    // Logind did not answer as Auri started.
    let (tx, mut told) = mpsc::unbounded_channel();
    let following = tokio::spawn(follow(auri, UID, None, move |front| {
        let _ = tx.send(front);
    }));
    let _logind = logind(&bus, &[(GREETER, "user")]).await;
    let of_a_user = tokio::time::timeout(Duration::from_secs(20), following).await.expect("nothing is followed any more").unwrap();
    assert!(of_a_user);
    assert_eq!(told.try_recv(), Ok(false));
}
