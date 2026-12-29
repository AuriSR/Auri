//! Connection lifecycle, registration, and the event drain.

use crate::calls::{Caller, ObjRef};
use crate::provider::AtspiProvider;
use crate::wire::*;
use auri_ax::{AxEvent, EventKind, Role};
use futures_util::StreamExt;
use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use zbus::{Connection, OwnedVariant, Variant};

#[derive(Clone, Debug)]
pub struct PlatformConfig {
    /// Deadline of one accessibility call.
    pub call_timeout: Duration,
    /// How long an application that missed a deadline is failed fast.
    pub unresponsive_backoff: Duration,
    /// Upper bound on objects visited when looking for the focused object.
    pub max_walk: usize,
    /// Diagnostic: receive every object event class instead of only the ones
    /// Auri uses. Everything Auri does not use is counted and discarded in
    /// the drain task.
    pub subscribe_all: bool,
    /// Where the connections on the accessibility bus are written down
    /// after the connection to it was lost and made again (`None`: nowhere).
    pub report_dir: Option<std::path::PathBuf>,
}

impl Default for PlatformConfig {
    fn default() -> Self {
        PlatformConfig {
            call_timeout: Duration::from_millis(800),
            unresponsive_backoff: Duration::from_secs(1),
            max_walk: 400,
            subscribe_all: false,
            report_dir: None,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("no session bus: {0}")]
    SessionBus(String),
    #[error("the accessibility bus is not available: {0}")]
    AccessibilityBus(String),
    #[error("the accessibility registry is not available: {0}")]
    Registry(String),
}

/// Counters maintained by the drain task.
#[derive(Default)]
pub struct PlatformCounters {
    /// Every signal received from the accessibility bus.
    pub signals: AtomicU64,
    /// Signals that became events for the core.
    pub forwarded: AtomicU64,
    /// Signals Auri has no use for; counted and dropped without any query.
    pub discarded: AtomicU64,
}

/// The running platform connection.
pub struct Platform {
    pub provider: Arc<AtspiProvider>,
    pub counters: Arc<PlatformCounters>,
    /// The enabled flag as found before Auri registered.
    pub was_enabled: bool,
    subscribe_all: bool,
    /// Drains the connection, and makes another when it is lost.
    supervisor: tokio::task::JoinHandle<()>,
}

impl Platform {
    /// (calls made, calls that timed out, calls failed fast) so far.
    pub fn provider_calls(&self) -> (u64, u64, u64) {
        let c = &self.provider.caller.counters;
        (c.calls.load(Ordering::Relaxed), c.timeouts.load(Ordering::Relaxed), c.failed_fast.load(Ordering::Relaxed))
    }

    /// Process identifiers of the applications on the accessibility bus.
    pub async fn application_pids(&self) -> Vec<u32> {
        self.provider.application_pids().await
    }

