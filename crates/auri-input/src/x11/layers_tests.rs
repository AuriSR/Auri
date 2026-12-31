//! Tests of the groups of keys: which keys are held for them, and which
//! command a key runs.

use super::*;
use crate::gesture::{keysym, naming_symbol};
use crate::Keymap;

const NUM: u16 = 1 << 4;
const L3: u16 = 1 << 7;
const ALT: u16 = 1 << 3;

fn group(keys: &[(&str, &str)], characters: bool, exclusive: bool) -> KeyLayer {
    let mut keymap = Keymap::empty();
    for (key, command) in keys {
        keymap.bind(Gesture::parse(key).unwrap(), *command);
    }
    KeyLayer { keymap, characters, exclusive, ..KeyLayer::default() }
}

/// The keyboard of these symbols, `per` to a key from keycode 8 on.
fn keyboard(rows: &[u32], per: usize) -> Keyboard {
    Keyboard {
        min: 8,
        names: rows.chunks(per).map(naming_symbol).collect(),
        locks: vec![0, layout::LOCK, NUM, layout::LOCK | NUM],
        num_lock: NUM,
        alt: ALT,
        shortcut: layout::CONTROL | ALT | 1 << 6,
        layout: Layout::from_core(8, per, rows, L3, NUM).into(),
    }
}

/// The symbols of a keyboard as large as a real one, eight to a key:
/// letters, digits and signs with a third level, the keys that move, and
/// the keypad with what its keys are without Num Lock and with it.
fn real_rows() -> Vec<u32> {
    use keysym::*;
    let mut rows: Vec<u32> = Vec::new();
    for c in ('a'..='z').chain('0'..='9').chain(",.;".chars()) {
        let (plain, shifted) = (c as u32, c.to_ascii_uppercase() as u32);
        rows.extend([plain, shifted, plain, shifted, '@' as u32, 0, '@' as u32, 0]);
    }
    for key in [SPACE, TAB, RETURN, ESCAPE, BACKSPACE, DELETE, INSERT, HOME, END, LEFT, RIGHT, UP, DOWN, PAGE_UP, PAGE_DOWN, KP_ENTER, KP_SUBTRACT] {
        rows.extend([key, 0, key, 0, 0, 0, 0, 0]);
    }
    for (digit, key) in (KP_0..).zip([KP_INSERT, KP_END, KP_DOWN, KP_PAGE_DOWN, KP_LEFT, KP_BEGIN, KP_RIGHT, KP_HOME, KP_UP, KP_PAGE_UP]) {
        rows.extend([key, digit, key, digit, 0, 0, 0, 0]);
    }
    rows
}

/// The keys to hold found the long way: every one is looked for among
/// all that were found before it.
fn found_one_by_one(groups: &[KeyLayer], mask: u32, keyboard: &Keyboard, reserved: &[u32]) -> Vec<(u8, u16)> {
    let mut out: Vec<(u8, u16)> = Vec::new();
    let mut want = |grab: (u8, u16)| {
        if !out.contains(&grab) {
            out.push(grab);
        }
    };
    for group in active(groups, mask) {
        for (gesture, _) in group.keymap.bindings() {
            let modifiers = modifiers(gesture, keyboard);
            for (i, _) in keyboard.names.iter().enumerate().filter(|(_, s)| normalize_key(**s) == gesture.key) {
                locks_of(group, keyboard).for_each(|lock| want((keyboard.min + i as u8, modifiers | lock)));
            }
        }
        if group.characters {
            keyboard.layout.typing_keys(&keyboard.locks, keyboard.shortcut, group.but).into_iter().for_each(&mut want);
        }
    }
    keypad::wanted(groups, mask, keyboard, reserved).into_iter().for_each(&mut want);
    out.retain(|(code, _)| !reserved.contains(&keyboard.names[usize::from(code - keyboard.min)]));
    out
}

