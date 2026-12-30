//! Deadline-bounded method calls and error classification.

use crate::wire::*;
use auri_ax::AxError;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::{Connection, DBusError, OwnedObjectPath, OwnedVariant};

pub type ObjRef = (String, OwnedObjectPath);

/// Call counters, for diagnostics.
#[derive(Default)]
pub struct CallCounters {
    pub calls: AtomicU64,
    pub timeouts: AtomicU64,
    pub failed_fast: AtomicU64,
}

/// The connection plus what is known about unresponsive applications. The
/// connection is replaced when the one before was lost (see `platform`).
pub struct Caller {
    conn: std::sync::RwLock<Connection>,
    pub timeout: Duration,
    backoff: Duration,
    unresponsive: Marks,
    pub counters: CallCounters,
    /// While a lock screen is up, what is below it is not asked (see `lock`).
    pub lock: Arc<crate::lock::LockScreen>,
    /// What stands in fields is never asked for (see `hidden_fields`).
    pub(crate) hides_fields: bool,
    /// The process of each application asked about.
    processes: Mutex<HashMap<Arc<str>, u32>>,
}

/// Applications that missed a deadline. Time is passed in.
#[derive(Default)]
struct Marks {
    /// When each one missed it, and until when calls to it fail at once.
    table: Mutex<HashMap<Arc<str>, (Instant, Instant)>>,
    /// How many are in the table: every signal asks, and none should take the lock for nothing.
    count: AtomicUsize,
}

impl Marks {
    fn table(&self) -> std::sync::MutexGuard<'_, HashMap<Arc<str>, (Instant, Instant)>> {
        self.table.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn mark(&self, bus: &str, now: Instant, backoff: Duration) {
        let mut g = self.table();
        g.insert(bus.into(), (now, now + backoff));
        self.count.store(g.len(), Ordering::Relaxed);
    }

    fn forget(&self, bus: &str) {
        let mut g = self.table();
        g.remove(bus);
        self.count.store(g.len(), Ordering::Relaxed);
    }

    fn failing_fast(&self, bus: &str, now: Instant) -> bool {
        if self.count.load(Ordering::Relaxed) == 0 {
            return false;
        }
        let mut g = self.table();
        match g.get(bus) {
            Some((_, until)) if *until > now => true,
            Some(_) => {
                // Backoff over: the next call is the probe.
                g.remove(bus);
                self.count.store(g.len(), Ordering::Relaxed);
                false
            }
            None => false,
        }
    }

    fn heard_from(&self, bus: &str, now: Instant) {
        if self.count.load(Ordering::Relaxed) == 0 {
            return;
        }
        let mut g = self.table();
        if g.get(bus).is_some_and(|(since, _)| now.saturating_duration_since(*since) >= PROOF_OF_LIFE_AFTER) {
            g.remove(bus);
            self.count.store(g.len(), Ordering::Relaxed);
        }
    }
}

/// A signal that arrives this long after an application missed a deadline was
/// sent by an application that is answering again; an earlier one may have
/// been on its way before it stopped.
const PROOF_OF_LIFE_AFTER: Duration = Duration::from_millis(50);

/// At most this many applications' processes are remembered.
const MAX_PROCESSES: usize = 1024;

impl Caller {
    pub fn new(conn: Connection, timeout: Duration, backoff: Duration) -> Self {
        Caller {
            conn: std::sync::RwLock::new(conn),
            timeout,
            backoff,
            unresponsive: Marks::default(),
            counters: CallCounters::default(),
            lock: Arc::default(),
            hides_fields: false,
            processes: Mutex::default(),
        }
    }

    /// The same, never asking for what stands in a field when `hide`.
    pub fn hiding_fields(self, hide: bool) -> Self {
        Caller { hides_fields: hide, ..self }
    }

    /// The connection calls go over now.
    pub fn conn(&self) -> Connection {
        self.conn.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// Calls go over `conn` from now on; what was known of the applications
    /// on the connection before is forgotten with it.
    pub fn replace(&self, conn: Connection) {
        *self.conn.write().unwrap_or_else(std::sync::PoisonError::into_inner) = conn;
        let mut marks = self.unresponsive.table();
        marks.clear();
        self.unresponsive.count.store(0, Ordering::Relaxed);
        self.processes.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
    }

    pub fn forget(&self, bus: &str) {
        self.unresponsive.forget(bus);
        self.processes.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(bus);
    }

    /// Whether application `bus` is below a lock screen that is up. Costs a
    /// read of the lock when none is; the process of each application is
    /// asked of the bus once.
    pub async fn withholds(&self, bus: &str) -> bool {
        // Only an application has a unique name: the registry and the bus itself are no application.
        if !self.lock.is_up() || !bus.starts_with(':') {
            return false;
        }
        let pid = self.process(bus).await;
        self.lock.withholds(pid)
    }

    /// The process of the application `bus`, asked of the bus once.
    pub async fn process(&self, bus: &str) -> Option<u32> {
        let known = self.processes.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(bus).copied();
        match known {
            Some(pid) => Some(pid),
            None => self.process_of(bus).await,
        }
    }

    async fn process_of(&self, bus: &str) -> Option<u32> {
        let conn = self.conn();
        let body = (bus,);
        let asked = conn.call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "GetConnectionUnixProcessID",
            &body,
        );
        let pid = tokio::time::timeout(self.timeout, asked).await.ok()?.ok()?.body().deserialize::<u32>().ok()?;
        // A connection keeps its process; one with no answer is asked again.
        let mut known = self.processes.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if known.len() >= MAX_PROCESSES {
            known.clear();
        }
        known.insert(bus.into(), pid);
        Some(pid)
    }

