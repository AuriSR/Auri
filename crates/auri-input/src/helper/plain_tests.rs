//! The plain keys of the groups: what the tests of the X11 backend say of
//! them against an X server, said here of the machine.

use super::*;

/// The characters typed to Auri by these keys, one after the other; a
/// question mark for a key that typed none.
fn typed(k: &mut Keys, codes: &[u16]) -> String {
    codes.iter().map(|code| k.tap(*code).strip_prefix("kept: typed ").unwrap_or("?").to_string()).collect()
}

#[test]
fn plain_keys_of_a_group_are_commands_only_while_the_group_is_on() {
    let mut k = Keys::us();
    // Off: the letter is the application's.
    assert_eq!(k.tap(c::H), "passed: key Typing cancels=true");
    // On: the letter is a command, with Shift another one, and the application sees neither.
    k.mask(MOVING);
    assert_eq!(k.press(c::H), "kept: command nav.heading.next x1");
    assert_eq!(k.release(c::H), "", "no key was reported, and none is let go of");
    // Shift itself is nobody's command; the keys pressed with and without it are.
    assert_eq!(k.press(c::LEFT_SHIFT), "passed: key Modifier cancels=false");
    assert_eq!(k.tap(c::H), "kept: command nav.heading.previous x1");
    k.release(c::LEFT_SHIFT);
    assert_eq!(k.tap(c::DOWN), "kept: command browse.next x1");
    // A key the group does not bind still reaches the application, and so
    // does a bound key with a modifier it is not bound with.
    assert_eq!(k.tap(c::Z), "passed: key Typing cancels=true");
    for modifier in [c::LEFT_CTRL, c::LEFT_ALT, c::LEFT_META] {
        k.press(modifier);
        assert_eq!(k.tap(c::H), "passed: key Shortcut cancels=true", "{modifier}");
        k.release(modifier);
    }
    // Auri's own chords still work, and with the Auri key the letter is a chord.
    k.press(c::INSERT);
    assert_eq!(k.tap(c::SPACE), "kept: command mode.toggle x1");
    assert_eq!(k.tap(c::H), "kept: unbound");
    k.release(c::INSERT);
    // What is locked makes no difference.
    k.locks(true, true);
    assert_eq!(k.tap(c::H), "kept: command nav.heading.next x1");
    k.locks(false, false);
    // Off again: back to the application.
    k.mask(0);
    assert_eq!(k.tap(c::H), "passed: key Typing cancels=true");
    // A bit that names no group switches nothing on.
    k.mask(1 << 9);
    assert_eq!(k.tap(c::H), "passed: key Typing cancels=true");
}

#[test]
fn a_group_that_takes_the_keys_that_type_reports_them_to_auri_and_keeps_them_from_the_application() {
    let mut k = Keys::us();
    // Both groups on: a bound letter is its command, any other letter is typed for Auri.
    k.mask(MOVING | TYPING);
    assert_eq!(k.tap(c::H), "kept: command nav.heading.next x1");
    assert_eq!(k.tap(c::X), "kept: command nav.check-box.next x1");
    assert_eq!(k.press(c::Z), "kept: typed z");
    assert_eq!(k.release(c::Z), "");
    // Shift types the sign of a key; the other Shift key is Shift too.
    for shift in [c::LEFT_SHIFT, c::RIGHT_SHIFT] {
        k.press(shift);
        assert_eq!(typed(&mut k, &[c::Z, c::N1, c::COMMA, c::SPACE]), "Z!< ");
        k.release(shift);
    }
    // Caps Lock: capitals of letters, digits as they are; Shift undoes it for a letter.
    k.locks(false, true);
    assert_eq!(typed(&mut k, &[c::Z, c::N1]), "Z1");
    k.press(c::LEFT_SHIFT);
    assert_eq!(typed(&mut k, &[c::Z, c::N1]), "z!");
    k.release(c::LEFT_SHIFT);
    k.locks(false, false);
    // Keys that type nothing are not kept: the arrow of the first group is, Left is not.
    assert_eq!(k.tap(c::DOWN), "kept: command browse.next x1");
    assert_eq!(k.tap(c::LEFT), "passed: key Move { unit: Character, select: false } cancels=true");
    assert_eq!(k.tap(c::F2), "passed: key Other cancels=true");
    // Control, Alt or Super with a letter is a shortcut of the application
    // even while Auri holds the keys that type: it is not kept, and it is
    // not text. On the American layout the right Alt is an Alt as the left is.
    for modifier in [c::LEFT_CTRL, c::LEFT_ALT, c::RIGHT_ALT, c::LEFT_META] {
        k.press(modifier);
        assert_eq!(k.tap(c::Z), "passed: key Shortcut cancels=true", "{modifier}");
        k.release(modifier);
    }
    // Only the first group on: the letters it does not bind go back to the application at once.
    k.mask(MOVING);
    assert_eq!(k.tap(c::Z), "passed: key Typing cancels=true");
    assert_eq!(k.tap(c::X), "passed: key Typing cancels=true");
}

