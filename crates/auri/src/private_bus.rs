//! A D-Bus bus of a test's own, for the tests that need services on one:
//! never the user's bus. Needs `dbus-daemon`; without it such a test says so
//! and passes.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

/// A bus daemon on a socket in a folder of its own.
pub(crate) struct PrivateBus {
    daemon: Child,
    dir: std::path::PathBuf,
    address: String,
}

impl PrivateBus {
    /// `name` is the test's: several run at once.
    pub(crate) fn start(name: &str) -> Option<PrivateBus> {
        let dir = std::env::temp_dir().join(format!("auri-{name}-bus-{}", std::process::id()));
        std::fs::create_dir_all(&dir).ok()?;
        let config = dir.join("bus.conf");
        let policy = r#"<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy>"#;
        let text = format!("<busconfig><type>session</type><listen>unix:path={}/socket</listen>{policy}</busconfig>", dir.display());
        std::fs::write(&config, text).ok()?;
        let started = Command::new("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .spawn();
        let Ok(mut daemon) = started else {
            let _ = std::fs::remove_dir_all(&dir);
            eprintln!("no dbus-daemon: not tested");
            return None;
        };
        let mut address = String::new();
        BufReader::new(daemon.stdout.take()?).read_line(&mut address).ok()?;
        let address = address.trim().to_string();
        Some(PrivateBus { daemon, dir, address })
    }

    pub(crate) async fn connect(&self) -> zbus::Connection {
        zbus::connection::Builder::address(self.address.as_str()).build().await.unwrap()
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
