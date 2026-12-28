//! The switchable groups of plain keys, against the isolated X server.

use crate::support::*;
use auri_input::AuriKey;
use std::time::Duration;
use x11rb::protocol::xproto::ConnectionExt as _;

#[test]
fn plain_keys_of_a_layer_are_commands_only_while_the_layer_is_on() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let layer = backend.layer();
    w.app_presses();
    seen(&rx);
    // Off: the letter is the application's.
    w.tap('h' as u32);
    assert_eq!(w.app_presses(), vec!['h' as u32]);
    assert_eq!(seen(&rx), vec!["key cancels=true"]);
    // On: the letter is a command, with Shift another one, and the application sees neither.
    assert!(layer.set_mask(1));
    w.tap('h' as u32);
    w.key(true, SHIFT_L);
    w.tap('h' as u32);
    w.key(false, SHIFT_L);
    w.tap(0xff54);
    let commands: Vec<String> = seen(&rx).into_iter().filter(|e| e.starts_with("command")).collect();
    assert_eq!(commands, ["command nav.heading.next x1", "command nav.heading.previous x1", "command browse.next x1"]);
    // Shift itself is nobody's command; the keys pressed with and without it are.
    assert_eq!(w.app_presses(), vec![SHIFT_L]);
    // A key the layer does not bind still reaches the application, and Auri's own chords still work.
    w.tap('z' as u32);
    assert_eq!(w.app_presses(), vec!['z' as u32]);
    seen(&rx);
    w.chord(INSERT, &[' ' as u32]);
    assert_eq!(seen(&rx), vec!["command mode.toggle x1"]);
    // Off again: back to the application.
    assert!(layer.set_mask(0));
    w.tap('h' as u32);
    assert_eq!(w.app_presses(), vec!['h' as u32]);
    // Stopping gives the keys back whatever the layer was.
    layer.set_mask(1);
    backend.stop();
    w.app_presses();
    w.tap('h' as u32);
    assert_eq!(w.app_presses(), vec!['h' as u32]);
}

#[test]
fn a_group_that_takes_the_keys_that_type_reports_them_to_auri_and_keeps_them_from_the_application() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let layer = backend.layer();
    w.app_presses();
    seen(&rx);
    // Both groups on: a bound letter is its command, any other letter is typed for Auri.
    assert!(layer.set_mask(3));
    w.tap('h' as u32);
    w.tap('x' as u32);
    w.tap('z' as u32);
    w.key(true, SHIFT_L);
    w.tap('z' as u32);
    w.key(false, SHIFT_L);
    let ours: Vec<String> = seen(&rx).into_iter().filter(|e| e.starts_with("command") || e.starts_with("typed")).collect();
    assert_eq!(ours, ["command nav.heading.next x1", "command nav.check-box.next x1", "typed z", "typed Z"]);
    assert_eq!(w.app_presses(), vec![SHIFT_L], "no letter reached the application");
    // Keys that type nothing are not taken: the arrow of the first group is, Left is not.
    w.tap(0xff51);
    assert_eq!(w.app_presses(), vec![0xff51]);
    // Only the first group on: the letters it does not bind go back to the application at once.
    told(&rx);
    assert!(layer.set_mask(1));
    w.tap('z' as u32);
    w.tap('x' as u32);
    assert_eq!(w.app_presses(), vec!['z' as u32, 'x' as u32]);
    // And of a key the application received Auri says that one was pressed
    // and what kind, the same for every key that types: never which.
    assert_eq!(told(&rx), ["key Typing cancels=true", "released", "key Typing cancels=true", "released"]);
    w.tap('h' as u32);
    assert!(seen(&rx).contains(&"command nav.heading.next x1".to_string()));
    backend.stop();
}

