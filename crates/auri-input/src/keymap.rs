//! The mapping from gestures to command identifiers.

use crate::Gesture;
use std::collections::HashMap;

#[path = "keymap_cursors.rs"]
mod cursors;
#[path = "keymap_math.rs"]
mod math;
#[path = "keymap_resources.rs"]
mod resources;
#[path = "keymap_review.rs"]
mod review;
#[path = "keymap_said.rs"]
mod said;
pub use cursors::{CURSOR_COMMON_BINDINGS, CURSOR_DESKTOP_BINDINGS, CURSOR_KEYPAD_BINDINGS, CURSOR_LAPTOP_BINDINGS, RESULT_BINDINGS, TOUCH_BINDINGS};
pub use math::MATH_BINDINGS;
pub use resources::RESOURCE_BINDINGS;
pub use review::{REVIEW_DESKTOP_BINDINGS, REVIEW_KEYPAD_BINDINGS, REVIEW_LAPTOP_BINDINGS, REVIEW_LAPTOP_UNBOUND};
pub use said::SAID_BINDINGS;

/// An immutable keymap. The input backend decides whether a chord is bound by
/// looking here; the decision never waits for the rest of Auri.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keymap {
    bindings: HashMap<Gesture, String>,
}

/// The keyboard layout family the default bindings are chosen for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Layout {
    /// A keyboard with a numeric keypad.
    #[default]
    Desktop,
    /// A keyboard without one.
    Laptop,
}

impl Layout {
    pub fn parse(s: &str) -> Option<Layout> {
        match s.trim().to_ascii_lowercase().as_str() {
            "desktop" => Some(Layout::Desktop),
            "laptop" => Some(Layout::Laptop),
            _ => None,
        }
    }

    /// The name of the layout, as it is written in files.
    pub fn name(self) -> &'static str {
        match self {
            Layout::Desktop => "desktop",
            Layout::Laptop => "laptop",
        }
    }
}

