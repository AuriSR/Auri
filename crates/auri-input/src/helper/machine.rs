//! The decisions of the key helper backend: every key the helper reports,
//! answered at once from what is known already.
//!
//! Nothing here waits, asks anyone or reads a clock: a key and its time go
//! in, the verdict and what to report come out. The rules, in the order
//! they are asked for a press:
//!
//! 0. while the keys go to another computer, every key is kept for it (see `sending`);
//! 1. while a shortcut is asked for, every key is Auri's and runs nothing;
//! 2. while the next key is the application's, every key is passed on;
//! 3. an Auri key, while none is held, is held as the modifier, or passed
//!    on when it is pressed twice;
//! 4. while an Auri key is held, a key is a chord;
//! 5. any other key is a plain key (see `plain`).

#[path = "capture.rs"]
mod capture;
#[path = "machine_locks.rs"]
mod locks;
#[path = "plain.rs"]
mod plain;
#[path = "repeat.rs"]
mod repeat;
#[path = "sending.rs"]
mod sending;

use super::keyboard::{Keyboard, Kind, Level};
use super::passing::{self, Passing};
use crate::gesture::keysym;
use crate::modifier::{Modifier, Press};
use crate::taps::Taps;
use crate::{classify_key, keypad_equivalent, AuriKey, Gesture, InputEvent, KeyClass, KeyLayer, Keymap, Mods};
use auri_inputd_proto::{keys, KeyValue};
pub(super) use capture::Capturing;
pub(super) use plain::Meaning;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What came of a key.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Decision {
    /// The answer to a press: the key is Auri's, and does not reach the application.
    pub(super) keep: bool,
    /// Keys to have typed on the helper's virtual keyboard before the answer is given.
    pub(super) emit: Vec<(u16, bool)>,
    /// What to report, in this order.
    pub(super) events: Vec<InputEvent>,
}

/// What the press of a key that is down was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    /// The Auri modifier, held.
    Auri,
    /// A plain key that ran a command.
    Command,
    /// A key that typed a character for Auri.
    Typed,
    /// An Alt that is held back from the application, and no key was
    /// pressed since: let go of now, it was a tap of its own (see `plain`).
    HeldBack,
    /// A key that went to another computer (Remote Access).
    Sent,
    Other,
}

/// A key that is down.
#[derive(Clone, Copy, Debug)]
struct Down {
    /// The number of its press in the helper's count.
    seq: u32,
    role: Role,
    /// The modifier it is, in the layout it was pressed in.
    kind: Option<Kind>,
    /// It is down for the application too: its press was passed on, or
    /// typed for it since.
    for_application: bool,
    /// Auri had it typed for the application, and has it let go of.
    put_down: bool,
}

/// The modifiers that are held, by the keys that are down.
#[derive(Clone, Copy, Debug, Default)]
struct Held {
    shift: bool,
    control: bool,
    alt: bool,
    super_: bool,
    level3: bool,
}

pub(super) struct Machine {
    keyboard: Arc<Keyboard>,
    auri_keys: Vec<AuriKey>,
    keymap: Keymap,
    /// The groups of plain keys, in the order of the bits that switch them.
    groups: Vec<KeyLayer>,
    /// The groups asked for (a bit each).
    requested: u32,
    /// The longest gap that counts as a double press or a repetition.
    window: Duration,
    modifier: Modifier,
    /// Quick presses in a row of a plain key that is a command.
    taps: Taps,
    num_lock: bool,
    caps_lock: bool,
    /// What else is kept of the locks, to say one the user switched.
    locks: locks::Locks,
    /// Every key that is down, by its code.
    down: HashMap<u16, Down>,
    /// The Auri key being held.
    held: Option<u16>,
    /// The key whose press was last reported, until it is released.
    last_reported: Option<u16>,
    capture: Capturing,
    passing: Passing,
    /// The kept key that is held down and does again what it did.
    repeating: repeat::Repeating,
    /// Every key goes to another computer (Remote Access).
    sending: bool,
    /// The character a key types for the application is reported too: asked for, and off until then.
    typed_characters: bool,
}