#[test]
fn a_group_that_stands_alone_silences_the_groups_switched_on_with_it() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let layer = backend.layer();
    w.app_presses();
    // The prompt and the moving keys asked for together: only the prompt is
    // on. The key both bind is the prompt's, and the letter that is a
    // command of the other group is text typed into the prompt.
    assert!(layer.set_mask(MOVING | PROMPT));
    told(&rx);
    w.tap(DOWN);
    w.tap('h' as u32);
    w.with(&[SHIFT_L], &['h' as u32]);
    assert_eq!(ours(&rx), ["command modal.next x1", "typed h", "typed H"]);
    assert_eq!(w.app_presses(), vec![SHIFT_L]);
    // Every group at once is the prompt alone too.
    assert!(layer.set_mask(u32::MAX));
    w.tap(DOWN);
    w.tap('x' as u32);
    assert_eq!(ours(&rx), ["command modal.next x1", "typed x"]);
    // Without it the others are themselves again.
    assert!(layer.set_mask(MOVING | TYPING));
    w.tap(DOWN);
    w.tap('h' as u32);
    w.tap('x' as u32);
    assert_eq!(ours(&rx), ["command browse.next x1", "command nav.heading.next x1", "command nav.check-box.next x1"]);
    assert_eq!(w.app_presses(), Vec::<u32>::new());
    backend.stop();
}

/// The keypad's keys by what they are while Num Lock is off: Home, Left, Up,
/// Right, Down, Page Up, Page Down, End, the middle key, Insert, Delete.
const KEYPAD: std::ops::RangeInclusive<u32> = 0xff95..=0xff9f;
const KP_HOME: u32 = 0xff95;
const KP_DOWN: u32 = 0xff99;
const KP_END: u32 = 0xff9c;
const KP_ENTER: u32 = 0xff8d;

#[test]
fn a_prompt_takes_the_navigation_keys_of_the_keypad_and_they_do_what_the_plain_keys_do() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let layer = backend.layer();
    w.num_lock(false);
    assert!(layer.set_mask(PROMPT));
    w.app_presses();
    told(&rx);
    // Num Lock off: the keypad's Down and Enter are the prompt's Down and
    // Enter, and Home with Shift is what Shift+Home is bound to.
    w.tap(KP_DOWN);
    w.tap(KP_ENTER);
    w.with(&[SHIFT_L], &[KP_HOME]);
    let bound = (ours(&rx), w.app_presses());
    // Every other one is bound to nothing there: swallowed, and nothing is typed.
    KEYPAD.filter(|k| *k != KP_DOWN).for_each(|k| w.tap(k));
    let unbound = (ours(&rx), w.app_presses());
    // With Caps Lock on they are the same keys.
    w.caps_lock(true);
    w.app_presses();
    w.tap(KP_DOWN);
    w.tap(KP_END);
    w.caps_lock(false);
    let capitals = (ours(&rx), w.app_presses());
    // Num Lock on: the same keys type digits into the prompt; Enter is still Enter.
    w.num_lock(true);
    w.app_presses();
    told(&rx);
    w.with(&[], &[KP_END, KP_DOWN, KP_HOME, KP_ENTER]);
    let digits = (ours(&rx), w.app_presses());
    w.num_lock(false);
    // Without the prompt the keypad is the application's, as it was.
    assert!(layer.set_mask(MOVING | TYPING));
    w.app_presses();
    told(&rx);
    w.tap(KP_DOWN);
    w.tap(KP_ENTER);
    let browsing = (ours(&rx), w.app_presses());
    assert!(layer.set_mask(0));
    w.tap(KP_END);
    let off = w.app_presses();
    backend.stop();
    let none = Vec::<u32>::new();
    assert_eq!(bound, (vec!["command modal.next x1".to_string(), "command modal.accept x1".into(), "command modal.first x1".into()], vec![SHIFT_L]));
    assert_eq!(unbound, (vec![], none.clone()), "no keypad key reached the application behind the prompt");
    assert_eq!(capitals, (vec!["command modal.next x1".to_string()], vec![CAPS]), "only Caps Lock itself was the application's");
    assert_eq!(digits, (vec!["typed 1".to_string(), "typed 2".into(), "typed 7".into(), "command modal.accept x1".into()], none));
    assert_eq!(browsing, (vec![], vec![KP_DOWN, KP_ENTER]));
    assert_eq!(off, vec![KP_END]);
}