/// Built-in bindings shared by both layouts: (gesture, command identifier).
pub const COMMON_BINDINGS: &[(&str, &str)] = &[
    // NVDA's keys: NVDA+N opens its menu, NVDA+Space switches between browse and focus mode.
    ("auri+n", "menu.open"),
    // NVDA+D: report details.
    ("auri+d", "read.details"),
    ("auri+space", "mode.toggle"),
    ("auri+tab", "read.focus"),
    ("auri+t", "read.window-title"),
    // NVDA+X: what was said last, again.
    ("auri+x", "speech.repeat-last"),
    // NVDA+S: the next speech mode.
    ("auri+s", "speech.mode"),
    // NVDA+P: the next symbol level.
    ("auri+p", "speech.symbol-level"),
    // NVDA+F12: the time; twice, the date.
    ("auri+f12", "read.time"),
    // NVDA+Shift+B: the battery; NVDA+C: the text on the clipboard.
    ("auri+shift+b", "read.battery"),
    ("auri+shift+e", "resources.layer"),
    ("auri+c", "read.clipboard"),
    // NVDA+2, 3, 5 and 6: typed characters, typed words, dynamic content
    // changes, the caret moving the review cursor (the Auri Cursor).
    ("auri+2", "speech.typed-characters"),
    ("auri+3", "speech.typed-words"),
    ("auri+4", "speech.command-keys"),
    ("auri+5", "speech.dynamic-content"),
    ("auri+6", "review.follow-caret"),
    // NVDA+B: everything in the window focus is in.
    ("auri+b", "read.foreground"),
    // NVDA+1: input help on and off.
    ("auri+1", "help.input"),
    // NVDA+Control+P: the Configuration Profiles dialog.
    ("auri+control+p", "profiles.open"),
    // NVDA+Control+T: braille tethered to the focus, the review, or automatically.
    ("auri+control+t", "braille.tether"),
    // Braille mode; NVDA+Alt+T, which NVDA has for it, is the table mode of terminals.
    ("auri+control+alt+t", "braille.mode"),
    // NVDA+Alt+K, L and J: the display scrolls by itself, faster, slower.
    ("auri+alt+k", "braille.auto-scroll"),
    ("auri+alt+l", "braille.auto-scroll-faster"),
    ("auri+alt+j", "braille.auto-scroll-slower"),
    // NVDA+Control+G, S and V, A, K, B, D: the settings on a category (general, the speech
    // for NVDA's synthesizer and voice, the braille for its display, keyboard, browse mode,
    // document formatting). The desktop layout has M and O too.
    ("auri+control+g", "settings.general"),
    ("auri+control+s", "settings.synthesizer"),
    ("auri+control+v", "settings.speech"),
    ("auri+control+a", "settings.braille"),
    ("auri+control+k", "settings.keyboard"),
    ("auri+control+b", "settings.browse"),
    ("auri+control+d", "settings.formatting"),
    // NVDA has nothing on NVDA+Control+W.
    ("auri+control+w", "read.window-text"),
    // NVDA+Control+Escape: the Screen Curtain.
    ("auri+control+escape", "screen-curtain.toggle"),
    ("auri+q", "auri.quit"),
    // NVDA has no key for it. It restarts without asking.
    ("auri+control+q", "auri.restart"),
    ("auri+control+alt+left", "table.read-row"),
    ("auri+control+alt+up", "table.read-column"),
    ("auri+control+alt+right", "table.read-row-from-here"),
    ("auri+control+alt+down", "table.read-column-from-here"),
    ("auri+f7", "elements.list"),
    ("auri+f5", "browse.refresh"),
    ("auri+shift+space", "browse.single-letter-navigation"),
    // NVDA+V: the screen layout on and off.
    ("auri+v", "browse.screen-layout"),
    ("auri+control+f", "find.start"),
    ("auri+f3", "find.next"),
    ("auri+shift+f3", "find.previous"),
    ("auri+f2", "input.pass-next-key"),
    // NVDA's key for native selection mode.
    ("auri+shift+f10", "browse.native-selection"),
    // NVDA's Remote Access: NVDA+Alt+R connects or disconnects, NVDA+Alt+Tab switches control.
    ("auri+alt+r", "remote.toggle-connection"),
    ("auri+alt+tab", "remote.switch-control"),
    // NVDA+F: the formatting at the caret; NVDA+Alt+C: the comment there;
    // NVDA+Shift+R: row headers (its Excel module).
    ("auri+f", "read.formatting"),
    ("auri+alt+c", "read.comment"),
    ("auri+shift+r", "table.set-row-headers"),
    // The formula of the cell (Orca's Orca+Equal, which many layouts type
    // with Shift).
    ("auri+alt+f", "read.formula"),
    // NVDA+R recognizes the navigator object.
    ("auri+r", "ocr.recognize"),
    // NVDA+Alt+M.
    ("auri+alt+m", "math.interact"),
    // Auri Agent, Auri's own: A for agent. Alt opens the chat, Alt+Shift stops what it does.
    ("auri+alt+a", "agent.chat"),
    ("auri+alt+shift+a", "agent.stop"),
    // NVDA+Shift+D: the audio ducking modes.
    ("auri+shift+d", "speech.cycle-audio-ducking"),
    // Orca's notification commands have no keys. N for notification (Auri+N
    // is the menu, Auri+Shift+N the review cursor to the mouse): Alt the
    // last, Alt+Shift the one before it, Control+Shift the one after,
    // Control the list.
    ("auri+alt+n", "notifications.last"),
    ("auri+alt+shift+n", "notifications.previous"),
    ("auri+control+shift+n", "notifications.next"),
    ("auri+control+n", "notifications.list"),
    // The key of SysTray List, NVDA's add-on. Orca+F11, the cell of a spreadsheet or its row, is beside it.
    ("auri+f11", "tray.open"),
    ("auri+control+f11", "table.spreadsheet-row"),
    // What Auri said: recorded and copied, and all of it in a window. The keys without the Auri key are in `SAID_BINDINGS`.
    ("auri+shift+f11", "said.start-recording"),
    ("auri+shift+f12", "said.stop-recording"),
    ("auri+h", "said.list"),
    // In terminals, Auri's own: T for table (Auri+T is the title, Auri+Control+T tethers braille).
    ("auri+alt+t", "terminal.table-mode"),
    // S for silence, Q for quiet, and beside it W reads what is (Auri+Control+W is the text of the window).
    ("auri+alt+s", "terminal.quiet-until-prompt"),
    ("auri+alt+q", "terminal.quiet-region"),
    ("auri+alt+w", "terminal.read-region"),
    // NVDA's start marker of the review cursor: NVDA+F9 marks it, NVDA+Shift+F9
    // goes back to it, NVDA+F10 selects up to the review cursor, twice copies.
    ("auri+f9", "review.mark-start"),
    ("auri+shift+f9", "review.move-to-mark"),
    ("auri+f10", "review.select-copy"),
];

