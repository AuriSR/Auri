//! The keys, over the wire: every press answered, the keys typed for the
//! application through the helper, the shortcut that is asked for, and the
//! layout that says what a key types.

use crate::support::*;
use auri_input::helper::XkbNames;
use auri_input::x11::Captured;
use auri_input::{Gesture, InputEvent, Keymap};
use auri_inputd_proto::HelperMessage;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

/// The time of the command reported next, with what is reported before it.
fn command(rx: &Receiver<InputEvent>) -> Instant {
    loop {
        if let InputEvent::Command { at, .. } = next(rx) {
            return at;
        }
    }
}

#[test]
fn every_press_is_answered_and_releases_and_repeats_ask_nothing() {
    let fake = Fake::new();
    let (backend, mut helper, rx) = started(&fake);
    // An ordinary key is passed on, and reported without its identity.
    assert!(!helper.tap(A));
    assert_eq!(told(&rx, 2), ["key Typing cancels=true", "released"]);
    // The Auri key and the key pressed with it are kept: a command.
    assert!(helper.press(INSERT));
    assert!(helper.press(T));
    helper.repeat(T);
    helper.release(T);
    helper.release(INSERT);
    assert_eq!(told(&rx, 3), ["modifier held=true", "command read.window-title x1", "modifier held=false"]);
    // Nothing was said to the helper but the verdicts of the presses.
    helper.idle(Duration::from_millis(100));
    assert!(helper.emitted.is_empty());
    // A group of plain keys is switched on and off while the backend runs.
    let layer = backend.layer();
    assert!(layer.set_mask(MOVING));
    assert!(helper.tap(H));
    assert_eq!(told(&rx, 1), ["command nav.heading.next x1"]);
    assert!(layer.set_mask(0));
    assert!(!helper.tap(H));
    assert_eq!(told(&rx, 2), ["key Typing cancels=true", "released"]);
    // The keys of the commands change while it runs, and the gap of a double press.
    let mut keymap = Keymap::empty();
    keymap.bind(Gesture::parse("auri+a").unwrap(), "test.other");
    backend.set_keymap(keymap);
    let mut layers = config(fake.place.socket.clone(), "us").layers;
    layers[0].keymap.bind(Gesture::parse("a").unwrap(), "test.plain");
    assert!(backend.set_layers(layers));
    backend.set_double_press(Duration::from_millis(5000));
    assert!(helper.tap(INSERT));
    assert!(!helper.tap(INSERT), "within the longer gap: a double press, which goes on to the application");
    assert_eq!(told(&rx, 4), ["modifier held=true", "modifier held=false", "modifier held=false", "key Other cancels=true"]);
    assert!(helper.press(INSERT));
    assert!(helper.tap(T));
    assert!(helper.tap(A));
    helper.release(INSERT);
    assert_eq!(told(&rx, 4), ["modifier held=true", "unbound", "command test.other x1", "modifier held=false"]);
    assert!(layer.set_mask(MOVING));
    assert!(helper.tap(A));
    assert_eq!(told(&rx, 1), ["command test.plain x1"]);
    assert_eq!(told_meanwhile(&rx), Vec::<String>::new());
    backend.stop();
}

#[test]
fn the_locks_the_helper_reports_decide_what_the_keypad_insert_is() {
    let fake = Fake::new();
    let (backend, mut helper, rx) = started(&fake);
    // Num Lock off: the Auri modifier.
    assert!(helper.tap(KP_0));
    assert_eq!(told(&rx, 2), ["modifier held=true", "modifier held=false"]);
    // Num Lock on: a digit, the application's; in a prompt, Auri's.
    helper.say(HelperMessage::Locks { num: true, caps: false, scroll: false });
    assert!(!helper.tap(KP_0));
    assert_eq!(told(&rx, 2), ["key Typing cancels=true", "released"]);
    backend.layer().set_mask(PROMPT);
    assert!(helper.tap(KP_0));
    assert_eq!(told(&rx, 1), ["typed 0"]);
    // Caps Lock on: capitals are typed into the prompt.
    helper.say(HelperMessage::Locks { num: true, caps: true, scroll: false });
    assert!(helper.tap(A));
    assert_eq!(told(&rx, 1), ["typed A"]);
    backend.stop();
}

