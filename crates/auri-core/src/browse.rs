//! Reading documents: browse mode and focus mode, and what the keys of
//! browse mode do.
//!
//! The behavior follows the established Windows screen reader (its browse
//! mode is recorded in the project's research notes). The mode is kept per
//! application and follows the focus: what is typed into gets focus mode,
//! everything else browse mode; the mode key switches by hand and holds the
//! choice until it is pressed again; Escape leaves a focus mode that the
//! focus chose. In browse mode groups of plain keys are taken from the
//! application; in focus mode, and outside documents, they are given back.
//! Auri keeps a reading position of its own in the document. Moving it
//! never moves the focus and never changes the mode: focus goes to where
//! the reading is when something is activated there or a key is passed on
//! to it, when Tab is pressed, and when focus mode is chosen by hand.

use super::*;
use auri_ax::State;
use doc::Unit;
use select::Extend;

#[path = "activate.rs"]
mod activate;
#[path = "follow.rs"]
mod follow;
#[path = "modes.rs"]
mod modes;
#[path = "pages.rs"]
mod pages;
#[path = "pass_on.rs"]
mod pass_on;
#[path = "place.rs"]
mod place;
pub(super) use place::{is_widget, Place};

/// A focus report within this time of Auri asking for that focus is its own doing.
const OWN_FOCUS: Duration = Duration::from_secs(2);

/// The groups of plain keys the input layer takes for Auri, a bit each. The
/// input layer holds the keys of each group in this order.
pub mod layers {
    /// Moving, selecting and activating in browse mode.
    pub const MOVE: u32 = 1;
    /// The single letters of browse mode, and every other key that types.
    pub const LETTERS: u32 = 1 << 1;
    /// Tab, while the reading is somewhere else than the focus.
    pub const TAB: u32 = 1 << 2;
    /// Escape, in a focus mode that the focus chose.
    pub const ESCAPE: u32 = 1 << 3;
    /// One of Auri's own lists or prompts is open.
    pub const MODAL: u32 = 1 << 4;
    /// The Auri Cursor on the keypad: always, and in force while Num Lock is off.
    pub const REVIEW: u32 = 1 << 5;
    /// Alt+Down and Alt+Up, on a drop-down that does not take them itself.
    pub const OPEN: u32 = 1 << 6;
    /// The Touch Cursor's keys, while it is on.
    pub const TOUCH: u32 = 1 << 7;
    /// Moving by cell in a table of a text document of LibreOffice, while
    /// the caret is in one.
    /// In a terminal too, in table mode.
    pub const OFFICE_TABLE: u32 = 1 << 8;
    /// The keys of a recognition result, while it is read.
    pub const RESULT: u32 = 1 << 9;
    /// The keys of a formula, while the user is in one.
    pub const MATH: u32 = 1 << 10;
    /// Browse mode in a text document of LibreOffice: its own keys move the
    /// caret, and what would change the text is Auri's.
    pub const OFFICE_BROWSE: u32 = 1 << 11;
    /// The Resource Monitor's keys, in front of whatever else is on.
    pub const RESOURCES: u32 = 1 << 12;
    /// Going back through what Auri said: always, but where nothing of it may be had.
    pub const SAID: u32 = 1 << 13;
    /// Moving the caret of a text that is only read, whose application does not (Qt).
    pub const READ_ONLY: u32 = 1 << 14;
    /// Going to an item of a list by its first letters, where the application does not (GTK 3).
    pub const FIRST_LETTER: u32 = 1 << 15;
    /// On a notification of a list: the keys that open what it offers to do.
    pub const NOTIFICATION: u32 = 1 << 16;
}

/// The mode of one application.
#[derive(Clone, Copy, Default)]
struct AppMode {
    focus_mode: bool,
    /// Chosen by hand: the focus does not change it.
    held: bool,
    /// Held because pages start in focus mode (browse mode on page load is off).
    by_page_load: bool,
}

/// Where the reading was when focus left a document.
struct Parked {
    document: NodeId,
    cursor: Option<NodeId>,
    at: Option<doc::At>,
    /// What was selected there.
    selection: Option<select::Selection>,
    /// Focus was only reported on something that could not be read.
    briefly: bool,
}