/// The single keys of browse mode: (key, the kind of element it moves to).
/// With Shift the key moves to the previous one. The letters are those of
/// the established screen readers.
pub const BROWSE_ELEMENTS: &[(&str, &str)] = &[
    ("h", "heading"),
    ("1", "heading-1"),
    ("2", "heading-2"),
    ("3", "heading-3"),
    ("4", "heading-4"),
    ("5", "heading-5"),
    ("6", "heading-6"),
    ("k", "link"),
    ("v", "visited-link"),
    ("u", "unvisited-link"),
    ("b", "button"),
    ("f", "form-field"),
    ("e", "edit"),
    ("x", "check-box"),
    ("r", "radio-button"),
    ("c", "combo-box"),
    ("l", "list"),
    ("i", "list-item"),
    ("t", "table"),
    ("d", "landmark"),
    ("g", "graphic"),
    ("q", "block-quote"),
    ("s", "separator"),
    ("m", "frame"),
    ("o", "embedded-object"),
    ("a", "annotation"),
    ("w", "error"),
    ("n", "text-after-links"),
    ("p", "text-paragraph"),
];

/// Other keys of browse mode that type a character: with single letter
/// navigation off they reach the page like the letters do.
pub const BROWSE_CHARACTER_BINDINGS: &[(&str, &str)] = &[("comma", "browse.container-end"), ("shift+comma", "browse.container-start")];

/// The keys of browse mode that move the reading, select, and activate: the
/// keys of the established Windows screen reader.
pub const BROWSE_BINDINGS: &[(&str, &str)] = &[
    ("down", "browse.next"),
    ("up", "browse.previous"),
    ("right", "browse.next-character"),
    ("left", "browse.previous-character"),
    ("control+right", "browse.next-word"),
    ("control+left", "browse.previous-word"),
    ("control+down", "browse.next-paragraph"),
    ("control+up", "browse.previous-paragraph"),
    ("home", "browse.line-start"),
    ("end", "browse.line-end"),
    ("control+home", "browse.top"),
    ("control+end", "browse.bottom"),
    ("pagedown", "browse.next-page"),
    ("pageup", "browse.previous-page"),
    ("shift+right", "select.next-character"),
    ("shift+left", "select.previous-character"),
    ("shift+control+right", "select.next-word"),
    ("shift+control+left", "select.previous-word"),
    ("shift+down", "select.next-line"),
    ("shift+up", "select.previous-line"),
    ("shift+pagedown", "select.next-page"),
    ("shift+pageup", "select.previous-page"),
    ("shift+control+down", "select.next-paragraph"),
    ("shift+control+up", "select.previous-paragraph"),
    ("shift+end", "select.line-end"),
    ("shift+home", "select.line-start"),
    ("shift+control+end", "select.bottom"),
    ("shift+control+home", "select.top"),
    ("control+a", "select.all"),
    ("control+c", "select.copy"),
    ("enter", "browse.activate"),
    ("kpenter", "browse.activate"),
    ("space", "browse.activate"),
    // Keys that are the page's: focus goes to what the reading is on, and
    // the key goes on to it (the context menu, a link opened elsewhere).
    ("control+enter", "browse.pass-through"),
    ("control+kpenter", "browse.pass-through"),
    ("shift+enter", "browse.pass-through"),
    ("shift+kpenter", "browse.pass-through"),
    ("control+shift+enter", "browse.pass-through"),
    ("control+shift+kpenter", "browse.pass-through"),
    ("alt+enter", "browse.pass-through"),
    ("alt+kpenter", "browse.pass-through"),
    ("applications", "browse.pass-through"),
    ("shift+applications", "browse.pass-through"),
    ("shift+f10", "browse.pass-through"),
    // By sentence; on a control that opens (a combo box), opening and closing it.
    ("alt+down", "browse.next-sentence"),
    ("alt+up", "browse.previous-sentence"),
    // Tables, on the keys of the established Windows screen reader.
    ("control+alt+down", "table.next-row"),
    ("control+alt+up", "table.previous-row"),
    ("control+alt+right", "table.next-column"),
    ("control+alt+left", "table.previous-column"),
    ("control+alt+pageup", "table.first-row"),
    ("control+alt+pagedown", "table.last-row"),
    ("control+alt+home", "table.first-column"),
    ("control+alt+end", "table.last-column"),
];

