//! The decisions, key by key: sequences of keys in, verdicts and what is
//! reported out. No socket and no clock: time is counted by the tests.

use super::*;
use crate::helper::codes as c;
use crate::helper::XkbNames;

#[path = "passing_tests.rs"]
mod handing_on;
#[path = "alt_tests.rs"]
mod holding_alt_back;
#[path = "plain_tests.rs"]
mod plain_keys;
#[path = "repeat_tests.rs"]
mod repeating;
#[path = "sending_tests.rs"]
mod sending_keys;

/// The groups of plain keys the machine under test has, as the bits that
/// switch them: those the tests of the X11 backend have.
const MOVING: u32 = 1;
const TYPING: u32 = 1 << 1;
const PROMPT: u32 = 1 << 2;
/// The keypad of flat review: in force only while Num Lock is off.
const REVIEW: u32 = 1 << 3;
/// Opening and closing a combo box: the keys it binds are bound with Alt.
const OPEN: u32 = 1 << 4;
const FRONT: u32 = 1 << 5;
const FIRST_LETTER: u32 = 1 << 6;

/// The longest gap that counts as a double press, in milliseconds.
const DOUBLE: u64 = 400;

fn keymap(bindings: &[(&str, &str)]) -> Keymap {
    let mut keymap = Keymap::empty();
    for (key, command) in bindings {
        keymap.bind(Gesture::parse(key).unwrap(), *command);
    }
    keymap
}

fn groups() -> Vec<KeyLayer> {
    let group =
        |keys: &[(&str, &str)], characters: bool, exclusive: bool| KeyLayer { keymap: keymap(keys), characters, exclusive, ..KeyLayer::default() };
    vec![
        group(&[("h", "nav.heading.next"), ("shift+h", "nav.heading.previous"), ("down", "browse.next"), ("tab", "browse.tab-next")], false, false),
        // A second group that takes every key that types, and binds one of them.
        group(&[("escape", "modal.cancel"), ("x", "nav.check-box.next")], true, false),
        // A third that stands alone, as one of Auri's prompts does, and shares a key with the first.
        group(&[("down", "modal.next"), ("escape", "modal.cancel"), ("enter", "modal.accept"), ("shift+home", "modal.first")], true, true),
        // A fourth that is the keypad of flat review: its keys are Auri's only while Num Lock is off.
        KeyLayer {
            num_lock_off: true,
            ..group(&[("kp7", "review.previous-line"), ("kp5", "review.current-word"), ("kpminus", "review.toggle")], false, false)
        },
        // A fifth whose keys are bound with Alt.
        group(&[("alt+down", "focus.open-or-close"), ("alt+up", "focus.open-or-close")], false, false),
        // A sixth in front of the others, as the Resource Monitor's is.
        KeyLayer { front: true, ..group(&[("h", "resources.cpu"), ("escape", "resources.exit")], false, false) },
        // A seventh that takes the keys that type but for some, as in a list gone through by first letters.
        KeyLayer { but: crate::keymap::LEFT_TO_LISTS, ..group(&[], true, false) },
    ]
}

/// The chords the machine under test knows.
const CHORDS: &[(&str, &str)] = &[
    ("auri+t", "read.window-title"),
    ("auri+space", "mode.toggle"),
    ("auri+shift+up", "read.selection"),
    ("auri+control+alt+left", "table.read-row"),
    ("auri+super+t", "test.super"),
    ("auri+f2", "input.pass-next-key"),
    ("auri+kp7", "review.home"),
];

fn told(events: Vec<InputEvent>) -> Vec<String> {
    let one = |e: InputEvent| match e {
        InputEvent::CommandKey { .. } => unreachable!("left out below"),
        InputEvent::KeyPressed { cancels, class, .. } => format!("key {class:?} cancels={cancels}"),
        InputEvent::KeyReleased { .. } => "released".into(),
        InputEvent::Command { id, repeat, .. } => format!("command {id} x{repeat}"),
        InputEvent::Typed { character, .. } => format!("typed {character}"),
        InputEvent::TypedThrough { character, .. } => format!("typed through {character}"),
        InputEvent::CapsLock { on } => format!("capslock on={on}"),
        InputEvent::NumLock { on } => format!("numlock on={on}"),
        InputEvent::ScrollLock { on } => format!("scrolllock on={on}"),
        InputEvent::Unbound => "unbound".into(),
        InputEvent::Panic => "panic".into(),
        InputEvent::Lost(_) => "lost".into(),
        InputEvent::Modifier { held, .. } => format!("modifier held={held}"),
        InputEvent::RemoteKey { code, pressed, .. } => format!("remote key {code} pressed={pressed}"),
    };
    // A command key's name is told apart (see `named`).
    events.into_iter().filter(|e| !matches!(e, InputEvent::CommandKey { .. })).map(one).collect()
}

