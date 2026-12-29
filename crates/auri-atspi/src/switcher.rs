//! The window switcher of marco, the window manager of MATE (and of
//! metacity, which it comes from): what Alt+Tab shows while Alt is held.
//!
//! It is a popup that never takes the focus, with a row of pictures nobody
//! can ask about, and the title of the window chosen in it in a label under
//! them. The label has the role of a status bar, which these programs give
//! it for screen readers, and is given another name with every Tab. That
//! name is what the user hears, as they hear the item that has the focus in
//! the switcher of Windows. The popup that goes through the workspaces is
//! made the same way.

use super::*;
use crate::PlatformCounters;
use auri_ax::{AxEvent, EventKind};
use tokio::sync::mpsc;

/// How the window managers name themselves on the accessibility bus.
const NAMES: [&str; 2] = ["marco", "metacity"];
/// The raw role of the label.
const STATUS_BAR: u32 = 54;
/// Changes waiting to be looked at at most; more are dropped.
const MAX_WAITING: usize = 32;

/// Where the drain leaves what a window manager reports.
pub(crate) struct Switcher {
    provider: Arc<AtspiProvider>,
    renamed: mpsc::Sender<NodeId>,
}

impl Switcher {
    /// A property of an object changed: its name, when it is the label of the switcher.
    pub(crate) fn property(&self, bus: &str, path: &str, message: &zbus::Message) {
        if !self.provider.is_window_manager(bus) {
            return;
        }
        let body = message.body();
        let named =
            body.deserialize::<(&str, i32, i32, zbus::Variant<'_>, HashMap<&str, zbus::Variant<'_>>)>().is_ok_and(|(p, ..)| p == "accessible-name");
        if named {
            let _ = self.renamed.try_send(self.provider.node(bus, path));
        }
    }
}

/// Follows the switcher beside the drain, and passes on the title of each
/// window the user comes to as an announcement.
pub(crate) fn spawn_follower(provider: Arc<AtspiProvider>, sink: Arc<dyn Fn(AxEvent) + Send + Sync>, counters: Arc<PlatformCounters>) -> Switcher {
    let (renamed, mut changes) = mpsc::channel::<NodeId>(MAX_WAITING);
    let follower = Switcher { provider: provider.clone(), renamed };
    tokio::spawn(async move {
        // The switcher is made with its label named already, and one name is reported more than once.
        let mut last: Option<(NodeId, String)> = None;
        while let Some(label) = changes.recv().await {
            let Some(title) = provider.chosen_in_switcher(&label).await else { continue };
            let chosen = Some((label.clone(), title.clone()));
            if last != chosen {
                last = chosen;
                counters.forwarded.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                sink(AxEvent::now(EventKind::Announcement { node: label, text: title, assertive: true, live: false }));
            }
        }
    });
    follower
}

impl AtspiProvider {
    /// True when the application on `bus` is one of these window managers. Asks nothing.
    fn is_window_manager(&self, bus: &str) -> bool {
        self.known_application(bus).is_some_and(|a| NAMES.contains(&a.name.as_str()))
    }

    /// The title of the window chosen in the switcher `label` is in, while it is shown.
    async fn chosen_in_switcher(&self, label: &NodeId) -> Option<String> {
        if self.raw_role(label).await != Ok(STATUS_BAR) || !self.live_states(label).await.ok()?.contains(State::Showing) {
            return None;
        }
        Some(self.name(label).await.ok()?.trim().to_string()).filter(|title| !title.is_empty())
    }
}