/// Tab, while the reading is somewhere else than the focus: focus goes on
/// from where the reading is.
pub const TAB_BINDINGS: &[(&str, &str)] = &[("tab", "browse.tab-next"), ("shift+tab", "browse.tab-previous")];

/// Alt+Down and Alt+Up on a combo box that does not take them itself: both
/// open it when it is closed and close it when it is open, as they do on
/// Windows.
pub const OPEN_BINDINGS: &[(&str, &str)] = &[("alt+down", "focus.open-or-close"), ("alt+up", "focus.open-or-close")];

/// On a notification in a list whose own buttons no key reaches: the keys
/// that open a context menu, which it does not have.
pub const NOTIFICATION_BINDINGS: &[(&str, &str)] = &[("applications", "notifications.actions"), ("shift+f10", "notifications.actions")];

/// Escape in focus mode: back to browse mode.
pub const ESCAPE_BINDINGS: &[(&str, &str)] = &[("escape", "mode.browse")];

/// The keys of one of Auri's own lists or prompts, which holds every key
/// that types while it is open. The keys that would otherwise move or change
/// the page behind it are held as well.
pub const MODAL_BINDINGS: &[(&str, &str)] = &[
    ("down", "modal.next"),
    ("up", "modal.previous"),
    ("home", "modal.first"),
    ("end", "modal.last"),
    ("pageup", "modal.page-up"),
    ("pagedown", "modal.page-down"),
    ("right", "modal.next-kind"),
    ("left", "modal.previous-kind"),
    ("tab", "modal.next-kind"),
    ("shift+tab", "modal.previous-kind"),
    ("enter", "modal.accept"),
    ("kpenter", "modal.accept"),
    ("shift+enter", "modal.move"),
    ("shift+kpenter", "modal.move"),
    ("backspace", "modal.erase"),
    ("delete", "modal.ignore"),
    ("escape", "modal.cancel"),
];

/// A group of plain keys that are commands only while the group is switched on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyLayer {
    pub keymap: Keymap,
    /// Take every key that types a character while the group is on: one that
    /// is bound to nothing is reported as typed for Auri, and does not reach
    /// the application.
    pub characters: bool,
    /// Of those keys, the characters whose keys stay the application's.
    pub but: &'static str,
    /// The group stands alone: while it is on, the keys of no other group
    /// are held or looked at, whatever else is switched on with it.
    pub exclusive: bool,
    /// The keys of the group are Auri's only while Num Lock is off: with it
    /// on they are not held, and type what they type.
    pub num_lock_off: bool,
    /// The keys of the group come before those of every other group that is
    /// on, also of one that stands alone, and take nothing else from them.
    pub front: bool,
    /// The group is in force beside one that stands alone too: it has no key
    /// that such a group has.
    pub beside: bool,
}