#[test]
fn the_keys_to_hold_are_those_found_one_by_one_and_in_the_same_order() {
    let keyboard = keyboard(&real_rows(), 8);
    let reserved = [keysym::INSERT, keysym::KP_INSERT];
    let mut most = 0;
    for layout in [crate::keymap::Layout::Desktop, crate::keymap::Layout::Laptop] {
        let groups = Keymap::layers_for(layout);
        // No group, all of them, each two of them (and so each alone), and all without one: what a
        // group adds and what two of them share is in these, and every set of them takes twenty seconds.
        let (count, all) = (groups.len(), (1u32 << groups.len()) - 1);
        let pairs = (0..count).flat_map(|a| (a..count).map(move |b| 1 << a | 1 << b));
        for mask in [0, all].into_iter().chain(pairs).chain((0..count).map(|a| all & !(1 << a))) {
            let expected = found_one_by_one(&groups, mask, &keyboard, &reserved);
            let found = plan(&groups, mask, &keyboard, &reserved);
            assert_eq!(found.order, expected, "{layout:?}, groups {mask:#b}");
            assert_eq!(found.all, expected.iter().copied().collect(), "{layout:?}, groups {mask:#b}");
            assert_eq!(found.all.len(), found.order.len(), "none twice");
            most = most.max(expected.len());
        }
    }
    assert!(most > 400, "{most} keys: fewer than a real keyboard has");
}

#[test]
fn the_keyboard_is_read_once_until_it_changes_and_its_keys_are_found_once_until_the_bindings_do() {
    let reads = std::cell::Cell::new(0);
    let read = || {
        reads.set(reads.get() + 1);
        Some(keyboard(&real_rows(), 8))
    };
    let layers = Layers::new(Keymap::layers(), Vec::new(), true);
    let mut state = layers.state.lock().unwrap();
    let first = state.keys_for(0b11, &[], read).unwrap();
    let again = state.keys_for(0b11, &[], read).unwrap();
    assert!(Arc::ptr_eq(&first.0, &again.0) && Arc::ptr_eq(&first.1, &again.1));
    assert_ne!(state.keys_for(0b01, &[], read).unwrap().0, first.0, "other groups have other keys");
    // Other bindings: other keys, on the keyboard that is known.
    let mut groups = Keymap::layers();
    groups[0].keymap = Keymap::empty();
    state.rebind(groups);
    let rebound = state.keys_for(0b11, &[], read).unwrap();
    assert!(rebound.0 != first.0 && Arc::ptr_eq(&rebound.1, &first.1));
    assert_eq!(reads.get(), 1);
    drop(state);
    // Another keyboard: it is read again, and one that could not be read is asked for again.
    layers.keyboard_changed();
    let mut state = layers.state.lock().unwrap();
    assert!(state.keys_for(0b11, &[], || None).is_none());
    assert_eq!(state.keys_for(0b11, &[], read).unwrap().0, rebound.0);
    assert_eq!(reads.get(), 2);
    // A server that does not tell of changes is asked every time.
    state.told_of_changes = false;
    assert!(state.keys_for(0b11, &[], read).is_some() && state.keys_for(0b11, &[], read).is_some());
    assert_eq!(reads.get(), 4);
}

#[test]
fn a_group_that_stands_alone_silences_the_others() {
    let groups = [
        group(&[("down", "browse.next")], false, false),
        group(&[("h", "nav.heading.next")], true, false),
        group(&[("down", "modal.next")], true, true),
    ];
    assert_eq!(in_force(&groups, 0), 0);
    assert_eq!(in_force(&groups, 0b011), 0b011);
    assert_eq!(in_force(&groups, 0b100), 0b100);
    assert_eq!(in_force(&groups, 0b111), 0b100, "the prompt alone, whatever else was asked for");
    assert_eq!(in_force(&groups, u32::MAX), 0b100);
    assert_eq!(in_force(&groups[..2], u32::MAX), 0b011, "bits that name no group count for nothing");
    // The prompts silence every other group but the one in front of them and the one beside them.
    assert_eq!(in_force(&Keymap::layers(), u32::MAX), 1 << 4 | 1 << 12 | 1 << 13);
    assert_eq!(in_force(&Keymap::layers(), 1 | 1 << 10 | 1 << 12), 1 << 10 | 1 << 12);
    assert_eq!(in_force(&Keymap::layers(), 1 | 1 << 12), 1 | 1 << 12);
    // The key both bind runs the command of the prompt, and only that.
    let layers = Layers::new(groups.to_vec(), Vec::new(), true);
    assert!(layers.stands_alone(0b100) && !layers.stands_alone(0b011));
    let down = Gesture::parse("down").unwrap();
    assert_eq!(layers.command(in_force(&groups, 0b101), &down, false).as_deref(), Some("modal.next"));
    assert_eq!(layers.command(in_force(&groups, 0b001), &down, false).as_deref(), Some("browse.next"));
    assert_eq!(layers.command(in_force(&groups, 0b110), &Gesture::parse("h").unwrap(), false), None);
    assert!(!layers.takes(0b001, 'a') && layers.takes(0b010, 'a') && !layers.takes(0, 'a'));
    assert_eq!(layers.now().0, 0, "nothing is in force before it is asked for");
}

