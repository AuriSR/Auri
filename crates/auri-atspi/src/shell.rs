//! GNOME Shell, which draws the desktop's own interfaces (the Alt+Tab
//! switcher, the overview, its prompts) in one window named "Main stage".
//!
//! That window has the focus whenever the shell has the keyboard, and it and
//! the panels without a name that take the focus in it tell the user nothing.
//! It also says that it took the focus each time it gives the keyboard back to
//! a program, right after what has the focus there said so (a menu of Files
//! that closes); it is believed only while it stays active.
//! What the user chose is told in other ways, which are followed here:
//!
//! - The switcher keeps the focus itself. The item Tab came to says that it
//!   is selected, and its words are in a label inside it, or, for the
//!   pictures of windows, in a label below them.
//! - The first thing found by the overview's search says it is selected
//!   while the search field keeps the focus. That nothing was found is a
//!   label that is renamed.
//! - A prompt says that the password was wrong, and the box a command is
//!   typed into that there is no such command, by renaming a label.
//!
//! The field of the overview's search has no name, nor has the one for the
//! password on the lock screen. What they are for stands in them while they
//! are empty ("Type to search", "Password"), and describes them.
//!
//! The overview, a panel with a name, hides while the window keeps the focus
//! when no program has a window: what had the focus in it says that it has it
//! again, and the user is on the empty desktop. Right after signing in the
//! overview is shown and nothing in it has the focus, though the window has.
//!
//! The lock screen itself is a window without a name inside the other. It is
//! read as what it shows: the time, the date, and what to press.

use super::document::raw;
use super::wayland::WINDOWS;
use super::*;
use crate::PlatformCounters;
use auri_ax::{AxEvent, EventKind};
use tokio::sync::mpsc;
use tokio::time::Instant as Tick;

/// How the shell names itself on the accessibility bus.
const NAME: &str = "gnome-shell";
/// How long until the shell is looked for again among all applications.
const LOOK_AGAIN: Duration = Duration::from_secs(30);
/// Raw roles of its window and of its notifications.
const WINDOW: u32 = 69;
const NOTIFICATION: u32 = 101;
/// Changes waiting to be looked at at most; more are dropped.
const MAX_WAITING: usize = 256;
/// Levels between an item and what has the focus around it (a picture in the
/// grid of programs lies nine below the overview's controls).
const MAX_ABOVE: usize = 12;
/// Levels below an object, children of one, and objects in all looked through for a label or a field.
const MAX_BELOW: usize = 4;
const MAX_WIDTH: usize = 8;
const MAX_SEARCHED: usize = 60;
/// Levels between the lock screen and the labels it shows.
const LOCK_SCREEN_BELOW: usize = 5;
/// What the shell writes between the hours and the minutes, which a synthesizer reads as a ratio or not at all.
const RATIO: char = '\u{2236}';
/// How long a renamed label must keep its words: a search says "Searching"
/// at each key, and only then what came of it.
const SETTLES: Duration = Duration::from_millis(300);
/// A label that was not known is one of a prompt that opens when the focus moved this shortly before.
const OPENS: Duration = Duration::from_secs(1);
/// Labels remembered at most.
const MAX_LABELS: usize = 512;

/// Panels with a name remembered at most: the overview, and those of menus.
const MAX_PANELS: usize = 16;
/// Levels between the window and the overview.
const OVERVIEW_BELOW: usize = 5;

/// How soon the window of the shell says that it is no longer active, when it took the focus only to give it back.
const GIVES_BACK: Duration = Duration::from_millis(30);

/// Something the shell reports that may tell what the user chose.
enum ShellChange {
    /// An object says it is selected.
    Chosen(NodeId),
    /// An object was given another name.
    Renamed(NodeId, Tick),
    /// A panel with a name is no longer shown.
    Hidden,
    /// Something in it took the focus.
    Focused(Tick),
}

/// Where the drain leaves what the shell reports.
pub(crate) struct Follower {
    provider: Arc<AtspiProvider>,
    changes: mpsc::Sender<ShellChange>,
}