#[derive(Default)]
pub(super) struct Browse {
    /// What was read where the reading is has to be read again before it
    /// is used: the mode changed, or the user asked what is there.
    pub(super) stale: bool,
    /// The document focus is in.
    pub(super) document: Option<NodeId>,
    /// The object the reading is on.
    pub(super) cursor: Option<NodeId>,
    /// Where the reading is in the text of a piece, once that was needed.
    pub(super) at: Option<doc::At>,
    /// The piece read last: coming to another one, what it is is said.
    pub(super) last_piece: Option<NodeId>,
    /// The containers around the place said last (lists, landmarks, tables).
    pub(super) containers: Option<doc::Containers>,
    pub(super) selection: Option<select::Selection>,
    /// What of the selection was shown last as the page's own, in native
    /// selection mode: its two ends, the earlier first.
    pub(super) shown: Option<(select::Mark, select::Mark)>,
    /// When the page was last given a selection: its caret moves with it,
    /// which is no movement of the user's to follow.
    pub(super) shown_at: Option<Tick>,
    pub(super) reading: Option<reading::Reading>,
    /// One of Auri's own lists or prompts, while it is open.
    pub(super) modal: Option<modal::Modal>,
    /// What the single key pressed last was told (see `nav`).
    pub(super) found: Option<nav::FoundBefore>,
    /// The text looked for last, and the kind of element listed last.
    pub(super) searched: Option<String>,
    pub(super) listed: usize,
    /// Whether capitals counted in the text looked for last, and the texts looked for.
    pub(super) find: find::FindMemory,
    /// A window of Auri's interface that browse mode opened.
    pub(super) window: Option<windows::OwnWindow>,
    /// Tables: what was last said of a cell, and the column or row being kept to.
    pub(super) table: table::TableState,
    modes: HashMap<Arc<str>, AppMode>,
    /// The application of the document focus is in.
    app: Option<Arc<str>>,
    /// The object in the document that the mode was last decided for.
    pub(super) focused: Option<NodeId>,
    /// Where the reading was in the document that focus left.
    parked: Option<Parked>,
    /// The object Auri asked the application to focus, and when.
    pub(super) asked_focus: Option<(NodeId, Tick)>,
    /// The object Auri sent focus to after saying it: its focus report
    /// switches the mode but is not said again.
    pub(super) said_before_focus: Option<(NodeId, Tick)>,
    /// What was activated, as it was just before: what the activation
    /// changed on it is told from this when its focus report comes.
    before_activation: Option<(NodeId, Snapshot)>,
    /// The control opened with Alt+Down (focus back on it ends focus mode),
    /// and when a key was last passed on to what the reading is on.
    expanded: Option<NodeId>,
    passed: Option<Tick>,
    /// The groups of keys last asked of the input layer.
    layers: u32,
    /// The mode told last, in any document (NVDA's `reportPassThrough.last`).
    pub(super) told_focus_mode: bool,
    /// Single letter navigation is switched off: letters go to the page.
    letters_off: bool,
    /// The reading is somewhere else than the focus: Tab goes on from the reading.
    detached: bool,
    /// The focused object answers Escape itself.
    takes_escape: bool,
    /// Focus is in a part of the page that declares itself an application.
    in_application: bool,
    /// What is known of the page beyond where the reading is.
    pub(super) pages: pages::Pages,
}

impl<P: Provider> Core<P> {
    /// True when this focus report is the one Auri asked for by moving there
    /// itself: it was said when Auri moved.
    pub(super) fn own_focus(&mut self, node: &NodeId) -> bool {
        matches!(self.browse.asked_focus.take(), Some((asked, at)) if asked == *node && at.elapsed() < OWN_FOCUS)
    }

    /// True when this focus report is for an object that was said just
    /// before Auri sent focus to it.
    pub(super) fn said_before_focus(&mut self, node: &NodeId) -> bool {
        matches!(self.browse.said_before_focus.take(), Some((sent, at)) if sent == *node && at.elapsed() < OWN_FOCUS)
    }

    /// What was activated, as it was before the activation, when `node` is it.
    pub(super) fn before_activation(&mut self, node: &NodeId) -> Option<Snapshot> {
        self.browse.before_activation.take().filter(|(activated, _)| activated == node).map(|(_, before)| before)
    }

    /// The mode of the application of the document focus is in.
    fn mode(&self) -> Option<AppMode> {
        self.browse.document.as_ref()?;
        Some(self.browse.modes.get(self.browse.app.as_ref()?).copied().unwrap_or_default())
    }

