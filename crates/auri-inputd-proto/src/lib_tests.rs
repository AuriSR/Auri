//! The protocol's messages through their frames and back.
use super::*;

fn through_client(m: ClientMessage) -> ClientMessage {
    let frame = m.encode();
    assert_eq!(usize::from(frame[0]), frame.len() - 1, "the first byte says how many follow");
    ClientMessage::decode(&frame[1..]).expect("what was written is read")
}

fn through_helper(m: HelperMessage) -> HelperMessage {
    let frame = m.encode();
    assert_eq!(usize::from(frame[0]), frame.len() - 1);
    HelperMessage::decode(&frame[1..]).expect("what was written is read")
}

#[test]
fn every_message_of_the_client_is_read_as_it_was_written() {
    for m in [
        ClientMessage::Hello { version: PROTOCOL_VERSION, features: Features::NONE },
        ClientMessage::Hello { version: PROTOCOL_VERSION, features: Features::ALL },
        ClientMessage::Start,
        ClientMessage::Stop,
        ClientMessage::Verdict { seq: 0x0102_0304, keep: true },
        ClientMessage::Verdict { seq: 7, keep: false },
        ClientMessage::Heartbeat { count: u32::MAX },
        ClientMessage::Emit { tag: 9, code: 15, pressed: true },
        ClientMessage::Point { tag: 10, act: Point::MoveTo { x: 0x0102, y: POINTER_MAX } },
        ClientMessage::Point { tag: 11, act: Point::Button { button: Button::Middle, pressed: true } },
        ClientMessage::Point { tag: 12, act: Point::Wheel { direction: Direction::Left } },
    ] {
        assert_eq!(through_client(m.clone()), m);
    }
}

#[test]
fn every_message_of_the_helper_is_read_as_it_was_written() {
    for m in [
        HelperMessage::Welcome { version: 1, verdict_ms: 100, heartbeat_ms: 500, silence_ms: 2000, features: Features::NONE },
        HelperMessage::Welcome { version: 1, verdict_ms: 100, heartbeat_ms: 500, silence_ms: 2000, features: Features::POINTER },
        HelperMessage::Goodbye { reason: Goodbye::Refused, text: "the session is not in front".into() },
        HelperMessage::Device { id: 3, state: DeviceState::Held, name: "AT Translated Set 2 keyboard".into() },
        HelperMessage::Device { id: 4, state: DeviceState::Gone, name: String::new() },
        HelperMessage::Key { seq: 1, device: 3, code: 30, value: KeyValue::Press, asks: true },
        HelperMessage::Key { seq: 2, device: 3, code: 30, value: KeyValue::Repeat, asks: false },
        HelperMessage::Key { seq: 3, device: 3, code: 30, value: KeyValue::Release, asks: false },
        HelperMessage::Locks { num: true, caps: false, scroll: true },
        HelperMessage::Expired { seq: 5 },
        HelperMessage::Released { reason: Released::Emergency },
        HelperMessage::Heartbeat { count: 77 },
        HelperMessage::Emitted { tag: 9, outcome: Emitted::TooMany },
        HelperMessage::Device { id: 5, state: DeviceState::Program, name: "keyd virtual keyboard".into() },
        HelperMessage::Pointed { tag: 10, outcome: Pointed::NotReady },
    ] {
        assert_eq!(through_helper(m.clone()), m);
    }
}

#[test]
fn what_is_no_message_is_malformed() {
    // A message of the other side, an unknown type, too short, too long, a flag that is no flag.
    assert_eq!(ClientMessage::decode(&HelperMessage::Heartbeat { count: 1 }.encode()[1..]), Err(Malformed));
    assert_eq!(HelperMessage::decode(&ClientMessage::Start.encode()[1..]), Err(Malformed));
    assert_eq!(ClientMessage::decode(&[0x7f]), Err(Malformed));
    assert_eq!(ClientMessage::decode(&[]), Err(Malformed));
    assert_eq!(ClientMessage::decode(&[0x04, 1, 0, 0]), Err(Malformed));
    assert_eq!(ClientMessage::decode(&[0x02, 0]), Err(Malformed));
    assert_eq!(ClientMessage::decode(&[0x04, 1, 0, 0, 0, 2]), Err(Malformed));
    assert_eq!(HelperMessage::decode(&[0x87, 99]), Err(Malformed));
    assert_eq!(HelperMessage::decode(&[0x85, 8]), Err(Malformed));
    assert_eq!(HelperMessage::decode(&[0x82, 1, 0xff, 0xfe]), Err(Malformed), "text is UTF-8");
}

#[test]
fn a_long_text_is_cut_between_characters_and_still_one_frame() {
    let name = "ğ".repeat(300);
    let frame = HelperMessage::Device { id: 1, state: DeviceState::Ignored, name }.encode();
    assert!(frame.len() - 1 <= MAX_FRAME);
    match HelperMessage::decode(&frame[1..]) {
        Ok(HelperMessage::Device { name, .. }) => assert_eq!(name, "ğ".repeat(100)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn frames_come_out_of_a_stream_however_its_bytes_arrive() {
    let mut stream = Vec::new();
    stream.extend(ClientMessage::Hello { version: 1, features: Features::NONE }.encode());
    stream.extend(ClientMessage::Start.encode());
    stream.extend(ClientMessage::Verdict { seq: 1, keep: true }.encode());
    let mut frames = Frames::default();
    let mut read = Vec::new();
    for byte in stream {
        frames.push(&[byte]);
        while let Some(frame) = frames.next_frame() {
            read.push(ClientMessage::decode(&frame.unwrap()).unwrap());
        }
    }
    assert_eq!(read, [ClientMessage::Hello { version: 1, features: Features::NONE }, ClientMessage::Start, ClientMessage::Verdict { seq: 1, keep: true }]);
    // A frame of no bytes is never sent.
    frames.push(&[0]);
    assert_eq!(frames.next_frame(), Some(Err(Malformed)));
}

/// An older Auri and an older helper read a message only when its frame is exactly the one they know.
#[test]
fn a_greeting_without_features_is_the_one_of_the_first_protocol() {
    assert_eq!(ClientMessage::Hello { version: 1, features: Features::NONE }.encode(), [3, 0x01, 1, 0]);
    let welcome = HelperMessage::Welcome { version: 1, verdict_ms: 100, heartbeat_ms: 500, silence_ms: 2000, features: Features::NONE };
    assert_eq!(welcome.encode(), [9, 0x81, 1, 0, 100, 0, 0xf4, 1, 0xd0, 7]);
}

#[test]
fn a_feature_nobody_knows_is_asked_for_without_harm() {
    let asked = Features::from_bits(0x8000_0001);
    let hello = through_client(ClientMessage::Hello { version: 1, features: asked });
    assert_eq!(hello, ClientMessage::Hello { version: 1, features: asked });
    assert_eq!(asked.and(Features::ALL), Features::POINTER);
    assert!(asked.has(Features::POINTER) && !asked.has(Features::PROGRAMS));
    // Half a set of features is no message.
    assert_eq!(ClientMessage::decode(&[0x01, 1, 0, 1, 0]), Err(Malformed));
}
