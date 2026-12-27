//! The characters typed to Auri while it holds the keys that type, and the
//! rule that nothing is said of a key an application received but its kind.

use crate::support::*;
use auri_input::AuriKey;

fn c(text: &str) -> Vec<u32> {
    text.chars().map(|c| c as u32).collect()
}

#[test]
fn which_key_an_application_received_is_never_reported() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let layer = backend.layer();
    w.app_presses();
    told(&rx);
    let one_key = ["key Typing cancels=true", "released"];
    // No group on, a group that takes no characters on, and a group that
    // takes them switched on and off again: a key that types reaches the
    // application, and every such key is reported in the same words.
    for mask in [0, MOVING, TYPING, 0, PROMPT, MOVING] {
        assert!(layer.set_mask(mask));
        if mask == TYPING || mask == PROMPT {
            continue;
        }
        for key in c("zq7,ö") {
            let Some(_) = w.syms.iter().position(|s| *s == key) else { continue };
            w.tap(key);
            assert_eq!(told(&rx), one_key, "group mask {mask}, key {key:#x}");
            assert_eq!(w.app_presses(), vec![key]);
        }
    }
    // With Shift it is the same again, after the report of Shift itself.
    w.with(&[SHIFT_L], &c("z"));
    assert_eq!(told(&rx), ["key Modifier cancels=false", "key Typing cancels=true", "released"]);
    w.app_presses();
    // Control with a letter is a shortcut of the application even while Auri
    // holds the keys that type: it is not taken, and it is not text.
    for mask in [TYPING, PROMPT, MOVING | TYPING] {
        assert!(layer.set_mask(mask));
        told(&rx);
        w.with(&[CONTROL_L], &c("zw"));
        let said = told(&rx);
        assert_eq!(
            said,
            ["key Modifier cancels=true", "key Shortcut cancels=true", "released", "key Shortcut cancels=true", "released"],
            "mask {mask}"
        );
        assert_eq!(w.app_presses(), vec![CONTROL_L, 'z' as u32, 'w' as u32]);
        // And the letter by itself is Auri's, there.
        w.tap('z' as u32);
        assert_eq!(typed(&rx), "z");
        assert_eq!(w.app_presses(), Vec::<u32>::new());
    }
    backend.stop();
}

#[test]
fn shift_types_the_sign_of_a_key_and_caps_lock_capitals_only() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    assert!(!w.lock_on(), "the test session starts with Caps Lock off");
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let layer = backend.layer();
    assert!(layer.set_mask(PROMPT));
    w.app_presses();
    told(&rx);
    // The American keyboard: digits and punctuation, plain and with Shift.
    w.with(&[], &c("a1290-=[];'\\,./` "));
    assert_eq!(typed(&rx), "a1290-=[];'\\,./` ");
    w.with(&[SHIFT_L], &c("a1290-=[];'\\,./`"));
    assert_eq!(typed(&rx), "A!@()_+{}:\"|<>?~");
    // The other Shift key is Shift too.
    w.with(&[SHIFT_R], &c("5"));
    assert_eq!(typed(&rx), "%");
    assert_eq!(w.app_presses(), vec![SHIFT_L, SHIFT_R], "nothing that types reached the application");
    // Caps Lock: capitals of letters, digits as they are; Shift undoes it for a letter.
    w.caps_lock(true);
    told(&rx);
    w.with(&[], &c("az1;"));
    w.with(&[SHIFT_L], &c("a1"));
    let locked = typed(&rx);
    w.caps_lock(false);
    assert_eq!(locked, "AZ1;a!");
    // Num Lock: the keypad types its digits into the prompt, and nothing changes for the rest.
    w.num_lock(true);
    w.app_presses();
    told(&rx);
    w.with(&[], &[0xff9c, 0xff99, 'a' as u32]);
    let numeric = (typed(&rx), w.app_presses());
    w.num_lock(false);
    assert_eq!(numeric, ("12a".to_string(), vec![]));
    backend.stop();
}

