//! What the client does with the pointer, and the wheels of the keyboards.

use super::*;
use crate::axes::{Axis, Turn};
use auri_inputd_proto::keys::EMERGENCY;
use auri_inputd_proto::{Button, Direction, Point, Pointed, Released, POINT_BURST, POINT_PER_SECOND, VIRTUAL_SETTLE};

const HERE: Point = Point::MoveTo { x: 100, y: 200 };
const PRESS: Point = Point::Button { button: Button::Left, pressed: true };
const RELEASE: Point = Point::Button { button: Button::Left, pressed: false };

/// What was written to the virtual pointing device.
fn pointed(actions: &[Action]) -> Vec<Point> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Point { act } => Some(*act),
            _ => None,
        })
        .collect()
}

impl Rig {
    /// Asks for something to be done with the pointer: the answer, and what was done.
    fn point(&mut self, act: Point) -> (Pointed, Vec<Point>) {
        let actions = self.say(ClientMessage::Point { tag: 6, act });
        match said(&actions).as_slice() {
            [HelperMessage::Pointed { tag: 6, outcome }] => (*outcome, pointed(&actions)),
            other => panic!("one answer, with the tag of the question: {other:?}"),
        }
    }

    /// A rig whose client has the pointer, and the left button down.
    fn dragging() -> Rig {
        let mut rig = Rig::capturing_with(Features::POINTER);
        assert_eq!(rig.point(PRESS), (Pointed::Done, vec![PRESS]));
        rig
    }
}

#[test]
fn the_pointing_device_is_made_for_a_client_that_asked_for_it_and_for_no_other() {
    let mut rig = Rig::served();
    assert!(!rig.say(ClientMessage::Start).contains(&Action::MakePointer));
    rig.pass(VIRTUAL_SETTLE);
    assert_eq!(rig.point(HERE), (Pointed::Unavailable, vec![]));

    let mut rig = Rig::new();
    rig.features = Features::POINTER;
    let welcome = rig.welcome(CLIENT, 1000, true);
    assert!(matches!(said(&welcome).as_slice(), [HelperMessage::Welcome { features: Features::POINTER, .. }]), "{welcome:?}");
    assert_eq!(rig.say(ClientMessage::Start), [Action::Watch, Action::MakeVirtual, Action::MakePointer]);
    assert_eq!(rig.point(HERE), (Pointed::NotCapturing, vec![]));
    rig.pass(VIRTUAL_SETTLE);
    assert_eq!(rig.point(HERE), (Pointed::Done, vec![HERE]));
    // It goes with its client.
    let gone = rig.give(Input::Disconnected { conn: CLIENT });
    assert!(gone.contains(&Action::DropPointer) && gone.contains(&Action::DropVirtual), "{gone:?}");
}

#[test]
fn what_the_helper_does_not_know_is_not_granted() {
    let mut rig = Rig::new();
    rig.features = Features::from_bits(0xffff_0001);
    let welcome = rig.welcome(CLIENT, 1000, true);
    assert!(matches!(said(&welcome).as_slice(), [HelperMessage::Welcome { features: Features::POINTER, .. }]), "{welcome:?}");
}

#[test]
fn a_pointing_device_that_fails_takes_no_key_with_it() {
    let mut rig = Rig::new();
    rig.features = Features::POINTER;
    rig.pointer_works = false;
    rig.welcome(CLIENT, 1000, true);
    rig.say(ClientMessage::Start);
    rig.give(Input::Appeared { device: KEYBOARD, name: "keyboard".into(), kind: Kind::Keyboard });
    rig.pass(VIRTUAL_SETTLE);
    assert!(rig.core.holds_keyboards(), "the keys do not wait for the pointer");
    assert_eq!(rig.point(HERE), (Pointed::Unavailable, vec![]));

    // One that breaks later is taken away, and the keys stay.
    let mut rig = Rig::dragging();
    assert_eq!(rig.give(Input::Pointer { ready: false }), [Action::DropPointer]);
    assert_eq!(rig.point(HERE), (Pointed::Unavailable, vec![]));
    assert!(rig.core.holds_keyboards());
    // It is made anew when the keyboards are taken anew, with no button down.
    rig.say(ClientMessage::Stop);
    assert!(rig.say(ClientMessage::Start).contains(&Action::MakePointer));
    rig.pass_alive(VIRTUAL_SETTLE);
    assert_eq!(rig.point(PRESS), (Pointed::Done, vec![PRESS]));
}