    /// True when the keys of browse mode are Auri's.
    pub(super) fn in_browse_mode(&self) -> bool {
        self.mode().is_some_and(|m| !m.focus_mode)
    }

    /// Focus settled on an object: follow it with the mode and the reading position.
    pub(super) fn focus_placed(&mut self, node: &NodeId, place: Place, own: bool) {
        let Some(document) = place.document.clone() else {
            // The caret of what took the focus is no place in the page.
            self.browse.pages.caret_away.take_if(|caret| caret == node);
            return self.focus_left();
        };
        let entered = self.browse.document.as_ref() != Some(&document);
        let had_document = self.browse.document.is_some();
        // From a page into a dialog of it, or back: still the same page.
        let same_page = had_document && place.page.is_some() && self.browse.pages.page() == place.page.as_ref();
        // Focus on the document itself while it is read (a link to a place in
        // the page was followed): the reading stays where it is (NVDA).
        let root_again = !entered && *node == document && self.in_browse_mode();
        if entered {
            self.leave_document();
        }
        // Back in the document that was left, with focus where it was: the
        // reading is where the user left it, not where the focus is.
        let parked = self.browse.parked.take().filter(|p| entered && p.document == document && self.browse.focused.as_ref() == Some(node));
        let quietly = parked.as_ref().is_some_and(|p| p.briefly) | self.quietly_back();
        let caret_away = if entered { self.browse.pages.caret_away.take().filter(|caret| caret.app == document.app) } else { None };
        self.browse.document = Some(document.clone());
        self.provider.watch_document(Some(place.page.as_ref().unwrap_or(&document)));
        self.came_to_document(&document, &place, entered);
        self.browse.app = Some(node.app.clone());
        self.browse.takes_escape = place.takes_escape;
        // A report for the object that has the focus already (a page reports
        // its field again when it closes the suggestions of it) is no reason
        // to leave the mode the user chose with Escape, nor to take the
        // reading back from where it went.
        let again = self.browse.focused.as_ref() == Some(node) || root_again;
        tracing::debug!(?node, own, again, entered, widget = place.widget, previous = ?self.browse.focused, "focus placed in a document");
        self.browse.focused = Some(node.clone());
        if let Some(parked) = parked {
            self.browse.detached = parked.cursor.as_ref() != Some(node);
            self.browse.cursor = parked.cursor;
            self.browse.at = parked.at;
            self.browse.selection = parked.selection;
            // Where the browser put its caret meanwhile (its find bar).
            self.browse.pages.caret_back = caret_away;
        } else if !own && !again {
            // The reading follows the focus, and lets go of what it held.
            self.stop_reading();
            self.browse.cursor = Some(node.clone());
            self.browse.at = None;
            self.browse.last_piece = None;
            self.browse.selection = None;
            self.browse.detached = false;
            self.browse.pages.caret_back = caret_away.filter(|_| *node == document);
            self.browse.pages.caret = None;
            self.keep_place_later();
        } else if self.browse.cursor.as_ref() == Some(node) {
            self.browse.detached = false;
        }
        // The control opened with Alt+Down has closed again: back to browse mode.
        let closed = self.closed_again(node, own);
        // Focus changes switch the mode (setting "focus mode on focus
        // change"), and so does the focus that Auri gave a field to type into.
        let follows = self.cfg.browse.focus_mode_on_focus_change || self.browse.pages.take_focus_mode_for(node);
        let first_time = entered && self.browse.pages.first_time(&document);
        // With browse mode on page load off, a page starts in focus mode and
        // stays in it until browse mode is chosen there by hand.
        let page_load = entered && !same_page && !self.cfg.browse.on_page_load && !self.browse.pages.browsed(place.page.as_ref());
        let mode = self.browse.modes.entry(node.app.clone()).or_default();
        let before = mode.focus_mode;
        if page_load {
            *mode = AppMode { focus_mode: true, held: true, by_page_load: true };
        } else if entered && !same_page && mode.by_page_load {
            *mode = AppMode::default();
        }
        if !mode.held && (closed || (!own && !again)) {
            if closed {
                mode.focus_mode = false;
            } else if follows {
                mode.focus_mode = place.widget;
            } else if first_time {
                // A document come to for the first time is in browse mode.
                mode.focus_mode = false;
            }
        }
        // A page that turned out to be an application once it had loaded
        // (focus was on it while it was still empty): its keys are its own.
        let settled_as_application = again && place.application && !mode.held && !mode.focus_mode;
        if settled_as_application {
            mode.focus_mode = true;
        }
        let now = *mode;
        // Coming into a program that is an application all over, nothing is
        // said about the mode: there is nothing to browse there by default.
        let unremarkable = place.application && now.focus_mode && !now.held;
        self.browse.in_application = place.application;
        let arrived = entered && !own && !quietly && !same_page;
        let quiet_entry = unremarkable && arrived && !had_document;
        if !quiet_entry && !settled_as_application && (arrived || now.focus_mode != before) {
            self.say_mode(now.focus_mode);
        }
        self.apply_layers();
        // A page that has just loaded is read from its top, after what focus said.
        if entered && !own && !now.focus_mode {
            if let Some(loaded) = self.browse.pages.take_loaded(&document) {
                self.browse.pages.read_now = Some(loaded);
            }
        }
    }

