//! The whole conversation of the protocol, over real sockets: the server
//! and the core as the helper runs them, a client that speaks the protocol
//! crate, and the test bench in place of the keyboards.

#[path = "conversation/client.rs"]
mod client;
#[path = "conversation/pointing.rs"]
mod pointing;
mod support;

use auri_inputd_proto::keys::{ESC, LEFT_CTRL, LEFT_SHIFT, RIGHT_SHIFT, SYSRQ};
use auri_inputd_proto::{
    ClientMessage, DeviceState, Emitted, Features, Goodbye, HelperMessage, KeyValue, Released, EMIT_BURST, HEARTBEAT_INTERVAL,
    HEARTBEAT_TIMEOUT, PROTOCOL_VERSION, VERDICT_TIMEOUT,
};
use std::time::{Duration, Instant};
use support::{Client, Helper, Script, SETTLE};

const A: u16 = 30;
const S: u16 = 31;
const D: u16 = 32;
const C: u16 = 46;

fn press(seq: u32, device: u32, code: u16) -> HelperMessage {
    HelperMessage::Key { seq, device, code, value: KeyValue::Press, asks: true }
}

fn release(seq: u32, device: u32, code: u16) -> HelperMessage {
    HelperMessage::Key { seq, device, code, value: KeyValue::Release, asks: false }
}

fn millis(time: Duration) -> u16 {
    u16::try_from(time.as_millis()).unwrap()
}

/// Asks for a key to be typed: the answer.
async fn emit(client: &mut Client, tag: u32, code: u16, pressed: bool) -> Emitted {
    client.say(ClientMessage::Emit { tag, code, pressed }).await;
    match client.hear().await {
        HelperMessage::Emitted { tag: answered, outcome } if answered == tag => outcome,
        other => panic!("the answer to {tag}: {other:?}"),
    }
}

async fn goodbye(client: &mut Client) -> Goodbye {
    match client.hear().await {
        HelperMessage::Goodbye { reason, .. } => {
            client.ended().await;
            reason
        }
        other => panic!("a goodbye was expected: {other:?}"),
    }
}

#[tokio::test]
async fn a_client_is_welcomed_with_the_times_of_the_protocol() {
    let helper = Helper::start().await;
    let mut client = Client::connect(&helper).await;
    client.say(ClientMessage::Hello { version: PROTOCOL_VERSION, features: Features::NONE }).await;
    let welcome = HelperMessage::Welcome {
        version: PROTOCOL_VERSION,
        verdict_ms: millis(VERDICT_TIMEOUT),
        heartbeat_ms: millis(HEARTBEAT_INTERVAL),
        silence_ms: millis(HEARTBEAT_TIMEOUT),
        features: Features::NONE,
    };
    assert_eq!(client.hear().await, welcome);
    client.say(ClientMessage::Heartbeat { count: 7 }).await;
    assert_eq!(client.hear().await, HelperMessage::Heartbeat { count: 7 });
}

#[tokio::test]
async fn what_is_not_the_greeting_is_answered_with_a_goodbye_and_the_connection_closed() {
    let helper = Helper::start().await;
    let mut old = Client::connect(&helper).await;
    old.say(ClientMessage::Hello { version: PROTOCOL_VERSION + 1, features: Features::NONE }).await;
    assert_eq!(goodbye(&mut old).await, Goodbye::Version);
    let mut hasty = Client::connect(&helper).await;
    hasty.say(ClientMessage::Start).await;
    assert_eq!(goodbye(&mut hasty).await, Goodbye::Malformed);
    // A frame that is no message at all, and a frame of no bytes.
    for bytes in [&[1u8, 0x7f][..], &[0u8][..], &[3u8, 0x01, 1][..]] {
        let mut wrong = Client::connect(&helper).await;
        wrong.say_raw(bytes).await;
        if bytes.len() < 1 + usize::from(bytes[0]) {
            // Half a frame is no frame yet: the helper waits for the rest,
            // and gives up when no Hello has come in time.
            assert_eq!(goodbye(&mut wrong).await, Goodbye::Silent);
        } else {
            assert_eq!(goodbye(&mut wrong).await, Goodbye::Malformed);
        }
    }
    // A served client that sends what is no message is let go of as well.
    let mut script = Script::connect(&helper).await;
    let (mut client, _) = Client::capturing(&helper).await;
    script.reads(&["grabbed"]).await;
    client.say_raw(&[2, 0x02, 0x00]).await;
    assert_eq!(goodbye(&mut client).await, Goodbye::Malformed);
    script.reads(&["ungrabbed"]).await;
}

