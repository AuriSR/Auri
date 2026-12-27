//! A kept key that is held down: repeated by Auri's own clock, which the
//! tests turn.

use super::*;

/// The delay and the interval a key repeats with until other ones are handed over.
const DELAY: u64 = 500;
const INTERVAL: u64 = 33;

fn nothing() -> Vec<String> {
    Vec::new()
}

#[test]
fn a_kept_key_repeats_after_the_delay_and_at_the_interval_not_when_the_kernel_says() {
    let mut k = Keys::us();
    k.mask(MOVING | TYPING);
    assert_eq!(k.press(c::Z), "kept: typed z");
    // The kernel repeats after a quarter of a second: that is not Auri's time.
    k.wait(250);
    assert_eq!(k.repeat(c::Z), "");
    assert_eq!(k.repeat(c::Z), "");
    // Nothing until the delay is over; then once, and once every interval.
    assert_eq!(k.hold(DELAY - 250 - 21), nothing());
    assert_eq!(k.hold(1), ["typed z"]);
    assert_eq!(k.hold(INTERVAL - 1), nothing());
    assert_eq!(k.hold(1), ["typed z"]);
    assert_eq!(k.hold(3 * INTERVAL), ["typed z"; 3]);
    // Let go of, it repeats no more.
    assert_eq!(k.release(c::Z), "");
    assert_eq!(k.hold(5000), nothing());
    assert_eq!(k.machine.repeat_due(), None);
    // A plain key that is a command runs it again each time, as one press.
    assert_eq!(k.press(c::DOWN), "kept: command browse.next x1");
    assert_eq!(k.hold(DELAY + INTERVAL), ["command browse.next x1"; 2]);
    k.release(c::DOWN);
    // A press that is slightly long is one press: shorter than the delay, it does nothing twice.
    assert_eq!(k.press(c::H), "kept: command nav.heading.next x1");
    assert_eq!(k.hold(300), nothing());
    k.release(c::H);
    assert_eq!(k.hold(5000), nothing());
}

#[test]
fn only_the_key_pressed_last_repeats_and_any_other_key_ends_it() {
    let mut k = Keys::us();
    k.mask(MOVING | TYPING);
    // A key that is passed on, a modifier: the repeating is over, though the key is still down.
    for other in [c::LEFT, c::LEFT_SHIFT] {
        k.press(c::DOWN);
        assert_eq!(k.hold(DELAY), ["command browse.next x1"], "{other}");
        k.press(other);
        assert_eq!(k.hold(5000), nothing(), "{other}");
        k.release(other);
        assert_eq!(k.hold(5000), nothing(), "letting go of the other key brings nothing back");
        k.release(c::DOWN);
    }
    // Another kept key takes its place, with a delay of its own.
    k.press(c::DOWN);
    k.hold(DELAY);
    assert_eq!(k.press(c::Z), "kept: typed z");
    assert_eq!(k.hold(DELAY - 11), nothing());
    assert_eq!(k.hold(11 + INTERVAL), ["typed z"; 2]);
    // Its release ends its own repeating, and not that of the key pressed after it.
    k.release(c::DOWN);
    assert_eq!(k.hold(INTERVAL), ["typed z"]);
    k.release(c::Z);
    assert_eq!(k.hold(5000), nothing());
    // The Auri key ends it too, and a chord with it is one press however long it is held.
    k.press(c::DOWN);
    assert_eq!(k.press(c::INSERT), "kept: modifier held=true");
    assert_eq!(k.hold(5000), nothing());
    assert_eq!(k.press(c::T), "kept: command read.window-title x1");
    assert_eq!(k.hold(5000), nothing());
    k.release(c::T);
    k.release(c::INSERT);
    k.release(c::DOWN);
    // A key that went to the application is the desktop's to repeat.
    assert_eq!(k.press(c::LEFT), "passed: key Move { unit: Character, select: false } cancels=true");
    assert_eq!(k.hold(5000), nothing());
}

#[test]
fn a_key_repeats_only_while_it_still_does_what_it_did() {
    let mut k = Keys::us();
    k.mask(MOVING | TYPING);
    // Its group is switched off while it is held: it types for no one, and not again when the group is back.
    k.press(c::Z);
    assert_eq!(k.hold(DELAY), ["typed z"]);
    k.mask(MOVING);
    assert_eq!(k.hold(5000), nothing());
    k.mask(MOVING | TYPING);
    assert_eq!(k.hold(5000), nothing());
    k.release(c::Z);
    // A shortcut is asked for, or the next key is the application's: no key runs anything meanwhile.
    k.press(c::DOWN);
    let asked = k.machine.start_capture().unwrap();
    assert_eq!(k.hold(5000), nothing());
    drop(asked);
    k.release(c::DOWN);
    let mut k = Keys::us();
    k.mask(MOVING);
    k.press(c::DOWN);
    k.machine.pass_next();
    assert_eq!(k.hold(5000), nothing());
    k.release(c::DOWN);
    // Everything is taken as up: nothing repeats, and the key that comes next starts afresh.
    k.press(c::LEFT);
    k.release(c::LEFT);
    k.press(c::DOWN);
    k.hold(DELAY);
    k.machine.all_up(k.now);
    assert_eq!(k.hold(5000), nothing());
    assert_eq!(k.press(c::DOWN), "kept: command browse.next x1");
    assert_eq!(k.hold(DELAY), ["command browse.next x1"]);
}

#[test]
fn the_delay_and_the_interval_are_the_desktop_s_when_it_hands_them_over() {
    let mut k = Keys::us();
    k.mask(MOVING);
    k.machine.set_repeat(Duration::from_millis(200), Duration::from_millis(10));
    k.press(c::DOWN);
    assert_eq!(k.hold(189), nothing());
    assert_eq!(k.hold(11 + 30), ["command browse.next x1"; 4]);
    k.release(c::DOWN);
    // An interval of zero: no key repeats, and one that did stops.
    k.machine.set_repeat(Duration::from_millis(200), Duration::ZERO);
    k.press(c::DOWN);
    assert_eq!(k.hold(60_000), nothing());
    k.release(c::DOWN);
    k.machine.set_repeat(Duration::from_millis(200), Duration::from_millis(10));
    k.press(c::DOWN);
    assert_eq!(k.hold(200), ["command browse.next x1"]);
    k.machine.set_repeat(Duration::from_millis(200), Duration::ZERO);
    assert_eq!(k.hold(60_000), nothing());
}

#[test]
fn a_repetition_that_comes_late_is_not_made_up_for_by_a_burst() {
    let mut k = Keys::us();
    k.mask(MOVING);
    k.press(c::DOWN);
    // The thread that keeps time was kept from running for two seconds.
    let late = k.now + Duration::from_millis(DELAY + 2000);
    assert_eq!(told(k.machine.repeat_now(late)), ["command browse.next x1"]);
    assert_eq!(told(k.machine.repeat_now(late)), nothing(), "one, not the sixty that were missed");
    assert_eq!(k.machine.repeat_due(), Some(late + Duration::from_millis(INTERVAL)));
    // Asked before its time, it does nothing and keeps its time.
    assert_eq!(told(k.machine.repeat_now(late + Duration::from_millis(INTERVAL - 1))), nothing());
    assert_eq!(told(k.machine.repeat_now(late + Duration::from_millis(INTERVAL))), ["command browse.next x1"]);
}