#[test]
fn turkish_letters_and_what_altgr_types_reach_the_prompt() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let layer = backend.layer();
    // The prompt is open before the keyboard changes: its keys are taken again.
    assert!(layer.set_mask(PROMPT));
    let w = Keyboard::set(&mut w, "tr");
    w.app_presses();
    told(&rx);
    // ı ş ğ are symbols of the older tables; i is the dotted one.
    let letters = [0x2b9, 'i' as u32, 0x1ba, 0x2bb, 0xfc, 0xf6, 0xe7, 'e' as u32];
    w.with(&[], &letters);
    assert_eq!(typed(&rx), "ıişğüöçe");
    w.with(&[SHIFT_L], &letters);
    assert_eq!(typed(&rx), "IİŞĞÜÖÇE");
    // Shift with digits and punctuation, as this keyboard has them.
    w.with(&[SHIFT_L], &c("1247,."));
    assert_eq!(typed(&rx), "!'+/;:");
    // The third level.
    w.with(&[LEVEL3], &c("q347890*-e"));
    w.with(&[LEVEL3], &[0xfc, 0x1ba, 'i' as u32]);
    assert_eq!(typed(&rx), "@#${[]}\\|€~´'");
    w.with(&[LEVEL3, SHIFT_L], &c("q1"));
    assert_eq!(typed(&rx), "Ω¡");
    assert_eq!(w.app_presses(), vec![SHIFT_L, SHIFT_L, LEVEL3, LEVEL3, LEVEL3, SHIFT_L], "only the modifiers reached the application");
    // A dead key types nothing by itself, and does not reach the application either.
    w.with(&[LEVEL3], &c("."));
    w.with(&[LEVEL3, SHIFT_L], &[0xfc]);
    assert_eq!(told(&rx).iter().filter(|e| e.starts_with("typed") || e.starts_with("command")).count(), 0);
    assert_eq!(w.app_presses(), vec![LEVEL3, LEVEL3, SHIFT_L]);
    // Caps Lock: the capital of i is İ, that of ı is I.
    w.caps_lock(true);
    told(&rx);
    w.with(&[], &[0x2b9, 'i' as u32, 0x1ba, '1' as u32]);
    w.with(&[LEVEL3], &c("q"));
    let locked = typed(&rx);
    w.caps_lock(false);
    assert_eq!(locked, "IİŞ1@");
    // The prompt closes: the letters are the application's again, and nothing says which.
    assert!(layer.set_mask(0));
    w.app_presses();
    told(&rx);
    w.with(&[], &[0x2b9]);
    w.with(&[LEVEL3], &c("q"));
    assert_eq!(w.app_presses(), vec![0x2b9, LEVEL3, 'q' as u32]);
    assert_eq!(told(&rx), ["key Typing cancels=true", "released", "key Modifier cancels=false", "key Typing cancels=true", "released"]);
    backend.stop();
}

#[test]
fn the_layout_in_use_decides_what_a_key_types() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    let layer = backend.layer();
    // American first, Turkish second: the keys are found by their American symbols.
    let w = Keyboard::set(&mut w, "us,tr");
    assert!(layer.set_mask(PROMPT));
    w.app_presses();
    told(&rx);
    let keys = c("i';[q");
    w.with(&[], &keys);
    w.with(&[SHIFT_L], &keys);
    assert_eq!(typed(&rx), "i';[qI\":{Q");
    w.second_layout(true);
    w.with(&[], &keys);
    w.with(&[SHIFT_L], &keys);
    // The second layout has a third level and the first has none: @ is on q there.
    w.with(&[LEVEL3], &c("q3"));
    let turkish = typed(&rx);
    w.second_layout(false);
    w.with(&[], &keys);
    let american = typed(&rx);
    assert_eq!(turkish, "ıişğqIİŞĞQ@#");
    assert_eq!(american, "i';[q");
    // Only the modifiers and the key that changes the layout reached the application.
    assert_eq!(w.app_presses(), vec![SHIFT_L, NEXT_LAYOUT, SHIFT_L, LEVEL3, NEXT_LAYOUT]);
    // A letter bound in a group is found on its key whichever layout is in use.
    assert!(layer.set_mask(MOVING | TYPING));
    w.second_layout(true);
    told(&rx);
    w.with(&[], &c("hx"));
    w.with(&[], &c("i"));
    let bound = ours(&rx);
    w.second_layout(false);
    assert_eq!(bound, ["command nav.heading.next x1", "command nav.check-box.next x1", "typed ı"]);
    backend.stop();
}

/// Keypad 0, by what it is while Num Lock is off.
const KP_INSERT: u32 = 0xff9e;
const UP: u32 = 0xff52;