#[tokio::test]
async fn start_takes_the_keyboard_and_tells_of_it_and_of_the_lights() {
    let helper = Helper::start().await;
    let mut script = Script::connect(&helper).await;
    let begun = Instant::now();
    let (mut client, _keyboard) = Client::capturing(&helper).await;
    assert!(begun.elapsed() >= SETTLE, "the desktop was given its time first");
    script.reads(&["grabbed"]).await;
    script.write("leds 2").await;
    assert_eq!(client.hear().await, HelperMessage::Locks { num: false, caps: true, scroll: false });
    script.write("leds 7").await;
    assert_eq!(client.hear().await, HelperMessage::Locks { num: true, caps: true, scroll: true });
    // A script that connects now is told where things stand.
    let mut late = Script::connect_any(&helper).await;
    assert_eq!(late.line().await, "grabbed");
}

#[tokio::test]
async fn the_keyboard_is_not_taken_while_one_of_its_keys_is_down() {
    let helper = Helper::start().await;
    let mut script = Script::connect(&helper).await;
    script.key(A, 1).await;
    let mut client = Client::welcome(&helper).await;
    client.say(ClientMessage::Start).await;
    assert!(matches!(client.hear().await, HelperMessage::Locks { .. }));
    script.reads_nothing(SETTLE * 5).await;
    client.hears_nothing(SETTLE).await;
    script.key(A, 0).await;
    script.reads(&["grabbed"]).await;
    assert!(matches!(client.hear().await, HelperMessage::Device { state: DeviceState::Held, .. }));
    // The key that was down before belonged to the desktop: nothing of it
    // is told or typed.
    script.key(S, 1).await;
    assert!(matches!(client.hear().await, HelperMessage::Key { seq: 1, code: S, value: KeyValue::Press, asks: true, .. }));
}

#[tokio::test]
async fn a_kept_key_is_never_typed_and_passed_keys_are_typed_in_the_order_typed() {
    let helper = Helper::start().await;
    let mut script = Script::connect(&helper).await;
    let (mut client, keyboard) = Client::capturing(&helper).await;
    script.reads(&["grabbed"]).await;
    for code in [A, S, D] {
        script.key(code, 1).await;
    }
    for (seq, code) in [(1, A), (2, S), (3, D)] {
        assert_eq!(client.hear().await, press(seq, keyboard, code));
    }
    // The answers come in the wrong order: the last key first, the middle
    // one kept. Nothing is typed until the first is decided.
    client.say(ClientMessage::Verdict { seq: 3, keep: false }).await;
    client.say(ClientMessage::Verdict { seq: 2, keep: true }).await;
    script.reads_nothing(Duration::from_millis(40)).await;
    client.say(ClientMessage::Verdict { seq: 1, keep: false }).await;
    script.reads(&["out 30 1", "out 32 1"]).await;
    // A repeat is told and not typed; releases follow their press.
    script.key(A, 2).await;
    assert_eq!(client.hear().await, HelperMessage::Key { seq: 4, device: keyboard, code: A, value: KeyValue::Repeat, asks: false });
    for code in [S, A, D] {
        script.key(code, 0).await;
    }
    for (seq, code) in [(5, S), (6, A), (7, D)] {
        assert_eq!(client.hear().await, release(seq, keyboard, code));
    }
    script.reads(&["out 30 0", "out 32 0"]).await;
    script.reads_nothing(Duration::from_millis(40)).await;
}

#[tokio::test]
async fn a_press_that_is_not_answered_is_passed_on_at_its_bound() {
    let helper = Helper::start().await;
    let mut script = Script::connect(&helper).await;
    let (mut client, keyboard) = Client::capturing(&helper).await;
    script.reads(&["grabbed"]).await;
    let pressed = Instant::now();
    script.key(A, 1).await;
    assert_eq!(client.hear().await, press(1, keyboard, A));
    assert_eq!(client.hear().await, HelperMessage::Expired { seq: 1 });
    assert!(pressed.elapsed() >= VERDICT_TIMEOUT - Duration::from_millis(5), "not before its time: {:?}", pressed.elapsed());
    script.reads(&["out 30 1"]).await;
    // The verdict that comes after all changes nothing.
    client.say(ClientMessage::Verdict { seq: 1, keep: true }).await;
    script.key(A, 0).await;
    script.reads(&["out 30 0"]).await;
}