/// A keyboard under the user's hands, and the machine that answers it.
struct Keys {
    machine: Machine,
    seq: u32,
    now: Instant,
}

impl Keys {
    fn new(layout: &str, variant: &str, options: &str, auri: &[AuriKey]) -> Keys {
        let names =
            XkbNames { rules: "evdev".into(), model: "pc105".into(), layout: layout.into(), variant: variant.into(), options: options.into(), given: None };
        let keyboard = Keyboard::compile(&names).expect("the system describes the layout");
        let machine = Machine::new(auri.to_vec(), keymap(CHORDS), groups(), Duration::from_millis(DOUBLE), Arc::new(keyboard));
        Keys { machine, seq: 0, now: Instant::now() }
    }

    /// The American layout, with Insert as the Auri key.
    fn us() -> Keys {
        Keys::new("us", "", "", &[AuriKey::Insert])
    }

    /// Ten milliseconds pass between two keys.
    fn key(&mut self, code: u16, value: KeyValue) -> Decision {
        self.now += Duration::from_millis(10);
        self.seq += 1;
        self.machine.key(self.seq, code, value, value == KeyValue::Press, self.now)
    }

    /// A press: the verdict, and what is reported, in one line.
    fn press(&mut self, code: u16) -> String {
        let decision = self.key(code, KeyValue::Press);
        let verdict = if decision.keep { "kept" } else { "passed" };
        match told(decision.events).join(", ") {
            events if events.is_empty() => verdict.to_string(),
            events => format!("{verdict}: {events}"),
        }
    }

    /// What is reported of a release.
    fn release(&mut self, code: u16) -> String {
        told(self.key(code, KeyValue::Release).events).join(", ")
    }

    /// What is reported when the kernel repeats a key that is held down.
    fn repeat(&mut self, code: u16) -> String {
        told(self.key(code, KeyValue::Repeat).events).join(", ")
    }

    /// Time passes with the keys as they are: what the key that is held
    /// does again meanwhile, asked of the machine when it says it is due,
    /// as the key thread asks it.
    fn hold(&mut self, ms: u64) -> Vec<String> {
        let until = self.now + Duration::from_millis(ms);
        let mut events = Vec::new();
        while let Some(due) = self.machine.repeat_due().filter(|due| *due <= until) {
            self.now = self.now.max(due);
            events.extend(told(self.machine.repeat_now(self.now)));
        }
        self.now = until;
        events
    }

    /// Press and let go: what the press came to.
    fn tap(&mut self, code: u16) -> String {
        let pressed = self.press(code);
        self.release(code);
        pressed
    }

    /// The names of command keys a press reports (see `crate::command_key`).
    fn named(&mut self, code: u16) -> Vec<String> {
        let events = self.key(code, KeyValue::Press).events;
        events.into_iter().filter_map(|e| if let InputEvent::CommandKey { name, .. } = e { Some(name.to_string()) } else { None }).collect()
    }

    fn wait(&mut self, ms: u64) {
        self.now += Duration::from_millis(ms);
    }

    fn mask(&mut self, mask: u32) {
        self.machine.set_mask(mask);
    }

    fn locks(&mut self, num: bool, caps: bool) {
        self.machine.set_locks(num, caps, false, Instant::now());
    }

    /// The lights as the helper reads them now: what is said of them.
    fn lights(&mut self, num: bool, caps: bool, scroll: bool) -> String {
        self.now += Duration::from_millis(10);
        told(self.machine.set_locks(num, caps, scroll, self.now)).join(", ")
    }
}