impl Machine {
    /// A machine that holds nothing yet: no key is down, no group is on.
    pub(super) fn new(auri_keys: Vec<AuriKey>, keymap: Keymap, groups: Vec<KeyLayer>, window: Duration, keyboard: Arc<Keyboard>) -> Machine {
        Machine {
            keyboard,
            auri_keys,
            keymap,
            groups,
            requested: 0,
            window,
            modifier: Modifier::new(window),
            taps: Taps::new(window),
            num_lock: false,
            caps_lock: false,
            locks: locks::Locks::default(),
            down: HashMap::new(),
            held: None,
            last_reported: None,
            capture: Capturing::default(),
            passing: Passing::default(),
            repeating: repeat::Repeating::default(),
            sending: false,
            typed_characters: false,
        }
    }

    /// The layout in use changed. The keys that are down stay what they were.
    pub(super) fn set_keyboard(&mut self, keyboard: Arc<Keyboard>) {
        self.keyboard = keyboard;
    }

    pub(super) fn set_keymap(&mut self, keymap: Keymap) {
        self.keymap = keymap;
    }

    /// Other bindings for the groups: the same groups, in the same order.
    pub(super) fn set_groups(&mut self, groups: Vec<KeyLayer>) {
        self.groups = groups;
    }

    /// Report the character a key types for the application, or stop.
    pub(super) fn set_typed_characters(&mut self, on: bool) {
        self.typed_characters = on;
    }

    /// The groups whose bit is set are asked for, the others are not.
    pub(super) fn set_mask(&mut self, mask: u32) {
        self.requested = mask;
    }

    pub(super) fn set_window(&mut self, window: Duration) {
        self.window = window;
        self.modifier.set_window(window);
        self.taps.set_window(window);
    }

    /// The next key the user presses goes to the application.
    pub(super) fn pass_next(&mut self) {
        self.passing.arm_next();
    }

    /// The plain key that ran the command reported at `at` goes on to the
    /// application: the key events that type it, once. `None` when no key
    /// ran a command at that time, or the application has it already.
    pub(super) fn pass_taken(&mut self, at: Instant, now: Instant) -> Option<Vec<(u16, bool)>> {
        let key = self.passing.ask(at, now)?;
        // A modifier it was pressed with that is still held, and that Auri
        // keeps from the application, goes down for it now and stays down
        // until the user lets go of it.
        let mut events = Vec::new();
        for code in &key.modifiers {
            if let Some(held) = self.down.get_mut(code).filter(|k| !k.for_application) {
                (held.for_application, held.put_down, held.role) = (true, true, Role::Other);
                events.push((*code, true));
            }
        }
        events.extend(passing::events(&key, |code| self.down.get(&code).is_some_and(|k| k.for_application)));
        Some(events)
    }

    /// The helper passed this press on by itself: Auri's answer came too
    /// late. Whatever Auri made of the key, the application has it: it is
    /// not typed for it again, and its repeating is the desktop's. An Auri
    /// key stays held all the same, so that what is pressed with it does
    /// not reach the application as well.
    pub(super) fn expired(&mut self, seq: u32) {
        self.passing.reached_the_application(seq);
        if let Some((code, key)) = self.down.iter_mut().find(|(_, k)| k.seq == seq) {
            (key.for_application, key.role) = (true, Role::Other);
            self.repeating.released(*code);
        }
    }

