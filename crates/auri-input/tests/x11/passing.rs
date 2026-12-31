//! Keys passed on to the application, against the isolated X server: a key
//! taken for a command and found to be the application's, and the next key.

use crate::support::*;
use auri_input::{AuriKey, InputEvent};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, KeyButMask};
use x11rb::protocol::Event;

const F2: u32 = 0xffbf;

/// When the command `id` was reported as run; everything reported before it is dropped.
fn command_at(rx: &Receiver<InputEvent>, id: &str) -> Instant {
    std::thread::sleep(Duration::from_millis(80));
    rx.try_iter()
        .find_map(|e| match e {
            InputEvent::Command { id: run, at, .. } if run == id => Some(at),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{id} was not run"))
}

/// The key presses the application received since the last call, each
/// with whether Shift was down with it.
fn presses_with_shift(w: &World) -> Vec<(u32, bool)> {
    std::thread::sleep(Duration::from_millis(80));
    let mut out = Vec::new();
    while let Ok(Some(e)) = w.app.poll_for_event() {
        if let Event::KeyPress(k) = e {
            out.push((w.syms[usize::from(k.detail - w.min)], u16::from(k.state) & u16::from(KeyButMask::SHIFT) != 0));
        }
    }
    out
}

fn shift_down(w: &World) -> bool {
    let p = w.app.query_pointer(w.root).unwrap().reply().unwrap();
    u16::from(p.mask) & u16::from(KeyButMask::SHIFT) != 0
}

#[test]
fn a_key_taken_for_a_command_goes_on_to_the_application_once_when_it_is_up() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let (layer, passer) = (backend.layer(), backend.passer());
    assert!(layer.set_mask(MOVING));
    w.app_presses();
    told(&rx);
    // H runs its command; while it is still held, the command finds that it is the application's.
    w.key(true, 'h' as u32);
    let at = command_at(&rx, "nav.heading.next");
    assert!(passer.pass_taken(at));
    let held = w.app_presses();
    // The keyboard repeating it runs nothing, and asking again passes nothing more.
    w.key(true, 'h' as u32);
    assert!(!passer.pass_taken(at));
    let repeated = ours(&rx);
    // Let go of: the application has it, once.
    w.key(false, 'h' as u32);
    let passed = w.app_presses();
    // The key Auri typed is not reported as a key the user pressed.
    let after = told(&rx);
    // And H is Auri's again.
    std::thread::sleep(Duration::from_millis(450));
    w.tap('h' as u32);
    let again = (ours(&rx), w.app_presses());
    // A time at which no key ran a command passes nothing.
    assert!(!passer.pass_taken(Instant::now()));
    backend.stop();
    assert_eq!(held, Vec::<u32>::new(), "not while it is held down");
    assert_eq!(repeated, Vec::<String>::new());
    assert_eq!(passed, ['h' as u32]);
    assert!(!after.iter().any(|e| e.starts_with("key ") || e.starts_with("command")), "{after:?}");
    assert_eq!(again, (vec!["command nav.heading.next x1".to_string()], vec![]));
}

#[test]
fn a_letter_typed_in_a_list_is_auris_and_can_go_on_and_some_keys_are_the_lists() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let (layer, passer) = (backend.layer(), backend.passer());
    assert!(layer.set_mask(FIRST_LETTER));
    w.app_presses();
    told(&rx);
    w.tap('h' as u32);
    let letter = (ours(&rx), w.app_presses());
    for key in [' ', '.', '/', '-'] {
        w.tap(key as u32);
    }
    let left = (ours(&rx), w.app_presses());
    // The state owner finds that the letter is the application's: it has it once it is up.
    w.key(true, 'h' as u32);
    std::thread::sleep(Duration::from_millis(80));
    let typed = rx.try_iter().find_map(|e| if let InputEvent::Typed { at, .. } = e { Some(at) } else { None });
    let asked = passer.pass_taken(typed.expect("a letter was typed"));
    w.key(false, 'h' as u32);
    let passed = w.app_presses();
    backend.stop();
    assert_eq!(letter, (vec!["typed h".to_string()], vec![]));
    assert_eq!(left, (vec![], [' ', '.', '/', '-'].map(|c| c as u32).to_vec()));
    assert!(asked);
    assert_eq!(passed, ['h' as u32]);
}

#[test]
fn a_key_passed_on_comes_with_the_modifiers_it_was_pressed_with() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let (layer, passer) = (backend.layer(), backend.passer());
    assert!(layer.set_mask(MOVING));
    w.app_presses();
    told(&rx);
    // Shift+H, both let go of before the command asks: Shift is pressed for it, and let go of after it.
    w.key(true, SHIFT_L);
    w.key(true, 'h' as u32);
    let at = command_at(&rx, "nav.heading.previous");
    w.key(false, 'h' as u32);
    w.key(false, SHIFT_L);
    presses_with_shift(&w);
    assert!(passer.pass_taken(at));
    let alone = (presses_with_shift(&w), shift_down(&w));
    // Shift still held: the key alone, with it.
    w.key(true, SHIFT_L);
    w.key(true, 'h' as u32);
    let at = command_at(&rx, "nav.heading.previous");
    w.key(false, 'h' as u32);
    presses_with_shift(&w);
    assert!(passer.pass_taken(at));
    let with = presses_with_shift(&w);
    w.key(false, SHIFT_L);
    let after = (told(&rx), shift_down(&w));
    backend.stop();
    assert_eq!(alone, (vec![(SHIFT_L, false), ('h' as u32, true)], false), "no Shift is left down");
    assert_eq!(with, [('h' as u32, true)]);
    assert!(!after.0.iter().any(|e| e.starts_with("command")), "{:?}", after.0);
    assert!(!after.1);
}

