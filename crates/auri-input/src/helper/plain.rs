//! A plain key: one pressed while no Auri key is held. A key of a group
//! that is on runs its command or types its character for Auri, and is
//! kept; any other key is the application's.
//!
//! Which keys those are is what the X11 backend takes from the server for
//! the same groups, key by key: a key bound in a group with exactly the
//! modifiers held; every key that types, while a group takes those; and in
//! a prompt the navigation keys of the keypad, which its bindings do not
//! name.

use super::{Decision, Kind, Machine, Role};
use crate::groups;
use crate::keysyms;
use crate::{Gesture, InputEvent, KeyLayer, Mods};
use std::time::Instant;

/// Whether a group of `mask` that stands alone binds `key` with exactly
/// these modifiers (Shift, Control, Alt). The X11 backend takes a
/// navigation key of the keypad with the modifiers of each such binding.
fn binds(groups: &[KeyLayer], mask: u32, key: u32, mods: Mods) -> bool {
    let same = |bound: &Gesture| bound.key == key && (bound.mods.shift, bound.mods.control, bound.mods.alt) == (mods.shift, mods.control, mods.alt);
    groups::active(groups, mask).filter(|g| g.exclusive).any(|g| g.keymap.bindings().any(|(bound, _)| same(bound)))
}

/// What a plain key means right now.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::helper) enum Meaning {
    /// It runs this command.
    Command(String),
    /// It types this character for Auri.
    Typed(char),
    /// It is Auri's and does nothing: a key that must not act on the
    /// application behind a prompt.
    Nothing,
    /// It is the application's.
    Application,
}

impl Machine {
    /// The groups in force (a bit each).
    pub(super) fn mask(&self) -> u32 {
        groups::in_force(&self.groups, self.requested)
    }

    /// The groups in front of the others go off.
    pub(in crate::helper) fn drop_front(&mut self) {
        self.requested = groups::without_front(&self.groups, self.requested);
    }

    /// Whether `code`, pressed now, is a key of a group in front of the others.
    fn is_in_front(&self, code: u16) -> bool {
        let held = self.held();
        let mods = Mods { shift: held.shift, control: held.control, alt: held.alt, ..Mods::default() };
        !held.super_ && !held.level3 && groups::in_front(&self.groups, self.mask(), &Gesture::new(mods, self.keyboard.name(code)))
    }

    /// The command a key pressed for Auri itself (braille input) runs here:
    /// an Auri chord's, or a plain key's of a group in force.
    pub(in crate::helper) fn command_for(&self, gesture: &crate::Gesture) -> Option<String> {
        if gesture.mods.auri {
            return self.keymap.command(gesture).map(str::to_string);
        }
        groups::command(&self.groups, self.mask(), gesture, self.num_lock).map(str::to_string)
    }

    /// What a character Auri types for itself (braille input) does, as the
    /// key of the layout that types it (`code`, with Shift or not) would do
    /// pressed by itself: run the command a group in force binds to it, or
    /// be typed for Auri while a group takes characters (a prompt, a list's
    /// filter). `None`: it is the application's. Under an X server the key
    /// Auri types comes back to it through the same grabs.
    pub(in crate::helper) fn for_auri(&self, code: u16, shift: bool, level3: bool, character: char) -> Option<Meaning> {
        let mask = self.mask();
        if mask == 0 {
            return None;
        }
        let mods = Mods { shift, ..Mods::default() };
        let command = groups::command(&self.groups, mask, &Gesture::new(mods, self.keyboard.name(code)), self.num_lock).filter(|_| !level3);
        if let Some(id) = command {
            return Some(Meaning::Command(id.to_string()));
        }
        groups::takes(&self.groups, mask, Some(character)).then_some(Meaning::Typed(character))
    }

    /// The layout and the locks (Caps Lock, Num Lock), for typing for Auri.
    pub(in crate::helper) fn for_typing(&self) -> (std::sync::Arc<super::Keyboard>, bool, bool) {
        (self.keyboard.clone(), self.caps_lock, self.num_lock)
    }

    /// The modifiers held that tell apart two presses of a plain key, as bits.
    pub(super) fn with(&self) -> u8 {
        let held = self.held();
        u8::from(held.shift) | u8::from(held.control) << 1 | u8::from(held.alt) << 2
    }

