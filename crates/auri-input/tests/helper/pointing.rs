//! The pointer and the wheel, asked of the helper.

use crate::support::*;
use auri_input::helper::{Button, Direction, HelperBackend, Pointer, PointerAct, PointerRefused};
use auri_inputd_proto::{ClientMessage, Features, HelperMessage, Point, Pointed, Released, BUTTON_GAP};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Do this on another thread, while the test is the helper.
fn doing(pointer: &Pointer, act: PointerAct) -> JoinHandle<Result<(), PointerRefused>> {
    let pointer = pointer.clone();
    std::thread::spawn(move || pointer.act(act))
}

/// Hear what is to be done with the pointer, and answer it.
fn answer(helper: &mut Served, outcome: Pointed) -> Point {
    match helper.hear() {
        ClientMessage::Point { tag, act } => {
            helper.say(HelperMessage::Pointed { tag, outcome });
            act
        }
        other => panic!("something for the pointer was expected, not {other:?}"),
    }
}

fn with_pointer(fake: &Fake) -> (HelperBackend, Served, Pointer) {
    let (backend, helper, _) = started(fake);
    let pointer = backend.pointer().expect("the helper has a pointer");
    (backend, helper, pointer)
}

const PRESSED: Point = Point::Button { button: Button::Left, pressed: true };
const RELEASED: Point = Point::Button { button: Button::Left, pressed: false };

#[test]
fn what_is_asked_of_the_pointer_is_done_in_order_and_answered() {
    let fake = Fake::new();
    let (_backend, mut helper, pointer) = with_pointer(&fake);
    let acts = [
        (PointerAct::MoveTo { x: 100, y: 65535 }, vec![Point::MoveTo { x: 100, y: 65535 }]),
        (PointerAct::Click(Button::Left), vec![PRESSED, RELEASED]),
        (PointerAct::Press(Button::Left), vec![PRESSED]),
        (PointerAct::Release(Button::Left), vec![RELEASED]),
        (PointerAct::Wheel(Direction::Down), vec![Point::Wheel { direction: Direction::Down }]),
    ];
    let mut changed: Option<Instant> = None;
    for (act, asked) in acts {
        let done = doing(&pointer, act);
        for expected in asked {
            assert_eq!(answer(&mut helper, Pointed::Done), expected);
            if let Point::Button { .. } = expected {
                // The desktop would take a button that changes again at once for a worn switch.
                assert!(changed.is_none_or(|at| at.elapsed() >= BUTTON_GAP - Duration::from_millis(5)));
                changed = Some(Instant::now());
            }
        }
        assert_eq!(done.join().unwrap(), Ok(()));
    }
}

#[test]
fn nothing_is_clicked_right_after_a_move_that_was_refused() {
    let fake = Fake::new();
    let (_backend, mut helper, pointer) = with_pointer(&fake);
    let moved = doing(&pointer, PointerAct::MoveTo { x: 1, y: 2 });
    answer(&mut helper, Pointed::TooMany);
    assert_eq!(moved.join().unwrap(), Err(PointerRefused::TooMany));
    for act in [PointerAct::Click(Button::Left), PointerAct::Press(Button::Right), PointerAct::Wheel(Direction::Up)] {
        assert_eq!(pointer.act(act), Err(PointerRefused::NotMoved));
    }
    helper.idle(Duration::from_millis(50));
    // Once a move was made, a click is made too.
    let moved = doing(&pointer, PointerAct::MoveTo { x: 1, y: 2 });
    answer(&mut helper, Pointed::Done);
    assert_eq!(moved.join().unwrap(), Ok(()));
    let clicked = doing(&pointer, PointerAct::Click(Button::Left));
    assert_eq!([answer(&mut helper, Pointed::Done), answer(&mut helper, Pointed::Done)], [PRESSED, RELEASED]);
    assert_eq!(clicked.join().unwrap(), Ok(()));
}

#[test]
fn a_helper_that_does_not_answer_is_waited_for_a_moment_and_no_button_stays_down() {
    let fake = Fake::new();
    let (_backend, mut helper, pointer) = with_pointer(&fake);
    for act in [PointerAct::Click(Button::Left), PointerAct::Press(Button::Left)] {
        let before = Instant::now();
        let done = doing(&pointer, act);
        // The press may have been made: it is let go of all the same.
        let heard = [helper.hear(), helper.hear()].map(|m| match m {
            ClientMessage::Point { act, .. } => act,
            other => panic!("{other:?}"),
        });
        assert_eq!(heard, [PRESSED, RELEASED]);
        assert_eq!(done.join().unwrap(), Err(PointerRefused::NoAnswer));
        assert!(before.elapsed() < Duration::from_secs(2));
    }
    // A press that was refused has nothing to let go of.
    let clicked = doing(&pointer, PointerAct::Click(Button::Left));
    assert_eq!(answer(&mut helper, Pointed::NotReady), PRESSED);
    assert_eq!(clicked.join().unwrap(), Err(PointerRefused::NotReady));
    helper.idle(Duration::from_millis(100));
}

#[test]
fn a_button_that_the_helper_let_go_of_by_itself_counts_as_let_go_of() {
    let fake = Fake::new();
    let (_backend, mut helper, pointer) = with_pointer(&fake);
    // Another console was in front for a while: the helper has the button up, and Auri takes it for down.
    let released = doing(&pointer, PointerAct::Release(Button::Left));
    assert_eq!(answer(&mut helper, Pointed::Refused), RELEASED);
    assert_eq!(released.join().unwrap(), Ok(()));
    // The other way round it matters: what is down already was not pressed here.
    let pressed = doing(&pointer, PointerAct::Press(Button::Left));
    assert_eq!(answer(&mut helper, Pointed::Refused), PRESSED);
    assert_eq!(pressed.join().unwrap(), Err(PointerRefused::NoChange));
    helper.idle(Duration::from_millis(50));
}

#[test]
fn the_pointer_is_only_there_while_the_helper_gives_it() {
    let fake = Fake::new();
    // A helper that has the keys to give and no pointer.
    let (backend, ..) = start_with(&fake, config(fake.place.socket.clone(), "us"), |helper| {
        helper.features = Features::PROGRAMS;
        helper.admit();
    });
    assert!(backend.expect("the backend starts").pointer().is_none());
    // The user took the keyboards back: nothing is asked of it any more.
    let (backend, mut helper, rx) = started(&fake);
    let pointer = backend.pointer().unwrap();
    helper.say(HelperMessage::Released { reason: Released::Emergency });
    assert_eq!(told(&rx, 1), ["panic"]);
    assert_eq!(pointer.act(PointerAct::Click(Button::Left)), Err(PointerRefused::NotServed));
    helper.idle(Duration::from_millis(50));
    // It goes away while it is asked: nobody waits for it any longer.
    let (_backend, mut helper, pointer) = with_pointer(&fake);
    let moved = doing(&pointer, PointerAct::MoveTo { x: 1, y: 1 });
    helper.hear();
    helper.hang_up();
    assert_eq!(moved.join().unwrap(), Err(PointerRefused::NotServed));
    assert_eq!(pointer.act(PointerAct::Release(Button::Left)), Err(PointerRefused::NotServed));
}