#[test]
fn ordinary_keys_are_passed_on_and_reported_without_their_identity() {
    let mut k = Keys::us();
    // Every key that types is reported in the same words.
    for code in [c::A, c::Z, c::N1, c::SPACE, c::COMMA] {
        assert_eq!(k.press(code), "passed: key Typing cancels=true", "{code}");
        assert_eq!(k.release(code), "released");
    }
    // A modifier by itself silences nothing, but Control does; its release is not told.
    assert_eq!(k.press(c::LEFT_SHIFT), "passed: key Modifier cancels=false");
    assert_eq!(k.press(c::LEFT), "passed: key Move { unit: Character, select: true } cancels=true");
    assert_eq!(k.release(c::LEFT), "released");
    assert_eq!(k.press(c::TAB), "passed: key Focus cancels=true");
    assert_eq!(k.release(c::TAB), "released");
    assert_eq!(k.release(c::LEFT_SHIFT), "");
    assert_eq!(k.press(c::LEFT_CTRL), "passed: key Modifier cancels=true");
    assert_eq!(k.tap(c::A), "passed: key Shortcut cancels=true");
    assert_eq!(k.tap(c::LEFT), "passed: key Move { unit: Word, select: false } cancels=true");
    assert_eq!(k.release(c::LEFT_CTRL), "");
    assert_eq!(k.tap(c::ENTER), "passed: key Enter cancels=true");
    assert_eq!(k.tap(c::F2), "passed: key Other cancels=true");
    assert_eq!(k.tap(c::DELETE), "passed: key Delete cancels=true");
    assert_eq!(k.tap(c::CAPS_LOCK), "passed: capslock on=true, key Modifier cancels=false", "Caps Lock that is no Auri key locks as ever");
    // The keypad navigates without Num Lock and types with it.
    assert_eq!(k.tap(c::KP_4), "passed: key Move { unit: Character, select: false } cancels=true");
    k.locks(true, false);
    assert_eq!(k.tap(c::KP_4), "passed: key Typing cancels=true");
    // Only the release of the key reported last is told.
    k.press(c::A);
    k.press(c::Z);
    assert_eq!(k.release(c::A), "");
    assert_eq!(k.release(c::Z), "released");
    // The keyboard repeating a key that went to the application says nothing.
    k.press(c::A);
    assert_eq!(k.repeat(c::A), "");
    // A key the layout has no symbol for is still a key that was pressed.
    assert_eq!(k.tap(keys::MAX), "passed: key Other cancels=true");
}

#[test]
fn a_chord_with_the_auri_key_is_kept_and_runs_its_command() {
    let mut k = Keys::us();
    assert_eq!(k.press(c::INSERT), "kept: modifier held=true");
    assert_eq!(k.press(c::T), "kept: command read.window-title x1");
    // The keyboard repeating a chord key is no new key.
    assert_eq!(k.repeat(c::T), "");
    assert_eq!(k.repeat(c::INSERT), "");
    assert_eq!(k.release(c::T), "", "a chord is not a key that was pressed for anyone else");
    // Repetitions are counted; an unbound chord is kept and reported.
    assert_eq!(k.tap(c::T), "kept: command read.window-title x2");
    assert_eq!(k.tap(c::T), "kept: command read.window-title x3");
    assert_eq!(k.tap(c::Q), "kept: unbound");
    assert_eq!(k.tap(c::T), "kept: command read.window-title x1");
    k.wait(DOUBLE + 100);
    assert_eq!(k.tap(c::T), "kept: command read.window-title x1", "too late to be a second one");
    assert_eq!(k.release(c::INSERT), "modifier held=false");
    // Afterwards the letter is the application's again.
    assert_eq!(k.tap(c::T), "passed: key Typing cancels=true");
    // The locks make no difference.
    k.locks(true, true);
    k.wait(DOUBLE + 100);
    k.press(c::INSERT);
    assert_eq!(k.tap(c::T), "kept: command read.window-title x1");
    // A key of the keypad is one key whatever Num Lock is.
    assert_eq!(k.tap(c::KP_7), "kept: command review.home x1");
    k.locks(false, false);
    k.wait(DOUBLE + 100);
    assert_eq!(k.tap(c::KP_7), "kept: command review.home x1");
    assert_eq!(k.release(c::INSERT), "modifier held=false");
    // A key the layout has no symbol for names no chord, and is Auri's all the same.
    k.wait(DOUBLE + 100);
    k.press(c::INSERT);
    assert_eq!(k.tap(keys::MAX), "kept");
}