    /// Focus was reported on an object that could not be read. Wherever it
    /// is, it is no longer known to be in the document: the keys of browse
    /// mode must not stay taken from something Auri cannot see.
    pub(super) fn focus_went_elsewhere(&mut self, node: &NodeId) {
        if self.tracker.focus.as_ref() != Some(node) {
            // In LibreOffice itself it may be the text all the same: a letter must not be typed into it.
            if self.office.browsing.document().is_some_and(|document| document.app != node.app) {
                self.office.browsing.left();
            }
            self.focus_left();
            // Often only for a moment (a suggestion that went away while it
            // was read): coming back is not worth a word about the mode.
            if let Some(parked) = self.browse.parked.as_mut() {
                parked.briefly = true;
            }
        }
    }

    /// Focus is nowhere Auri knows: no document, no keys of browse mode.
    /// Where the reading was is kept for when focus comes back to where it was.
    pub(super) fn focus_left(&mut self) {
        if let Some(document) = self.browse.document.clone() {
            self.browse.parked = Some(Parked {
                document,
                cursor: self.browse.cursor.take(),
                at: self.browse.at.take(),
                selection: self.browse.selection.take(),
                briefly: false,
            });
        }
        self.leave_document();
        self.browse.document = None;
        self.provider.watch_document(None);
        self.browse.app = None;
        self.browse.cursor = None;
        self.apply_layers();
    }

    /// What belongs to the document the reading was in is let go of.
    fn leave_document(&mut self) {
        self.stop_reading();
        self.browse.pages.left();
        self.browse.at = None;
        self.browse.last_piece = None;
        self.browse.containers = None;
        self.browse.selection = None;
        // What the page shows of it stays the page's.
        self.browse.shown = None;
        self.browse.modal = None;
        self.browse.detached = false;
        self.browse.table = table::TableState::default();
    }

    /// The reading was moved by one of Auri's keys: it may be somewhere
    /// else than the focus now, and Tab goes on from it.
    pub(super) fn reading_moved(&mut self) {
        self.browse.detached = self.browse.cursor.is_some() && self.browse.cursor != self.tracker.focus;
        self.apply_layers();
        self.keep_place_later();
    }

    /// The groups of keys that are Auri's as things stand.
    fn wanted_layers(&self) -> u32 {
        let said = if self.lock.up || self.secure { 0 } else { layers::SAID };
        if self.browse.modal.is_some() {
            return layers::MODAL | said;
        }
        // An application in sleep mode gets every key.
        if self.focus_asleep() {
            return 0;
        }
        let front = if self.resources.entered() { layers::RESOURCES } else { 0 };
        self.layers_where_the_user_is() | front | said
    }

    fn layers_where_the_user_is(&self) -> u32 {
        // A recognition result being read has the keys of a document, the
        // Touch Cursor's too while the result is read.
        if self.reading_result() {
            return layers::RESULT;
        }
        // So has a formula the user went into.
        if self.in_formula() {
            return layers::MATH;
        }
        // The Touch Cursor, while it is on, has the keys it has.
        if self.touch.is_some() {
            return layers::TOUCH;
        }
        // A drop-down that does not open with Alt+Down by itself is opened by Auri.
        let open = if self.tracker.opener.is_some() { layers::OPEN } else { 0 };
        let Some(mode) = self.mode() else { 
            return layers::REVIEW | open | self.office_table_layer() | self.office_browse_layer(self.browse.letters_off) | self.terminal_table_layer() | self.read_only_layer() | self.first_letter_layer() | self.notification_layer();
        };
        if mode.focus_mode {
            // Escape leaves a focus mode that the focus chose, unless what
            // has focus answers Escape itself.
            return open | if mode.held || self.browse.takes_escape { layers::REVIEW } else { layers::ESCAPE | layers::REVIEW };
        }
        let mut wanted = layers::MOVE | layers::REVIEW;
        if !self.browse.letters_off {
            wanted |= layers::LETTERS;
        }
        if self.browse.detached {
            wanted |= layers::TAB;
        }
        wanted
    }