    /// Stop receiving events and drop the connection. The platform derives
    /// the enabled flag from registered listeners and clears it itself;
    /// nothing is written on exit.
    pub async fn shutdown(self) {
        // No connection is made again from here on.
        self.supervisor.abort();
        let _ = self.supervisor.await;
        let reg = self.provider.caller.conn();
        for ev in registered_events(self.subscribe_all) {
            let _ = tokio::time::timeout(
                Duration::from_millis(300),
                reg.call_method(Some(REGISTRY_BUS), REGISTRY_PATH, Some(IFACE_REGISTRY), "DeregisterEvent", &(ev.as_str(),)),
            )
            .await;
        }
    }
}

fn registered_events(all: bool) -> Vec<String> {
    let mut v: Vec<String> = [
        "object:state-changed:focused",
        "object:state-changed:defunct",
        "object:state-changed:busy",
        "object:text-caret-moved",
        "object:text-changed",
        "object:text-selection-changed",
        "window:activate",
        "window:deactivate",
        // The popups of the program that shows the desktop's notifications.
        "window:create",
        "document:load-complete",
    ]
    .map(String::from)
    .to_vec();
    v.extend(CHANGE_STATES.iter().map(|s| format!("object:state-changed:{s}")));
    v.extend(CHANGE_PROPERTIES.iter().map(|p| format!("object:property-change:{p}")));
    v.push("object:active-descendant-changed".into());
    v.push("object:selection-changed".into());
    v.push("object:announcement".into());
    v.push("object:state-changed:showing".into());
    // What changes in the page the user is in, which is copied for browse
    // mode. Every application sends them; the bus passes on only those of
    // the application whose page is copied (see `page_keep`).
    v.push("object:state-changed".into());
    // Of the properties, the role a script gives an element and the parent it moves it to.
    v.push("object:property-change:accessible-role".into());
    v.push("object:property-change:accessible-parent".into());
    v.push("object:children-changed".into());
    v.push("object:attributes-changed".into());
    if all {
        v.push("object:".into());
    }
    v
}

async fn status_enabled(session: &Connection) -> Option<bool> {
    let m =
        session.call_method(Some("org.a11y.Bus"), "/org/a11y/bus", Some(IFACE_PROPERTIES), "Get", &("org.a11y.Status", "IsEnabled")).await.ok()?;
    let v: OwnedVariant = m.body().deserialize().ok()?;
    bool::try_from(v).ok()
}

/// Connect, announce Auri as an active assistive technology, and start
/// delivering normalized events to `sink`.
///
/// `sink` is called from the drain task and must not block.
pub async fn start(cfg: PlatformConfig, sink: impl Fn(AxEvent) + Send + Sync + 'static) -> Result<Platform, PlatformError> {
    let session = Connection::session().await.map_err(|e| PlatformError::SessionBus(e.to_string()))?;
    let was_enabled = status_enabled(&session).await.unwrap_or(false);
    let conn = open(&bus_address(&session, false).await?).await?;
    let provider = AtspiProvider::new(Caller::new(conn.clone(), cfg.call_timeout, cfg.unresponsive_backoff), cfg.max_walk);
    let counters = Arc::new(PlatformCounters::default());
    let sink: Sink = Arc::new(sink);
    let drain = attach(&conn, &provider, &counters, &sink, cfg.subscribe_all).await?;

    // Platform versions before the flag was derived from listeners: turn the
    // generic flag on. It is never turned off again, and the separate
    // "screen reader enabled" setting is never touched.
    // The launcher updates the flag shortly after registration: give it time
    // before concluding that this platform does not derive it.
    let mut enabled = status_enabled(&session).await;
    for _ in 0..20 {
        if enabled != Some(false) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        enabled = status_enabled(&session).await;
    }
    if enabled == Some(false) {
        let r = session
            .call_method(Some("org.a11y.Bus"), "/org/a11y/bus", Some(IFACE_PROPERTIES), "Set", &("org.a11y.Status", "IsEnabled", Variant::from(true)))
            .await;
        tracing::info!(ok = r.is_ok(), "enabled flag was not derived from listeners; set it");
    }

    let apps = learn_applications(&provider).await;
    tracing::info!(applications = apps, was_enabled, "accessibility platform ready");
    let subscribe_all = cfg.subscribe_all;
    let supervisor = tokio::spawn(supervise(drain, session, provider.clone(), counters.clone(), sink, cfg));
    Ok(Platform { provider, counters, was_enabled, subscribe_all, supervisor })
}

/// Whether the accessibility bus takes a connection, so that [`start`] can read it. Nothing is asked of the
/// applications, and nothing is changed.
pub async fn reachable() -> Result<(), PlatformError> {
    let connected = async {
        let session = Connection::session().await.map_err(|e| PlatformError::SessionBus(e.to_string()))?;
        open(&bus_address(&session, false).await?).await.map(drop)
    };
    let late = || Err(PlatformError::AccessibilityBus("no connection in time".into()));
    tokio::time::timeout(REACHED_WITHIN, connected).await.unwrap_or_else(|_| late())
}

/// How long the accessibility bus has to take a connection.
const REACHED_WITHIN: Duration = Duration::from_secs(10);

/// What the drain hands events to.
type Sink = Arc<dyn Fn(AxEvent) + Send + Sync>;

/// How long the first try to connect again waits, and the longest wait
/// between two tries after that.
const RECONNECT_FIRST: Duration = Duration::from_millis(500);
const RECONNECT_MOST: Duration = Duration::from_secs(10);
/// Messages the connection keeps for the drain while it is busy for a
/// moment, before it stops reading the socket and the bus keeps them for
/// Auri instead (the bus counts what it keeps against the user's quota,
/// shared by every program of the user on the bus).
const MAX_QUEUED: NonZeroUsize = NonZeroUsize::new(4096).unwrap();
/// Connections written down in the report after a lost connection, and
/// how long writing it down may take.
const MAX_REPORTED: usize = 200;
const REPORT_TAKES_AT_MOST: Duration = Duration::from_secs(10);

/// A task that is stopped when this is dropped.
struct Aborting(tokio::task::JoinHandle<()>);

impl Drop for Aborting {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// The address of the accessibility bus: as the environment gives it, or
/// else as its launcher on the session bus says. Once a connection was
/// lost, the launcher is asked first: a bus started again has another address.
async fn bus_address(session: &Connection, launcher_first: bool) -> Result<String, PlatformError> {
    let from_environment = std::env::var("AT_SPI_BUS_ADDRESS").ok().filter(|a| !a.is_empty());
    if let Some(a) = from_environment.clone().filter(|_| !launcher_first) {
        return Ok(a);
    }
    match launcher_address(session).await {
        Ok(a) => Ok(a),
        Err(e) => from_environment.ok_or(e),
    }
}

async fn launcher_address(session: &Connection) -> Result<String, PlatformError> {
    let m = tokio::time::timeout(
        Duration::from_secs(5),
        session.call_method(Some("org.a11y.Bus"), "/org/a11y/bus", Some("org.a11y.Bus"), "GetAddress", &()),
    )
    .await
    .map_err(|_| PlatformError::AccessibilityBus("no answer from the bus launcher".into()))?
    .map_err(|e| PlatformError::AccessibilityBus(e.to_string()))?;
    m.body().deserialize().map_err(|e| PlatformError::AccessibilityBus(e.to_string()))
}

async fn open(address: &str) -> Result<Connection, PlatformError> {
    zbus::connection::Builder::address(address)
        .max_queued(MAX_QUEUED)
        .build()
        .await
        .map_err(|e| PlatformError::AccessibilityBus(e.to_string()))
}

/// Drain `conn` into `sink`, and ask for the events Auri uses: of the bus,
/// which of them it passes on; of the registry, which the applications send.
async fn attach(
    conn: &Connection,
    provider: &Arc<AtspiProvider>,
    counters: &Arc<PlatformCounters>,
    sink: &Sink,
    subscribe_all: bool,
) -> Result<Aborting, PlatformError> {
    // The stream must exist, and be drained, before anything else uses the
    // connection: an unpolled stream stalls every method call on it.
    let stream = zbus::MessageStream::from(conn);
    let drain = Aborting(tokio::spawn(drain(stream, provider.clone(), counters.clone(), sink.clone())));

    let add_match = |rule: String| {
        let conn = conn.clone();
        async move { conn.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "AddMatch", &(rule,)).await }
    };
    let mut rules = vec![
        format!("type='signal',interface='{IFACE_EVENT_WINDOW}'"),
        format!("type='signal',interface='{IFACE_EVENT_DOCUMENT}',member='LoadComplete'"),
        "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged'".to_string(),
    ];
    if subscribe_all {
        rules.push(format!("type='signal',interface='{IFACE_EVENT_OBJECT}'"));
    } else {
        // Every change of state, of children and of attributes is heard only
        // from the application whose page is copied, while it is (`page_keep`).
        // And busy: a live region done being busy is said whole.
        for state in ["focused", "defunct", "showing", "busy"].iter().chain(CHANGE_STATES) {
            rules.push(format!("type='signal',interface='{IFACE_EVENT_OBJECT}',member='StateChanged',arg0='{state}'"));
        }
        for member in ["TextCaretMoved", "TextChanged", "TextSelectionChanged", "ActiveDescendantChanged", "SelectionChanged", "Announcement"] {
            rules.push(format!("type='signal',interface='{IFACE_EVENT_OBJECT}',member='{member}'"));
        }
        for property in CHANGE_PROPERTIES {
            rules.push(format!("type='signal',interface='{IFACE_EVENT_OBJECT}',member='PropertyChange',arg0='{property}'"));
        }
    }
    for r in rules {
        add_match(r).await.map_err(|e| PlatformError::AccessibilityBus(e.to_string()))?;
    }