#[test]
fn the_keys_that_type_are_auris_in_a_list_but_for_those_the_list_has_a_use_for() {
    let mut k = Keys::us();
    k.mask(FIRST_LETTER);
    assert_eq!(k.tap(c::H), "kept: typed h");
    for code in [c::SPACE, c::DOT, c::SLASH, c::MINUS] {
        assert_eq!(k.tap(code), "passed: key Typing cancels=true", "{code}");
    }
    // Shift with a key may type something else: "+" is the list's, "=" is not.
    assert_eq!(k.tap(c::EQUAL), "kept: typed =");
    k.press(c::LEFT_SHIFT);
    assert_eq!(k.tap(c::EQUAL), "passed: key Typing cancels=true");
    assert_eq!(k.tap(c::DOT), "kept: typed >");
    k.release(c::LEFT_SHIFT);
    assert_eq!(k.tap(c::DOWN), "passed: key Move { unit: Line, select: false } cancels=true");
    // A letter the state owner finds to be the application's goes on to it, once.
    k.press(c::H);
    let at = k.now;
    assert_eq!(k.machine.pass_taken(at, k.now), Some(vec![(c::H, true), (c::H, false)]));
    assert!(k.hold(1000).is_empty(), "held on, it types nothing for Auri");
    assert_eq!(k.machine.pass_taken(at, k.now), None);
}

#[test]
fn a_group_that_stands_alone_silences_the_groups_switched_on_with_it() {
    let mut k = Keys::us();
    // The prompt and the moving keys asked for together: only the prompt is
    // on. The key both bind is the prompt's, and the letter that is a
    // command of the other group is text typed into the prompt.
    k.mask(PROMPT | MOVING);
    assert_eq!(k.tap(c::DOWN), "kept: command modal.next x1");
    assert_eq!(k.tap(c::H), "kept: typed h");
    assert_eq!(k.tap(c::TAB), "passed: key Focus cancels=true", "a key only the silenced group binds is nobody's");
    // Every group at once is the prompt alone too.
    k.mask(MOVING | TYPING | PROMPT | REVIEW);
    assert_eq!(k.tap(c::X), "kept: typed x");
    assert_eq!(k.tap(c::ESC), "kept: command modal.cancel x1");
    // Without it the others are themselves again.
    k.mask(MOVING | TYPING);
    assert_eq!(k.tap(c::DOWN), "kept: command browse.next x1");
    assert_eq!(k.tap(c::H), "kept: command nav.heading.next x1");
    assert_eq!(k.tap(c::TAB), "kept: command browse.tab-next x1");
}

#[test]
fn a_prompt_takes_the_navigation_keys_of_the_keypad_and_they_do_what_the_plain_keys_do() {
    let mut k = Keys::us();
    k.mask(PROMPT);
    // Num Lock off: the keypad's Down and Enter are the prompt's Down and
    // Enter, and Home with Shift is what Shift+Home is bound to.
    assert_eq!(k.tap(c::KP_2), "kept: command modal.next x1");
    assert_eq!(k.tap(c::KP_ENTER), "kept: command modal.accept x1");
    k.press(c::LEFT_SHIFT);
    assert_eq!(k.tap(c::KP_7), "kept: command modal.first x1");
    k.release(c::LEFT_SHIFT);
    // Every other one is bound to nothing there: kept, and nothing is typed.
    for code in [c::KP_4, c::KP_5, c::KP_7, c::KP_1] {
        assert_eq!(k.tap(code), "kept", "{code}");
    }
    // With a modifier the prompt binds its key with nothing, it is not the prompt's.
    k.press(c::LEFT_CTRL);
    assert_eq!(k.tap(c::KP_2), "passed: key Move { unit: Paragraph, select: false } cancels=true");
    k.release(c::LEFT_CTRL);
    // With Caps Lock on they are the same keys.
    k.locks(false, true);
    assert_eq!(k.tap(c::KP_2), "kept: command modal.next x1");
    assert_eq!(k.tap(c::KP_4), "kept");
    // Num Lock on: the same keys type digits into the prompt; Enter is still Enter.
    k.locks(true, false);
    assert_eq!(typed(&mut k, &[c::KP_2, c::KP_5, c::KP_7]), "257");
    assert_eq!(k.tap(c::KP_ENTER), "kept: command modal.accept x1");
    // Without the prompt the keypad is the application's, as it was.
    k.mask(MOVING);
    assert_eq!(k.tap(c::KP_2), "passed: key Typing cancels=true");
    k.locks(false, false);
    assert_eq!(k.tap(c::KP_2), "passed: key Move { unit: Line, select: false } cancels=true");
    assert_eq!(k.tap(c::KP_ENTER), "passed: key Enter cancels=true");
}