#[tokio::test]
async fn the_emergency_chord_gives_the_keyboard_back() {
    let helper = Helper::start().await;
    let mut script = Script::connect(&helper).await;
    let (mut client, keyboard) = Client::capturing(&helper).await;
    script.reads(&["grabbed"]).await;
    script.key(LEFT_SHIFT, 1).await;
    assert_eq!(client.hear().await, press(1, keyboard, LEFT_SHIFT));
    client.say(ClientMessage::Verdict { seq: 1, keep: false }).await;
    script.reads(&["out 42 1"]).await;
    script.key(RIGHT_SHIFT, 1).await;
    assert_eq!(client.hear().await, press(2, keyboard, RIGHT_SHIFT));
    // The client answers nothing more: the chord does not need it.
    script.key(ESC, 1).await;
    script.reads(&["out 42 0", "ungrabbed"]).await;
    assert_eq!(client.hear().await, HelperMessage::Device { id: keyboard, state: DeviceState::Gone, name: auri_inputd::bench::KEYBOARD_NAME.into() });
    assert_eq!(client.hear().await, HelperMessage::Released { reason: Released::Emergency });
    // The right Shift waited for a verdict: it is dropped, not typed. And
    // nothing is taken again by itself.
    for code in [ESC, RIGHT_SHIFT, LEFT_SHIFT] {
        script.key(code, 0).await;
    }
    script.reads_nothing(SETTLE * 5).await;
    client.hears_nothing(Duration::from_millis(20)).await;
    // Only when it is asked to.
    client.say(ClientMessage::Start).await;
    script.reads(&["grabbed"]).await;
}

#[tokio::test]
async fn stop_gives_the_keyboard_back_and_types_what_still_waited() {
    let helper = Helper::start().await;
    let mut script = Script::connect(&helper).await;
    let (mut client, keyboard) = Client::capturing(&helper).await;
    script.reads(&["grabbed"]).await;
    // Control is held and passed on, C still waits for its verdict.
    script.key(LEFT_CTRL, 1).await;
    assert_eq!(client.hear().await, press(1, keyboard, LEFT_CTRL));
    client.say(ClientMessage::Verdict { seq: 1, keep: false }).await;
    script.reads(&["out 29 1"]).await;
    script.key(C, 1).await;
    assert_eq!(client.hear().await, press(2, keyboard, C));
    client.say(ClientMessage::Stop).await;
    // What waited is typed whole while Control is still down, so that the
    // application gets Control+C; then what is down goes up, and only then
    // the keyboard goes back.
    script.reads(&["out 46 1", "out 46 0", "out 29 0", "ungrabbed"]).await;
    assert!(matches!(client.hear().await, HelperMessage::Device { state: DeviceState::Gone, .. }));
    assert_eq!(client.hear().await, HelperMessage::Released { reason: Released::Stopped });
    // A key typed now is the desktop's.
    script.key(C, 0).await;
    script.key(S, 1).await;
    client.hears_nothing(Duration::from_millis(50)).await;
}

#[tokio::test]
async fn a_client_that_leaves_has_what_waited_typed_with_its_modifiers_too() {
    let helper = Helper::start().await;
    let mut script = Script::connect(&helper).await;
    let (mut client, keyboard) = Client::capturing(&helper).await;
    script.reads(&["grabbed"]).await;
    // Neither Control nor C is answered: both wait when the client goes.
    script.key(LEFT_CTRL, 1).await;
    script.key(C, 1).await;
    assert_eq!(client.hear().await, press(1, keyboard, LEFT_CTRL));
    assert_eq!(client.hear().await, press(2, keyboard, C));
    drop(client);
    script.reads(&["out 29 1", "out 46 1", "out 46 0", "out 29 0", "ungrabbed"]).await;
}

#[tokio::test]
async fn a_client_that_disconnects_is_let_go_of_and_its_keys_released() {
    let helper = Helper::start().await;
    let mut script = Script::connect(&helper).await;
    let (mut client, keyboard) = Client::capturing(&helper).await;
    script.reads(&["grabbed"]).await;
    script.key(A, 1).await;
    assert_eq!(client.hear().await, press(1, keyboard, A));
    client.say(ClientMessage::Verdict { seq: 1, keep: false }).await;
    script.reads(&["out 30 1"]).await;
    drop(client);
    script.reads(&["out 30 0", "ungrabbed"]).await;
    // The helper serves the next client.
    script.key(A, 0).await;
    let (_next, _) = Client::capturing(&helper).await;
    script.reads(&["grabbed"]).await;
}