    // Registering listeners is what announces an assistive technology: the
    // platform derives its enabled flag from them, and toolkits start emitting.
    let mut registry_error = None;
    for attempt in 0..25 {
        registry_error = None;
        for ev in registered_events(subscribe_all) {
            if let Err(e) = register(conn, &ev).await {
                registry_error = Some(e);
                break;
            }
        }
        if registry_error.is_none() {
            break;
        }
        // The registry daemon may still be starting.
        tracing::debug!(attempt, "accessibility registry not ready yet");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    match registry_error {
        Some(e) => Err(PlatformError::Registry(e)),
        None => Ok(drain),
    }
}

/// Learn the applications already running (and wake Chromium-family
/// trees). How many there are.
async fn learn_applications(provider: &AtspiProvider) -> usize {
    let apps: Vec<ObjRef> = provider.caller.call(REGISTRY_BUS, ROOT_PATH, IFACE_ACCESSIBLE, "GetChildren", &()).await.unwrap_or_default();
    futures_util::future::join_all(apps.iter().map(|a| provider.probe_application(&a.0))).await;
    apps.len()
}

/// While Auri runs: when the connection to the accessibility bus is lost
/// (the bus closes it when the user's programs on it together keep it
/// from passing on what it is sent, as when one of them stops reading),
/// another is made, as soon as the bus takes one, and everything Auri
/// asked for is asked for again. Every node from before is invalid.
async fn supervise(
    mut drain: Aborting,
    session: Connection,
    provider: Arc<AtspiProvider>,
    counters: Arc<PlatformCounters>,
    sink: Sink,
    cfg: PlatformConfig,
) {
    loop {
        let _ = (&mut drain.0).await;
        tracing::warn!("the connection to the accessibility bus was lost");
        sink(AxEvent::now(EventKind::Disconnected));
        let mut wait = RECONNECT_FIRST;
        let conn = loop {
            tokio::time::sleep(wait).await;
            wait = (wait * 2).min(RECONNECT_MOST);
            let conn = match bus_address(&session, true).await {
                Ok(address) => open(&address).await,
                Err(e) => Err(e),
            };
            let conn = match conn {
                Ok(conn) => conn,
                Err(e) => {
                    tracing::debug!(error = %e, "the accessibility bus does not take a connection yet");
                    continue;
                }
            };
            provider.connection_replaced(conn.clone());
            match attach(&conn, &provider, &counters, &sink, cfg.subscribe_all).await {
                Ok(attached) => {
                    drain = attached;
                    break conn;
                }
                Err(e) => tracing::debug!(error = %e, "the accessibility bus took a connection, and not what Auri asks of it"),
            }
        };
        let apps = learn_applications(&provider).await;
        tracing::warn!(applications = apps, "connected to the accessibility bus again");
        sink(AxEvent::now(EventKind::Reconnected));
        // Written down beside Auri's work, never in its way.
        if let Some(dir) = cfg.report_dir.clone() {
            tokio::spawn(async move {
                let _ = tokio::time::timeout(REPORT_TAKES_AT_MOST, report_peers(&conn, &dir)).await;
            });
        }
    }
}

/// Write down who is connected to the accessibility bus, by process, after
/// the connection to it was lost: the program that kept it from passing
/// on messages may still be there, and is found by it.
async fn report_peers(conn: &Connection, dir: &std::path::Path) {
    let dbus = |method: &'static str, name: Option<String>| {
        let conn = conn.clone();
        async move {
            let call = async {
                match name {
                    Some(n) => {
                        conn.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), method, &(n,)).await
                    }
                    None => conn.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), method, &()).await,
                }
            };
            tokio::time::timeout(Duration::from_secs(2), call).await.ok()?.ok()
        }
    };
    let Some(names) = dbus("ListNames", None).await.and_then(|m| m.body().deserialize::<Vec<String>>().ok()) else { return };
    let mut lines =
        vec![format!("connections on the accessibility bus, {} seconds after the epoch, once Auri's was lost and made again:", now_secs())];
    let names: Vec<String> = names.into_iter().filter(|n| n.starts_with(':')).take(MAX_REPORTED).collect();
    let pids = futures_util::future::join_all(
        names
            .iter()
            .map(|name| async { dbus("GetConnectionUnixProcessID", Some(name.clone())).await.and_then(|m| m.body().deserialize::<u32>().ok()) }),
    )
    .await;
    for (name, pid) in names.iter().zip(pids) {
        let program = pid.and_then(|p| std::fs::read_to_string(format!("/proc/{p}/comm")).ok()).map(|c| c.trim().to_string());
        lines.push(format!("{name} pid {} {}", pid.map_or("?".into(), |p| p.to_string()), program.unwrap_or_default()));
    }
    let path = dir.join("accessibility-bus-lost.txt");
    let written = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&path, lines.join("\n") + "\n"));
    if let Err(e) = written {
        tracing::debug!(error = %e, "could not write down the connections on the accessibility bus");
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

async fn register(conn: &Connection, event: &str) -> Result<(), String> {
    let call = |with_filters: bool| {
        let conn = conn.clone();
        let event = event.to_string();
        async move {
            let fut = async {
                if with_filters {
                    conn.call_method(Some(REGISTRY_BUS), REGISTRY_PATH, Some(IFACE_REGISTRY), "RegisterEvent", &(event, Vec::<String>::new(), ""))
                        .await
                } else {
                    conn.call_method(Some(REGISTRY_BUS), REGISTRY_PATH, Some(IFACE_REGISTRY), "RegisterEvent", &(event,)).await
                }
            };
            tokio::time::timeout(Duration::from_secs(2), fut).await
        }
    };
    match call(true).await {
        Ok(Ok(_)) => Ok(()),
        Err(_) => Err("no answer".into()),
        // Older registries take only the event name.
        Ok(Err(_)) => match call(false).await {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(e)) => Err(e.to_string()),
            Err(_) => Err("no answer".into()),
        },
    }
}

#[path = "drain.rs"]
mod drain;
use drain::drain;