    /// A signal from `bus` arrived. An application that sends signals is
    /// answering again: what it reports now must be readable now, not after
    /// the rest of its backoff. Costs one atomic read when nothing is marked.
    pub fn heard_from(&self, bus: &str) {
        self.unresponsive.heard_from(bus, Instant::now());
    }

    /// The application `bus` did not answer `method` in time: calls to it
    /// fail at once for a while. Also for one that is asked in another way
    /// than through here (see `konsole`).
    pub fn missed(&self, bus: &str, method: &str) {
        self.counters.timeouts.fetch_add(1, Ordering::Relaxed);
        self.unresponsive.mark(bus, Instant::now(), self.backoff);
        tracing::warn!(bus, method, "accessibility call timed out; failing fast for this application");
    }

    /// True while calls to `bus` fail at once, after it missed a deadline.
    pub fn is_failing_fast(&self, bus: &str) -> bool {
        self.unresponsive.failing_fast(bus, Instant::now())
    }

    /// One method call with a deadline. Dropping the returned future abandons
    /// the call; a late reply is discarded by the connection.
    pub async fn call<B, R>(&self, bus: &str, path: &str, iface: &str, method: &str, body: &B) -> Result<R, AxError>
    where
        B: serde::Serialize + zbus::wire::DynamicType + Sync,
        R: serde::de::DeserializeOwned + zbus::Type,
    {
        self.call_with(self.timeout, true, bus, path, iface, method, body).await
    }

    /// A probing call with a short deadline. Missing it says nothing about the
    /// application's health, so it is not recorded as unresponsive.
    pub async fn probe<B, R>(&self, timeout: Duration, bus: &str, path: &str, iface: &str, method: &str, body: &B) -> Result<R, AxError>
    where
        B: serde::Serialize + zbus::wire::DynamicType + Sync,
        R: serde::de::DeserializeOwned + zbus::Type,
    {
        self.call_with(timeout, false, bus, path, iface, method, body).await
    }

    #[allow(clippy::too_many_arguments)]
    async fn call_with<B, R>(&self, timeout: Duration, mark: bool, bus: &str, path: &str, iface: &str, method: &str, body: &B) -> Result<R, AxError>
    where
        B: serde::Serialize + zbus::wire::DynamicType + Sync,
        R: serde::de::DeserializeOwned + zbus::Type,
    {
        // Below a lock screen, an application is as good as gone: first, so that
        // nothing (not that it is not responding) is said of it.
        if self.withholds(bus).await {
            return Err(AxError::Gone);
        }
        if self.keeps_back(bus, path, iface, method).await {
            return Err(AxError::NotSupported);
        }
        self.exchange(timeout, mark, bus, path, iface, method, body).await
    }

    /// The question itself, and its answer.
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn exchange<B, R>(
        &self,
        timeout: Duration,
        mark: bool,
        bus: &str,
        path: &str,
        iface: &str,
        method: &str,
        body: &B,
    ) -> Result<R, AxError>
    where
        B: serde::Serialize + zbus::wire::DynamicType + Sync,
        R: serde::de::DeserializeOwned + zbus::Type,
    {
        if self.unresponsive.failing_fast(bus, Instant::now()) {
            self.counters.failed_fast.fetch_add(1, Ordering::Relaxed);
            return Err(AxError::Unresponsive);
        }
        self.counters.calls.fetch_add(1, Ordering::Relaxed);
        // What is asked about a run of a block is asked of the block (see `runs`).
        let path = bus_path(path);
        let conn = self.conn();
        // How long the application took over each question, for whoever looks into a slow command (`--log-level trace`).
        let asked = tracing::enabled!(tracing::Level::TRACE).then(Instant::now);
        let fut = conn.call_method(Some(bus), path, Some(iface), method, body);
        let answer = tokio::time::timeout(timeout, fut).await;
        if let Some(asked) = asked {
            tracing::trace!(bus, path, method, micros = asked.elapsed().as_micros() as u64, "accessibility call");
        }
        match answer {
            Err(_) => {
                if mark {
                    self.missed(bus, method);
                }
                Err(AxError::Unresponsive)
            }
            Ok(Err(e)) => Err(classify(&e)),
            Ok(Ok(m)) => m.body().deserialize::<R>().map_err(|e| AxError::Application(e.to_string())),
        }
    }