#[test]
fn the_keypad_key_that_is_the_auri_modifier_stays_it_in_a_prompt() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::KeypadInsert]);
    let backend = backend.expect("backend starts");
    let layer = backend.layer();
    w.num_lock(false);
    assert!(layer.set_mask(PROMPT));
    w.app_presses();
    seen(&rx);
    // In the prompt it is held for chords as everywhere, not swallowed with the keypad.
    w.chord(0xff9e, &[' ' as u32]);
    let inside = (seen(&rx), w.app_presses());
    // And the prompt did not take it away: afterwards it is whole.
    // (After a pause: the same chord again at once would count as repeated.)
    assert!(layer.set_mask(0));
    std::thread::sleep(Duration::from_millis(600));
    w.chord(0xff9e, &[' ' as u32]);
    let after = (seen(&rx), w.app_presses());
    backend.stop();
    assert_eq!(inside, (vec!["command mode.toggle x1".to_string()], vec![]));
    assert_eq!(after, (vec!["command mode.toggle x1".to_string()], vec![]));
}

#[test]
fn the_keys_of_a_group_are_taken_again_where_a_changed_mapping_puts_them() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let layer = backend.layer();
    assert!(layer.set_mask(MOVING | TYPING));
    // A keycode that is no key: nobody's.
    let spare = w.min + w.syms.iter().rposition(|s| *s == 0).expect("an unused keycode") as u8;
    let per = w.app.get_keyboard_mapping(spare, 1).unwrap().reply().unwrap().keysyms_per_keycode;
    let remap = |symbols: &[u32]| {
        let mut row = vec![0u32; usize::from(per)];
        row[..symbols.len()].copy_from_slice(symbols);
        w.app.change_keyboard_mapping(1, spare, per, &row).unwrap().check().unwrap();
        std::thread::sleep(Duration::from_millis(300));
    };
    w.tap_code(spare);
    w.app_presses();
    assert_eq!(ours(&rx), Vec::<String>::new());
    // It becomes the letter that is a command of the first group, while the groups are on.
    remap(&['h' as u32, 'H' as u32]);
    told(&rx);
    w.tap_code(spare);
    let first = (ours(&rx), w.app_presses());
    // Then a letter that is bound to nothing: typed for Auri, also with Shift.
    remap(&['j' as u32, 'J' as u32]);
    told(&rx);
    w.tap_code(spare);
    w.key(true, SHIFT_L);
    w.tap_code(spare);
    w.key(false, SHIFT_L);
    let second = (ours(&rx), w.app_presses());
    // Then no key again: given back, and nothing is said of it but that a key was pressed.
    remap(&[]);
    told(&rx);
    w.tap_code(spare);
    let third = (told(&rx), w.app_presses());
    backend.stop();
    assert_eq!(first, (vec!["command nav.heading.next x1".to_string()], vec![]));
    assert_eq!(second, (vec!["typed j".to_string(), "typed J".to_string()], vec![SHIFT_L]));
    assert_eq!(third.1.len(), 1, "the application has the key again");
    assert!(!third.0.iter().any(|e| e.starts_with("typed") || e.starts_with("command")), "{:?}", third.0);
}

#[test]
fn a_held_layer_key_does_not_take_other_keys_and_released_keys_stay_released() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let layer = backend.layer();
    assert!(layer.set_mask(1));
    w.app_presses();
    seen(&rx);
    // While a key of the layer is held down, another key is still the application's.
    w.key(true, 'h' as u32);
    w.tap('z' as u32);
    w.key(false, 'h' as u32);
    assert_eq!(w.app_presses(), vec!['z' as u32]);
    // Every key was given back (the emergency chord, the guardian): the layer cannot take any again.
    backend.releaser().release();
    layer.set_mask(1);
    w.tap('h' as u32);
    assert_eq!(w.app_presses(), vec!['h' as u32]);
    backend.stop();
}

