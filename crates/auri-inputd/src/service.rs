//! What the helper owes the service manager, and the watch kept on its own
//! loop.
//!
//! A helper that hangs while it holds the keyboards has taken them from the
//! user for good: no key reaches anything any more, the emergency chord
//! included, since it is the helper that reads it. The kernel gives the
//! keyboards back when the process ends, so a helper that hangs must end.
//! Two things see to that: the service manager, which is told at intervals
//! that the loop still turns ([`Notifier`]), and, quicker and with nobody
//! else's help, a thread of the helper's own ([`Pulse`]).

use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixDatagram};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The line to the service manager, if the helper was started by one that
/// wants to hear from it (`NOTIFY_SOCKET`).
#[derive(Debug)]
pub struct Notifier {
    line: Option<(UnixDatagram, SocketAddr)>,
    watchdog: Option<Duration>,
}

impl Notifier {
    /// A notifier that tells nobody.
    pub fn silent() -> Notifier {
        Notifier { line: None, watchdog: None }
    }

    /// The notifier the environment asks for.
    pub fn from_env() -> Notifier {
        let var = |name: &str| std::env::var(name).ok();
        Notifier::to(var("NOTIFY_SOCKET").as_deref(), var("WATCHDOG_USEC").as_deref(), var("WATCHDOG_PID").as_deref())
    }

    /// The notifier for what the service manager put in `NOTIFY_SOCKET`,
    /// `WATCHDOG_USEC` and `WATCHDOG_PID`.
    fn to(socket: Option<&str>, watchdog_micros: Option<&str>, watchdog_pid: Option<&str>) -> Notifier {
        let line = socket.filter(|name| !name.is_empty()).and_then(|name| {
            // A name that starts with @ is no file: it is a name in the
            // kernel's own space of socket names.
            let address = match name.strip_prefix('@') {
                Some(in_kernel) => SocketAddr::from_abstract_name(in_kernel).ok()?,
                None => SocketAddr::from_pathname(name).ok()?,
            };
            let socket = UnixDatagram::unbound().ok()?;
            // The loop never waits for the service manager.
            socket.set_nonblocking(true).ok()?;
            Some((socket, address))
        });
        // The watchdog may be meant for another process of the service.
        let ours = watchdog_pid.is_none_or(|pid| pid.parse() == Ok(std::process::id()));
        let micros = watchdog_micros.and_then(|micros| micros.parse::<u64>().ok()).filter(|micros| *micros > 0 && ours);
        Notifier { watchdog: micros.filter(|_| line.is_some()).map(Duration::from_micros), line }
    }

    fn tell(&self, what: &str) {
        if let Some((socket, address)) = &self.line {
            // A message that does not get through is made up for by the next.
            let _ = socket.send_to_addr(what.as_bytes(), address);
        }
    }

    /// The helper listens.
    pub fn ready(&self) {
        self.tell("READY=1");
    }

    /// The helper is stopping.
    pub fn stopping(&self) {
        self.tell("STOPPING=1");
    }

    /// The loop still turns.
    pub fn alive(&self) {
        self.tell("WATCHDOG=1");
    }

    /// How often the service manager wants to hear that the loop turns, if
    /// it does: twice in the time after which it would end the helper.
    pub fn alive_every(&self) -> Option<Duration> {
        self.watchdog.map(|limit| limit / 2)
    }
}

/// How long the loop may stand still while keyboards are held.
pub const STALL_LIMIT: Duration = Duration::from_secs(1);

#[derive(Debug)]
struct Beat {
    origin: Instant,
    /// When the loop last turned, in milliseconds since `origin`.
    turned: AtomicU64,
    /// Whether a keyboard is held.
    holding: AtomicBool,
}

/// The sign of life of the server's loop, and the thread that watches it.
#[derive(Clone, Debug)]
pub struct Pulse(Arc<Beat>);

impl Default for Pulse {
    fn default() -> Self {
        Pulse::new()
    }
}

impl Pulse {
    /// A pulse that beats now.
    pub fn new() -> Pulse {
        Pulse(Arc::new(Beat { origin: Instant::now(), turned: AtomicU64::new(0), holding: AtomicBool::new(false) }))
    }

    fn millis(&self, at: Instant) -> u64 {
        u64::try_from(at.saturating_duration_since(self.0.origin).as_millis()).unwrap_or(u64::MAX)
    }

    /// The loop turns, at `now`, and says whether it holds a keyboard.
    pub fn beat(&self, now: Instant, holding: bool) {
        self.0.turned.store(self.millis(now), Ordering::Relaxed);
        self.0.holding.store(holding, Ordering::Relaxed);
    }

    /// Whether, at `now`, the loop has stood still for longer than `limit`
    /// with a keyboard held. Time before `forgiven` does not count.
    pub fn stalled(&self, now: Instant, forgiven: Instant, limit: Duration) -> bool {
        let turned = self.0.turned.load(Ordering::Relaxed).max(self.millis(forgiven));
        self.0.holding.load(Ordering::Relaxed) && self.millis(now).saturating_sub(turned) > u64::try_from(limit.as_millis()).unwrap_or(u64::MAX)
    }