#[test]
fn the_modifiers_held_with_a_chord_are_part_of_it() {
    let mut k = Keys::us();
    k.press(c::INSERT);
    // Shift and Control go on to the application: they do nothing alone,
    // and must be down for it when a key that follows is passed on.
    assert_eq!(k.press(c::LEFT_SHIFT), "passed");
    assert_eq!(k.tap(c::UP), "kept: command read.selection x1");
    assert_eq!(k.tap(c::T), "kept: unbound", "auri+shift+t is another chord than auri+t");
    assert_eq!(k.release(c::LEFT_SHIFT), "");
    // The same key with another modifier is another chord, not a repetition.
    assert_eq!(k.tap(c::T), "kept: command read.window-title x1");
    // Alt and Super are kept: alone they open menus and overviews.
    assert_eq!(k.press(c::RIGHT_CTRL), "passed");
    assert_eq!(k.press(c::LEFT_ALT), "kept");
    assert_eq!(k.tap(c::LEFT), "kept: command table.read-row x1");
    assert_eq!(k.release(c::LEFT_ALT), "");
    assert_eq!(k.release(c::RIGHT_CTRL), "");
    assert_eq!(k.press(c::LEFT_META), "kept");
    assert_eq!(k.tap(c::T), "kept: command test.super x1");
    k.release(c::LEFT_META);
    // On the American layout the right Alt is an Alt; where it is the
    // level-3 modifier it is passed on, and names no chord of its own.
    assert_eq!(k.tap(c::RIGHT_ALT), "kept");
    // A key that locks does its work, as it does under an X server.
    assert_eq!(k.tap(c::NUM_LOCK), "passed");
    assert_eq!(k.tap(c::CAPS_LOCK), "passed");
    assert_eq!(k.release(c::INSERT), "modifier held=false");

    let mut k = Keys::new("tr", "", "", &[AuriKey::Insert, AuriKey::KeypadInsert]);
    k.press(c::INSERT);
    assert_eq!(k.press(c::RIGHT_ALT), "passed");
    assert_eq!(k.tap(c::T), "kept: command read.window-title x1", "AltGr is no part of a chord's name");
    k.release(c::RIGHT_ALT);
    // The other Auri key is Auri's as the first is, and ends nothing when it goes up.
    assert_eq!(k.press(c::KP_0), "kept");
    assert_eq!(k.release(c::KP_0), "");
    k.wait(DOUBLE + 100);
    assert_eq!(k.tap(c::T), "kept: command read.window-title x1");
    assert_eq!(k.release(c::INSERT), "modifier held=false");
}

#[test]
fn a_quick_second_press_of_the_auri_key_goes_to_the_application() {
    let mut k = Keys::us();
    assert_eq!(k.press(c::INSERT), "kept: modifier held=true");
    assert_eq!(k.release(c::INSERT), "modifier held=false");
    assert_eq!(k.press(c::INSERT), "passed: modifier held=false, key Other cancels=true");
    assert_eq!(k.release(c::INSERT), "", "as the X11 backend tells it: no release of a key that was the modifier's");
    // A third press starts over.
    assert_eq!(k.tap(c::INSERT), "kept: modifier held=true");
    // A slow second press is no double press.
    k.wait(DOUBLE + 100);
    assert_eq!(k.tap(c::INSERT), "kept: modifier held=true");
    k.wait(DOUBLE + 100);
    // A key typed in between is the end of it, and so is a chord.
    k.tap(c::INSERT);
    k.tap(c::A);
    assert_eq!(k.tap(c::INSERT), "kept: modifier held=true");
    k.wait(DOUBLE + 100);
    k.press(c::INSERT);
    k.tap(c::T);
    k.release(c::INSERT);
    assert_eq!(k.tap(c::INSERT), "kept: modifier held=true");
    // The gap that counts can be changed while Auri runs.
    k.machine.set_window(Duration::from_millis(2 * DOUBLE));
    k.wait(2 * DOUBLE + 100);
    k.tap(c::INSERT);
    k.wait(DOUBLE + 100);
    assert_eq!(k.tap(c::INSERT), "passed: modifier held=false, key Other cancels=true");
}