#[test]
fn the_desktop_has_its_time_for_the_pointing_device_too() {
    let mut rig = Rig::capturing_with(Features::POINTER);
    rig.give(Input::Pointer { ready: false });
    rig.say(ClientMessage::Stop);
    // The virtual keyboard has been there all along: the keys are back at once, the pointer is not.
    rig.say(ClientMessage::Start);
    rig.give(Input::Appeared { device: KEYBOARD, name: "keyboard".into(), kind: Kind::Keyboard });
    assert!(rig.core.holds_keyboards());
    assert_eq!(rig.point(HERE), (Pointed::NotReady, vec![]));
    rig.pass_alive(VIRTUAL_SETTLE);
    assert_eq!(rig.point(HERE), (Pointed::Done, vec![HERE]));
}

#[test]
fn a_place_the_pointer_was_put_at_already_is_told_again_by_a_step_aside() {
    let mut rig = Rig::capturing_with(Features::POINTER);
    // A new device stands at 0, 0 for the kernel.
    let corner = Point::MoveTo { x: 0, y: 0 };
    assert_eq!(rig.point(corner), (Pointed::Done, vec![Point::MoveTo { x: 1, y: 0 }, corner]));
    assert_eq!(rig.point(HERE), (Pointed::Done, vec![HERE]));
    assert_eq!(rig.point(HERE), (Pointed::Done, vec![Point::MoveTo { x: 99, y: 200 }, HERE]));
}

#[test]
fn a_button_is_down_once_and_goes_up_only_when_it_is_down() {
    let mut rig = Rig::dragging();
    assert_eq!(rig.point(PRESS), (Pointed::Refused, vec![]));
    let middle = Point::Button { button: Button::Middle, pressed: true };
    assert_eq!(rig.point(middle), (Pointed::Done, vec![middle]), "each button is on its own");
    assert_eq!(rig.point(RELEASE), (Pointed::Done, vec![RELEASE]));
    assert_eq!(rig.point(RELEASE), (Pointed::Refused, vec![]));
}

#[test]
fn a_button_that_is_down_goes_up_whenever_the_helper_lets_go() {
    let endings = [
        Input::Message { conn: CLIENT, message: ClientMessage::Stop },
        Input::Disconnected { conn: CLIENT },
        Input::Malformed { conn: CLIENT },
        Input::Session { conn: CLIENT, front: false },
        Input::Sleep { coming: true },
        Input::Virtual { ready: false },
        Input::Shutdown,
    ];
    for ending in endings {
        let mut rig = Rig::dragging();
        assert_eq!(pointed(&rig.give(ending.clone())), [RELEASE], "{ending:?}");
        assert_eq!(pointed(&rig.give(Input::Shutdown)), [], "once: {ending:?}");
    }
    // The client falls silent.
    let mut rig = Rig::dragging();
    assert_eq!(pointed(&rig.pass(ms(5000))), [RELEASE]);
    // The emergency chord.
    let mut rig = Rig::dragging();
    let last = EMERGENCY.iter().map(|key| rig.press(*key)).last().unwrap();
    assert_eq!(pointed(&last), [RELEASE]);
    assert!(said(&last).contains(&HelperMessage::Released { reason: Released::Emergency }));
    assert_eq!(rig.point(HERE), (Pointed::NotCapturing, vec![]));
}

#[test]
fn too_much_at_once_is_refused_and_letting_go_of_a_button_never() {
    let mut rig = Rig::dragging();
    let notch = Point::Wheel { direction: Direction::Down };
    let done = (0..POINT_BURST * 2).take_while(|_| rig.point(notch).0 == Pointed::Done).count();
    assert_eq!(done, usize::try_from(POINT_BURST).unwrap() - 1, "the press was the first");
    assert_eq!(rig.point(HERE), (Pointed::TooMany, vec![]));
    assert_eq!(rig.point(RELEASE), (Pointed::Done, vec![RELEASE]));
    // Over time there is room again.
    rig.pass(Duration::from_secs(1) / POINT_PER_SECOND);
    assert_eq!(rig.point(HERE), (Pointed::Done, vec![HERE]));
    assert_eq!(rig.point(notch), (Pointed::TooMany, vec![]));
}

#[test]
fn what_is_turned_on_a_held_keyboard_goes_on_to_the_desktop_at_once() {
    let turns = vec![Turn { axis: Axis::Volume, value: 12 }];
    let turned = |device| Input::Turned { device, turns: turns.clone() };
    let mut rig = Rig::capturing();
    // Also while a key waits for its verdict: nobody is asked about a wheel.
    rig.press(30);
    assert_eq!(rig.give(turned(KEYBOARD)), [Action::Turn { turns: turns.clone() }]);
    assert_eq!(rig.give(turned(KEYBOARD + 1)), [], "a keyboard nobody has heard of");
    // One that is not held is read by the desktop itself.
    rig.grabs.insert(2, GrabOutcome::KeysDown);
    rig.give(Input::Appeared { device: 2, name: "second".into(), kind: Kind::Keyboard });
    assert_eq!(rig.give(turned(2)), []);
    rig.say(ClientMessage::Stop);
    assert_eq!(rig.give(turned(KEYBOARD)), []);
}