#[test]
fn a_key_kept_for_a_command_is_typed_for_the_application_through_the_helper() {
    let fake = Fake::new();
    let (backend, mut helper, rx) = started(&fake);
    let passer = backend.passer();
    backend.layer().set_mask(MOVING);
    // Shift+H runs its command, and both are let go of before the command
    // finds that the key is the application's.
    assert!(!helper.press(LEFT_SHIFT));
    assert!(helper.press(H));
    helper.release(H);
    helper.release(LEFT_SHIFT);
    // Another key pressed meanwhile (and answered: the releases were read)
    // is not the one that goes on.
    assert!(!helper.tap(A));
    let at = command(&rx);
    assert!(passer.pass_taken(at));
    assert!(!passer.pass_taken(at), "exactly once");
    assert!(!passer.pass_taken(Instant::now()), "no key ran a command at that time");
    helper.idle(Duration::from_millis(200));
    // Shift is pressed for it and let go of after it, in the order typed.
    let typed: Vec<(u16, bool)> = helper.emitted.iter().map(|(_, code, pressed, _)| (*code, *pressed)).collect();
    assert_eq!(typed, [(LEFT_SHIFT, true), (H, true), (H, false), (LEFT_SHIFT, false)]);
    let tags: Vec<u32> = helper.emitted.iter().map(|(tag, ..)| *tag).collect();
    assert!(tags.windows(2).all(|pair| pair[1] == pair[0] + 1), "each has a number of its own: {tags:?}");
    // The key is held down for a moment: a press let go of at once is none to some applications.
    let held = helper.emitted[2].3.duration_since(helper.emitted[1].3);
    assert!(held >= Duration::from_millis(10), "{held:?}");
    // Still held when its command asks: the key alone, at once, and its repeating runs nothing more.
    helper.emitted.clear();
    assert!(!helper.press(LEFT_SHIFT));
    assert!(helper.press(H));
    let at = command(&rx);
    assert!(passer.pass_taken(at));
    helper.repeat(H);
    helper.idle(Duration::from_millis(200));
    let typed: Vec<(u16, bool)> = helper.emitted.iter().map(|(_, code, pressed, _)| (*code, *pressed)).collect();
    assert_eq!(typed, [(H, true), (H, false)]);
    helper.release(H);
    helper.release(LEFT_SHIFT);
    assert_eq!(told_meanwhile(&rx), Vec::<String>::new(), "nothing is said of a key Auri typed itself");
    // A press the helper passed on because the answer came too late is the
    // application's already: it is not typed again.
    helper.emitted.clear();
    std::thread::sleep(Duration::from_millis(500));
    assert!(helper.press(H));
    let at = command(&rx);
    helper.say(HelperMessage::Expired { seq: helper.seq });
    helper.release(H);
    assert!(!helper.tap(A), "answered after the notice: the notice was read");
    assert!(!passer.pass_taken(at));
    helper.idle(Duration::from_millis(100));
    assert!(helper.emitted.is_empty());
    backend.stop();
}

#[test]
fn the_next_key_is_the_application_s_when_auri_is_asked_for_that() {
    let fake = Fake::new();
    let (backend, mut helper, rx) = started(&fake);
    backend.layer().set_mask(MOVING);
    backend.passer().pass_next();
    assert!(!helper.tap(H), "a key of a group that is on");
    assert_eq!(told(&rx, 2), ["key Typing cancels=true", "released"]);
    assert!(helper.tap(H), "that one only");
    backend.passer().pass_next();
    assert!(!helper.tap(INSERT), "the Auri key itself");
    assert!(helper.tap(INSERT));
    backend.stop();
}

#[test]
fn a_modifier_auri_kept_is_typed_before_the_key_it_is_held_with() {
    let fake = Fake::new();
    let (backend, mut helper, _rx) = started(&fake);
    // Alt pressed while the Auri key is held is Auri's: alone it would open a menu.
    assert!(helper.press(INSERT));
    assert!(helper.press(LEFT_ALT));
    helper.release(INSERT);
    assert!(helper.emitted.is_empty());
    // Still held when a key follows that is the application's: Alt goes down for it first.
    assert!(!helper.press(TAB));
    let typed: Vec<(u16, bool)> = helper.emitted.iter().map(|(_, code, pressed, _)| (*code, *pressed)).collect();
    assert_eq!(typed, [(LEFT_ALT, true)], "heard before the verdict of the key");
    // And is let go of for it when the user lets go.
    helper.release(TAB);
    helper.release(LEFT_ALT);
    helper.idle(Duration::from_millis(100));
    assert_eq!(helper.emitted.last().map(|(_, code, pressed, _)| (*code, *pressed)), Some((LEFT_ALT, false)));
    assert_eq!(helper.emitted.len(), 2);
    backend.stop();
}

