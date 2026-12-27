use super::*;
use crate::keys::UsLayout;
use serde_json::{json, Value};

fn peer(id: u64, mode: Mode) -> Peer {
    Peer { id, mode: Some(mode) }
}

fn joined(session: &mut Session, peers: Vec<Peer>) -> Vec<Action> {
    session.receive(Incoming::ChannelJoined { peers }, &UsLayout)
}

fn sent(actions: &[Action]) -> Vec<Value> {
    actions
        .iter()
        .filter_map(|a| match a {
            Action::Send(line) => serde_json::from_slice(line).ok(),
            _ => None,
        })
        .collect()
}

#[test]
fn a_follower_forwards_its_speech_while_a_leader_is_there() {
    let mut s = Session::new(Mode::Follower);
    let actions = joined(&mut s, vec![]);
    assert_eq!(actions, vec![Action::Tell(Notice::ConnectedAsControlled), Action::Cue(Cue::Controlled)]);
    assert!(!s.forwarding());
    let actions = s.receive(Incoming::PeerJoined(peer(2, Mode::Leader)), &UsLayout);
    assert_eq!(actions, vec![Action::Cue(Cue::PeerJoined), Action::Forward(true)]);
    // A second leader changes nothing; the last one leaving stops it.
    s.receive(Incoming::PeerJoined(peer(3, Mode::Leader)), &UsLayout);
    assert_eq!(s.receive(Incoming::PeerLeft(peer(2, Mode::Leader)), &UsLayout), vec![Action::Cue(Cue::PeerLeft)]);
    assert_eq!(s.receive(Incoming::PeerLeft(peer(3, Mode::Leader)), &UsLayout), vec![Action::Cue(Cue::PeerLeft), Action::Forward(false)]);
}

#[test]
fn a_follower_types_the_keys_a_leader_sends_and_lets_them_go_when_it_leaves() {
    let mut s = Session::new(Mode::Follower);
    joined(&mut s, vec![peer(2, Mode::Leader)]);
    let a = |pressed| Incoming::Key { vk: b'A' as u32, scan: Some(0x1E), extended: false, pressed };
    let shift = Incoming::Key { vk: 0xA0, scan: Some(0x2A), extended: false, pressed: true };
    assert_eq!(s.receive(shift, &UsLayout), vec![Action::Type { evdev: 42, pressed: true }]);
    assert_eq!(s.receive(a(true), &UsLayout), vec![Action::Type { evdev: 30, pressed: true }]);
    assert_eq!(s.receive(a(false), &UsLayout), vec![Action::Type { evdev: 30, pressed: false }]);
    // A release of what was not pressed here does nothing.
    assert_eq!(s.receive(a(false), &UsLayout), vec![]);
    // The leader goes with Shift held: it is released.
    let actions = s.receive(Incoming::PeerLeft(peer(2, Mode::Leader)), &UsLayout);
    assert_eq!(actions, vec![Action::Cue(Cue::PeerLeft), Action::Forward(false), Action::Type { evdev: 42, pressed: false }]);
}

#[test]
fn a_leader_says_what_the_other_computer_says_unless_muted() {
    let mut s = Session::new(Mode::Leader);
    let actions = joined(&mut s, vec![peer(1, Mode::Follower)]);
    assert_eq!(actions[..3], [Action::Tell(Notice::Connected), Action::Cue(Cue::Connected), Action::Cue(Cue::PeerJoined)]);
    assert_eq!(sent(&actions), vec![json!({"type": "set_braille_info", "name": "noBraille", "numCells": 0})]);
    let speak = || Incoming::Speak { sequence: vec![json!("Recycle Bin")], priority: 0 };
    assert_eq!(s.receive(speak(), &UsLayout), vec![Action::Speak { parts: vec![Part { text: "Recycle Bin".into(), language: None, spell: false }], interrupt: false }]);
    assert_eq!(s.receive(Incoming::Cancel, &UsLayout), vec![Action::StopSpeech]);
    assert_eq!(s.toggle_mute(), vec![Action::StopSpeech, Action::Tell(Notice::Muted)]);
    assert_eq!(s.receive(speak(), &UsLayout), vec![]);
    assert_eq!(s.receive(Incoming::Tone { hz: 440.0, length: 40, left: 50, right: 50 }, &UsLayout), vec![]);
    assert_eq!(s.toggle_mute(), vec![Action::Tell(Notice::Unmuted)]);
    // Muted, and the keyboard goes there: unmuted, as NVDA unmutes then.
    s.toggle_mute();
    assert_eq!(s.switch_control(), vec![Action::SendKeys(true), Action::Tell(Notice::ControllingRemote), Action::Tell(Notice::Unmuted)]);
    assert!(!s.is_muted());
}