    /// Starts the thread that calls `stalled` once the loop has stood still
    /// for longer than `limit` with a keyboard held. It is meant to end the
    /// process, and must not need the loop for that.
    pub fn watch(&self, limit: Duration, stalled: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
        let pulse = self.clone();
        let nap = (limit / 10).max(Duration::from_millis(1));
        std::thread::Builder::new().name("watchdog".into()).spawn(move || {
            let mut forgiven = Instant::now();
            loop {
                let before = Instant::now();
                std::thread::sleep(nap);
                let now = Instant::now();
                // A nap that took far longer than it should means that the
                // whole process stood still (it was stopped, or the machine
                // was going to sleep): the loop is not to blame for that
                // time, and gets a whole limit again.
                if now.saturating_duration_since(before) > nap + limit / 2 {
                    forgiven = now;
                }
                if pulse.stalled(now, forgiven, limit) {
                    stalled();
                    return;
                }
            }
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn a_loop_that_stands_still_is_stalled_only_while_it_holds_a_keyboard() {
        let pulse = Pulse::new();
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        pulse.beat(at(100), true);
        assert!(!pulse.stalled(at(1100), start, STALL_LIMIT), "exactly the limit is not over it");
        assert!(pulse.stalled(at(1101), start, STALL_LIMIT));
        pulse.beat(at(1200), true);
        assert!(!pulse.stalled(at(1300), start, STALL_LIMIT), "it turned again");
        // Nothing is held: the loop may sleep for as long as it likes.
        pulse.beat(at(1300), false);
        assert!(!pulse.stalled(at(60_000), start, STALL_LIMIT));
        // Time that the whole process stood still does not count.
        pulse.beat(at(60_000), true);
        assert!(pulse.stalled(at(70_000), start, STALL_LIMIT));
        assert!(!pulse.stalled(at(70_000), at(69_500), STALL_LIMIT));
    }

    #[test]
    fn the_watching_thread_acts_when_the_loop_stops_turning_and_not_before() {
        let pulse = Pulse::new();
        let (tell, told) = mpsc::channel();
        let limit = Duration::from_millis(200);
        pulse.watch(limit, move || tell.send(Instant::now()).unwrap()).unwrap();
        // A loop that turns, with a keyboard held.
        let begun = Instant::now();
        while begun.elapsed() < limit * 3 {
            pulse.beat(Instant::now(), true);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(told.try_recv().is_err(), "nothing happens while the loop turns");
        // Then it stops.
        let stopped = Instant::now();
        let acted = told.recv_timeout(limit * 10).expect("the thread acts");
        assert!(acted.duration_since(stopped) >= limit - Duration::from_millis(20), "not before the limit");
    }

    #[test]
    fn a_helper_that_no_service_manager_started_tells_nobody() {
        let notifier = Notifier::silent();
        notifier.ready();
        notifier.alive();
        notifier.stopping();
        assert_eq!(notifier.alive_every(), None);
    }

    #[test]
    fn the_service_manager_is_told_on_the_socket_it_names() {
        let dir = std::env::temp_dir().join(format!("auri-inputd-notify-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("notify");
        let _ = std::fs::remove_file(&path);
        let by_path = UnixDatagram::bind(&path).unwrap();
        // The other kind of name: one that is no file.
        let name = format!("auri-inputd-notify-test-{}", std::process::id());
        let by_name = UnixDatagram::bind_addr(&SocketAddr::from_abstract_name(&name).unwrap()).unwrap();
        for (manager, socket) in [(by_path, path.to_str().unwrap().to_owned()), (by_name, format!("@{name}"))] {
            manager.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let notifier = Notifier::to(Some(&socket), Some("3000000"), None);
            assert_eq!(notifier.alive_every(), Some(Duration::from_millis(1500)));
            let mut heard = Vec::new();
            for tell in [Notifier::ready, Notifier::alive, Notifier::stopping] {
                tell(&notifier);
                let mut buffer = [0u8; 64];
                let n = manager.recv(&mut buffer).unwrap();
                heard.push(String::from_utf8_lossy(&buffer[..n]).into_owned());
            }
            assert_eq!(heard, ["READY=1", "WATCHDOG=1", "STOPPING=1"], "{socket}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_watchdog_is_fed_only_when_it_is_this_process_that_is_watched() {
        let dir = std::env::temp_dir().join(format!("auri-inputd-watchdog-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("notify");
        let _manager = UnixDatagram::bind(&path).unwrap();
        let socket = path.to_str();
        let me = std::process::id().to_string();
        let every = |micros: Option<&str>, pid: Option<&str>| Notifier::to(socket, micros, pid).alive_every();
        assert_eq!(every(Some("2000000"), Some(&me)), Some(Duration::from_secs(1)));
        assert_eq!(every(Some("2000000"), Some("1")), None, "another process is watched");
        assert_eq!(every(None, None), None, "nobody watches");
        assert_eq!(every(Some("0"), None), None);
        assert_eq!(every(Some("soon"), None), None);
        // Without a socket to say it on there is nothing to say.
        assert_eq!(Notifier::to(None, Some("2000000"), None).alive_every(), None);
        assert_eq!(Notifier::to(Some(""), Some("2000000"), None).alive_every(), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