    /// The helper holds no keyboard any more, and every key is up. What to
    /// report of it: the end of a hold, and of the key reported last.
    pub(super) fn all_up(&mut self, now: Instant) -> Vec<InputEvent> {
        let mut events = Vec::new();
        if self.held.take().is_some() {
            events.push(InputEvent::Modifier { held: false, at: now });
        }
        if self.last_reported.take().is_some() {
            events.push(InputEvent::KeyReleased { at: now });
        }
        self.modifier.reset();
        self.taps = Taps::new(self.window);
        self.down.clear();
        self.passing.all_up();
        self.repeating.stop();
        // Whoever asked for a shortcut finds that none comes.
        self.capture.end(None);
        self.capture.auri_up();
        events
    }

    /// A key changed on a keyboard the helper holds. `asks` says that the
    /// helper waits for the verdict of this press.
    pub(super) fn key(&mut self, seq: u32, code: u16, value: KeyValue, asks: bool, now: Instant) -> Decision {
        match value {
            KeyValue::Press => self.press(seq, code, asks, now),
            // The kernel's repeating is not Auri's (see `repeat`): a key
            // that was passed on is repeated by the desktop, one that Auri
            // keeps by Auri's own clock.
            KeyValue::Repeat => self.send_repeat(code, now),
            KeyValue::Release => self.release(code, now),
        }
    }

    /// The Auri key this key is, if it is one of those in use.
    fn auri_key(&self, code: u16) -> Option<AuriKey> {
        let key = match code {
            keys::INSERT => AuriKey::Insert,
            keys::KP_0 => AuriKey::KeypadInsert,
            keys::CAPS_LOCK => AuriKey::CapsLock,
            _ => return None,
        };
        self.auri_keys.contains(&key).then_some(key)
    }

    fn held(&self) -> Held {
        let mut held = Held::default();
        for key in self.down.values() {
            match key.kind {
                Some(Kind::Shift) => held.shift = true,
                Some(Kind::Control) => held.control = true,
                Some(Kind::Alt) => held.alt = true,
                Some(Kind::Super) => held.super_ = true,
                Some(Kind::Level3) => held.level3 = true,
                Some(Kind::Lock) | None => {}
            }
        }
        held
    }

    /// What chooses among the symbols of a key right now.
    fn level(&self) -> Level {
        let held = self.held();
        Level { shift: held.shift, level3: held.level3, caps: self.caps_lock, num: self.num_lock }
    }

    fn press(&mut self, seq: u32, code: u16, asks: bool, now: Instant) -> Decision {
        let kind = self.keyboard.kind(code);
        let auri = self.auri_key(code);
        let mut out = Decision::default();
        let mut role = Role::Other;
        // Only the key pressed last repeats; and an Alt that is held back
        // is no tap of its own once another key was pressed with it.
        self.repeating.stop();
        for held in self.down.values_mut().filter(|k| k.role == Role::HeldBack) {
            held.role = Role::Other;
        }
        if asks && self.sending {
            // Rule 0.
            role = self.send_press(code, now, &mut out);
        } else if asks && self.capture.asked() {
            // Rule 1. Kept whatever it is, the Auri key and the modifiers too.
            self.capture_press(code, auri);
            out.keep = true;
        } else {
            // Any other key ends a row of quick presses of a plain key: the
            // Auri key (Caps Lock too) and its chords too. Not another
            // modifier: Shift pressed again with the key is part of the
            // same press.
            if !keysym::is_modifier(self.keyboard.name(code)) || auri.is_some() {
                self.taps.other_key(code);
            }
            let next = self.passing.next_armed();
            self.passing.next_key(code, true);
            role = match (auri, self.held) {
                // A press the helper does not ask about is passed on
                // already, whatever Auri would have made of it.
                _ if !asks => self.passed(code, now, &mut out),
                // Rule 2. An Auri key is passed on as its second press is.
                (Some(key), None) if next && !self.types_a_digit(key) => self.passed_through(code, key, now, &mut out),
                _ if next => self.passed(code, now, &mut out),
                // Rule 3.
                (Some(key), None) => self.auri_press(code, key, now, &mut out),
                // Rule 4.
                (_, Some(_)) => self.chord(code, auri.is_some(), kind, now, &mut out),
                // Rule 5.
                (None, None) => self.plain(seq, code, kind, now, &mut out),
            };
        }
        if matches!(role, Role::Command | Role::Typed) {
            self.repeating.start(code, now);
        }
        self.down.insert(code, Down { seq, role, kind, for_application: !out.keep, put_down: false });
        out
    }