#[tokio::test]
async fn a_client_that_falls_silent_is_let_go_of() {
    let helper = Helper::start().await;
    let mut script = Script::connect(&helper).await;
    let (mut client, _) = Client::capturing(&helper).await;
    script.reads(&["grabbed"]).await;
    // Alive for longer than the silence that is allowed, by saying something.
    let begun = Instant::now();
    let mut count = 0;
    while begun.elapsed() < HEARTBEAT_TIMEOUT + HEARTBEAT_INTERVAL {
        count += 1;
        client.say(ClientMessage::Heartbeat { count }).await;
        assert_eq!(client.hear().await, HelperMessage::Heartbeat { count });
        tokio::time::sleep(HEARTBEAT_INTERVAL).await;
    }
    // Then silent.
    let silent_since = Instant::now();
    assert_eq!(goodbye(&mut client).await, Goodbye::Silent);
    assert!(silent_since.elapsed() >= HEARTBEAT_TIMEOUT - HEARTBEAT_INTERVAL - Duration::from_millis(50), "{:?}", silent_since.elapsed());
    script.reads(&["ungrabbed"]).await;
}

#[tokio::test]
async fn keys_are_typed_for_the_client_within_the_rules() {
    let helper = Helper::start().await;
    let mut script = Script::connect(&helper).await;
    let mut client = Client::welcome(&helper).await;
    assert_eq!(emit(&mut client, 1, A, true).await, Emitted::NotCapturing);
    client.say(ClientMessage::Start).await;
    assert!(matches!(client.hear().await, HelperMessage::Locks { .. }));
    assert!(matches!(client.hear().await, HelperMessage::Device { state: DeviceState::Held, .. }));
    script.reads(&["grabbed"]).await;

    assert_eq!(emit(&mut client, 2, A, true).await, Emitted::Out);
    assert_eq!(emit(&mut client, 3, A, true).await, Emitted::RefusedKey, "it is down already");
    assert_eq!(emit(&mut client, 4, S, false).await, Emitted::RefusedKey, "it is not down");
    assert_eq!(emit(&mut client, 5, SYSRQ, true).await, Emitted::RefusedKey, "the machine's own key");
    assert_eq!(emit(&mut client, 6, 0x110, true).await, Emitted::RefusedKey, "a button");
    assert_eq!(emit(&mut client, 7, A, false).await, Emitted::Out);
    script.reads(&["out 30 1", "out 30 0"]).await;

    // Far more keys at once than the client may have typed at once.
    let mut typed = 2;
    let mut too_many = 0;
    let mut down = false;
    for tag in 100..100 + 2 * EMIT_BURST {
        match emit(&mut client, tag, D, !down).await {
            Emitted::Out => {
                typed += 1;
                down = !down;
            }
            Emitted::TooMany => too_many += 1,
            other => panic!("{other:?}"),
        }
    }
    assert!(too_many > 0, "the helper said stop");
    assert!(typed <= EMIT_BURST + EMIT_BURST / 4, "and not much later than at the burst: {typed}");
    // What was typed for the client and is still down goes up when the helper lets go.
    client.say(ClientMessage::Stop).await;
    let mut last = String::new();
    loop {
        let line = script.line().await;
        if line == "ungrabbed" {
            break;
        }
        last = line;
    }
    assert_eq!(last, "out 32 0", "every key that was down is up");
}

#[tokio::test]
async fn a_second_client_is_told_that_another_is_served() {
    let helper = Helper::start().await;
    let mut first = Client::welcome(&helper).await;
    let mut second = Client::connect(&helper).await;
    second.say(ClientMessage::Hello { version: PROTOCOL_VERSION, features: Features::NONE }).await;
    assert_eq!(goodbye(&mut second).await, Goodbye::Busy);
    first.say(ClientMessage::Heartbeat { count: 1 }).await;
    assert_eq!(first.hear().await, HelperMessage::Heartbeat { count: 1 }, "the first is still served");
    // When the first is gone, the next is served.
    drop(first);
    let mut third = Client::connect(&helper).await;
    // The helper may not have read yet that the first left.
    let begun = Instant::now();
    loop {
        third.say(ClientMessage::Hello { version: PROTOCOL_VERSION, features: Features::NONE }).await;
        match third.hear().await {
            HelperMessage::Welcome { .. } => break,
            HelperMessage::Goodbye { reason: Goodbye::Busy, .. } if begun.elapsed() < support::PATIENCE => third = Client::connect(&helper).await,
            other => panic!("{other:?}"),
        }
    }
}

