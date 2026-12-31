//! The provider trait implemented over AT-SPI.

use crate::calls::{Caller, ObjRef};
use crate::wire::*;
use auri_ax::{
    quirks, AxError, AxResult, NameSource, NodeId, Protection, Provider, Role, Snapshot, State, StateSet, TextSpan, TextState, TextUnit, Toolkit,
    Value,
};
use futures_util::future::join_all;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

#[derive(Clone, Debug, Default)]
pub(crate) struct AppInfo {
    pub name: String,
    pub toolkit: Toolkit,
    /// The one activating call for lazily built trees has been made.
    pub poked: bool,
    /// The application is LibreOffice. Its spreadsheets are tables of a
    /// million rows that make every child that is asked for, and one of its
    /// answers ends it (see `tables.rs`).
    pub libreoffice: bool,
}

/// Retired object identities remembered at once.
const MAX_RETIRED: usize = 65_536;

/// The name of Mutter's program that draws the frames of X windows.
const X11_FRAMES: &str = "mutter-x11-frames";

/// (bus name, object path).
type ObjectKey = (Arc<str>, Arc<str>);

#[path = "applications.rs"]
mod applications;
#[path = "at_point.rs"]
mod at_point;
#[path = "document.rs"]
mod document;
#[path = "editor.rs"]
pub(crate) mod editor;
#[path = "geometry.rs"]
mod geometry;
#[path = "language.rs"]
mod language;
#[path = "chat.rs"]
mod chat;
#[path = "letters.rs"]
mod letters;
#[path = "line_end.rs"]
mod line_end;
#[path = "live.rs"]
pub(crate) mod live;
#[path = "shell.rs"]
pub(crate) mod shell;
#[path = "shell_point.rs"]
mod shell_point;
#[path = "shell_actions.rs"]
mod shell_actions;
#[cfg(test)]
#[path = "desktop_tests.rs"]
mod desktop_tests;
#[cfg(test)]
#[path = "hidden_fields_tests.rs"]
mod hidden_fields_tests;
#[path = "chromium_menu.rs"]
mod chromium_menu;
#[path = "switcher.rs"]
pub(crate) mod switcher;
#[path = "konsole.rs"]
mod konsole;
#[path = "names.rs"]
mod names;
#[path = "office.rs"]
mod office;
#[path = "office_find.rs"]
mod office_find;
#[path = "office_walk.rs"]
mod office_walk;
#[path = "page.rs"]
mod page;
#[path = "page_fetch.rs"]
mod page_fetch;
#[path = "page_keep.rs"]
mod page_keep;
#[path = "page_route.rs"]
mod page_route;
#[path = "search.rs"]
mod search;
#[path = "trait_impl.rs"]
mod trait_impl;
#[path = "walk_memo.rs"]
mod walk_memo;
#[path = "wayland.rs"]
pub(crate) mod wayland;
#[path = "wayland_point.rs"]
mod wayland_point;
#[path = "webkit.rs"]
mod webkit;
use names::{named_by_content, CONTENT_DEPTH};