#[test]
fn the_keypad_reviews_only_while_num_lock_is_off() {
    let mut k = Keys::us();
    k.mask(REVIEW);
    // Num Lock off: the keys of the group are commands, and do not reach the application.
    assert_eq!(k.tap(c::KP_7), "kept: command review.previous-line x1");
    assert_eq!(k.tap(c::KP_MINUS), "kept: command review.toggle x1");
    // A key of the keypad the group does not bind is the application's.
    assert_eq!(k.tap(c::KP_4), "passed: key Move { unit: Character, select: false } cancels=true");
    // With Caps Lock on they are the same keys.
    k.locks(false, true);
    assert_eq!(k.tap(c::KP_5), "kept: command review.current-word x1");
    // Num Lock on: every one of them is the application's, as if Auri were not there.
    k.locks(true, false);
    for code in [c::KP_7, c::KP_5, c::KP_MINUS] {
        assert_eq!(k.tap(code), "passed: key Typing cancels=true", "{code}");
    }
    // Beside the keys of browse mode that type: with Num Lock on a digit of
    // the keypad is typed to Auri like any other, and runs no review command.
    k.mask(REVIEW | TYPING);
    assert_eq!(k.tap(c::KP_7), "kept: typed 7");
    k.locks(false, false);
    assert_eq!(k.tap(c::KP_7), "kept: command review.previous-line x1");
    // A prompt stands alone: there the keypad is the prompt's.
    k.mask(REVIEW | PROMPT);
    assert_eq!(k.tap(c::KP_7), "kept");
    assert_eq!(k.tap(c::KP_2), "kept: command modal.next x1");
}

#[test]
fn quick_presses_of_a_plain_key_are_counted_and_a_held_key_is_one_press() {
    let mut k = Keys::us();
    k.mask(REVIEW);
    assert_eq!(k.tap(c::KP_5), "kept: command review.current-word x1");
    assert_eq!(k.tap(c::KP_5), "kept: command review.current-word x2");
    assert_eq!(k.tap(c::KP_5), "kept: command review.current-word x3");
    // A key that is held down runs its command each time it repeats, and
    // that is one press however long it lasts.
    k.wait(DOUBLE + 100);
    assert_eq!(k.press(c::KP_5), "kept: command review.current-word x1");
    assert_eq!(k.hold(500 + 2 * 33), ["command review.current-word x1"; 3]);
    assert_eq!(k.release(c::KP_5), "");
    // The press that was held began too long ago to be doubled.
    assert_eq!(k.tap(c::KP_5), "kept: command review.current-word x1");
    assert_eq!(k.tap(c::KP_5), "kept: command review.current-word x2");
    // Another key in between starts the count again; so does waiting.
    k.tap(c::A);
    assert_eq!(k.tap(c::KP_5), "kept: command review.current-word x1");
    k.wait(DOUBLE + 100);
    assert_eq!(k.tap(c::KP_5), "kept: command review.current-word x1");
    // The Auri key alone in between, and a chord with it.
    k.tap(c::INSERT);
    assert_eq!(k.tap(c::KP_5), "kept: command review.current-word x1");
    k.press(c::INSERT);
    k.tap(c::T);
    k.release(c::INSERT);
    assert_eq!(k.tap(c::KP_5), "kept: command review.current-word x1");
    // The gap that counts can be changed while Auri runs.
    k.machine.set_window(Duration::from_millis(1000));
    k.wait(600);
    assert_eq!(k.tap(c::KP_5), "kept: command review.current-word x2", "slower presses count once the gap is longer");
    k.machine.set_window(Duration::from_millis(100));
    k.wait(200);
    assert_eq!(k.tap(c::KP_5), "kept: command review.current-word x1", "and no longer once it is shorter");
    // The same key running another command (a group was switched in between) is no second press of it.
    k.machine.set_window(Duration::from_millis(DOUBLE));
    k.mask(MOVING);
    assert_eq!(k.tap(c::DOWN), "kept: command browse.next x1");
    k.mask(PROMPT);
    assert_eq!(k.tap(c::DOWN), "kept: command modal.next x1");
}