/// The keys that move by cell in a table of a text document of an office
/// program, while the caret is in one (NVDA's keys for tables): the same
/// as in browse mode. The office program's own use of them in a table
/// (moving rows) is given up there. In a terminal too, in table mode.
pub const OFFICE_TABLE_BINDINGS: &[(&str, &str)] = &[
    ("control+alt+down", "table.next-row"),
    ("control+alt+up", "table.previous-row"),
    ("control+alt+right", "table.next-column"),
    ("control+alt+left", "table.previous-column"),
    ("control+alt+pageup", "table.first-row"),
    ("control+alt+pagedown", "table.last-row"),
    ("control+alt+home", "table.first-column"),
    ("control+alt+end", "table.last-column"),
];

/// The keys that move the caret of a text that is only read, where its
/// application does not (Qt scrolls): those of browse mode, as the user has
/// them. The others of browse mode are the application's there.
pub const READ_ONLY_BINDINGS: &[(&str, &str)] = &[
    ("down", "browse.next"),
    ("up", "browse.previous"),
    ("right", "browse.next-character"),
    ("left", "browse.previous-character"),
    ("control+right", "browse.next-word"),
    ("control+left", "browse.previous-word"),
    ("home", "browse.line-start"),
    ("end", "browse.line-end"),
    ("control+home", "browse.top"),
    ("control+end", "browse.bottom"),
];

/// The characters whose keys stay the application's in a list that is gone
/// through by first letters: Space selects, `+`, `-`, `*` and `/` open and
/// close the rows of a tree of GTK 3, and `/`, `~` and `.` begin a path in its
/// file dialogs.
pub const LEFT_TO_LISTS: &str = " +-*/~.";

/// The command that keeps a key from the document, with a sound.
pub const KEEP_KEY: &str = "browse.keep-key";

/// Browse mode in a text document of LibreOffice, whose own caret is where
/// the reading is. The keys that follow a link and go to the next are those
/// of browse mode, as the user has them (see `user::effective_with`); the
/// others would change the text, and are kept from it. The keys that type
/// are the group of the letters.
pub const OFFICE_BROWSE_BINDINGS: &[(&str, &str)] = &[
    ("enter", "browse.activate"),
    ("kpenter", "browse.activate"),
    ("space", "browse.activate"),
    ("tab", "browse.tab-next"),
    ("shift+tab", "browse.tab-previous"),
    // LibreOffice's own key for following a link; away from one it writes a page break.
    ("control+enter", "browse.activate"),
    ("control+kpenter", "browse.activate"),
    ("shift+enter", KEEP_KEY),
    ("shift+kpenter", KEEP_KEY),
    ("control+shift+enter", KEEP_KEY),
    ("control+shift+kpenter", KEEP_KEY),
    ("alt+enter", KEEP_KEY),
    ("alt+kpenter", KEEP_KEY),
    ("shift+space", KEEP_KEY),
    ("control+shift+space", KEEP_KEY),
    ("backspace", KEEP_KEY),
    ("shift+backspace", KEEP_KEY),
    ("control+backspace", KEEP_KEY),
    ("control+shift+backspace", KEEP_KEY),
    ("delete", KEEP_KEY),
    ("shift+delete", KEEP_KEY),
    ("control+delete", KEEP_KEY),
    ("control+shift+delete", KEEP_KEY),
    ("kpdelete", KEEP_KEY),
    ("shift+kpdelete", KEEP_KEY),
    ("control+kpdelete", KEEP_KEY),
    ("control+shift+kpdelete", KEEP_KEY),
    // A tab in a cell or a heading, and the two kinds of hyphen.
    ("control+tab", KEEP_KEY),
    ("control+-", KEEP_KEY),
    ("control+shift+-", KEEP_KEY),
];