/// Hold Shift and the keypad's Insert, press Up: a chord of the Auri modifier
/// while that key is one. What Auri ran, and what the application received.
fn shifted_chord(w: &World, rx: &std::sync::mpsc::Receiver<auri_input::InputEvent>) -> (Vec<String>, Vec<u32>) {
    // (After a pause: the same chord again at once would count as repeated.)
    std::thread::sleep(std::time::Duration::from_millis(600));
    w.app_presses();
    told(rx);
    w.key(true, SHIFT_L);
    w.chord(KP_INSERT, &[UP]);
    w.key(false, SHIFT_L);
    (ours(rx), w.app_presses())
}

/// Keypad 0 with Num Lock on, where the key is the Auri modifier: a digit.
/// What Auri took of it, and what the application received.
fn digit(w: &World, rx: &std::sync::mpsc::Receiver<auri_input::InputEvent>) -> (Vec<String>, Vec<u32>) {
    w.num_lock(true);
    w.app_presses();
    told(rx);
    w.tap(KP_INSERT);
    let got = (ours(rx), w.app_presses());
    w.num_lock(false);
    got
}

#[test]
fn a_prompt_leaves_the_keypad_key_that_is_the_auri_modifier_as_it_was() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::KeypadInsert]);
    let backend = backend.expect("backend starts");
    let layer = backend.layer();
    w.num_lock(false);
    let before = (shifted_chord(&w, &rx), digit(&w, &rx));
    // A prompt takes the keys that type, this one among them with Shift or
    // Num Lock, and gives them back when it closes.
    assert!(layer.set_mask(PROMPT));
    let inside = shifted_chord(&w, &rx);
    assert!(layer.set_mask(0));
    let after = (shifted_chord(&w, &rx), digit(&w, &rx));
    // The same once more, with Num Lock on while the prompt opens and closes.
    w.num_lock(true);
    assert!(layer.set_mask(PROMPT));
    assert!(layer.set_mask(0));
    w.num_lock(false);
    let again = (shifted_chord(&w, &rx), digit(&w, &rx));
    backend.stop();
    // With Shift it is the modifier of a chord; with Num Lock it types a
    // digit, which is the application's while no prompt is open.
    let chord = (vec!["command read.selection x1".to_string()], vec![SHIFT_L]);
    let expected = (chord.clone(), (vec![], vec![KP_INSERT]));
    assert_eq!(before, expected);
    assert_eq!(inside, chord, "in the prompt it is the modifier too");
    assert_eq!(after, expected, "after the prompt");
    assert_eq!(again, expected, "after a prompt opened and closed with Num Lock on");
}

#[test]
fn the_keypad_key_that_is_the_auri_modifier_types_its_digit_into_a_prompt() {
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
    w.num_lock(true);
    w.app_presses();
    told(&rx);
    // Keypad 0 and keypad 1 with Num Lock on: both are text for the prompt.
    w.with(&[], &[KP_INSERT, 0xff9c, KP_INSERT]);
    let inside = (ours(&rx), w.app_presses());
    w.num_lock(false);
    backend.stop();
    assert_eq!(inside, (vec!["typed 0".to_string(), "typed 1".into(), "typed 0".into()], vec![]));
}

#[test]
fn the_character_a_key_types_for_the_application_is_told_only_while_asked_for() {
    if !isolated() {
        return;
    }
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let w = World::new();
    let (backend, rx) = start(vec![AuriKey::Insert]);
    let backend = backend.expect("backend starts");
    w.app_presses();
    told(&rx);
    let through = |rx: &_| told(rx).iter().filter_map(|e| e.strip_prefix("typed through ").map(str::to_string)).collect::<String>();
    w.with(&[], &c("a1"));
    assert_eq!(told(&rx), ["key Typing cancels=true", "released", "key Typing cancels=true", "released"]);
    backend.set_typed_characters(true);
    w.with(&[], &c("a1,"));
    w.with(&[SHIFT_L], &c("a1"));
    assert_eq!(through(&rx), "a1,A!");
    // A shortcut types nothing, and the application received every key.
    w.with(&[CONTROL_L], &c("z"));
    assert_eq!(through(&rx), "");
    assert_eq!(w.app_presses().len(), 10, "two before, and three, Shift and two, Control and one since");
    backend.set_typed_characters(false);
    w.with(&[], &c("a"));
    assert_eq!(told(&rx), ["key Typing cancels=true", "released"]);
    backend.stop();
}