impl Follower {
    /// A state of an object went on or off.
    pub(crate) fn state(&self, bus: &str, path: &str, state: &str, on: bool) {
        if !on && state == "showing" && self.provider.is_shell_panel(bus, path) {
            let _ = self.changes.try_send(ShellChange::Hidden);
        }
        if !on || !matches!(state, "selected" | "focused") || !self.provider.is_gnome_shell(bus) {
            return;
        }
        let change = if state == "focused" { ShellChange::Focused(Tick::now()) } else { ShellChange::Chosen(self.provider.node(bus, path)) };
        let _ = self.changes.try_send(change);
    }

    /// A property of an object changed: its name, for a label that says something new.
    pub(crate) fn property(&self, bus: &str, path: &str, message: &zbus::Message) {
        if !self.provider.is_gnome_shell(bus) {
            return;
        }
        let body = message.body();
        if body
            .deserialize::<(&str, i32, i32, zbus::Variant<'_>, HashMap<&str, zbus::Variant<'_>>)>()
            .is_ok_and(|(p, ..)| p == "accessible-name")
        {
            let _ = self.changes.try_send(ShellChange::Renamed(self.provider.node(bus, path), Tick::now()));
        }
    }
}

/// Labels that were named, and when each was first; when the focus last moved.
#[derive(Default)]
struct Memory {
    labels: HashMap<NodeId, Tick>,
    focused: Option<Tick>,
}

/// Follows what the shell reports, beside the drain, and passes on what it
/// says as announcements.
pub(crate) fn spawn_follower(provider: Arc<AtspiProvider>, sink: Arc<dyn Fn(AxEvent) + Send + Sync>, counters: Arc<PlatformCounters>) -> Follower {
    let (tx, mut rx) = mpsc::channel::<ShellChange>(MAX_WAITING);
    let memory = Arc::new(Mutex::new(Memory::default()));
    let follower = Follower { provider: provider.clone(), changes: tx };
    tokio::spawn(async move {
        let tell = Arc::new(move |kind: EventKind| {
            counters.forwarded.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            sink(AxEvent::now(kind));
        });
        let telling = tell.clone();
        let say = Arc::new(move |node: NodeId, text: String| telling(EventKind::Announcement { node, text, assertive: true, live: false }));
        while let Some(change) = rx.recv().await {
            match change {
                ShellChange::Focused(at) => locked(&memory).focused = Some(at),
                ShellChange::Hidden => {
                    let (provider, tell) = (provider.clone(), tell.clone());
                    tokio::spawn(async move {
                        let Some(stage) = provider.known_stage() else { return };
                        if provider.stage_keeps_focus(&stage).await {
                            tell(EventKind::FocusGained(stage));
                        }
                    });
                }
                ShellChange::Chosen(node) => {
                    if let Some(text) = provider.chosen_in_shell(&node).await {
                        say(node, text);
                    }
                }
                ShellChange::Renamed(node, at) => {
                    let first = remember(&memory, &node, at);
                    let (provider, memory, say) = (provider.clone(), memory.clone(), say.clone());
                    tokio::spawn(async move {
                        if let Some(text) = provider.renamed_in_shell(&node, at, first, &memory).await {
                            say(node, text);
                        }
                    });
                }
            }
        }
    });
    follower
}

fn locked(memory: &Mutex<Memory>) -> std::sync::MutexGuard<'_, Memory> {
    memory.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// When `label` was first named, if that was before `at`.
fn remember(memory: &Mutex<Memory>, label: &NodeId, at: Tick) -> Option<Tick> {
    let mut memory = locked(memory);
    if memory.labels.len() >= MAX_LABELS {
        memory.labels.clear();
    }
    let first = *memory.labels.entry(label.clone()).or_insert(at);
    (first + SETTLES < at).then_some(first)
}

/// Whether the label renamed at `at` tells something new: it was there
/// before, or no prompt was opening then, which is read as a whole.
fn is_news(known_before: bool, focused: Option<Tick>, at: Tick) -> bool {
    known_before || focused.is_none_or(|focused| focused + OPENS < at)
}

impl AtspiProvider {
    /// Learns which object the window of the shell on `bus` is.
    pub(super) async fn learn_stage(&self, bus: &str) {
        for window in self.children(&self.node(bus, ROOT_PATH)).await.unwrap_or_default().into_iter().take(MAX_WIDTH) {
            if self.raw_role(&window).await == Ok(WINDOW) {
                return self.remember_stage(window);
            }
        }
    }