#[test]
fn turkish_letters_and_what_altgr_types_reach_the_prompt() {
    let mut k = Keys::new("tr", "", "", &[AuriKey::Insert]);
    k.mask(PROMPT);
    // The keys of ı i ş ğ ü ö ç, by where they are, and e.
    let letters = [c::I, c::APOSTROPHE, c::SEMICOLON, c::LEFT_BRACE, c::RIGHT_BRACE, c::COMMA, c::DOT, c::E];
    assert_eq!(typed(&mut k, &letters), "ıişğüöçe");
    k.press(c::LEFT_SHIFT);
    assert_eq!(typed(&mut k, &letters), "IİŞĞÜÖÇE");
    k.release(c::LEFT_SHIFT);
    // The third level: AltGr goes on to the application, what it types with a key does not.
    assert_eq!(k.press(c::RIGHT_ALT), "passed: key Modifier cancels=false");
    assert_eq!(typed(&mut k, &[c::Q, c::E]), "@€");
    // A dead key types nothing by itself, and does not reach the application either.
    assert_eq!(k.tap(c::SLASH), "kept");
    k.release(c::RIGHT_ALT);
    // Caps Lock: the capital of i is İ, that of ı is I.
    k.locks(false, true);
    assert_eq!(typed(&mut k, &[c::I, c::APOSTROPHE, c::SEMICOLON, c::N1]), "IİŞ1");
    k.press(c::RIGHT_ALT);
    assert_eq!(typed(&mut k, &[c::Q]), "@");
    k.release(c::RIGHT_ALT);
    k.locks(false, false);
    // Among the single letters of browse mode: with AltGr the key types
    // what its third level holds, and is no command of its letter.
    k.mask(TYPING);
    assert_eq!(k.tap(c::X), "kept: command nav.check-box.next x1");
    k.press(c::RIGHT_ALT);
    let third = k.tap(c::X);
    assert!(third.starts_with("kept: typed "), "{third}");
    k.release(c::RIGHT_ALT);
    // The prompt closes: the letters are the application's again, and nothing says which.
    k.mask(0);
    assert_eq!(k.tap(c::I), "passed: key Typing cancels=true");
    assert_eq!(k.tap(c::LEFT_BRACE), "passed: key Typing cancels=true");
    k.press(c::RIGHT_ALT);
    assert_eq!(k.tap(c::Q), "passed: key Typing cancels=true");
}

#[test]
fn the_turkish_f_layout_types_its_letters_where_it_has_them() {
    let mut k = Keys::new("tr", "f", "", &[AuriKey::Insert]);
    k.mask(PROMPT);
    // ğ ı i ü ş are on other keys than on the Q layout.
    let letters = [c::E, c::R, c::S, c::G, c::APOSTROPHE];
    assert_eq!(typed(&mut k, &letters), "ğıiüş");
    k.press(c::RIGHT_SHIFT);
    assert_eq!(typed(&mut k, &letters), "ĞIİÜŞ");
    k.release(c::RIGHT_SHIFT);
    k.locks(false, true);
    assert_eq!(typed(&mut k, &letters), "ĞIİÜŞ");
    // The commands on letters follow the letters: q is where the layout has it.
    k.locks(false, false);
    k.press(c::INSERT);
    assert_eq!(k.tap(c::Q), "kept: unbound", "this key is f here");
    assert_eq!(k.tap(c::A), "kept: unbound", "and this one u");
    k.release(c::INSERT);
}

#[test]
fn a_key_that_begins_a_composed_character_is_kept_and_types_nothing() {
    // The international variant of the American layout: the apostrophe is a dead key.
    let mut k = Keys::new("us", "intl", "", &[AuriKey::Insert]);
    k.mask(TYPING);
    assert_eq!(k.tap(c::APOSTROPHE), "kept");
    assert_eq!(k.tap(c::Z), "kept: typed z");
    k.mask(0);
    assert_eq!(k.tap(c::APOSTROPHE), "passed: key Other cancels=true");
}