    pub(super) fn apply_layers(&mut self) {
        let wanted = self.wanted_layers();
        if self.browse.layers != wanted {
            self.browse.layers = wanted;
            if let Some(switch) = &self.layer {
                switch(wanted);
            }
        }
    }

    pub(super) fn say_mode(&mut self, focus_mode: bool) {
        if !self.mode_to_tell(focus_mode, false) {
            return;
        }
        let report = self.mode_report(focus_mode);
        let keep = self.last_said.take();
        self.say(report, None, None, None, Priority::Normal, false);
        self.last_said = keep;
    }

    /// Run a command of browse mode. False when `id` is not one.
    pub(super) async fn browse_command(&mut self, id: &str, at: Instant) -> bool {
        // Boxed: a text document of an office program is seldom where the user is.
        if self.browse.document.is_none() && Box::pin(self.office_browse_command(id, at)).await {
            return true;
        }
        if self.browse.document.is_none() && self.read_only_command(id, at).await {
            return true;
        }
        let moved = |unit, forward| (unit, forward);
        let movement = match id {
            "browse.next" => Some(moved(Unit::Line, true)),
            "browse.previous" => Some(moved(Unit::Line, false)),
            "browse.next-character" => Some(moved(Unit::Character, true)),
            "browse.previous-character" => Some(moved(Unit::Character, false)),
            "browse.next-word" => Some(moved(Unit::Word, true)),
            "browse.previous-word" => Some(moved(Unit::Word, false)),
            "browse.next-paragraph" => Some(moved(Unit::Paragraph, true)),
            "browse.previous-paragraph" => Some(moved(Unit::Paragraph, false)),
            "browse.next-page" => Some(moved(Unit::Page, true)),
            "browse.previous-page" => Some(moved(Unit::Page, false)),
            _ => None,
        };
        if let Some((unit, forward)) = movement {
            self.move_reading(unit, forward, at).await;
            return true;
        }
        let selecting = Extend::of_command(id);
        if let Some(how) = selecting {
            self.extend_selection(how, at).await;
            return true;
        }
        match id {
            "mode.toggle" => self.toggle_mode(at).await,
            "mode.browse" => self.leave_focus_mode(at),
            "browse.single-letter-navigation" => self.toggle_letters(at),
            "browse.activate" => self.activate(at).await,
            // NVDA's getAlternativeScript: on a control that opens, the keys open and close it.
            "browse.next-sentence" | "browse.previous-sentence" => {
                if !self.expand_or_collapse_at_reading(at).await {
                    self.by_sentence(id == "browse.next-sentence", at).await
                }
            }
            "browse.screen-layout" => self.toggle_screen_layout(at),
            "browse.line-start" => self.move_in_line(false, at).await,
            "browse.line-end" => self.move_in_line(true, at).await,
            "browse.top" => self.move_to_edge(false, at).await,
            "browse.bottom" => self.move_to_edge(true, at).await,
            "browse.tab-next" => self.tab_from_reading(true, at).await,
            "browse.tab-previous" => self.tab_from_reading(false, at).await,
            "browse.pass-through" => self.pass_through(at).await,
            "browse.container-start" => self.leave_container(false, at).await,
            "browse.container-end" => self.leave_container(true, at).await,
            "select.copy" => self.copy_selection(at).await,
            "elements.list" => self.open_elements_list(at).await,
            "browse.refresh" => self.refresh(at).await,
            "find.start" => self.open_find(true, at),
            "find.next" => self.find_again(true, at).await,
            "find.previous" => self.find_again(false, at).await,
            "browse.long-description" => self.long_description(at).await,
            "browse.native-selection" => self.native_selection(at).await,
            _ if id.starts_with("table.") => return self.table_command(id, at).await,
            _ if id.starts_with("nav.") => return self.nav_command(id, at).await,
            _ if id.starts_with("modal.") => {}
            _ => return false,
        }
        true
    }
}