#[test]
fn the_keys_of_a_group_are_taken_by_name_and_the_keys_that_type_by_what_they_type() {
    let (l3, alt) = (L3, ALT);
    // Keycode 8 is q with @ on the third level, 9 is Down, 10 is Tab.
    let symbols = ['q' as u32, 'Q' as u32, 'q' as u32, 'Q' as u32, '@' as u32, 0, '@' as u32, 0];
    let mut rows = symbols.to_vec();
    rows.extend([keysym::DOWN, 0, keysym::DOWN, 0, 0, 0, 0, 0]);
    rows.extend([keysym::TAB, keysym::ISO_LEFT_TAB, keysym::TAB, keysym::ISO_LEFT_TAB, 0, 0, 0, 0]);
    let keyboard = keyboard(&rows, 8);
    let groups = [
        group(&[("down", "browse.next"), ("control+alt+down", "table.next-row"), ("shift+tab", "browse.tab-previous")], false, false),
        group(&[("q", "nav.block-quote.next")], true, false),
    ];
    let of = |mask: u32, code: u8| -> Vec<u16> {
        let mut m: Vec<u16> = wanted(&groups, mask, &keyboard).into_iter().filter(|g| g.0 == code).map(|g| g.1).collect();
        m.sort_unstable();
        m
    };
    let all = |bases: &[u16]| -> Vec<u16> {
        let mut m: Vec<u16> = bases.iter().flat_map(|b| keyboard.locks.iter().map(move |l| b | l)).collect();
        m.sort_unstable();
        m
    };
    assert_eq!(wanted(&groups, 0, &keyboard), Vec::new());
    // The first group: its keys with exactly the modifiers of their gestures.
    assert_eq!(of(1, 9), all(&[0, layout::CONTROL | alt]));
    assert_eq!(of(1, 10), all(&[layout::SHIFT]));
    assert_eq!(of(1, 8), Vec::<u16>::new(), "a letter is nobody's while only the moving keys are on");
    // The second: the letter plain and with Shift, and with the level-3
    // modifier where it types @ — but not with Shift and level 3, where it types nothing.
    assert_eq!(of(2, 8), all(&[0, layout::SHIFT, l3]));
    assert_eq!(of(2, 9), Vec::<u16>::new());
    assert_eq!(of(3, 8), all(&[0, layout::SHIFT, l3]));
    assert!(
        wanted(&groups, 3, &keyboard).iter().all(|g| g.1 & layout::CONTROL == 0 || g.0 == 9),
        "Control with a key that types is the application's"
    );
}

#[test]
fn a_group_for_num_lock_off_takes_its_keys_only_without_num_lock_and_runs_nothing_with_it() {
    // Keycode 8 is keypad 7 (Home without Num Lock), 9 the keypad's minus.
    let keyboard = keyboard(&[keysym::KP_HOME, 0xffb7, keysym::KP_SUBTRACT, 0], 2);
    let review = KeyLayer { num_lock_off: true, ..group(&[("kp7", "review.previous-line"), ("kpminus", "review.toggle")], false, false) };
    let groups = [review];
    let mut taken = wanted(&groups, 1, &keyboard);
    taken.sort_unstable();
    assert_eq!(taken, [(8, 0), (8, layout::LOCK), (9, 0), (9, layout::LOCK)], "never with Num Lock: the digit is the application's");
    // The key named by its digit is the same key.
    let layers = Layers::new(groups.to_vec(), Vec::new(), true);
    let seven = Gesture::new(Default::default(), 0xffb7);
    assert_eq!(layers.command(1, &seven, false).as_deref(), Some("review.previous-line"));
    assert_eq!(layers.command(1, &seven, true), None, "with Num Lock on the group is not asked");
}
