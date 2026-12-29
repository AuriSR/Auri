//! A window that comes up: one of the program that shows the desktop's
//! notifications (Orca's script of the notification daemons) is a popup of
//! labels that says it is a notification in no other way.

use super::*;
use auri_ax::{NodeId, Provider};

/// The programs that show the desktop's notifications, by the name of their
/// application (Orca's aliases of its notification-daemon script).
const NOTIFICATION_DAEMONS: &[&str] = &["notification-daemon", "mate-notification-daemon", "xfce4-notifyd"];

/// How often the words of a notification are looked at until they stay as
/// they are, and how many times at most. Its window is told of as it is
/// made, before the program has written into it all it has to say.
const SETTLES: Duration = Duration::from_millis(50);
const MOST_LOOKS: usize = 10;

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
    let notifies = |name: &str| NOTIFICATION_DAEMONS.contains(&name);
    let known = provider.known_application(bus);
    if !known.as_ref().map_or_else(may_ask, |info| notifies(&info.name)) {
        counters.discarded.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let (p, sink, counters) = (provider.clone(), sink.clone(), counters.clone());
    let (bus, path) = (bus.to_string(), path.to_string());
    tokio::spawn(async move {
        if known.is_none() && !notifies(&p.probe_application(&bus).await.name) {
            counters.discarded.fetch_add(1, Ordering::Relaxed);
            return;
        }
        let window = p.node(&bus, &path);
        written(&p, &window).await;
        counters.forwarded.fetch_add(1, Ordering::Relaxed);
        sink(AxEvent::now(EventKind::Notified(window)));
    });
}

/// Waits until the words in `window` stay as they are. Bounded.
async fn written(provider: &AtspiProvider, window: &NodeId) {
    let mut before = None;
    for _ in 0..MOST_LOOKS {
        let words = provider.dialog_text(window).await.ok().filter(|words| !words.trim().is_empty());
        if words.is_some() && words == before {
            return;
        }
        before = words;
        tokio::time::sleep(SETTLES).await;
    }
}