/// Accessible objects over AT-SPI.
pub struct AtspiProvider {
    pub(crate) caller: Caller,
    pub(crate) apps: Mutex<HashMap<Arc<str>, AppInfo>>,
    /// Generation per (bus, path); absent means zero.
    generations: Mutex<HashMap<ObjectKey, u32>>,
    max_walk: usize,
    /// The one object whose text events are forwarded.
    text_watch: Mutex<Option<ObjectKey>>,
    /// The object whose text is being read, to be watched when that is done.
    text_expected: Mutex<Option<ObjectKey>>,
    /// Whether the text events of every other object are told as `TextElsewhere`.
    typing_watch: std::sync::atomic::AtomicBool,
    /// The one object whose state, value, and name changes are forwarded.
    change_watch: Mutex<Option<ObjectKey>>,
    /// The window whose change of name is wanted.
    window_watch: Mutex<Option<ObjectKey>>,
    /// The window of GNOME Shell, once the shell is known.
    stage: Mutex<Option<NodeId>>,
    /// When the shell was not found among the applications.
    shell_missed: tokio::sync::Mutex<Option<tokio::time::Instant>>,
    /// Panels of GNOME Shell with a name that were read (see `shell`).
    shell_panels: Mutex<Vec<NodeId>>,
    /// The terminals of KDE, whose text is asked of their program (`konsole`).
    konsole: konsole::Konsole,
    /// The application whose toggle buttons are watched for going on and off.
    toggle_watch: Mutex<Option<Arc<str>>>,
    /// The Name Box and input line of spreadsheet windows, by window.
    office_bars: Mutex<HashMap<NodeId, office_find::Bars>>,
    /// Rich text editors of web pages, whose text is read as one (`editor`).
    editors: Mutex<editor::Editors>,
    /// Pages of WebKitGTK edited as a whole (`webkit`).
    edited_pages: Mutex<webkit::EditedPages>,
    /// A key was pressed while such a page has the focus.
    edited_page_key: tokio::sync::Notify,
    /// The objects above the object whose ancestors were asked for last,
    /// nearest first. Identities only, and only a guess at what the next
    /// climb will pass: nothing is read from it.
    last_chain: Mutex<Vec<NodeId>>,
    /// The same for the last climb inside a document (see `walk`).
    last_lineage: Mutex<Vec<NodeId>>,
    standings: Mutex<document::Standings>,
    /// The copy of the web page the user is in, for browse mode.
    page: Mutex<Option<page::Page>>,
    /// Documents watched so far: work for one that is not watched any more stops.
    page_epochs: AtomicU64,
    /// Every answer from the copy is asked of the application as well, and
    /// a difference is logged (`AURI_PAGE_CHECK=1`). For tests.
    page_check: bool,
    /// The page browse mode is in is copied (`AURI_PAGE_COPY=1`). Off by
    /// default: Chromium on Linux does not report every change a page makes
    /// (a page that goes from offline to online renders a part of itself
    /// anew without a word), and a copy then reads what is no longer there.
    page_copy: bool,
    /// The desktop, in a Wayland session (`wayland`).
    wayland: std::sync::OnceLock<Arc<dyn wayland::WaylandDesktop>>,
    /// Whether the window in front is another program's than this process's, where the X server tells that.
    another_in_front: std::sync::OnceLock<Box<dyn Fn(u32) -> bool + Send + Sync>>,
    /// The pointer as it was last (`wayland_point`).
    pointer_memory: Mutex<wayland_point::PointerMemory>,
    /// The provider itself, for the work it does in the background.
    me: Weak<AtspiProvider>,
    /// Bounds the questions of the copy waiting at once (`page_keep`).
    page_permits: tokio::sync::Semaphore,
    /// What was shown of the selection of browse mode as the page's own.
    shown: Mutex<document::Shown>,
    /// Whether the page numbers the rows of a table itself, by table.
    pub(crate) numbered_tables: Mutex<HashMap<NodeId, bool>>,
}

impl AtspiProvider {
    /// While a lock screen is up, what is below it is not read: tell it here.
    pub fn lock_screen(&self) -> Arc<crate::lock::LockScreen> {
        self.caller.lock.clone()
    }