#[test]
fn caps_lock_as_the_auri_key_locks_only_when_it_is_pressed_twice() {
    let mut k = Keys::new("us", "", "", &[AuriKey::CapsLock, AuriKey::Insert]);
    // One press is kept: it never reaches the desktop, and the lock stays as it is.
    assert_eq!(k.press(c::CAPS_LOCK), "kept: modifier held=true");
    assert_eq!(k.tap(c::T), "kept: command read.window-title x1");
    assert_eq!(k.release(c::CAPS_LOCK), "modifier held=false");
    k.wait(DOUBLE + 100);
    // Two quick presses: the second goes on, switches the lock there, and Auri is told what it will be.
    assert_eq!(k.tap(c::CAPS_LOCK), "kept: modifier held=true");
    assert_eq!(k.press(c::CAPS_LOCK), "passed: capslock on=true");
    assert_eq!(k.release(c::CAPS_LOCK), "");
    // The helper says that the light is on; twice again switches it off.
    k.locks(false, true);
    k.wait(DOUBLE + 100);
    k.tap(c::CAPS_LOCK);
    assert_eq!(k.tap(c::CAPS_LOCK), "passed: capslock on=false");
    // Where the layout makes another key of it, it locks nothing: it is told as the other Auri keys are.
    let mut k = Keys::new("us", "", "caps:escape", &[AuriKey::CapsLock]);
    k.tap(c::CAPS_LOCK);
    assert_eq!(k.tap(c::CAPS_LOCK), "passed: modifier held=false, key Other cancels=true");
}

#[test]
fn the_keypad_insert_types_a_digit_while_num_lock_is_on() {
    let mut k = Keys::new("us", "", "", &[AuriKey::Insert, AuriKey::KeypadInsert]);
    // Num Lock off: the Auri modifier.
    assert_eq!(k.press(c::KP_0), "kept: modifier held=true");
    assert_eq!(k.tap(c::T), "kept: command read.window-title x1");
    assert_eq!(k.release(c::KP_0), "modifier held=false");
    k.wait(DOUBLE + 100);
    // Num Lock on: a digit, which is the application's while no group holds the keys that type.
    k.locks(true, false);
    assert_eq!(k.press(c::KP_0), "passed: key Typing cancels=true");
    assert_eq!(k.tap(c::T), "passed: key Typing cancels=true", "nothing is held: the letter is no chord");
    assert_eq!(k.release(c::KP_0), "");
    assert_eq!(k.tap(c::KP_0), "passed: key Typing cancels=true", "and two of them are no double press");
    // While a group holds the keys that type, the digit is for Auri as theirs are.
    k.mask(TYPING);
    assert_eq!(k.press(c::KP_0), "kept: typed 0");
    assert_eq!(k.hold(500 + 33), ["typed 0", "typed 0"], "held down, it types again as any key that types does");
    assert_eq!(k.release(c::KP_0), "");
    k.mask(PROMPT);
    assert_eq!(k.tap(c::KP_0), "kept: typed 0");
    assert_eq!(k.tap(c::KP_1), "kept: typed 1");
    // With Control it is a shortcut of the application.
    k.press(c::LEFT_CTRL);
    assert_eq!(k.tap(c::KP_0), "passed: key Shortcut cancels=true");
    k.release(c::LEFT_CTRL);
    // The other Auri key is the modifier all the while.
    assert_eq!(k.tap(c::INSERT), "kept: modifier held=true");
}

#[test]
fn when_the_helper_lets_go_every_key_is_up() {
    let mut k = Keys::us();
    k.press(c::INSERT);
    k.press(c::T);
    assert_eq!(told(k.machine.all_up(k.now)), ["modifier held=false"]);
    // Nothing is held any more: the next key is a plain key, and the Auri key a first press.
    assert_eq!(k.tap(c::T), "passed: key Typing cancels=true");
    assert_eq!(k.release(c::INSERT), "", "a release that comes late ends nothing");
    assert_eq!(k.tap(c::INSERT), "kept: modifier held=true");
    // A key that was reported is let go of, for whoever follows it.
    k.wait(DOUBLE + 100);
    k.press(c::LEFT_SHIFT);
    k.press(c::A);
    assert_eq!(told(k.machine.all_up(k.now)), ["released"]);
    assert_eq!(k.tap(c::A), "passed: key Typing cancels=true", "Shift is up with everything else");
    assert_eq!(told(k.machine.all_up(k.now)), Vec::<String>::new());
}

