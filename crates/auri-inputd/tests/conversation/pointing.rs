//! The pointer and the wheels.

use super::support::{Client, Helper, Script};
use auri_inputd_proto::{Button, ClientMessage, Direction, Features, HelperMessage, Point, Pointed};

/// Asks for something to be done with the pointer: the answer.
async fn point(client: &mut Client, tag: u32, act: Point) -> Pointed {
    client.say(ClientMessage::Point { tag, act }).await;
    match client.hear().await {
        HelperMessage::Pointed { tag: answered, outcome } if answered == tag => outcome,
        other => panic!("the answer to {tag}: {other:?}"),
    }
}

#[tokio::test]
async fn a_client_that_asked_for_the_pointer_moves_clicks_and_scrolls() {
    let helper = Helper::start().await;
    let mut script = Script::connect(&helper).await;
    let (mut client, _) = Client::capturing_with(&helper, Features::ALL).await;
    script.reads(&["grabbed"]).await;
    let press = |pressed| Point::Button { button: Button::Right, pressed };
    for (tag, act) in [
        (1, Point::MoveTo { x: 300, y: 65535 }),
        (2, press(true)),
        (3, press(false)),
        (4, Point::Wheel { direction: Direction::Up }),
        (5, press(true)),
    ] {
        assert_eq!(point(&mut client, tag, act).await, Pointed::Done, "{act:?}");
    }
    script.reads(&["point 300 65535", "button right 1", "button right 0", "wheel up", "button right 1"]).await;
    // The client goes with the button down.
    drop(client);
    script.reads(&["button right 0", "ungrabbed"]).await;
}

#[tokio::test]
async fn a_client_from_before_the_pointer_gets_its_keys_and_no_pointer() {
    let helper = Helper::start().await;
    let (mut client, _) = Client::capturing(&helper).await;
    assert_eq!(point(&mut client, 1, Point::MoveTo { x: 1, y: 1 }).await, Pointed::Unavailable);
}

#[tokio::test]
async fn a_wheel_and_a_slider_of_a_held_keyboard_go_on_to_the_desktop() {
    let helper = Helper::start().await;
    let mut script = Script::connect(&helper).await;
    let (_client, _) = Client::capturing(&helper).await;
    script.reads(&["grabbed"]).await;
    script.write("turn wheel -1").await;
    script.write("turn volume 500").await;
    script.reads(&["turn wheel -1", "turn volume 500"]).await;
}