#[test]
fn the_next_shortcut_is_asked_for_and_nothing_else_happens_meanwhile() {
    let fake = Fake::new();
    let (backend, mut helper, rx) = started(&fake);
    backend.layer().set_mask(MOVING);
    let shortcut = backend.capture().expect("the keyboards are held");
    assert!(backend.capture().is_err(), "one at a time");
    // Every key is Auri's: its own key, and a chord that is bound to a command.
    assert!(helper.press(INSERT));
    assert!(helper.press(T));
    assert_eq!(shortcut.wait(PATIENCE), Some(Captured::Gesture(Gesture::parse("auri+t").unwrap())));
    helper.release(T);
    helper.release(INSERT);
    // Escape alone gives up.
    let shortcut = backend.capture().unwrap();
    assert!(helper.tap(ESC));
    assert_eq!(shortcut.wait(PATIENCE), Some(Captured::Cancelled));
    assert_eq!(told_meanwhile(&rx), Vec::<String>::new(), "no command ran and no key was reported");
    // One that does not come in time, and one that is dropped, leave the keys as they were.
    assert_eq!(backend.capture().unwrap().wait(Duration::from_millis(50)), None);
    drop(backend.capture().unwrap());
    assert!(!helper.tap(A));
    assert!(helper.tap(H));
    assert_eq!(told(&rx, 3), ["key Typing cancels=true", "released", "command nav.heading.next x1"]);
    backend.stop();
}

#[test]
fn the_layout_in_use_decides_what_a_key_types_and_changes_while_auri_runs() {
    let fake = Fake::new();
    let (backend, mut helper, rx) = started(&fake);
    backend.layer().set_mask(PROMPT);
    assert!(helper.tap(Q));
    assert_eq!(told(&rx, 1), ["typed q"]);
    // The Turkish F layout: the same key is another letter, and Shift types its capital.
    backend.set_layout(XkbNames { layout: "tr".into(), variant: "f".into(), ..XkbNames::default() });
    assert!(helper.tap(Q));
    assert!(!helper.press(LEFT_SHIFT));
    assert!(helper.tap(31));
    helper.release(LEFT_SHIFT);
    assert_eq!(told(&rx, 3), ["typed f", "key Modifier cancels=false", "typed İ"]);
    assert_eq!(backend.warnings(), Vec::<String>::new());
    // A layout the system does not have: the default is used, and the user is told.
    backend.set_layout(XkbNames { layout: "no-such-layout".into(), ..XkbNames::default() });
    let warnings = backend.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("\"no-such-layout\"") && warnings[0].contains("default layout"), "{warnings:?}");
    assert!(helper.tap(Q), "the keys are still read");
    told(&rx, 1);
    // One that it has: nothing is left to tell.
    backend.set_layout(XkbNames { layout: "us".into(), ..XkbNames::default() });
    assert_eq!(backend.warnings(), Vec::<String>::new());
    assert!(helper.tap(Q));
    assert_eq!(told(&rx, 1), ["typed q"]);
    backend.stop();
    // The same when Auri starts with such a layout.
    let (backend, _helper, _rx) = start_with(&fake, config(fake.place.socket.clone(), "no-such-layout"), Served::admit);
    let backend = backend.expect("the backend starts all the same");
    assert_eq!(backend.warnings().len(), 1);
}

/// The keys the client asked to have typed so far, in the order they were heard.
fn typed(helper: &Served) -> Vec<(u16, bool)> {
    helper.emitted.iter().map(|(_, code, pressed, _)| (*code, *pressed)).collect()
}