    /// The keypad's Insert with Num Lock on: it types a digit, and is no Auri key.
    fn types_a_digit(&self, key: AuriKey) -> bool {
        key == AuriKey::KeypadInsert && self.num_lock
    }

    /// An Auri key was pressed while none is held.
    fn auri_press(&mut self, code: u16, key: AuriKey, now: Instant, out: &mut Decision) -> Role {
        if self.types_a_digit(key) {
            // While a group holds the keys that type, the digit is for Auri
            // as theirs are; otherwise it is the application's, like the
            // digit of any other key of the keypad.
            let held = self.held();
            let typed = self.keyboard.character(code, self.level()).filter(|_| !(held.control || held.alt || held.super_));
            return match typed.filter(|c| crate::groups::takes(&self.groups, self.mask(), Some(*c))) {
                Some(character) => {
                    self.modifier.other_key();
                    out.keep = true;
                    out.events.push(InputEvent::Typed { character, at: now });
                    Role::Typed
                }
                None => self.passed(code, now, out),
            };
        }
        match self.modifier.press(now) {
            Press::Hold => {
                self.held = Some(code);
                out.keep = true;
                out.events.push(InputEvent::Modifier { held: true, at: now });
                Role::Auri
            }
            Press::PassThrough => self.passed_through(code, key, now, out),
        }
    }

    /// An Auri key goes to the application as if Auri were not there: its
    /// second press in quick succession, or the next key when that is the
    /// application's.
    fn passed_through(&mut self, code: u16, key: AuriKey, now: Instant, out: &mut Decision) -> Role {
        if key == AuriKey::CapsLock && self.keyboard.kind(code) == Some(Kind::Lock) {
            // This press is what switches the lock, in the desktop: a press
            // Auri kept never got there. Auri is told what the lock will
            // be, so that it can say it.
            out.events.extend(self.lock_pressed(keysym::CAPS_LOCK, true, now));
        } else {
            out.events.push(InputEvent::Modifier { held: false, at: now });
            out.events.push(InputEvent::KeyPressed { cancels: true, class: KeyClass::Other, at: now });
        }
        Role::Other
    }

    /// A key was pressed while an Auri key is held.
    fn chord(&mut self, code: u16, auri: bool, kind: Option<Kind>, now: Instant, out: &mut Decision) -> Role {
        let name = self.keyboard.name(code);
        match kind {
            // Another Auri key is Auri's as the first one is, whatever else it is.
            _ if auri => out.keep = true,
            // Passed on: they must be down for the application when a key
            // that follows is passed on to it, and do nothing by themselves.
            // A key that locks does its work as it does under an X server.
            Some(Kind::Shift | Kind::Control | Kind::Level3 | Kind::Lock) => {}
            // Alone they open menus and overviews: Auri's, as the chord is.
            Some(Kind::Alt | Kind::Super) => out.keep = true,
            // A key the layout has no symbol for names no chord.
            None if name == 0 => out.keep = true,
            None => {
                let held = self.held();
                let mods = Mods { auri: true, shift: held.shift, control: held.control, alt: held.alt, super_: held.super_ };
                let gesture = Gesture::new(mods, name);
                let with = u8::from(mods.shift) | u8::from(mods.control) << 1 | u8::from(mods.alt) << 2 | u8::from(mods.super_) << 3;
                let repeat = self.modifier.chord(gesture.key, with, now);
                out.keep = true;
                if let Some(name) = crate::command_key(mods, name) {
                    out.events.push(InputEvent::CommandKey { name, cancels: false });
                }
                out.events.push(match self.keymap.command(&gesture) {
                    Some(id) => InputEvent::Command { id: id.to_string(), repeat, at: now },
                    None => InputEvent::Unbound,
                });
            }
        }
        Role::Other
    }