#[tokio::test]
async fn a_helper_that_stops_says_goodbye_and_gives_everything_back() {
    let mut helper = Helper::start().await;
    let mut script = Script::connect(&helper).await;
    let (mut client, keyboard) = Client::capturing(&helper).await;
    script.reads(&["grabbed"]).await;
    script.key(A, 1).await;
    assert_eq!(client.hear().await, press(1, keyboard, A));
    client.say(ClientMessage::Verdict { seq: 1, keep: false }).await;
    script.reads(&["out 30 1"]).await;
    let mut waiting = Client::connect(&helper).await;
    helper.stop().await;
    assert_eq!(goodbye(&mut client).await, Goodbye::Shutdown);
    script.reads(&["out 30 0", "ungrabbed"]).await;
    // A connection that never said hello is told as well, or simply closed.
    assert!(matches!(waiting.hear_or_end().await, None | Some(HelperMessage::Goodbye { reason: Goodbye::Shutdown, .. })));
    assert!(!helper.socket().exists(), "the socket is gone with the helper");
}

#[tokio::test]
async fn a_client_that_does_not_read_is_closed_and_nothing_is_kept_for_it() {
    let helper = Helper::start().await;
    let mut script = Script::connect(&helper).await;
    let (mut client, _) = Client::capturing(&helper).await;
    script.reads(&["grabbed"]).await;
    // It talks without end, and reads none of the answers: they fill the
    // socket, then the queue the helper keeps for it, and that is all the
    // helper keeps.
    let flood = async {
        for count in 0..5_000_000 {
            if client.try_say(ClientMessage::Heartbeat { count }).await.is_err() {
                return count;
            }
        }
        panic!("the helper took everything and closed nothing");
    };
    let said = tokio::time::timeout(support::PATIENCE * 3, flood).await.expect("the helper closes the connection");
    assert!(said > 512, "a client that is only a little behind is not closed: {said}");
    // And with the client the keyboard is let go of.
    script.reads(&["ungrabbed"]).await;
    // The helper is none the worse for it.
    let (_next, _) = Client::capturing(&helper).await;
    script.reads(&["grabbed"]).await;
}

#[tokio::test]
async fn one_script_reads_what_the_keys_of_the_others_become() {
    let helper = Helper::start().await;
    // One script stays, and only reads what the helper types.
    let mut reader = Script::connect(&helper).await;
    let (mut client, keyboard) = Client::capturing(&helper).await;
    reader.reads(&["grabbed"]).await;
    // Another comes, presses a key and goes, without reading a line.
    let mut writer = Script::connect_any(&helper).await;
    writer.key(A, 1).await;
    drop(writer);
    assert_eq!(client.hear().await, press(1, keyboard, A));
    client.say(ClientMessage::Verdict { seq: 1, keep: false }).await;
    reader.reads(&["out 30 1"]).await;
    // The key it left down stays down, as on a real keyboard, until a script
    // releases it. A third one does, and presses a key that the client keeps.
    let mut third = Script::connect_any(&helper).await;
    assert_eq!(third.line().await, "grabbed", "a script that comes later is told where things stand");
    third.key(A, 0).await;
    third.key(S, 1).await;
    assert_eq!(client.hear().await, release(2, keyboard, A));
    assert_eq!(client.hear().await, press(3, keyboard, S));
    client.say(ClientMessage::Verdict { seq: 3, keep: true }).await;
    // Both scripts read the same: the release of the passed key, and nothing of the kept one.
    reader.reads(&["out 30 0"]).await;
    third.reads(&["out 30 0"]).await;
    reader.reads_nothing(Duration::from_millis(40)).await;
    // The lights are taken from any script as well.
    third.write("leds 2").await;
    assert_eq!(client.hear().await, HelperMessage::Locks { num: false, caps: true, scroll: false });
    // The reader is none the worse for the others coming and going.
    drop(third);
    client.say(ClientMessage::Stop).await;
    reader.reads(&["ungrabbed"]).await;
}