#[test]
fn a_leader_sends_its_keys_only_while_it_controls_the_other_computer() {
    let mut s = Session::new(Mode::Leader);
    assert_eq!(s.switch_control(), vec![Action::Tell(Notice::NotConnected)]);
    joined(&mut s, vec![]);
    assert_eq!(s.switch_control(), vec![Action::Tell(Notice::NoControlledComputers)]);
    s.receive(Incoming::PeerJoined(peer(5, Mode::Follower)), &UsLayout);
    assert_eq!(s.local_key(30, true, false, &UsLayout), None);
    assert_eq!(s.switch_control(), vec![Action::SendKeys(true), Action::Tell(Notice::ControllingRemote)]);
    // The keys of the switch itself, held while it happened, are released here only.
    assert_eq!(s.local_key(15, false, false, &UsLayout), None);
    let press: Value = serde_json::from_slice(&s.local_key(29, true, false, &UsLayout).unwrap()).unwrap();
    assert_eq!(press, json!({"type": "key", "vk_code": 0xA2, "extended": false, "pressed": true, "scan_code": 0x1D}));
    s.local_key(30, true, false, &UsLayout).unwrap();
    // Back to this computer: what is held is released over there, last pressed first.
    let actions = s.switch_control();
    let released: Vec<u64> = sent(&actions).iter().map(|m| m["vk_code"].as_u64().unwrap()).collect();
    assert_eq!(released, vec![u64::from(b'A'), 0xA2]);
    assert_eq!(actions[2..], [Action::SendKeys(false), Action::Tell(Notice::ControllingLocal)]);
}

#[test]
fn a_leader_gets_its_keyboard_back_when_nobody_is_left_to_control() {
    let mut s = Session::new(Mode::Leader);
    joined(&mut s, vec![peer(5, Mode::Follower)]);
    s.switch_control();
    s.local_key(30, true, false, &UsLayout);
    let actions = s.receive(Incoming::PeerLeft(peer(5, Mode::Follower)), &UsLayout);
    assert!(actions.contains(&Action::SendKeys(false)));
    assert!(actions.contains(&Action::Tell(Notice::ControllingLocal)));
    // And when the connection is lost.
    let mut s = Session::new(Mode::Leader);
    joined(&mut s, vec![peer(5, Mode::Follower)]);
    s.switch_control();
    let actions = s.lost();
    assert!(actions.contains(&Action::SendKeys(false)));
    assert!(actions.ends_with(&[Action::Tell(Notice::Disconnected), Action::Cue(Cue::Disconnected)]));
    assert!(!s.joined());
}

#[test]
fn a_wrong_key_or_another_version_closes_the_connection() {
    let mut s = Session::new(Mode::Follower);
    assert_eq!(s.receive(Incoming::Error("incorrect_password".into()), &UsLayout), vec![Action::Tell(Notice::Refused("incorrect_password".into())), Action::Close]);
    assert_eq!(s.receive(Incoming::VersionMismatch, &UsLayout), vec![Action::Tell(Notice::VersionMismatch), Action::Close]);
}

#[test]
fn the_clipboard_goes_to_the_others_and_comes_from_them() {
    let mut s = Session::new(Mode::Leader);
    assert_eq!(s.push_clipboard(Some("x".into())), vec![Action::Tell(Notice::NotConnected)]);
    joined(&mut s, vec![]);
    assert_eq!(s.push_clipboard(Some("x".into())), vec![Action::Tell(Notice::NoOneElse)]);
    s.receive(Incoming::PeerJoined(peer(2, Mode::Follower)), &UsLayout);
    let actions = s.push_clipboard(Some("hello".into()));
    assert_eq!(sent(&actions), vec![json!({"type": "set_clipboard_text", "text": "hello"})]);
    assert_eq!(s.push_clipboard(None), vec![Action::Tell(Notice::ClipboardUnavailable)]);
    let got = s.receive(Incoming::Clipboard("there".into()), &UsLayout);
    assert_eq!(got, vec![Action::SetClipboard("there".into()), Action::Cue(Cue::ClipboardReceived), Action::Tell(Notice::ClipboardReceived)]);
}

