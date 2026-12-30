//! A system bus for tests, with nobody on it but the test.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use zbus::Connection;

/// A bus daemon of the test's own, on a socket in a folder of its own: never the machine's bus.
pub(super) struct PrivateBus {
    daemon: Child,
    dir: std::path::PathBuf,
    address: String,
}

impl PrivateBus {
    pub(super) fn start() -> Option<PrivateBus> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("auri-inputd-bus-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).ok()?;
        let config = dir.join("bus.conf");
        let policy = r#"<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy>"#;
        let text = format!("<busconfig><type>session</type><listen>unix:path={}/socket</listen>{policy}</busconfig>", dir.display());
        std::fs::write(&config, text).ok()?;
        let mut daemon = Command::new("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        let mut address = String::new();
        BufReader::new(daemon.stdout.take()?).read_line(&mut address).ok()?;
        let address = address.trim().to_string();
        Some(PrivateBus { daemon, dir, address })
    }

    pub(super) async fn connect(&self) -> Connection {
        zbus::connection::Builder::address(self.address.as_str()).build().await.unwrap()
    }

    /// From now on it takes what it is sent, and answers nothing.
    pub(super) fn freeze(&self) {
        rustix::process::kill_process(rustix::process::Pid::from_child(&self.daemon), rustix::process::Signal::STOP).unwrap();
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
