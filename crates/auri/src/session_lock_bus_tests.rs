//! logind's signals on a bus of the test's own, with a stand-in logind and
//! another user of the bus: only what the owner of logind's name broadcast
//! is heard. Needs `dbus-daemon`; without it the test says so and passes.
use super::*;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

/// A bus daemon of the test's own, on a socket in a folder of its own: never the user's bus.
struct PrivateBus {
    daemon: Child,
    dir: std::path::PathBuf,
    address: String,
}

impl PrivateBus {
    fn start() -> Option<PrivateBus> {
        let dir = std::env::temp_dir().join(format!("auri-lock-bus-{}", std::process::id()));
        std::fs::create_dir_all(&dir).ok()?;
        let config = dir.join("bus.conf");
        let policy = r#"<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy>"#;
        let text = format!("<busconfig><type>session</type><listen>unix:path={}/socket</listen>{policy}</busconfig>", dir.display());
        std::fs::write(&config, text).ok()?;
        let mut daemon =
            Command::new("dbus-daemon").arg(format!("--config-file={}", config.display())).args(["--nofork", "--print-address"]).stdout(Stdio::piped()).spawn().ok()?;
        let mut address = String::new();
        BufReader::new(daemon.stdout.take()?).read_line(&mut address).ok()?;
        let address = address.trim().to_string();
        Some(PrivateBus { daemon, dir, address })
    }

    async fn connect(&self) -> Connection {
        zbus::connection::Builder::address(self.address.as_str()).unwrap().build().await.unwrap()
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn what(h: &Heard) -> String {
    match h {
        Heard::Lock => "lock".into(),
        Heard::Unlock => "unlock".into(),
        Heard::Hint(on) => format!("hint {on}"),
        Heard::Active(..) | Heard::Owner(_) => "other".into(),
    }
}

async fn next(heard: &mut mpsc::UnboundedReceiver<Heard>) -> Option<String> {
    tokio::time::timeout(Duration::from_secs(5), heard.recv()).await.ok().flatten().map(|h| what(&h))
}

async fn signal(from: &Connection, to: Option<&str>, path: &str, member: &str) {
    from.emit_signal(to, path, LOGIND_SESSION, member, &()).await.unwrap();
}

async fn hint(from: &Connection, to: Option<&str>, path: &str, on: bool) {
    let changed = std::collections::HashMap::from([("LockedHint", zbus::zvariant::Value::from(on))]);
    from.emit_signal(to, path, PROPERTIES, "PropertiesChanged", &(LOGIND_SESSION, changed, Vec::<String>::new())).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_what_the_owner_of_loginds_name_broadcast_is_heard() {
    let Some(bus) = PrivateBus::start() else {
        eprintln!("no dbus-daemon: not tested");
        return;
    };
    let path = "/org/freedesktop/login1/session/_31";
    let session = OwnedObjectPath::try_from(path).unwrap();
    let (logind, auri, other) = (bus.connect().await, bus.connect().await, bus.connect().await);
    logind.request_name(LOGIND).await.unwrap();
    let (tx, mut heard) = mpsc::unbounded_channel();
    hear_logind(&auri, &session, tx).await.expect("logind is listened to");
    let me = auri.unique_name().unwrap().to_string();

    // Another user of the bus sends Unlock and a cleared hint straight to Auri: nothing is heard of it.
    signal(&other, Some(&me), path, "Unlock").await;
    hint(&other, Some(&me), path, false).await;
    // Nor of what logind itself sent to Auri alone: logind broadcasts.
    signal(&logind, Some(&me), path, "Unlock").await;
    signal(&logind, None, path, "Lock").await;
    assert_eq!(next(&mut heard).await.as_deref(), Some("lock"));
    hint(&logind, None, path, true).await;
    assert_eq!(next(&mut heard).await.as_deref(), Some("hint true"));

    // logind starts again: what the new owner broadcasts is heard, the old one's not.
    logind.release_name(LOGIND).await.unwrap();
    let again = bus.connect().await;
    again.request_name(LOGIND).await.unwrap();
    signal(&logind, Some(&me), path, "Unlock").await;
    signal(&other, Some(&me), path, "Unlock").await;
    signal(&again, None, path, "Unlock").await;
    assert_eq!(next(&mut heard).await.as_deref(), Some("unlock"));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(heard.try_recv().is_err(), "nothing else is heard");
}