/// Bindings of the desktop layout only.
pub const DESKTOP_BINDINGS: &[(&str, &str)] = &[
    ("auri+up", "read.line"),
    // NVDA+Shift+Up: the selection. The laptop layout has NVDA's laptop key, Shift+S.
    ("auri+shift+up", "read.selection"),
    // NVDA+Shift+C: column headers (its Excel module). The laptop layout
    // keeps that key for the cursors' "which cursor".
    ("auri+shift+c", "table.set-column-headers"),
    ("auri+end", "read.status-bar"),
    ("auri+down", "read.say-all"),
    // NVDA+Shift+S: sleep mode for the application focus is in.
    ("auri+shift+s", "app.sleep"),
    // NVDA+U: progress bar output; NVDA+7: the focus moving the navigator
    // object. The laptop layout keeps Auri+U and Auri+7 for the Auri Cursor.
    ("auri+u", "speech.progress-bars"),
    // NVDA+K: the destination of a link; the laptop layout keeps Auri+K for the Auri Cursor.
    ("auri+k", "read.link-destination"),
    ("auri+7", "review.follow-focus"),
    // NVDA+M: mouse tracking. The laptop layout has it on Auri+Shift+M: Auri+M is the Auri Cursor's there.
    ("auri+m", "mouse.tracking"),
    // NVDA+Control+M and O: the mouse and the object presentation settings. The laptop
    // layout keeps them for the Auri Cursor.
    ("auri+control+m", "settings.mouse"),
    ("auri+control+o", "settings.presentation"),
    // NVDA's synth settings ring.
    ("auri+control+right", "speech.ring-next"),
    ("auri+control+left", "speech.ring-previous"),
    ("auri+control+up", "speech.ring-increase"),
    ("auri+control+down", "speech.ring-decrease"),
    ("auri+control+pageup", "speech.ring-increase-large"),
    ("auri+control+pagedown", "speech.ring-decrease-large"),
];

/// Bindings of the laptop layout only.
pub const LAPTOP_BINDINGS: &[(&str, &str)] = &[
    ("auri+l", "read.line"),
    // NVDA's laptop key of the selection: Auri+Shift+Up moves the navigator object here.
    ("auri+shift+s", "read.selection"),
    // Column headers: Auri+Shift+C is "which cursor" here.
    ("auri+control+shift+c", "table.set-column-headers"),
    ("auri+shift+end", "read.status-bar"),
    ("auri+a", "read.say-all"),
    // NVDA+Shift+Z: sleep mode for the application focus is in.
    ("auri+shift+z", "app.sleep"),
    ("auri+shift+m", "mouse.tracking"),
    // NVDA+Control+[ and ]: the left and the right mouse button locked. NVDA+Control+] finds
    // backwards with the Auri Cursor here: the right button has Shift added.
    ("auri+control+[", "mouse.left-lock"),
    ("auri+control+shift+]", "mouse.right-lock"),
    // NVDA's synth settings ring.
    ("auri+shift+control+right", "speech.ring-next"),
    ("auri+shift+control+left", "speech.ring-previous"),
    ("auri+shift+control+up", "speech.ring-increase"),
    ("auri+shift+control+down", "speech.ring-decrease"),
    ("auri+shift+control+pageup", "speech.ring-increase-large"),
    ("auri+shift+control+pagedown", "speech.ring-decrease-large"),
];

/// Gestures that belong to commands which do not exist yet. Nothing else may
/// be bound to them by default, so that the commands can arrive on the keys
/// users of established screen readers expect, without moving anything.
/// (gesture, future command, layout; `None` is both.)
///
/// Four gestures that were kept here are the Auri Cursor's now: the
/// modifier with keypad 5 and, in the laptop layout, with Shift and O (the
/// navigator object, NVDA's), and in the laptop layout the modifier with K
/// and with comma (the word and the character under review, Orca's).
pub const RESERVED: &[(&str, &str, Option<Layout>)] = &[
    ("auri+shift+t", "cursor.touch-toggle", Some(Layout::Laptop)),
    ("auri+shift+c", "cursor.which", Some(Layout::Laptop)),
];

impl Keymap {
    fn of(bindings: &[(&str, &str)]) -> Keymap {
        let mut k = Keymap::default();
        for (key, command) in bindings {
            k.bind(Gesture::parse(key).expect("built-in gesture is valid"), *command);
        }
        k
    }