#[test]
fn a_modifier_auri_kept_goes_down_for_the_application_with_the_key_it_is_held_with() {
    let mut k = Keys::us();
    k.press(c::INSERT);
    assert_eq!(k.press(c::LEFT_ALT), "kept");
    assert_eq!(k.press(c::LEFT_SHIFT), "passed");
    k.release(c::INSERT);
    // Alt is still held, and the application does not know: it is told before the key.
    let tab = k.key(c::TAB, KeyValue::Press);
    assert_eq!((tab.keep, tab.emit.as_slice()), (false, &[(c::LEFT_ALT, true)][..]), "Shift is down for it already");
    assert_eq!(told(tab.events), ["key Shortcut cancels=true"]);
    // Once only, and let go of for it when the user lets go.
    assert_eq!(k.key(c::Q, KeyValue::Press).emit, []);
    assert_eq!(k.key(c::LEFT_ALT, KeyValue::Release).emit, [(c::LEFT_ALT, false)]);
    assert_eq!(k.key(c::LEFT_SHIFT, KeyValue::Release).emit, []);
    // A modifier that goes up before any key follows is typed for no one.
    k.wait(DOUBLE + 100);
    k.press(c::INSERT);
    k.press(c::LEFT_ALT);
    k.release(c::INSERT);
    assert_eq!(k.key(c::LEFT_ALT, KeyValue::Release).emit, []);
    assert_eq!(k.key(c::TAB, KeyValue::Press).emit, []);
}

#[test]
fn a_press_the_helper_does_not_ask_about_is_the_application_s() {
    let mut k = Keys::us();
    k.mask(MOVING);
    // Whatever Auri would have made of it: an Auri key, a key of a group.
    for (code, class) in [(c::INSERT, "Other"), (c::H, "Typing")] {
        let unasked = k.machine.key(900, code, KeyValue::Press, false, k.now);
        assert_eq!((unasked.keep, told(unasked.events)), (false, vec![format!("key {class} cancels=true")]));
        assert_eq!(k.release(code), "released");
    }
    assert_eq!(k.tap(c::H), "kept: command nav.heading.next x1");
}

#[test]
fn the_keys_of_the_commands_change_while_the_machine_runs() {
    let mut k = Keys::us();
    k.press(c::INSERT);
    assert_eq!(k.tap(c::T), "kept: command read.window-title x1");
    k.machine.set_keymap(keymap(&[("auri+q", "auri.quit")]));
    assert_eq!(k.tap(c::T), "kept: unbound");
    assert_eq!(k.tap(c::Q), "kept: command auri.quit x1");
    k.release(c::INSERT);
    // The layout changes too: the key that was q is another letter's.
    k.machine.set_keyboard(Arc::new(Keyboard::compile(&XkbNames { layout: "tr".into(), variant: "f".into(), ..XkbNames::default() }).unwrap()));
    k.wait(DOUBLE + 100);
    k.press(c::INSERT);
    assert_eq!(k.tap(c::Q), "kept: unbound", "f is where q was");
    assert_eq!(k.tap(c::LEFT_BRACE), "kept: command auri.quit x1", "and q is the key right of p");
}

#[test]
fn caps_lock_as_the_auri_key_ends_a_row_of_quick_presses() {
    let mut k = Keys::new("us", "", "", &[AuriKey::CapsLock]);
    k.mask(MOVING);
    assert_eq!(k.tap(c::H), "kept: command nav.heading.next x1");
    assert_eq!(k.tap(c::H), "kept: command nav.heading.next x2");
    k.wait(DOUBLE + 100);
    assert_eq!(k.tap(c::H), "kept: command nav.heading.next x1");
    // The Auri key between two presses: no double press, as with any other key.
    k.tap(c::CAPS_LOCK);
    assert_eq!(k.tap(c::H), "kept: command nav.heading.next x1");
}