    fn remember_stage(&self, window: NodeId) {
        *self.stage.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(window);
    }

    /// The window of the shell, once it was seen.
    fn known_stage(&self) -> Option<NodeId> {
        self.stage.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// The window of the shell; looked for when it was not seen yet.
    pub(super) async fn shell_window(&self) -> Option<NodeId> {
        if self.known_stage().is_none() {
            let shell = {
                let apps = self.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                apps.iter().find(|(_, app)| app.name == NAME).map(|(bus, _)| bus.to_string())
            };
            let shell = match shell {
                Some(bus) => bus,
                None => self.shell_on_the_bus().await?,
            };
            self.learn_stage(&shell).await;
        }
        self.known_stage()
    }

    /// The shell among all applications: it started before Auri, and sent
    /// nothing since. When it is not there, it is not looked for again for a while.
    async fn shell_on_the_bus(&self) -> Option<String> {
        let mut missed = self.shell_missed.lock().await;
        if missed.is_some_and(|at: Tick| at.elapsed() < LOOK_AGAIN) {
            return None;
        }
        let apps: Vec<ObjRef> = self.caller.call(REGISTRY_BUS, ROOT_PATH, IFACE_ACCESSIBLE, "GetChildren", &()).await.unwrap_or_default();
        let names = join_all(apps.iter().map(|app| self.caller.property(&app.0, app.1.as_str(), IFACE_ACCESSIBLE, "Name"))).await;
        let is_shell = |name: AxResult<zbus::OwnedVariant>| name.ok().and_then(|name| String::try_from(name).ok()).is_some_and(|name| name == NAME);
        let shell = apps.iter().zip(names).find_map(|(app, name)| is_shell(name).then(|| app.0.to_string()));
        *missed = shell.is_none().then(Tick::now);
        shell
    }

    /// True when (bus, path) is the window of the shell. Asks nothing.
    pub(crate) fn is_stage(&self, bus: &str, path: &str) -> bool {
        self.known_stage().is_some_and(|s| &*s.app == bus && &*s.path == path)
    }

    /// True for a panel of the shell with a name that was read. Asks nothing.
    fn is_shell_panel(&self, bus: &str, path: &str) -> bool {
        self.shell_panels.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().any(|p| &*p.app == bus && &*p.path == path)
    }

    fn remember_shell_panel(&self, panel: &NodeId) {
        let mut panels = self.shell_panels.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !panels.contains(panel) {
            if panels.len() >= MAX_PANELS {
                panels.remove(0);
            }
            panels.push(panel.clone());
        }
    }

    /// The window of the shell when it shows the overview and says it has the
    /// focus, though no window is active: right after signing in.
    pub(super) async fn focused_stage(&self, applications: &[ObjRef]) -> Option<NodeId> {
        // The shell may not have been seen yet, as Auri has only just started.
        // Any of them may be it, so all are asked, and one that is slow to
        // answer is not taken for one that hangs.
        join_all(applications.iter().map(|a| self.probe_application(&a.0))).await;
        // Or it was seen before it had its window.
        if self.known_stage().is_none() {
            let shell = applications.iter().find(|a| self.is_gnome_shell(&a.0))?;
            self.learn_stage(&shell.0).await;
        }
        let stage = self.known_stage()?;
        let focused = self.live_states(&stage).await.ok()?.contains(State::Focused);
        (focused && self.shown_in_stage(&stage).await.is_some()).then_some(stage)
    }

    /// The panel with a name that is shown in the window of the shell while
    /// nothing in it has the focus: the overview.
    pub(super) async fn shown_in_stage(&self, stage: &NodeId) -> Option<NodeId> {
        if !self.is_stage(&stage.app, &stage.path) {
            return None;
        }
        let mut level = vec![stage.clone()];
        for _ in 0..OVERVIEW_BELOW {
            let mut next = Vec::new();
            for parent in &level {
                for child in self.children(parent).await.unwrap_or_default().into_iter().take(MAX_WIDTH) {
                    if self.raw_role(&child).await != Ok(raw::PANEL) || !self.live_states(&child).await.is_ok_and(|s| s.contains(State::Showing)) {
                        continue;
                    }
                    match self.name(&child).await.unwrap_or_default().trim() {
                        "" => next.push(child),
                        // The windows of the programs: one of them has the keyboard, and Auri may not be able to read it.
                        WINDOWS => {}
                        _ => return Some(child),
                    }
                }
            }
            level = next;
        }
        None
    }

    /// Whether the shell keeps the keyboard, now that its window says it has the focus.
    pub(crate) async fn stage_keeps_focus(&self, stage: &NodeId) -> bool {
        tokio::time::sleep(GIVES_BACK).await;
        self.live_states(stage).await.is_ok_and(|states| states.contains(State::Active) && states.contains(State::Focused))
    }

    /// True when the application on `bus` is GNOME Shell. Asks nothing.
    pub(crate) fn is_gnome_shell(&self, bus: &str) -> bool {
        self.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(bus).is_some_and(|a| a.name == NAME)
    }

    /// Make of `s`, an object of the shell, what it is to the user.
    pub(super) async fn shell_object(&self, node: &NodeId, raw_role: u32, s: &mut Snapshot) {
        if !matches!(raw_role, WINDOW | raw::PANEL | NOTIFICATION | raw::TEXT | raw::ENTRY | raw::PASSWORD_TEXT) || !self.is_gnome_shell(&node.app) {
            return;
        }
        match raw_role {
            // The stage. Its name is the same whatever is shown on it.
            // With nothing in it that has the focus, it is the empty desktop.
            WINDOW if s.top_level => {
                (s.name, s.name_source) = (String::new(), NameSource::None);
                s.role = Some(Role::Filler);
                self.remember_stage(node.clone());
            }
            // The lock screen, while nothing in it has the focus.
            WINDOW if s.name.trim().is_empty() && s.states.contains(State::Focused) => {
                if let Some(words) = self.name_from_content(node, LOCK_SCREEN_BELOW, "").await {
                    (s.name, s.name_source) = (words.replace(RATIO, ":"), NameSource::Content);
                    s.role = Some(Role::Filler);
                }
            }
            raw::PANEL if s.name.trim().is_empty() => s.role = Some(Role::Filler),
            raw::PANEL => self.remember_shell_panel(node),
            raw::TEXT | raw::ENTRY | raw::PASSWORD_TEXT if s.name.trim().is_empty() && s.states.contains(State::Editable) => {
                if let Some(words) = self.words_of_relation(node, RELATION_DESCRIBED_BY).await {
                    (s.name, s.name_source) = (words, NameSource::LabelledBy);
                }
            }
            // One in the list of notifications.
            NOTIFICATION if s.name.trim().is_empty() => {
                if let Some(words) = self.name_from_content(node, 8, "").await {
                    (s.name, s.name_source) = (words, NameSource::Content);
                }
                if s.states.contains(State::Focused) {
                    s.offers = self.actions_of_notification(node).await.ok().map(|actions| actions.len() as u32);
                }
            }
            _ => {}
        }
    }

    /// What is said of an item of the shell that says it is selected.
    async fn chosen_in_shell(&self, item: &NodeId) -> Option<String> {
        if !matches!(self.raw_role(item).await, Ok(raw::PUSH_BUTTON | raw::LIST_ITEM)) {
            return None;
        }
        let states = self.live_states(item).await.ok()?;
        if !states.contains(State::Selected) || !states.contains(State::Showing) {
            return None;
        }
        let around = self.holds_focus_around(item).await?;
        let name = self.name(item).await.unwrap_or_default().trim().to_string();
        if !name.is_empty() {
            return Some(name);
        }
        if let Some(words) = self.name_from_content(item, MAX_BELOW, "").await {
            return Some(words);
        }
        // A picture of a window: its title is the label beside the items.
        self.found_below(&around, raw::LABEL).await
    }

    /// What has the focus around `item`: something the item is in, or a text
    /// field beside it. `None` for what is selected while the user is
    /// elsewhere, as the day of the calendar is when the calendar is made.
    async fn holds_focus_around(&self, item: &NodeId) -> Option<NodeId> {
        let mut current = self.parent_of(item).await.ok()??;
        for _ in 0..MAX_ABOVE {
            let states = self.live_states(&current).await.ok()?;
            if matches!(self.raw_role(&current).await, Ok(raw::CALENDAR | WINDOW)) {
                return None;
            }
            if states.contains(State::Focused) || self.found_below(&current, raw::TEXT).await.is_some() {
                return Some(current);
            }
            current = self.parent_of(&current).await.ok()??;
        }
        None
    }

    /// The first object of the role `wanted` below `root`, not inside an item
    /// that can be chosen: for a label its words, for a field that has the
    /// focus what it is called.
    async fn found_below(&self, root: &NodeId, wanted: u32) -> Option<String> {
        let mut level = vec![root.clone()];
        let mut searched = 0;
        for _ in 0..MAX_BELOW {
            let mut next = Vec::new();
            for parent in &level {
                for child in self.children(parent).await.unwrap_or_default().into_iter().take(MAX_WIDTH) {
                    searched += 1;
                    if searched > MAX_SEARCHED {
                        return None;
                    }
                    let role = self.raw_role(&child).await.unwrap_or_default();
                    if role == wanted || (wanted == raw::TEXT && matches!(role, raw::PASSWORD_TEXT | raw::ENTRY)) {
                        let states = self.live_states(&child).await.unwrap_or_default();
                        let name = self.name(&child).await.unwrap_or_default().trim().to_string();
                        if wanted == raw::LABEL && states.contains(State::Showing) && !name.is_empty()
                            || wanted != raw::LABEL && states.contains(State::Focused)
                        {
                            return Some(name);
                        }
                    }
                    if !matches!(role, raw::PUSH_BUTTON | raw::LIST_ITEM) {
                        next.push(child);
                    }
                }
            }
            level = next;
        }
        None
    }

    /// What is said of a label of the shell that was renamed at `at`: its
    /// words, when they stay, tell something new, and the field the user
    /// types into is near it.
    async fn renamed_in_shell(&self, label: &NodeId, at: Tick, first: Option<Tick>, memory: &Mutex<Memory>) -> Option<String> {
        if self.raw_role(label).await != Ok(raw::LABEL) {
            return None;
        }
        let words = self.name(label).await.ok()?.trim().to_string();
        if words.is_empty() {
            return None;
        }
        tokio::time::sleep(SETTLES).await;
        let states = self.live_states(label).await.ok()?;
        if !states.contains(State::Showing) || self.name(label).await.ok()?.trim() != words {
            return None;
        }
        if !is_news(first.is_some(), locked(memory).focused, at) {
            return None;
        }
        // Not the words of something that can be chosen, which says them itself.
        let mut current = self.parent_of(label).await.ok()??;
        for _ in 0..MAX_BELOW {
            if matches!(self.raw_role(&current).await, Ok(raw::PUSH_BUTTON | raw::LIST_ITEM | raw::CALENDAR | WINDOW | NOTIFICATION)) {
                return None;
            }
            if self.found_below(&current, raw::TEXT).await.is_some() {
                return Some(words);
            }
            current = self.parent_of(&current).await.ok()??;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_labels_of_a_prompt_that_opens_are_no_news_and_what_changes_later_is() {
        let start = Tick::now();
        let later = start + Duration::from_secs(5);
        // Made with the prompt, which takes the focus.
        assert!(!is_news(false, Some(later), later));
        // Renamed long after it was made, or with no prompt opening.
        assert!(is_news(true, Some(later), later));
        assert!(is_news(false, Some(start), later));
        assert!(is_news(false, None, later));
    }

    #[tokio::test]
    async fn a_label_is_known_once_it_was_named_a_while_before() {
        let memory = Mutex::new(Memory::default());
        let label = NodeId::new(":1.2", "/label", 0);
        let start = Tick::now();
        assert_eq!(remember(&memory, &label, start), None);
        assert_eq!(remember(&memory, &label, start + Duration::from_millis(50)), None);
        assert_eq!(remember(&memory, &label, start + Duration::from_secs(2)), Some(start));
    }
}