#[test]
fn the_next_key_goes_to_the_application_whatever_auri_would_do_with_it() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let (layer, passer) = (backend.layer(), backend.passer());
    assert!(layer.set_mask(MOVING | TYPING));
    w.app_presses();
    told(&rx);
    // A key of a group that is on: the application's, once.
    passer.pass_next();
    w.tap('h' as u32);
    let letter = (ours(&rx), w.app_presses());
    w.tap('h' as u32);
    let then = (ours(&rx), w.app_presses());
    // A chord: every key pressed until all of them are up.
    passer.pass_next();
    w.with(&[SHIFT_L], &['h' as u32, 'x' as u32]);
    let chord = (ours(&rx), w.app_presses());
    // The Auri key itself.
    passer.pass_next();
    w.tap(INSERT);
    let auri = (seen(&rx), w.app_presses());
    // A key pressed while the Auri key is held is the application's too.
    std::thread::sleep(Duration::from_millis(450));
    w.key(true, INSERT);
    passer.pass_next();
    w.tap('t' as u32);
    w.key(false, INSERT);
    let under_auri = (ours(&rx), w.app_presses());
    // Afterwards everything is Auri's again.
    std::thread::sleep(Duration::from_millis(450));
    w.chord(INSERT, &['t' as u32]);
    w.tap('z' as u32);
    let afterwards = (ours(&rx), w.app_presses());
    backend.stop();
    let none = Vec::<String>::new();
    assert_eq!(letter, (none.clone(), vec!['h' as u32]));
    assert_eq!(then, (vec!["command nav.heading.next x1".to_string()], vec![]));
    assert_eq!(chord, (none.clone(), vec![SHIFT_L, 'h' as u32, 'x' as u32]));
    assert_eq!(auri, (vec!["key cancels=true".to_string()], vec![INSERT]));
    assert_eq!(under_auri, (none, vec!['t' as u32]));
    assert_eq!(afterwards, (vec!["command read.window-title x1".to_string(), "typed z".to_string()], vec![]));
}

#[test]
fn the_keyboard_repeating_the_key_that_asked_for_the_next_key_is_no_part_of_it() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let (layer, passer) = (backend.layer(), backend.passer());
    assert!(layer.set_mask(MOVING));
    w.app_presses();
    told(&rx);
    // Auri+F2, as Auri answers it, and F2 held until the keyboard repeats it.
    w.key(true, INSERT);
    w.key(true, F2);
    command_at(&rx, "input.pass-next-key");
    passer.pass_next();
    std::thread::sleep(Duration::from_millis(900));
    w.key(false, F2);
    w.key(false, INSERT);
    let repeated = (ours(&rx), w.app_presses());
    // The next key the user presses is the application's, and that one only.
    w.tap('h' as u32);
    let next = (ours(&rx), w.app_presses());
    w.tap('h' as u32);
    let then = (ours(&rx), w.app_presses());
    backend.stop();
    let none = Vec::<String>::new();
    assert_eq!(repeated, (none.clone(), vec![]), "F2 repeated is not the next key");
    assert_eq!(next, (none, vec!['h' as u32]));
    assert_eq!(then, (vec!["command nav.heading.next x1".to_string()], vec![]));
}

#[test]
fn after_the_next_key_the_auri_key_still_held_makes_chords_again() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let passer = backend.passer();
    w.app_presses();
    told(&rx);
    w.key(true, INSERT);
    w.tap(F2);
    command_at(&rx, "input.pass-next-key");
    passer.pass_next();
    w.tap('t' as u32);
    let next = (ours(&rx), w.app_presses());
    // The Auri key is still held: T with it is a chord again.
    w.tap('t' as u32);
    let chord = (ours(&rx), w.app_presses());
    w.key(false, INSERT);
    // Let go of, it holds the keyboard no longer.
    std::thread::sleep(Duration::from_millis(450));
    w.tap('t' as u32);
    let after = (ours(&rx), w.app_presses());
    backend.stop();
    let none = Vec::<String>::new();
    assert_eq!(next, (none.clone(), vec!['t' as u32]));
    assert_eq!(chord, (vec!["command read.window-title x1".to_string()], vec![]));
    assert_eq!(after, (none, vec!['t' as u32]));
}

#[test]
fn a_key_passed_on_while_the_auri_key_is_held_waits_for_it_and_is_no_chord() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let (layer, passer) = (backend.layer(), backend.passer());
    assert!(layer.set_mask(MOVING));
    w.app_presses();
    told(&rx);
    // H runs its command and is let go of; the Auri key is down before
    // the command finds that H is the application's.
    w.tap('h' as u32);
    let at = command_at(&rx, "nav.heading.next");
    w.key(true, INSERT);
    assert!(passer.pass_taken(at));
    let held = (seen(&rx), w.app_presses());
    w.key(false, INSERT);
    let after = (seen(&rx), w.app_presses());
    backend.stop();
    assert_eq!(held, (Vec::<String>::new(), vec![]), "not while the Auri key holds the keyboard");
    assert_eq!(after, (Vec::<String>::new(), vec!['h' as u32]), "once it is up, and as no chord");
}
