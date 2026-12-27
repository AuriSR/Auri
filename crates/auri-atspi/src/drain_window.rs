//! A window that comes up: one of the program that shows the desktop's
//! notifications (Orca's script of the notification daemons) is a popup of
//! labels that says it is a notification in no other way.

use super::*;

/// The programs that show the desktop's notifications, by the name of their
/// application (Orca's aliases of its notification-daemon script).
const NOTIFICATION_DAEMONS: &[&str] = &["notification-daemon", "mate-notification-daemon", "xfce4-notifyd"];

/// A window was created by `bus`: said as a notification when its program shows
/// the desktop's. An application already known is answered at once; one that is
/// not is asked only while the drain may ask (`may_ask`), as every application
/// makes windows for its menus and tooltips, and one that does not answer is
/// not remembered.
pub(super) fn created(
    provider: &Arc<AtspiProvider>,
    counters: &Arc<PlatformCounters>,
    sink: &Sink,
    bus: &str,
    path: &str,
    may_ask: impl FnOnce() -> bool,
) {
    let notified = |p: &AtspiProvider, counters: &PlatformCounters, sink: &Sink, bus: &str, path: &str| {
        counters.forwarded.fetch_add(1, Ordering::Relaxed);
        sink(AxEvent::now(EventKind::Notified(p.node(bus, path))));
    };
    match provider.known_application(bus) {
        Some(info) if NOTIFICATION_DAEMONS.contains(&info.name.as_str()) => notified(provider, counters, sink, bus, path),
        None if may_ask() => {
            let (p, sink, counters) = (provider.clone(), sink.clone(), counters.clone());
            let (bus, path) = (bus.to_string(), path.to_string());
            tokio::spawn(async move {
                if NOTIFICATION_DAEMONS.contains(&p.probe_application(&bus).await.name.as_str()) {
                    notified(&p, &counters, &sink, &bus, &path);
                } else {
                    counters.discarded.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
        _ => {
            counters.discarded.fetch_add(1, Ordering::Relaxed);
        }
    }
}
