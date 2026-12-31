//! The command registry: everything the user can ask Auri to do.
//!
//! A command has a stable identifier. Keys, and later menus and automation,
//! resolve to identifiers; the state owner runs them.

use auri_protocol::{CommandInfo, Tier};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

#[path = "commands_category.rs"]
mod category;

pub use category::Category;

/// One command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandSpec {
    /// Stable, ASCII, dotted. Never localized.
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// What a program connected to the control socket needs to run it.
    /// Starting, stopping and the menu are open to the user's own programs;
    /// everything that reads the screen or acts on it needs `Control`.
    pub tier: Tier,
}

const fn command(id: &'static str, name: &'static str, description: &'static str) -> CommandSpec {
    CommandSpec { id, name, description, tier: Tier::Control }
}

const fn lifecycle(id: &'static str, name: &'static str, description: &'static str) -> CommandSpec {
    CommandSpec { id, name, description, tier: Tier::Basic }
}

#[path = "commands_table.rs"]
mod table;

pub use table::COMMANDS;

/// The commands as the control protocol describes them.
pub fn command_infos() -> Vec<CommandInfo> {
    COMMANDS.iter().map(|c| CommandInfo { id: c.id.into(), name: c.name.into(), description: c.description.into(), tier: c.tier }).collect()
}

/// The command with this identifier.
pub fn lookup(id: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|c| c.id == id)
}

/// How the command that activates or deactivates one configuration profile
/// begins: `profile:` and the profile's name. There is one for each
/// profile there is (NVDA's `profile_<name>` scripts); none is in [`COMMANDS`].
pub const PROFILE_COMMAND: &str = "profile:";

/// The profile the command `id` activates or deactivates, when it is one of those.
pub fn profile_of(id: &str) -> Option<&str> {
    id.strip_prefix(PROFILE_COMMAND).filter(|name| !name.is_empty())
}

/// The kind of key the user pressed, as far as it explains what an
/// application does next. Typing keys are indistinguishable from each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyCause {
    /// A caret movement key; `select` with Shift held.
    Move {
        unit: MoveUnit,
        select: bool,
    },
    Backspace,
    Delete,
    /// A key that types a character.
    Typing,
    /// Enter. In a text field it types a line break; in a terminal what a
    /// command writes follows it.
    Enter,
    /// The keys that paste.
    Paste,
    /// A typing key with Control, Alt or Super: an application shortcut (paste, select all, …).
    Shortcut,
    /// A shortcut with which office programs format text (Control+B …).
    /// Everywhere else it is a shortcut like any other (a terminal's
    /// Control+L, Control+E): every match on `Shortcut` takes it too.
    Format(FormatKey),
    /// Tab: focus is about to move.
    Focus,
    Other,
}

/// What a formatting shortcut of an office program changes (see the input layer).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FormatKey {
    /// A style of the text that goes on or off: bold, italic, underline …
    Toggle,
    /// The alignment of the paragraph.
    Align,
    /// The size of the font.
    Size,
    /// The paragraph's style.
    Style,
}

/// How far a caret movement key moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MoveUnit {
    Character,
    Word,
    Line,
    Paragraph,
    LineEdge,
    Page,
    DocumentEdge,
}

/// What the input layer reports to the state owner.
///
/// It never says which ordinary key was typed, but where Auri has to know:
/// see `Typed` and `TypedThrough`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UserInput {
    /// Run a command. `repeat` counts quick repetitions, from 1. `at` is when the key was pressed.
    Command { id: String, repeat: u8, at: Instant },
    /// A key that is not an Auri chord was pressed. Only its kind is known.
    Key { cause: KeyCause, at: Instant },
    /// A modifier that silences speech (Control) was pressed by itself.
    Silenced,
    /// That key was released.
    KeyReleased { at: Instant },
    /// A key that types a character, pressed while Auri held such keys for
    /// itself (browse mode, one of its own lists): the character is for Auri
    /// and did not reach the application.
    Typed { character: char, at: Instant },
    /// The key reported just before (by `Key`) types this character for the
    /// application. Told only while it is asked for (see
    /// `Core::with_typed_characters`): in an editor of a web page in focus
    /// mode that is not hidden, which may report nothing of what is typed.
    TypedThrough { character: char, at: Instant },
    /// A chord with the Auri modifier that is bound to nothing.
    Unbound,
    /// The Auri modifier went down or up. While it is down the input layer
    /// holds the keyboard, and some applications report that as their window
    /// losing and regaining focus. Those reports are not news.
    AuriModifier { held: bool, at: Instant },
    /// Caps Lock was switched: by its key, or by a double press of the Auri modifier.
    CapsLock { on: bool },
    /// Num Lock was switched by its key.
    NumLock { on: bool },
    /// Scroll Lock was switched by its key.
    ScrollLock { on: bool },
    /// A key of this computer while every key goes to another one (Remote
    /// Access): by its evdev code, with Num Lock and what it types on its first level.
    RemoteKey { code: u16, pressed: bool, num_lock: bool, first_level: Option<char> },
    /// The emergency chord was typed: Auri no longer captures keys.
    KeyboardReleased,
    /// Key capture stopped unexpectedly.
    KeyboardLost,
    /// Keys are captured after all: what serves them was not there when
    /// Auri started, or went away and is back.
    KeyboardCaptured,
    /// In input help, a key was pressed: what it is (`auri+t`, `h`) and the
    /// command it runs where it was pressed, which it did not run.
    Help { gesture: String, command: Option<String>, at: Instant },
    /// The key reported next (by `Key` or `Command`) is one of NVDA's
    /// command keys, which types no character: its name (`down`,
    /// `control+c`, `auri+t`), said when command keys are spoken.
    CommandKey { gesture: String, at: Instant },
}