#[test]
fn command_keys_are_named_before_they_are_reported_and_keys_that_type_are_not() {
    let mut k = Keys::us();
    let none: Vec<String> = Vec::new();
    for code in [c::A, c::SPACE, c::LEFT_SHIFT] {
        assert_eq!(k.named(code), none, "{code}");
        k.release(code);
    }
    assert_eq!(k.named(c::DOWN), ["down"]);
    k.release(c::DOWN);
    // A key that types is a command key with Control, not with Shift.
    k.press(c::LEFT_SHIFT);
    assert_eq!((k.named(c::A), k.named(c::TAB)), (none.clone(), vec!["shift+tab".to_string()]));
    k.release(c::TAB);
    k.release(c::A);
    k.release(c::LEFT_SHIFT);
    k.press(c::LEFT_CTRL);
    assert_eq!(k.named(c::A), ["control+a"]);
    k.release(c::A);
    k.release(c::LEFT_CTRL);
    // The name comes first, with what silences speech, and the key's own report after it.
    let events = k.key(c::DOWN, KeyValue::Press).events;
    assert!(matches!(events.as_slice(), [InputEvent::CommandKey { cancels: true, .. }, InputEvent::KeyPressed { cancels: true, .. }]), "{events:?}");
    k.release(c::DOWN);
    // An Auri chord, bound or not.
    k.press(c::INSERT);
    assert_eq!(k.named(c::T), ["auri+t"]);
    k.release(c::T);
    assert_eq!(k.named(c::G), ["auri+g"]);
    k.release(c::G);
    k.release(c::INSERT);
    // A key Auri takes for itself in browse mode: named before its command.
    k.mask(MOVING);
    let events = k.key(c::DOWN, KeyValue::Press).events;
    assert!(matches!(events.as_slice(), [InputEvent::CommandKey { cancels: false, .. }, InputEvent::Command { .. }]), "{events:?}");
}

#[test]
fn a_lock_is_said_when_its_key_goes_down_and_not_again_when_its_light_changes() {
    let mut k = Keys::us();
    // The lights as they are when the helper starts: nobody pressed anything.
    assert_eq!(k.lights(true, false, false), "");
    assert_eq!(k.press(c::CAPS_LOCK), "passed: capslock on=true, key Modifier cancels=false");
    assert_eq!(k.lights(true, true, false), "", "its light says nothing new");
    k.release(c::CAPS_LOCK);
    assert_eq!(k.press(c::NUM_LOCK), "passed: numlock on=false, key Modifier cancels=false");
    // The desktop puts a light out when the key is let go of.
    k.wait(300);
    k.release(c::NUM_LOCK);
    assert_eq!(k.lights(false, true, false), "");
    // Two quick presses, and the lights of both after them.
    assert_eq!(k.tap(c::CAPS_LOCK), "passed: capslock on=false, key Modifier cancels=false");
    assert_eq!(k.tap(c::CAPS_LOCK), "passed: capslock on=true, key Modifier cancels=false");
    assert_eq!(k.lights(false, false, false), "");
    assert_eq!(k.lights(false, true, false), "");
    assert_eq!(k.tap(c::CAPS_LOCK), "passed: capslock on=false, key Modifier cancels=false");
}

#[test]
fn a_lock_whose_key_may_do_something_else_is_said_when_its_light_changes() {
    let mut k = Keys::us();
    // Scroll Lock switches nothing on most desktops.
    assert_eq!(k.tap(auri_inputd_proto::keys::SCROLL_LOCK), "passed: key Modifier cancels=false");
    assert_eq!(k.lights(false, false, true), "scrolllock on=true");
    // Shift with Num Lock moves the pointer with some keyboards.
    k.press(c::LEFT_SHIFT);
    assert_eq!(k.tap(c::NUM_LOCK), "passed: key Modifier cancels=false");
    k.release(c::LEFT_SHIFT);
    assert_eq!(k.lights(true, false, true), "numlock on=true");
    // Lights that change with no key of theirs pressed, or long after one: another program's doing.
    assert_eq!(k.lights(true, true, true), "");
    k.tap(auri_inputd_proto::keys::SCROLL_LOCK);
    k.wait(1500);
    assert_eq!(k.lights(true, true, false), "");
    // And the next press goes by what they show.
    assert_eq!(k.tap(c::CAPS_LOCK), "passed: capslock on=false, key Modifier cancels=false");
}

#[test]
fn a_keyboard_without_lights_has_its_locks_said_by_what_was_said_before() {
    let mut k = Keys::us();
    for on in [true, false, true] {
        assert_eq!(k.tap(c::CAPS_LOCK), format!("passed: capslock on={on}, key Modifier cancels=false"));
        k.wait(5000);
    }
}