    pub(crate) fn new(caller: Caller, max_walk: usize) -> Arc<Self> {
        Arc::new_cyclic(|me| AtspiProvider {
            caller,
            apps: Mutex::new(HashMap::new()),
            generations: Mutex::new(HashMap::new()),
            max_walk,
            text_watch: Mutex::new(None),
            text_expected: Mutex::new(None),
            typing_watch: std::sync::atomic::AtomicBool::new(false),
            change_watch: Mutex::new(None),
            window_watch: Mutex::new(None),
            stage: Mutex::new(None),
            shell_missed: tokio::sync::Mutex::default(),
            shell_panels: Mutex::new(Vec::new()),
            konsole: konsole::Konsole::default(),
            toggle_watch: Mutex::new(None),
            office_bars: Mutex::new(HashMap::new()),
            editors: Mutex::new(editor::Editors::default()),
            edited_pages: Mutex::new(webkit::EditedPages::default()),
            edited_page_key: tokio::sync::Notify::new(),
            last_chain: Mutex::new(Vec::new()),
            last_lineage: Mutex::new(Vec::new()),
            standings: Mutex::default(),
            page: Mutex::new(None),
            page_epochs: AtomicU64::new(0),
            page_check: std::env::var("AURI_PAGE_CHECK").is_ok_and(|v| v == "1"),
            page_copy: std::env::var("AURI_PAGE_COPY").is_ok_and(|v| v == "1"),
            wayland: std::sync::OnceLock::new(),
            another_in_front: std::sync::OnceLock::new(),
            pointer_memory: Mutex::default(),
            me: me.clone(),
            page_permits: tokio::sync::Semaphore::new(page_keep::BACKGROUND_QUESTIONS),
            shown: Mutex::new(document::Shown::default()),
            numbered_tables: Mutex::new(HashMap::new()),
        })
    }

    /// Who tells whether the window in front is of another program than a
    /// process: Chromium and Electron go on saying that a window is active
    /// which they hid in the system tray.
    pub fn told_in_front(&self, another_in_front: impl Fn(u32) -> bool + Send + Sync + 'static) {
        let _ = self.another_in_front.set(Box::new(another_in_front));
    }

    /// Calls go over `conn` from now on: the connection before it was lost.
    /// What was known of the applications and objects on it is forgotten
    /// (a bus started anew gives its names anew).
    pub(crate) fn connection_replaced(&self, conn: zbus::Connection) {
        fn clear<T>(m: &Mutex<T>, empty: T) {
            *m.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = empty;
        }
        self.caller.replace(conn);
        clear(&self.apps, HashMap::new());
        clear(&self.generations, HashMap::new());
        clear(&self.text_watch, None);
        clear(&self.text_expected, None);
        clear(&self.change_watch, None);
        clear(&self.window_watch, None);
        clear(&self.stage, None);
        clear(&self.shell_panels, Vec::new());
        self.konsole.forget();
        clear(&self.toggle_watch, None);
        clear(&self.office_bars, HashMap::new());
        clear(&self.editors, editor::Editors::default());
        clear(&self.edited_pages, webkit::EditedPages::default());
        clear(&self.last_chain, Vec::new());
        clear(&self.last_lineage, Vec::new());
        clear(&self.standings, document::Standings::default());
        clear(&self.page, None);
        clear(&self.shown, document::Shown::default());
        clear(&self.numbered_tables, HashMap::new());
        // Work in the background for the page of the connection before stops.
        self.page_epochs.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    /// The current identity of the object at (bus, path).
    pub(crate) fn node(&self, bus: &str, path: &str) -> NodeId {
        let key: ObjectKey = (bus.into(), path.into());
        let generation = self.generations.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&key).copied().unwrap_or(0);
        NodeId { app: key.0, path: key.1, generation }
    }

    /// True when text events of the object at (bus, path) are wanted.
    pub(crate) fn watches_text(&self, bus: &str, path: &str) -> bool {
        self.text_watch.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().is_some_and(|k| &*k.0 == bus && &*k.1 == path)
    }

    /// True when the text of the object at (bus, path) is being read, to be watched afterwards.
    pub(crate) fn expects_text(&self, bus: &str, path: &str) -> bool {
        self.text_expected.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().is_some_and(|k| &*k.0 == bus && &*k.1 == path)
    }

    /// True when active-descendant and selection events of this application are wanted.
    pub(crate) fn watches_application(&self, bus: &str) -> bool {
        self.change_watch.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().is_some_and(|k| &*k.0 == bus)
    }