#[test]
fn an_alt_that_the_application_would_see_tapped_alone_is_held_back_from_it() {
    let fake = Fake::new();
    let (backend, mut helper, rx) = started(&fake);
    backend.layer().set_mask(OPEN);
    // Alt+Down is a command of a group that is on: neither key reaches the
    // application, which would take the Alt around a key it never saw for
    // an Alt tapped alone, and open its menu bar.
    assert!(helper.press(LEFT_ALT));
    assert!(helper.press(DOWN));
    helper.release(DOWN);
    helper.release(LEFT_ALT);
    assert_eq!(told(&rx, 1), ["command focus.open-or-close x1"]);
    // Alt+Tab is not Auri's: Alt goes down for the application before the
    // verdict that passes Tab on, and up when the user lets go of it.
    assert!(helper.press(LEFT_ALT));
    assert_eq!(typed(&helper), [], "nothing was typed for the command, and nothing yet for this Alt");
    assert!(!helper.press(TAB));
    assert_eq!(typed(&helper), [(LEFT_ALT, true)], "heard before the verdict of the key");
    helper.release(TAB);
    helper.release(LEFT_ALT);
    // Alt by itself: the user's own tap, typed when it is let go of.
    assert!(helper.tap(LEFT_ALT));
    helper.idle(Duration::from_millis(100));
    assert_eq!(typed(&helper), [(LEFT_ALT, true), (LEFT_ALT, false), (LEFT_ALT, true), (LEFT_ALT, false)]);
    // While no group that is on binds a key with Alt, it is passed on at once.
    backend.layer().set_mask(MOVING);
    assert!(!helper.tap(LEFT_ALT));
    helper.idle(Duration::from_millis(50));
    assert_eq!(helper.emitted.len(), 4);
    backend.stop();
}

#[test]
fn a_key_auri_keeps_repeats_by_auri_s_clock_and_not_by_the_kernel_s() {
    let fake = Fake::new();
    let (backend, mut helper, rx) = started(&fake);
    backend.layer().set_mask(MOVING);
    // The kernel repeats after a quarter of a second, the desktops after
    // half of one: a press that is slightly long is one command, whatever
    // the helper hands on of the kernel's repeating.
    assert!(helper.press(H));
    helper.idle(Duration::from_millis(250));
    helper.repeat(H);
    helper.repeat(H);
    helper.release(H);
    assert!(!helper.tap(A));
    assert_eq!(told(&rx, 3), ["command nav.heading.next x1", "key Typing cancels=true", "released"]);
    // With the desktop's own times handed over, a key that is held does
    // again what it did: after the delay, then at the interval.
    backend.set_repeat(Duration::from_millis(60), Duration::from_millis(20));
    let before = Instant::now();
    assert!(helper.press(TAB));
    assert_eq!(told(&rx, 4), ["command browse.tab-next x1"; 4]);
    assert!(before.elapsed() >= Duration::from_millis(60 + 2 * 20), "{:?}", before.elapsed());
    // Any other key ends it, though the key is still down.
    assert!(!helper.press(LEFT_SHIFT));
    helper.idle(Duration::from_millis(100));
    rx.try_iter().for_each(drop);
    assert_eq!(told_meanwhile(&rx), Vec::<String>::new());
    helper.release(TAB);
    helper.release(LEFT_SHIFT);
    // An interval of zero: a kept key does not repeat at all.
    backend.set_repeat(Duration::from_millis(60), Duration::ZERO);
    assert!(helper.press(TAB));
    helper.idle(Duration::from_millis(250));
    helper.release(TAB);
    assert!(!helper.tap(A));
    let said = told(&rx, 3);
    assert!(said[0].starts_with("command browse.tab-next"), "{said:?}");
    assert_eq!(said[1..], ["key Typing cancels=true", "released"]);
    backend.stop();
}

#[test]
fn a_capital_typed_for_the_application_takes_shift_only_where_caps_lock_does_not_give_it() {
    let fake = Fake::new();
    let (backend, mut helper, _rx) = started(&fake);
    let typed = |helper: &mut Served| -> Vec<(u16, bool)> {
        helper.idle(Duration::from_millis(200));
        let keys = helper.emitted.iter().map(|(_, code, pressed, _)| (*code, *pressed)).collect();
        helper.emitted.clear();
        keys
    };
    // Caps Lock off: Shift and the key.
    assert!(backend.typist().key("H", &[]));
    assert_eq!(typed(&mut helper), [(LEFT_SHIFT, true), (H, true), (H, false), (LEFT_SHIFT, false)]);
    // Caps Lock on: the key alone types the capital; Shift with it would type the small letter.
    helper.say(HelperMessage::Locks { num: false, caps: true, scroll: false });
    helper.idle(Duration::from_millis(100));
    assert!(backend.typist().key("H", &[]));
    assert_eq!(typed(&mut helper), [(H, true), (H, false)]);
    backend.stop();
}