/// A key the state owner asks the input layer to pass on to the
/// application, as if Auri had not taken it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPass {
    /// The plain key that ran the command reported at `at`: Auri took it,
    /// and it is the application's after all.
    Taken { at: Instant },
    /// The next key the user presses, whatever Auri would do with it.
    Next,
}

/// Proof of life of the state owner, read by the guardian.
///
/// The state owner beats at least once a second while it is healthy. A
/// guardian that sees no beat for several seconds releases the keyboard, so a
/// stuck Auri can never hold keys the user needs.
#[derive(Debug)]
pub struct Heartbeat {
    origin: Instant,
    last_ms: AtomicU64,
    beats: AtomicU64,
}

impl Default for Heartbeat {
    fn default() -> Self {
        Heartbeat { origin: Instant::now(), last_ms: AtomicU64::new(0), beats: AtomicU64::new(0) }
    }
}

impl Heartbeat {
    pub fn beat(&self) {
        self.last_ms.store(self.origin.elapsed().as_millis() as u64, Ordering::Relaxed);
        self.beats.fetch_add(1, Ordering::Relaxed);
    }

    /// How many times the state owner has beaten.
    pub fn beats(&self) -> u64 {
        self.beats.load(Ordering::Relaxed)
    }

    /// Time since the last beat.
    pub fn age(&self) -> Duration {
        let now = self.origin.elapsed().as_millis() as u64;
        Duration::from_millis(now.saturating_sub(self.last_ms.load(Ordering::Relaxed)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_are_unique_and_well_formed() {
        for (i, c) in COMMANDS.iter().enumerate() {
            assert!(c.id.is_ascii() && c.id.contains('.') && !c.id.contains(' '), "{}", c.id);
            assert!(!c.name.is_empty() && !c.description.is_empty());
            assert!(COMMANDS[i + 1..].iter().all(|o| o.id != c.id), "duplicate {}", c.id);
        }
        assert!(lookup("menu.open").is_some());
        // Only stopping and restarting Auri and opening its menu and windows are open to a session without the control tier.
        let open: Vec<&str> = COMMANDS.iter().filter(|c| c.tier < Tier::Control).map(|c| c.id).collect();
        assert_eq!(
            open,
            [
                "settings.open",
                "settings.general",
                "settings.speech",
                "settings.synthesizer",
                "settings.braille",
                "settings.keyboard",
                "settings.mouse",
                "settings.presentation",
                "settings.browse",
                "settings.formatting",
                "shortcuts.open",
                "dictionary.default.open",
                "dictionary.voice.open",
                "dictionary.temporary.open",
                "dictionary.application.open",
                "symbols.open",
                "profiles.open",
                "addons.open",
                "menu.open",
                "auri.quit",
                "auri.restart",
                "auri.restart-debug"
            ]
        );
        assert_eq!(command_infos().len(), COMMANDS.len());
        assert!(lookup("no.such").is_none());
        // The command of a profile is named after it, whatever its name is; it is in no list.
        assert_eq!((profile_of("profile:Say all"), profile_of("profile:"), profile_of("profiles.open")), (Some("Say all"), None, None));
        assert!(lookup("profile:Say all").is_none());
    }

    #[test]
    fn heartbeat_ages_until_beaten() {
        let h = Heartbeat::default();
        std::thread::sleep(Duration::from_millis(30));
        assert!(h.age() >= Duration::from_millis(25));
        h.beat();
        assert!(h.age() < Duration::from_millis(25));
    }
}