    /// True when (bus, path) is the window whose name is watched.
    pub(crate) fn watches_window(&self, bus: &str, path: &str) -> bool {
        self.window_watch.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().is_some_and(|k| &*k.0 == bus && &*k.1 == path)
    }

    /// True when changes of the object at (bus, path) are wanted.
    pub(crate) fn watches_changes(&self, bus: &str, path: &str) -> bool {
        self.change_watch.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().is_some_and(|k| &*k.0 == bus && &*k.1 == path)
    }

    /// The role of an object an event came from, asked with a short deadline
    /// that says nothing about the application's health. For events whose
    /// worth depends on what sent them.
    pub(crate) async fn role_of(&self, bus: &str, path: &str) -> Option<Role> {
        let raw: u32 = self.caller.probe(PROBE_DEADLINE.min(self.caller.timeout), bus, path, IFACE_ACCESSIBLE, "GetRole", &()).await.ok()?;
        Some(Role::from_atspi(raw, false))
    }

    async fn int_property(&self, n: &NodeId, name: &str) -> AxResult<i32> {
        let v = self.caller.property(&n.app, &n.path, IFACE_TEXT, name).await?;
        i32::try_from(v).map_err(|e| AxError::Application(e.to_string()))
    }

    fn node_of(&self, r: &ObjRef) -> Option<NodeId> {
        let path = r.1.as_str();
        if r.0.is_empty() || path == NULL_PATH || r.0 == REGISTRY_BUS {
            return None;
        }
        Some(self.node(&r.0, path))
    }