    /// A key goes to the application: that one was pressed is reported, and
    /// what kind of key, never which.
    fn passed(&mut self, code: u16, now: Instant, out: &mut Decision) -> Role {
        // Whatever comes next is not the second half of a double press.
        self.modifier.other_key();
        let name = self.keyboard.name(code);
        let held = self.held();
        let alone = !(held.shift || held.control || held.alt || held.super_ || held.level3);
        out.events.extend(self.lock_pressed(name, alone, now));
        let cancels = !keysym::is_modifier(name) || matches!(name, keysym::CONTROL_L | keysym::CONTROL_R);
        // The class says what kind of key it was; for typing keys, nothing more.
        let class = classify_key(keypad_equivalent(name, self.num_lock), held.control, held.alt || held.super_, held.shift);
        if class != KeyClass::Modifier {
            self.last_reported = Some(code);
        }
        out.emit = self.put_down();
        let mods = Mods { auri: false, shift: held.shift, control: held.control, alt: held.alt, super_: held.super_ };
        if let Some(name) = crate::command_key(mods, name) {
            out.events.push(InputEvent::CommandKey { name, cancels });
        }
        out.events.push(InputEvent::KeyPressed { cancels, class, at: now });
        // The character it types, while such characters are asked for; a dead key types none.
        let typed = (self.typed_characters && class == KeyClass::Typing).then(|| self.keyboard.character(code, self.level())).flatten();
        if let Some(character) = typed.filter(|c| !c.is_control()) {
            out.events.push(InputEvent::TypedThrough { character, at: now });
        }
        Role::Other
    }

    /// The modifiers Auri kept that are still down (pressed while an Auri
    /// key was held or a shortcut was asked for, or an Alt held back for
    /// the keys of a group): the key that is passed on now was pressed
    /// with them, so they go down for the application before it, and up
    /// for it when the user lets go of them. An X server does the same by
    /// itself: a modifier is held there whoever received its press.
    fn put_down(&mut self) -> Vec<(u16, bool)> {
        let mut codes = Vec::new();
        for (code, key) in &mut self.down {
            if !key.for_application && matches!(key.kind, Some(Kind::Shift | Kind::Control | Kind::Alt | Kind::Super | Kind::Level3)) {
                (key.for_application, key.put_down) = (true, true);
                codes.push(*code);
            }
        }
        codes.sort_unstable();
        codes.into_iter().map(|code| (code, true)).collect()
    }

    fn release(&mut self, code: u16, now: Instant) -> Decision {
        let mut out = Decision::default();
        let key = self.down.remove(&code);
        self.repeating.released(code);
        self.passing.next_key(code, false);
        if self.held == Some(code) {
            self.held = None;
            self.modifier.release(now);
            out.events.push(InputEvent::Modifier { held: false, at: now });
        }
        if self.auri_key(code).is_some() {
            self.capture.auri_up();
        }
        self.taps.released(code);
        self.passing.released(code);
        if self.last_reported.take_if(|c| *c == code).is_some() {
            out.events.push(InputEvent::KeyReleased { at: now });
        }
        match key {
            // The helper lets go of a key as it took its press. One Auri
            // kept and had typed for the application since is let go of
            // the same way.
            Some(key) if key.put_down => out.emit.push((code, false)),
            // An Alt that was held back, and no key came with it: the user
            // tapped it, for what it does by itself in the application.
            Some(key) if key.role == Role::HeldBack => out.emit.extend([(code, true), (code, false)]),
            Some(key) if key.role == Role::Sent => self.send_release(code, now, &mut out),
            _ => {}
        }
        out
    }
}

#[cfg(test)]
#[path = "machine_tests.rs"]
mod tests;