    pub async fn property(&self, bus: &str, path: &str, iface: &str, name: &str) -> Result<OwnedVariant, AxError> {
        // Which one: the call itself is written down as "Get" once it is answered.
        tracing::trace!(path, name, "property asked");
        self.call(bus, path, IFACE_PROPERTIES, "Get", &(iface, name)).await
    }
}

/// What stands between the path of a block and the number of one of its
/// runs: a stretch of its text between the blocks inside it, which the
/// reading takes for an object of its own (see `document::runs`). No path
/// of the bus holds it (paths hold letters, digits, `_` and `/`).
pub(crate) const RUN_MARK: char = '#';

/// The path of the object of the bus that `path` is, or is a run of.
pub(crate) fn bus_path(path: &str) -> &str {
    path.split_once(RUN_MARK).map_or(path, |(object, _)| object)
}

/// The name of the D-Bus error a call was answered with; `None` when it failed otherwise. `zbus` has a
/// variant of its own for the errors the D-Bus specification names, and one for all others.
pub fn error_name(e: &zbus::Error) -> Option<String> {
    match e {
        zbus::Error::MethodError(name, _, _) => Some(name.to_string()),
        zbus::Error::FDO(e) => Some(e.name().to_string()),
        _ => None,
    }
}

/// Map a D-Bus error onto Auri's error classes by error name, never by message text.
fn classify(e: &zbus::Error) -> AxError {
    match e {
        zbus::Error::MethodError(name, msg, _) => classify_name(name.as_str(), msg.as_deref()),
        zbus::Error::FDO(e) => classify_name(e.name().as_str(), e.description()),
        other => AxError::Application(other.to_string()),
    }
}

fn classify_name(name: &str, message: Option<&str>) -> AxError {
    match name {
        // NoReply is how the bus answers a pending call when the called
        // application disconnects. A slow application never produces it:
        // Auri's own deadline ends the wait long before any bus would.
        "org.freedesktop.DBus.Error.UnknownObject"
        | "org.freedesktop.DBus.Error.ServiceUnknown"
        | "org.freedesktop.DBus.Error.NameHasNoOwner"
        | "org.freedesktop.DBus.Error.Disconnected"
        | "org.freedesktop.DBus.Error.NoReply" => AxError::Gone,
        "org.freedesktop.DBus.Error.UnknownMethod"
        | "org.freedesktop.DBus.Error.UnknownInterface"
        | "org.freedesktop.DBus.Error.UnknownProperty"
        | "org.freedesktop.DBus.Error.NotSupported" => AxError::NotSupported,
        "org.freedesktop.DBus.Error.Timeout" | "org.freedesktop.DBus.Error.TimedOut" => AxError::Unresponsive,
        other => AxError::Application(format!("{other}: {}", message.unwrap_or(""))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BACKOFF: Duration = Duration::from_secs(3);
    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn an_application_that_missed_a_deadline_fails_fast_until_its_backoff_is_over() {
        let (m, t) = (Marks::default(), Instant::now());
        assert!(!m.failing_fast("a", t));
        m.mark("a", t, BACKOFF);
        assert!(m.failing_fast("a", t + ms(2000)));
        assert!(!m.failing_fast("b", t + ms(2000)));
        assert!(!m.failing_fast("a", t + ms(4000)), "the next call is the probe");
    }

    #[test]
    fn a_signal_from_the_application_ends_its_backoff() {
        let (m, t) = (Marks::default(), Instant::now());
        m.mark("a", t, BACKOFF);
        // A signal that was already on its way when the deadline passed proves nothing.
        m.heard_from("a", t + ms(10));
        assert!(m.failing_fast("a", t + ms(20)));
        // Neither does a signal of another application.
        m.heard_from("b", t + ms(500));
        assert!(m.failing_fast("a", t + ms(510)));
        // One sent later does: the application is answering again.
        m.heard_from("a", t + ms(600));
        assert!(!m.failing_fast("a", t + ms(610)));
    }

    #[test]
    fn an_application_that_left_before_answering_is_gone_not_slow() {
        // The bus answers a pending call with NoReply when the called
        // application disconnects. Auri's own deadline is never an error reply.
        assert!(matches!(classify_name("org.freedesktop.DBus.Error.NoReply", None), AxError::Gone));
        assert!(matches!(classify_name("org.freedesktop.DBus.Error.ServiceUnknown", None), AxError::Gone));
        assert!(matches!(classify_name("org.freedesktop.DBus.Error.Timeout", None), AxError::Unresponsive));
        assert!(matches!(classify_name("org.freedesktop.DBus.Error.UnknownMethod", None), AxError::NotSupported));
        assert!(matches!(classify_name("org.example.Error", Some("x")), AxError::Application(_)));
    }
}