    /// The groups of plain keys, in the order of the bits that switch them:
    /// moving and selecting in browse mode; its single letters (and every
    /// other key that types, so that none reaches the page); Tab; Escape in
    /// focus mode; Auri's own lists and prompts; the Auri Cursor on the
    /// keypad; opening and closing a combo box that does not do it itself;
    /// the Touch Cursor; the tables of office documents; a recognition
    /// result; a formula; browse mode in a text of an office program; the
    /// Resource Monitor; going back through what Auri said; the caret of a
    /// text that is only read; the first letters of the items of a list.
    /// The lists and prompts stand alone: they share keys with the others,
    /// and while they are on the others are not looked at.
    pub fn layers() -> Vec<KeyLayer> {
        Keymap::layers_for(Layout::Desktop)
    }

    /// The groups of plain keys of a layout. They are the same in both but
    /// for the keypad, which reviews only in the desktop layout.
    pub fn layers_for(layout: Layout) -> Vec<KeyLayer> {
        let mut letters = Keymap::of(BROWSE_CHARACTER_BINDINGS);
        for (key, element) in BROWSE_ELEMENTS {
            letters.bind(Gesture::parse(key).expect("built-in gesture is valid"), format!("nav.{element}.next"));
            letters.bind(Gesture::parse(&format!("shift+{key}")).expect("built-in gesture is valid"), format!("nav.{element}.previous"));
        }
        let group = |keymap: Keymap, characters: bool| KeyLayer { keymap, characters, ..KeyLayer::default() };
        vec![
            group(Keymap::of(BROWSE_BINDINGS), false),
            group(letters, true),
            group(Keymap::of(TAB_BINDINGS), false),
            group(Keymap::of(ESCAPE_BINDINGS), false),
            KeyLayer { keymap: Keymap::of(MODAL_BINDINGS), characters: true, exclusive: true, ..KeyLayer::default() },
            review::keypad_layer(layout),
            group(Keymap::of(OPEN_BINDINGS), false),
            cursors::layer(TOUCH_BINDINGS),
            group(Keymap::of(OFFICE_TABLE_BINDINGS), false),
            cursors::layer(RESULT_BINDINGS),
            // What types is not let through to the page the formula is in.
            KeyLayer { keymap: Keymap::of(MATH_BINDINGS), characters: true, exclusive: true, ..KeyLayer::default() },
            group(Keymap::of(OFFICE_BROWSE_BINDINGS), false),
            KeyLayer { keymap: Keymap::of(RESOURCE_BINDINGS), front: true, ..KeyLayer::default() },
            KeyLayer { keymap: Keymap::of(SAID_BINDINGS), beside: true, ..KeyLayer::default() },
            group(Keymap::of(READ_ONLY_BINDINGS), false),
            KeyLayer { characters: true, but: LEFT_TO_LISTS, ..KeyLayer::default() },
            group(Keymap::of(NOTIFICATION_BINDINGS), false),
        ]
    }

    /// No bindings at all.
    pub fn empty() -> Keymap {
        Keymap { bindings: Default::default() }
    }

    pub fn defaults() -> Keymap {
        Keymap::for_layout(Layout::Desktop)
    }

    /// The built-in bindings of a layout.
    pub fn for_layout(layout: Layout) -> Keymap {
        let extra = match layout {
            Layout::Desktop => DESKTOP_BINDINGS,
            Layout::Laptop => LAPTOP_BINDINGS,
        };
        let mut k = Keymap::default();
        for (g, c) in COMMON_BINDINGS.iter().chain(extra).chain(review::chords(layout)).chain(cursors::chords(layout)) {
            let gesture = Gesture::parse(g).expect("built-in gesture is valid");
            k.bindings.insert(gesture, (*c).to_string());
        }
        k
    }

    pub fn bind(&mut self, gesture: Gesture, command: impl Into<String>) {
        self.bindings.insert(gesture, command.into());
    }

    pub fn unbind(&mut self, gesture: &Gesture) {
        self.bindings.remove(gesture);
    }

    pub fn command(&self, gesture: &Gesture) -> Option<&str> {
        self.bindings.get(gesture).map(String::as_str)
    }

    pub fn bindings(&self) -> impl Iterator<Item = (&Gesture, &str)> {
        self.bindings.iter().map(|(g, c)| (g, c.as_str()))
    }
}

#[cfg(test)]
#[path = "keymap_tests.rs"]
mod tests;
