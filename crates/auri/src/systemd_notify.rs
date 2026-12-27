//! What Auri owes systemd when a unit started it, as Orca's `orca.service`
//! starts Orca (`Type=notify-reload`, `WatchdogSec=10`): it says when it is
//! ready, says at intervals that it is alive, answers a reload (`SIGHUP`)
//! by saying it reloads and is ready again, and says when it stops. Without
//! that, systemd would kill it within seconds.
//!
//! systemd's variables are taken out of the environment as Auri starts,
//! before it has any thread, so that no program Auri starts inherits them.

use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixDatagram};
use std::sync::OnceLock;
use std::time::Duration;

/// The line to systemd, if a unit that wants to hear from Auri started it.
#[derive(Debug)]
pub struct Notifier {
    line: Option<(UnixDatagram, SocketAddr)>,
    watchdog: Option<Duration>,
}

static NOTIFIER: OnceLock<Notifier> = OnceLock::new();

/// Take systemd's variables out of the environment, and keep what they say.
/// Called before Auri has a thread of its own.
pub fn take_environment() {
    let take = |name: &str| {
        let value = std::env::var(name).ok();
        std::env::remove_var(name);
        value
    };
    let (socket, micros, pid) = (take("NOTIFY_SOCKET"), take("WATCHDOG_USEC"), take("WATCHDOG_PID"));
    let _ = NOTIFIER.set(Notifier::to(socket.as_deref(), micros.as_deref(), pid.as_deref()));
}

/// The notifier the environment asked for; one that tells nobody when it asked for none.
pub fn notifier() -> &'static Notifier {
    NOTIFIER.get_or_init(|| Notifier::to(None, None, None))
}

impl Notifier {
    fn to(socket: Option<&str>, watchdog_micros: Option<&str>, watchdog_pid: Option<&str>) -> Notifier {
        let line = socket.filter(|name| name.len() > 1).and_then(|name| {
            // A name that starts with @ is no file: it is a name in the kernel's own space of socket names.
            let address = match name.strip_prefix('@') {
                Some(in_kernel) => SocketAddr::from_abstract_name(in_kernel).ok()?,
                None if name.starts_with('/') => SocketAddr::from_pathname(name).ok()?,
                None => return None,
            };
            let socket = UnixDatagram::unbound().ok()?;
            socket.set_nonblocking(true).ok()?;
            Some((socket, address))
        });
        // The watchdog may be meant for another process of the unit.
        let ours = watchdog_pid.is_none_or(|pid| pid.parse() == Ok(std::process::id()));
        let micros = watchdog_micros.and_then(|m| m.parse::<u64>().ok()).filter(|m| *m > 0 && ours);
        Notifier { watchdog: micros.filter(|_| line.is_some()).map(Duration::from_micros), line }
    }

    /// Whether a unit that wants to hear from Auri started it.
    pub fn is_listening(&self) -> bool {
        self.line.is_some()
    }

    fn tell(&self, what: &str) {
        if let Some((socket, address)) = &self.line {
            // A message that does not get through is made up for by the next.
            if let Err(e) = socket.send_to_addr(what.as_bytes(), address) {
                tracing::debug!(error = %e, what, "systemd was not told");
            }
        }
    }

    pub fn ready(&self) {
        self.tell("READY=1");
    }

    pub fn stopping(&self) {
        self.tell("STOPPING=1");
    }

    /// A reload was asked for: Auri reloads (there is nothing it reads
    /// again), and is ready again. systemd wants to know when the reload
    /// began on its monotonic clock, later than when it asked: the time since
    /// the computer started, which counts as much or more, says so, rounded
    /// up past the hundredth of a second it is given in.
    pub fn reloaded(&self) {
        let since_start = std::fs::read_to_string("/proc/uptime").ok().and_then(|u| u.split_whitespace().next()?.parse::<f64>().ok());
        let micros = since_start.map_or(0, |seconds| (seconds * 1_000_000.0) as u64 + 10_000);
        self.tell(&format!("RELOADING=1\nMONOTONIC_USEC={micros}"));
        self.ready();
    }

    /// Tell systemd at intervals that Auri is alive, as long as its state
    /// owner beats (twice a second): a state owner that hangs is not alive,
    /// and systemd starts Auri again, as it does Orca.
    pub fn keep_alive(&'static self, heartbeat: std::sync::Arc<auri_core::Heartbeat>) {
        let Some(limit) = self.watchdog else { return };
        // Twice in the time after which it would end Auri.
        let every = (limit / 2).max(Duration::from_millis(50));
        let stale = every.max(Duration::from_secs(2));
        tokio::spawn(async move {
            let mut ticks = tokio::time::interval(every);
            loop {
                ticks.tick().await;
                if heartbeat.age() < stale {
                    self.tell("WATCHDOG=1");
                }
            }
        });
    }
}

/// The signals that stop Auri, or reload it, caught from now on: before
/// systemd is told Auri is ready, which is when it may send a reload.
pub struct Signals {
    term: tokio::signal::unix::Signal,
    int: tokio::signal::unix::Signal,
    hup: tokio::signal::unix::Signal,
}

impl Signals {
    pub fn catch() -> Option<Signals> {
        use tokio::signal::unix::{signal, SignalKind};
        match (signal(SignalKind::terminate()), signal(SignalKind::interrupt()), signal(SignalKind::hangup())) {
            (Ok(term), Ok(int), Ok(hup)) => Some(Signals { term, int, hup }),
            _ => {
                tracing::error!("cannot install signal handlers; stop Auri with SIGKILL");
                None
            }
        }
    }
}

/// Until Auri is asked to stop: by a signal, or by `stop` (the session
/// manager). SIGHUP from a unit that started Auri asks it to reload instead.
pub async fn until_asked_to_stop(signals: Option<Signals>, stop: std::sync::Arc<tokio::sync::Notify>) {
    let Some(Signals { mut term, mut int, mut hup }) = signals else {
        stop.notified().await;
        return;
    };
    loop {
        tokio::select! {
            _ = term.recv() => return,
            _ = int.recv() => return,
            _ = stop.notified() => return,
            _ = hup.recv() => {
                if !notifier().is_listening() {
                    return;
                }
                notifier().reloaded();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_systemd_gives_is_read_as_it_means_it() {
        let dir = std::env::temp_dir().join(format!("auri-notify-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("notify");
        let _ = std::fs::remove_file(&path);
        let listener = UnixDatagram::bind(&path).expect("bind");
        let socket = path.to_str().unwrap();
        let n = Notifier::to(Some(socket), Some("200000"), None);
        assert!(n.is_listening());
        assert_eq!(n.watchdog, Some(Duration::from_millis(200)));
        n.ready();
        n.reloaded();
        n.stopping();
        let mut got = Vec::new();
        let mut buffer = [0u8; 256];
        for _ in 0..4 {
            let size = listener.recv(&mut buffer).expect("a message");
            got.push(String::from_utf8_lossy(&buffer[..size]).to_string());
        }
        assert_eq!(got[0], "READY=1");
        assert!(got[1].starts_with("RELOADING=1\nMONOTONIC_USEC=") && !got[1].ends_with("=0"), "{}", got[1]);
        assert_eq!(&got[2..], ["READY=1", "STOPPING=1"]);
        // A watchdog meant for another process, a name that is no socket, none at all.
        assert_eq!(Notifier::to(Some(socket), Some("200000"), Some("1")).watchdog, None);
        assert!(!Notifier::to(Some("relative"), None, None).is_listening());
        assert!(!Notifier::to(None, Some("200000"), None).is_listening());
        assert!(Notifier::to(Some("@auri-test-abstract"), None, None).is_listening());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