#[test]
fn braille_goes_to_the_smallest_display_of_the_leaders_and_their_keys_come_back() {
    // A leader with a display of 40 cells tells its follower, and again when it changes.
    let mut leader = Session::new(Mode::Leader);
    leader.set_display("brltty", 40);
    let actions = joined(&mut leader, vec![peer(1, Mode::Follower)]);
    assert_eq!(sent(&actions), vec![json!({"type": "set_braille_info", "name": "brltty", "numCells": 40})]);
    assert_eq!(sent(&leader.set_display("noBraille", 0)), vec![json!({"type": "set_braille_info", "name": "noBraille", "numCells": 0})]);
    leader.set_display("brltty", 40);
    // It shows the other computer's cells, and sends its keys, only while it controls it.
    let key = BrailleGesture::key("brltty", "fwinrt", Some("braille.scroll-forward"), None);
    assert_eq!(leader.receive(Incoming::Display(vec![1, 2]), &UsLayout), vec![]);
    assert_eq!(leader.braille_line(&key), None);
    // Taking control, it shows at once what the other computer showed last: that is sent again only once it changes.
    assert!(leader.switch_control().contains(&Action::ShowBraille(vec![1, 2])));
    assert_eq!(leader.receive(Incoming::Display(vec![3, 4]), &UsLayout), vec![Action::ShowBraille(vec![3, 4])]);
    assert!(leader.braille_line(&key).is_some());
    // A follower writes for the smallest display of its leaders, and sends what it shows only then.
    let mut follower = Session::new(Mode::Follower);
    joined(&mut follower, vec![peer(2, Mode::Leader), peer(3, Mode::Leader)]);
    assert_eq!(follower.display_line(&[1]), None);
    let info = |origin, cells| Incoming::BrailleInfo { origin: Some(origin), name: "brltty".into(), cells };
    assert_eq!(follower.receive(info(2, 40), &UsLayout), vec![Action::BrailleSize(Some(40))]);
    assert_eq!(follower.receive(info(3, 0), &UsLayout), vec![]);
    assert_eq!(follower.receive(info(3, 20), &UsLayout), vec![Action::BrailleSize(Some(20))]);
    // A size no display has is not written for.
    assert_eq!(follower.receive(info(4, u32::MAX), &UsLayout), vec![]);
    assert!(follower.display_line(&[1]).is_some());
    assert_eq!(follower.receive(Incoming::BrailleInput(key.clone()), &UsLayout), vec![Action::BrailleInput(key)]);
    // The smaller one leaves; then the connection is lost.
    let left = follower.receive(Incoming::PeerLeft(peer(3, Mode::Leader)), &UsLayout);
    assert!(left.contains(&Action::BrailleSize(Some(40))), "{left:?}");
    assert!(follower.lost().contains(&Action::BrailleSize(None)));
    assert_eq!(follower.display_line(&[1]), None);
}

#[test]
fn a_key_with_modifiers_goes_as_nvda_s_emulated_key() {
    let g = BrailleGesture::emulated("brltty", "a", &["control", "super"]);
    assert_eq!(g.script.as_ref().map(|s| s[2].as_str()), Some("kb:control+windows+a"));
    assert_eq!(g.emulated_key(), Some(("a".to_string(), vec!["control", "super"])));
    // NVDA's own: its modifier names, and one Auri does not press.
    let nvda =
        |name: &str| BrailleGesture { script: Some(["globalCommands".into(), "GlobalCommands".into(), name.into()]), ..BrailleGesture::default() };
    assert_eq!(nvda("kb:alt+shift+Tab").emulated_key(), Some(("tab".to_string(), vec!["alt", "shift"])));
    assert_eq!(nvda("kb:nvda+t").emulated_key(), None);
    assert_eq!(nvda("braille_scrollBack").emulated_key(), None);
    assert_eq!(BrailleGesture::dots("brltty", 1, false).emulated_key(), None);
}