#[test]
fn command_keys_are_named_once_and_keys_that_type_are_not() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    names(&rx);
    w.tap('a' as u32);
    w.tap(' ' as u32);
    w.with(&[SHIFT_L], &['a' as u32]);
    assert!(names(&rx).is_empty());
    w.tap(DOWN);
    assert_eq!(names(&rx), ["down"]);
    w.with(&[SHIFT_L], &[TAB]);
    assert_eq!(names(&rx), ["shift+tab"]);
    w.with(&[CONTROL_L], &['c' as u32]);
    assert_eq!(names(&rx), ["control+c"]);
    w.chord(INSERT, &['t' as u32]);
    assert_eq!(names(&rx), ["auri+t"]);
    // A key taken for browse mode is one key: named once.
    assert!(backend.layer().set_mask(1));
    w.tap(DOWN);
    assert_eq!(names(&rx), ["down"]);
    backend.stop();
}

#[test]
fn a_key_of_a_group_in_front_is_told_as_its_command_and_as_no_key_pressed() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let layer = backend.layer();
    w.app_presses();
    assert!(layer.set_mask(MOVING | FRONT));
    told(&rx);
    // Before the group that has the key too. That a key was pressed is told
    // apart: whoever listens takes any other key for the end of the group.
    w.tap('h' as u32);
    let said = told(&rx);
    assert!(said.contains(&"command resources.cpu x1".to_string()) && said.contains(&"key InFront cancels=true".to_string()), "{said:?}");
    w.tap(DOWN);
    let said = told(&rx);
    assert!(said.contains(&"command browse.next x1".to_string()) && !said.iter().any(|e| e.contains("InFront")), "{said:?}");
    // Any other key ends the group at once, whatever keeps the state owner: the letter after it is the application's.
    assert!(layer.set_mask(FRONT));
    told(&rx);
    w.tap('z' as u32);
    w.tap('h' as u32);
    assert_eq!(told(&rx), ["key Typing cancels=true", "released"].repeat(2));
    assert_eq!(w.app_presses(), vec!['z' as u32, 'h' as u32]);
    // Not a modifier by itself.
    assert!(layer.set_mask(FRONT));
    w.tap(SHIFT_L);
    told(&rx);
    w.tap('h' as u32);
    assert_eq!(ours(&rx), ["command resources.cpu x1"]);
    w.app_presses();
    w.tap('z' as u32);
    assert_eq!(told(&rx), ["key Typing cancels=true", "released"]);
    assert_eq!(w.app_presses(), vec!['z' as u32]);
    // With AltGr its key types, and is any other key.
    assert!(layer.set_mask(FRONT));
    told(&rx);
    w.with(&[LEVEL3], &['h' as u32]);
    assert_eq!(told(&rx), ["key Modifier cancels=false", "key Typing cancels=true", "released"]);
    assert_eq!(w.app_presses(), vec![LEVEL3, 'h' as u32]);
    // Also before a prompt, whose other keys stay its own.
    assert!(layer.set_mask(MOVING | PROMPT | FRONT));
    told(&rx);
    w.tap(ESCAPE);
    w.tap(DOWN);
    w.tap('z' as u32);
    w.tap(ESCAPE);
    assert_eq!(ours(&rx), ["command resources.exit x1", "command modal.next x1", "typed z", "command modal.cancel x1"]);
    // Before Auri types something itself.
    assert!(layer.set_mask(FRONT));
    layer.drop_front();
    told(&rx);
    w.app_presses();
    w.tap('h' as u32);
    assert_eq!(w.app_presses(), vec!['h' as u32]);
    // Off: the key is told as any other.
    assert!(layer.set_mask(0));
    told(&rx);
    w.tap('h' as u32);
    assert_eq!(told(&rx), ["key Typing cancels=true", "released"]);
    backend.stop();
}