#[test]
fn a_character_auri_types_for_itself_does_what_its_key_would_do() {
    let mut k = Keys::us();
    // No group on: the application's.
    assert_eq!(k.machine.for_auri(c::H, false, false, 'h'), None);
    // A key of browse mode runs its command, with Shift its other one; a key it does not bind is the application's.
    k.mask(MOVING);
    assert_eq!(k.machine.for_auri(c::H, false, false, 'h'), Some(Meaning::Command("nav.heading.next".into())));
    assert_eq!(k.machine.for_auri(c::H, true, false, 'H'), Some(Meaning::Command("nav.heading.previous".into())));
    assert_eq!(k.machine.for_auri(c::Z, false, false, 'z'), None);
    // A group that takes characters gets the ones no command is bound to.
    k.mask(MOVING | TYPING);
    assert_eq!(k.machine.for_auri(c::Z, false, false, 'z'), Some(Meaning::Typed('z')));
    assert_eq!(k.machine.for_auri(c::H, false, true, '@'), Some(Meaning::Typed('@')), "what AltGr types is no command");
}

#[test]
fn the_character_a_key_types_for_the_application_is_told_only_while_asked_for() {
    let mut k = Keys::us();
    // Not asked for: that a key was pressed, and what kind, nothing else.
    assert_eq!(k.tap(c::H), "passed: key Typing cancels=true");
    k.machine.set_typed_characters(true);
    assert_eq!(k.tap(c::H), "passed: key Typing cancels=true, typed through h");
    // As the keyboard types it: Shift, Caps Lock.
    k.press(c::LEFT_SHIFT);
    assert_eq!(k.tap(c::H), "passed: key Typing cancels=true, typed through H");
    k.release(c::LEFT_SHIFT);
    k.locks(false, true);
    assert_eq!(k.tap(c::Z), "passed: key Typing cancels=true, typed through Z");
    k.locks(false, false);
    // A shortcut and a key that moves type nothing.
    k.press(c::LEFT_CTRL);
    assert_eq!(k.tap(c::H), "passed: key Shortcut cancels=true");
    k.release(c::LEFT_CTRL);
    assert_eq!(k.tap(c::DOWN), "passed: key Move { unit: Line, select: false } cancels=true");
    // A key Auri holds for itself is typed to Auri, as it was.
    k.mask(TYPING);
    assert!(k.tap(c::Z).starts_with("kept: "), "the key is Auri's");
    k.mask(0);
    // No longer asked for: nothing of it again.
    k.machine.set_typed_characters(false);
    assert_eq!(k.tap(c::H), "passed: key Typing cancels=true");
}

#[test]
fn the_keys_of_a_group_in_front_come_before_those_of_every_other_and_take_nothing_else() {
    let mut k = Keys::us();
    k.mask(MOVING | FRONT);
    assert_eq!(k.tap(c::H), "kept: command resources.cpu x1");
    assert_eq!(k.tap(c::DOWN), "kept: command browse.next x1");
    // With a modifier the key is not one of the group in front: the group behind it has it.
    k.mask(MOVING | FRONT);
    k.press(c::LEFT_SHIFT);
    assert_eq!(k.tap(c::H), "kept: command nav.heading.previous x1");
    k.release(c::LEFT_SHIFT);
    // A key that is nobody's is the application's.
    k.mask(FRONT);
    assert_eq!(k.tap(c::Z), "passed: key Typing cancels=true");
    // Also before a group that stands alone, which goes on silencing the others.
    k.mask(MOVING | PROMPT | FRONT);
    assert_eq!(k.tap(c::ESC), "kept: command resources.exit x1");
    assert_eq!(k.tap(c::DOWN), "kept: command modal.next x1");
    k.mask(MOVING | PROMPT | FRONT);
    assert_eq!(k.tap(c::Z), "kept: typed z");
    assert_eq!(k.tap(c::ESC), "kept: command modal.cancel x1");
}

#[test]
fn any_other_key_ends_a_group_in_front_at_once_and_a_modifier_by_itself_does_not() {
    let mut k = Keys::us();
    for ends in [c::Z, c::DOWN] {
        k.mask(FRONT);
        k.tap(c::LEFT_SHIFT);
        k.tap(c::LEFT_CTRL);
        assert_eq!(k.tap(c::H), "kept: command resources.cpu x1");
        // The state owner has not switched it off yet, and the user types on.
        k.tap(ends);
        assert_eq!(k.tap(c::H), "passed: key Typing cancels=true");
    }
    // Before Auri types something itself.
    k.mask(FRONT);
    k.machine.drop_front();
    assert_eq!(k.tap(c::H), "passed: key Typing cancels=true");
}