    fn is_current(&self, n: &NodeId) -> bool {
        self.generations.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&(n.app.clone(), n.path.clone())).copied().unwrap_or(0)
            == n.generation
    }

    /// The object at this path was reported defunct: retire its identity.
    pub(crate) fn retire(&self, bus: &str, path: &str) -> NodeId {
        let old = self.node(bus, path);
        let reset = {
            // Long-lived applications retire objects without end; the table is
            // bounded. Dropping it only matters for an identifier that is both
            // still held and whose path was reused, which the next read corrects.
            let mut g = self.generations.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let full = g.len() >= MAX_RETIRED;
            if full {
                tracing::debug!("generation table full; resetting");
                g.clear();
            }
            full
        };
        if reset {
            // The objects the copy of the page names are not named so any more.
            self.drop_page();
        }
        *self.generations.lock().unwrap_or_else(std::sync::PoisonError::into_inner).entry((old.app.clone(), old.path.clone())).or_insert(0) += 1;
        old
    }

    /// Forget everything about an application that left the bus. Returns
    /// whether it was a known accessible application.
    pub(crate) fn forget_application(&self, bus: &str) -> bool {
        self.forget_page_of(bus);
        self.forget_edited_pages_of(bus);
        self.generations.lock().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|k, _| k.0.as_ref() != bus);
        self.caller.forget(bus);
        self.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(bus).is_some()
    }

    /// Whether `bus` is the program with which Mutter draws the frames of X
    /// windows in a Wayland session: its frames come to the front with every
    /// X window, a Windows program's under Wine among them, and are never
    /// what the user is in (Orca passes over all it says).
    pub(crate) fn draws_x11_frames(&self, bus: &str) -> bool {
        self.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(bus).is_some_and(|i| i.name == X11_FRAMES)
    }

    pub(crate) fn knows(&self, bus: &str) -> bool {
        self.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains_key(bus)
    }

    /// Learn an application's name and toolkit once, and make the one ordinary
    /// call that causes Chromium-family applications to build their web tree.
    pub(crate) async fn ensure_application(&self, bus: &str) -> AppInfo {
        self.learn_application(bus, None).await
    }

    /// The states of an object from the words the application gave, without what its toolkit says wrongly.
    pub(crate) fn states_of(&self, node: &NodeId, words: &[u32]) -> StateSet {
        quirks::states_repaired(StateSet::from_words(words), || self.known_application(&node.app).map_or_else(Default::default, |info| info.toolkit))
    }

    /// What is known of an application already, asking nothing.
    pub(crate) fn known_application(&self, bus: &str) -> Option<AppInfo> {
        self.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(bus).cloned()
    }

    /// What [`Self::ensure_application`] learns, of an application that may not be
    /// ready to answer yet (one that has only just connected): asked with a
    /// short deadline, and a miss says nothing about its health. One that is
    /// still starting must not be found "not responding" by the time it shows
    /// its window.
    pub(crate) async fn probe_application(&self, bus: &str) -> AppInfo {
        self.learn_application(bus, Some(PROBE_DEADLINE.min(self.caller.timeout))).await
    }

    async fn learn_application(&self, bus: &str, probe: Option<Duration>) -> AppInfo {
        if let Some(i) = self.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(bus) {
            return i.clone();
        }
        let c = &self.caller;
        let property = |iface: &'static str, name: &'static str| async move {
            match probe {
                Some(deadline) => c.probe(deadline, bus, ROOT_PATH, IFACE_PROPERTIES, "Get", &(iface, name)).await,
                None => c.property(bus, ROOT_PATH, iface, name).await,
            }
        };
        let (name, tk, ver) =
            tokio::join!(property(IFACE_ACCESSIBLE, "Name"), property(IFACE_APPLICATION, "ToolkitName"), property(IFACE_APPLICATION, "Version"));
        let text = |v: Result<zbus::OwnedVariant, AxError>| v.ok().and_then(|v| String::try_from(v).ok()).unwrap_or_default();
        let (name, tk, ver) = (text(name), text(tk), text(ver));
        let libreoffice = office::is_libreoffice(&name);
        let mut info = AppInfo { name, toolkit: Toolkit::classify(&tk, &ver), poked: false, libreoffice };
        if info.toolkit == Toolkit::Chromium {
            // Chromium builds its web accessibility tree on the first GetAttributes it receives.
            let r: AxResult<HashMap<String, String>> = match probe {
                Some(deadline) => c.probe(deadline, bus, ROOT_PATH, IFACE_ACCESSIBLE, "GetAttributes", &()).await,
                None => c.call(bus, ROOT_PATH, IFACE_ACCESSIBLE, "GetAttributes", &()).await,
            };
            info.poked = r.is_ok();
            tracing::debug!(bus, ok = info.poked, "requested full accessibility tree from a Chromium-family application");
        }
        // An application that did not answer at all is not recorded, so it is
        // asked again later; neither is a Chromium-family one whose tree could
        // not be asked for yet, or it would stay unreadable.
        let asked = info.toolkit != Toolkit::Chromium || info.poked;
        if asked && tracing::enabled!(tracing::Level::DEBUG) {
            // By the program that runs, not by what the application calls itself: that is text of its own.
            let program = self.caller.process(bus).await.and_then(|pid| std::fs::read_to_string(format!("/proc/{pid}/comm")).ok());
            tracing::debug!(bus, program = ?program.as_deref().map(str::trim), toolkit = ?info.toolkit, "an application");
        }
        if asked && !(info.name.is_empty() && tk.is_empty()) {
            self.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(bus.into(), info.clone());
            if self.is_gnome_shell(bus) {
                self.learn_stage(bus).await;
            }
        }
        info
    }

    async fn read(&self, node: &NodeId) -> AxResult<Snapshot> {
        if !self.is_current(node) {
            return Err(AxError::Gone);
        }
        let bus = &*node.app;
        let page_route::Base { role, name, states, description, attributes, child_count, parent } = self.base(node).await;
        // Gone and unresponsive are properties of the object, not of one call.
        for e in [role.as_ref().err(), states.as_ref().err(), name.as_ref().err()].into_iter().flatten() {
            if matches!(e, AxError::Gone | AxError::Unresponsive) {
                return Err(e.clone());
            }
        }
        let info = self.ensure_application(bus).await;
        let states = states.map(|w| quirks::states_repaired(StateSet::from_words(&w), || info.toolkit)).unwrap_or_default();
        // The body of a page of WebKitGTK that is edited as a whole is the field its text is written in.
        let edited_page = self.is_edited_page(node, role.as_ref().ok(), attributes.as_ref().ok(), parent.as_ref().ok()).await;
        let (role, states) =
            if edited_page { (Ok(document::raw::TEXT), states.with(State::Editable).with(State::MultiLine)) } else { (role, states) };
        // What Google's editors mark as not editable is not, though the browser says it is
        // (a slide's text that is only shown), as NVDA has it.
        let states = if not_editable(attributes.iter().next()) { states.without(State::Editable) } else { states };
        // What a page took out says so, and one browser goes on answering for it.
        // The box of LibreOffice's input line says so too, and stands there.
        let stands = info.libreoffice && role.as_ref().is_ok_and(|r| office::stands_though_defunct(*r)) && matches!(parent, Ok(Some(_)));
        if states.contains(State::Defunct) && !stands {
            return Err(AxError::Gone);
        }
        let states = states.without(State::Defunct);
        let mut s = Snapshot { node: Some(node.clone()), states, toolkit: info.toolkit, libreoffice: info.libreoffice, ..Default::default() };
        let Ok(raw_role) = role else {
            // Could not be read (yet): the caller decides whether to try again.
            return Ok(s);
        };
        let role = Role::from_atspi(raw_role, states.contains(State::Editable)).with_states(states);
        let states = states.normalized(role);
        s.states = states;
        s.role = Some(role);
        s.searched_by_letter = letters::searched_by_letter(raw_role, info.toolkit, states);
        s.office_document = matches!(raw_role, 92..=94);
        s.office_kind = office::kind_of(raw_role);
        // Cut where they were read already; whatever answered, never longer here.
        (s.name, s.description) = (page_route::cut_name(name.unwrap_or_default()), page_route::cut_name(description.unwrap_or_default()));
        s.child_count = child_count.unwrap_or(0);
        s.parent = self.above_edited_page(node).or(parent.ok().flatten());
        s.edited_page = edited_page;
        let attributes = attributes.unwrap_or_default();
        s.child_count = self.items_counted(node, raw_role, &attributes).await.unwrap_or(s.child_count);
        (s.level, s.page_part) = (attributes.get("level").and_then(|v| v.parse().ok()), document::page_part(raw_role, &attributes));
        document::page_words(&mut s, &attributes);
        if info.libreoffice {
            office::libreoffice_snapshot(&mut s, &attributes);
        }
        if let (Some(i), Some(t)) = (attributes.get("posinset").and_then(|v| v.parse().ok()), attributes.get("setsize").and_then(|v| v.parse().ok()))
        {
            s.position = Some((i, t));
        }
        s.protection = match role {
            Role::PasswordEntry => Protection::Protected,
            // Toolkits do not reliably mark password fields: any editable text may be one.
            Role::Entry if states.contains(State::ReadOnly) => Protection::None,
            Role::Entry | Role::Terminal => Protection::Possible,
            _ if states.contains(State::Editable) => Protection::Possible,
            _ => Protection::None,
        };
        if s.name.trim().is_empty() {
            s.name_source = NameSource::None;
            // What takes focus, and a group (panel 39, grouping 99): one toolkit puts the label of a
            // frame on the box inside it, and leaves the frame without a name. A combo box one types
            // into takes no focus in GTK 3, the entry inside it does, and its label is the combo box's.
            // A progress bar and a level bar (42, 103) take no focus and are labelled all the same.
            if states.contains(State::Focusable) || matches!(raw_role, 39 | 99 | 42 | 103) || role == Role::ComboBox {
                if let Some(label) = self.label_from_relations(node).await {
                    s.name = label;
                    s.name_source = NameSource::LabelledBy;
                }
            }
            // LibreOffice's status bar: fields with text and no names.
            if s.name_source == NameSource::None && info.libreoffice && role == Role::StatusBar {
                if let Some(fields) = self.status_fields(node).await {
                    s.name = fields;
                    s.name_source = NameSource::Content;
                }
            }
            if s.name_source == NameSource::None && named_by_content(role) {
                if let Some(content) = self.name_from_content(node, CONTENT_DEPTH, "").await {
                    s.name = content;
                    s.name_source = NameSource::Content;
                }
            }
        }
        // A picture of a font of icons is no name where the page gives words as well (see `called`).
        if auri_ax::only_icons(&s.name) && !s.description.trim().is_empty() && !auri_ax::only_icons(&s.description) {
            (s.name, s.description_for_hearing) = (std::mem::take(&mut s.description), false);
        }
        if role == Role::ComboBox {
            // Two shapes are in use. Either the name is what is selected and a
            // label says what the combo box is for (GTK 3, Qt): then the label
            // is the name and the name is the value. Or the name already says
            // what it is for (GTK 4, web content): then the value is looked up.
            let own = s.name.trim().to_string();
            // In a page the label may have the combo box itself in it, and what is chosen with it: "Size Small".
            let web = matches!(s.toolkit, Toolkit::Gecko | Toolkit::Chromium | Toolkit::WebKitGtk);
            let label = if s.name_source == NameSource::Own && !web { self.label_from_relations(node).await } else { None };
            let shown = match label {
                Some(label) if !own.is_empty() && label != own => {
                    s.name = label;
                    s.name_source = NameSource::LabelledBy;
                    Some(own)
                }
                _ => match document::chosen::chosen_as_said(&attributes) {
                    Some(said) => Some(said),
                    None => self.combo_value(node, &own).await,
                },
            };
            s.value = shown.map(|text| Value { text: Some(text), ..Default::default() });
        }
        // A document whose content is one application (directly, or wrapped
        // in containers that hold nothing else): there is nothing in it to
        // browse by default.
        if role == Role::Document && s.child_count == 1 {
            s.application_document = self.holds_one_application(node).await;
        }
        if matches!(role, Role::Slider | Role::SpinButton | Role::ProgressBar | Role::LevelBar | Role::ScrollBar) {
            s.value = self.value(node, &attributes).await;
        }
        // What is wrong with what was entered, and that there are details:
        // asked only of an entry that is invalid, and of what the page says
        // has details.
        let invalid = states.contains(State::InvalidEntry);
        if invalid || attributes.contains_key("details-from") || attributes.contains_key("details-roles") {
            (s.error_message, s.details) = self.page_relations(node, invalid, &attributes).await;
        }
        s.top_level = s.parent.as_ref().is_some_and(|p| &*p.path == ROOT_PATH);
        self.item_of_a_view(node, raw_role, &mut s).await;
        let parent_role = s.top_level.then_some(Role::Application);
        quirks::apply(&mut s, parent_role, &info.name);
        self.caller.hide_field(&mut s, raw_role);
        // The menu an item opens is that item's menu.
        if s.role == Some(Role::Menu) && s.name.trim().is_empty() {
            if let Some(parent) = &s.parent {
                if let Some(name) = self.opener_name(parent).await {
                    s.name = name;
                    s.name_source = NameSource::Opener;
                }
            }
        }
        Ok(s)
    }
}

/// How long an application that has only just connected is given to say what it is.
const PROBE_DEADLINE: Duration = Duration::from_millis(300);
/// Objects asked at once while looking for the focused one.
const WALK_BATCH: usize = 4;
/// The whole search for the focused object may take this many call deadlines.
const WALK_DEADLINES: u32 = 2;

/// True when the attributes of an object say it is not editable whatever
/// its states say (`goog-editable="false"`, of Google's editors).
fn not_editable(attributes: Option<&HashMap<String, String>>) -> bool {
    attributes.is_some_and(|a| a.get("goog-editable").is_some_and(|v| v == "false"))
}