    pub(super) fn meaning(&self, code: u16) -> Meaning {
        let mask = self.mask();
        if mask == 0 {
            return Meaning::Application;
        }
        let groups = &self.groups;
        let held = self.held();
        let name = self.keyboard.name(code);
        // What the key gives with what is held and locked right now.
        let symbol = self.keyboard.symbol(code, self.level());
        let mods = Mods { shift: held.shift, control: held.control, alt: held.alt, ..Mods::default() };
        // With AltGr the key types what its third level holds (@ on q of
        // the Turkish layout): that is no single letter of browse mode. With
        // Super it is the desktop's.
        let own = !held.super_ && !held.level3;
        let bound = |key: u32| groups::command(groups, mask, &Gesture::new(mods, key), self.num_lock);
        let alone = groups::stands_alone(groups, mask);
        // In a prompt a navigation key of the keypad does what the key it
        // stands for does there, unless it is bound itself.
        let navigating = alone && groups::navigates(name) && groups::navigates(symbol);
        let command = bound(name).or_else(|| navigating.then(|| bound(groups::stands_for(name))).flatten()).filter(|_| own);
        if let Some(id) = command {
            return Meaning::Command(id.to_string());
        }
        // A key that types, kept so that it does not reach the application:
        // what it types is for Auri itself. With Control or Alt it is a
        // shortcut of the application, and is left to it.
        if !navigating && !held.super_ && !mods.control && !mods.alt && groups::takes(groups, mask, None) {
            if let Some(character) = keysyms::to_char(symbol) {
                return if groups::takes(groups, mask, Some(character)) { Meaning::Typed(character) } else { Meaning::Application };
            }
            // A dead key types nothing by itself, and must not begin a
            // character in the application behind.
            if keysyms::begins_a_composition(symbol) {
                return Meaning::Nothing;
            }
        }
        // The keypad's navigation keys in a prompt: by themselves, and with
        // the modifiers the prompt binds the key they stand for with.
        if alone && own && groups::navigates(name) && (mods == Mods::default() || binds(groups, mask, groups::stands_for(name), mods)) {
            return Meaning::Nothing;
        }
        Meaning::Application
    }

    /// Whether a group in force binds a key with Alt (Alt+Down, to open a
    /// combo box). Read from the bindings, whatever their commands are.
    fn alt_is_bound(&self) -> bool {
        let in_force = groups::active(&self.groups, self.mask()).filter(|g| !(g.num_lock_off && self.num_lock));
        in_force.flat_map(|g| g.keymap.bindings()).any(|(bound, _)| bound.mods.alt)
    }

    /// A key was pressed while no Auri key is held.
    pub(super) fn plain(&mut self, seq: u32, code: u16, kind: Option<Kind>, now: Instant, out: &mut Decision) -> Role {
        if kind == Some(Kind::Alt) && self.alt_is_bound() {
            // Alt is held back while a group binds a key with it. The key
            // that follows may be Auri's, and an Alt pressed and let go of
            // around a key the application never saw is to it an Alt
            // tapped by itself, which opens or focuses the menu bar in
            // many programs. Under an X server the grab of the key hides
            // that. What becomes of the Alt is decided by what follows: a
            // key of the group, and the application never sees it; a key
            // that is passed on, and it goes down for the application
            // before that key (`put_down`); nothing, and it was a tap of
            // its own, typed when it is let go of. Shift and Control do
            // nothing when they are tapped, and are passed on at once.
            self.modifier.other_key();
            out.keep = true;
            return Role::HeldBack;
        }
        let meaning = self.meaning(code);
        // Any other key ends a group in front of the others: one that is
        // told of, so not a modifier by itself and not one that does nothing.
        if kind.is_none() && meaning != Meaning::Nothing && !self.is_in_front(code) {
            self.drop_front();
        }
        if meaning == Meaning::Application {
            return self.passed(code, now, out);
        }
        // Whatever comes next is not the second half of a double press.
        self.modifier.other_key();
        out.keep = true;
        match meaning {
            Meaning::Command(id) => {
                // Pressed again quickly, it is the second press of its command, and the third.
                let repeat = self.taps.press(code, self.with(), &id, now);
                // Remembered for a while: its command may find that the key
                // is the application's after all.
                self.passing.took(seq, code, self.modifier_keys(), now);
                let held = self.held();
                let mods = Mods { auri: false, shift: held.shift, control: held.control, alt: held.alt, super_: held.super_ };
                if let Some(name) = crate::command_key(mods, self.keyboard.name(code)) {
                    out.events.push(InputEvent::CommandKey { name, cancels: false });
                }
                out.events.push(InputEvent::Command { id, repeat, at: now });
                Role::Command
            }
            Meaning::Typed(character) => {
                self.taps.other_key(0);
                // A letter typed into a list may turn out to be the application's.
                self.passing.took(seq, code, self.modifier_keys(), now);
                out.events.push(InputEvent::Typed { character, at: now });
                Role::Typed
            }
            // Kept, and nothing of Auri's: never said which key, only that it happened.
            _ => {
                tracing::debug!(mask = self.mask(), "a key kept for Auri runs nothing");
                Role::Other
            }
        }
    }

    /// The keys that are down and make a shortcut of another key (Shift,
    /// Control, Alt, Super), in a fixed order.
    fn modifier_keys(&self) -> Vec<u16> {
        let mut codes: Vec<u16> = self
            .down
            .iter()
            .filter(|(_, key)| matches!(key.kind, Some(Kind::Shift | Kind::Control | Kind::Alt | Kind::Super)))
            .map(|(code, _)| *code)
            .collect();
        codes.sort_unstable();
        codes
    }
}
