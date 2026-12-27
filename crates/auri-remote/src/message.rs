//! Messages as lines: what Auri sends, and what it is sent, read into what
//! it can act on. Fields are named as NVDA names them; a field a message of
//! NVDA may leave out is optional here too. What is not understood is kept
//! as [`Incoming::Other`] and passed by.

use crate::protocol::{kind, Mode, PROTOCOL_VERSION};
use serde_json::{json, Map, Value};

/// The longest line accepted before a client has joined (NVDA's server: 64 KB).
pub const MAX_UNJOINED_LINE: usize = 64 * 1024;
/// The longest line accepted at all (NVDA's server: 10 MB, for clipboard text).
pub const MAX_LINE: usize = 10 * 1024 * 1024;

/// One message as it goes on the wire: the object with its `type`, and the newline.
pub fn line(kind: &str, fields: Value) -> Vec<u8> {
    let mut object = match fields {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    object.insert("type".into(), Value::String(kind.into()));
    let mut bytes = serde_json::to_vec(&Value::Object(object)).unwrap_or_default();
    bytes.push(b'\n');
    bytes
}

/// What a client says first.
pub fn protocol_version() -> Vec<u8> {
    line(kind::PROTOCOL_VERSION, json!({ "version": PROTOCOL_VERSION }))
}

/// Join the channel of `key` in `mode`.
pub fn join(key: &str, mode: Mode) -> Vec<u8> {
    line(kind::JOIN, json!({ "channel": key, "connection_type": mode.wire() }))
}

pub fn generate_key() -> Vec<u8> {
    line(kind::GENERATE_KEY, json!({}))
}

/// A key pressed or released, as the Windows keyboard hook names it.
pub fn key(vk: u32, scan: Option<u32>, extended: bool, pressed: bool) -> Vec<u8> {
    line(kind::KEY, json!({ "vk_code": vk, "extended": extended, "pressed": pressed, "scan_code": scan }))
}

/// Something said, as a speech sequence ([`crate::speech`]), with NVDA's
/// priority: 0 normal, 1 next, 2 now.
pub fn speak(sequence: Vec<Value>, priority: u8) -> Vec<u8> {
    line(kind::SPEAK, json!({ "sequence": sequence, "priority": priority }))
}

pub fn cancel() -> Vec<u8> {
    line(kind::CANCEL, json!({}))
}

/// A beep: pitch in Hz, length in milliseconds, volume of each side 0 to 100.
pub fn tone(hz: f64, length: u32, left: u32, right: u32) -> Vec<u8> {
    line(kind::TONE, json!({ "hz": hz, "length": length, "left": left, "right": right }))
}

/// One of NVDA's own sounds, by its file: NVDA plays it from its folder.
pub fn wave(file: &str) -> Vec<u8> {
    line(kind::WAVE, json!({ "fileName": file }))
}

pub fn clipboard(text: &str) -> Vec<u8> {
    line(kind::SET_CLIPBOARD_TEXT, json!({ "text": text }))
}

pub fn send_sas() -> Vec<u8> {
    line(kind::SEND_SAS, json!({}))
}

/// The braille display of a controlling computer: its driver and its cells
/// in a row ("noBraille", 0 cells, without one).
pub fn braille_info(name: &str, cells: u32) -> Vec<u8> {
    line(kind::SET_BRAILLE_INFO, json!({ "name": name, "numCells": cells }))
}

/// The cells a controlled computer shows, for the display of the one controlling it.
pub fn display(cells: &[u8]) -> Vec<u8> {
    line(kind::DISPLAY, json!({ "cells": cells }))
}

/// A key of the braille display of a controlling computer, for the controlled one.
pub fn braille_input(gesture: &crate::BrailleGesture) -> Vec<u8> {
    line(kind::BRAILLE_INPUT, Value::Object(gesture.fields()))
}

/// The most cells a display's message may hold: more is no display's.
pub(crate) const MAX_CELLS: usize = 1024;

/// Another client of the channel, as the server describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peer {
    pub id: u64,
    /// Its role; a server of the first version of the protocol does not say it.
    pub mode: Option<Mode>,
}

/// A message received, read into what Auri can act on.
#[derive(Clone, Debug, PartialEq)]
pub enum Incoming {
    /// The channel was joined; who else is in it.
    ChannelJoined { peers: Vec<Peer> },
    PeerJoined(Peer),
    PeerLeft(Peer),
    /// The key the server made, asked for with `generate_key`.
    KeyGenerated(String),
    /// The server's message of the day; `force`: show it even when it was shown before.
    Motd { text: String, force: bool },
    /// The server does not speak this version of the protocol.
    VersionMismatch,
    /// The server refused, for instance a wrong key ("incorrect_password").
    Error(String),
    NotConnected,
    Ping,
    Key { vk: u32, scan: Option<u32>, extended: bool, pressed: bool },
    Speak { sequence: Vec<Value>, priority: u8 },
    Cancel,
    PauseSpeech(bool),
    Tone { hz: f64, length: u32, left: u32, right: u32 },
    Wave { file: String },
    Clipboard(String),
    SendSas,
    BrailleInfo { origin: Option<u64>, name: String, cells: u32 },
    /// The sizes of the displays of the controlling computers, as the server gathers them.
    DisplaySizes(Vec<u32>),
    /// The cells the controlled computer shows (dot 1 the lowest bit).
    Display(Vec<u8>),
    /// A key of a controlling computer's braille display.
    BrailleInput(crate::BrailleGesture),
    /// Of a kind Auri does nothing with (index marks, …).
    Other(String),
}

impl Incoming {
    /// Whether this, coming from client `origin` of the channel, is a
    /// forgery: it is the server's to say. A server adds `origin` only to
    /// what a client sent, and to `client_joined` and `client_left`, which
    /// come with the number of that client; a server of the first version
    /// adds none, and what it passes on cannot be told apart.
    pub fn forged(&self, origin: Option<u64>) -> bool {
        let Some(origin) = origin else { return false };
        match self {
            Incoming::ChannelJoined { .. }
            | Incoming::KeyGenerated(_)
            | Incoming::Motd { .. }
            | Incoming::VersionMismatch
            | Incoming::Error(_)
            | Incoming::NotConnected
            | Incoming::Ping => true,
            Incoming::PeerJoined(p) | Incoming::PeerLeft(p) => p.id != origin,
            _ => false,
        }
    }
}

fn peer(value: Option<&Value>, id: Option<&Value>) -> Peer {
    let id = value.and_then(|c| c.get("id")).or(id).and_then(Value::as_u64).unwrap_or(0);
    let mode = value.and_then(|c| c.get("connection_type")).and_then(Value::as_str).and_then(Mode::from_wire);
    Peer { id, mode }
}

fn as_u32(v: Option<&Value>, default: u32) -> u32 {
    v.and_then(|v| v.as_f64()).map_or(default, |f| f.clamp(0.0, f64::from(u32::MAX)) as u32)
}

/// Read one line. `None` for what is no JSON object with a `type`.
pub fn read(line: &[u8]) -> Option<(Incoming, Option<u64>)> {
    let value: Value = serde_json::from_slice(line).ok()?;
    let object = value.as_object()?;
    let kind = object.get("type")?.as_str()?;
    let origin = object.get("origin").and_then(Value::as_u64);
    let text = |name: &str| object.get(name).and_then(Value::as_str).unwrap_or_default().to_string();
    let flag = |name: &str| object.get(name).and_then(Value::as_bool).unwrap_or(false);
    let message = match kind {
        kind::CHANNEL_JOINED => {
            let peers = match object.get("clients").and_then(Value::as_array) {
                Some(list) => list.iter().map(|c| peer(Some(c), None)).collect(),
                // A server of the first version gives the numbers only.
                None => object.get("user_ids").and_then(Value::as_array).into_iter().flatten().map(|id| peer(None, Some(id))).collect(),
            };
            Incoming::ChannelJoined { peers }
        }
        kind::CLIENT_JOINED => Incoming::PeerJoined(peer(object.get("client"), object.get("user_id"))),
        kind::CLIENT_LEFT => Incoming::PeerLeft(peer(object.get("client"), object.get("user_id"))),
        kind::GENERATE_KEY => Incoming::KeyGenerated(text("key")),
        kind::MOTD => Incoming::Motd { text: text("motd"), force: flag("force_display") },
        kind::VERSION_MISMATCH => Incoming::VersionMismatch,
        kind::ERROR => Incoming::Error(text("message")),
        kind::NVDA_NOT_CONNECTED => Incoming::NotConnected,
        kind::PING => Incoming::Ping,
        kind::KEY => Incoming::Key {
            vk: as_u32(object.get("vk_code"), 0),
            scan: object.get("scan_code").and_then(Value::as_u64).and_then(|s| u32::try_from(s).ok()),
            extended: flag("extended"),
            pressed: flag("pressed"),
        },
        kind::SPEAK => Incoming::Speak {
            sequence: object.get("sequence").and_then(Value::as_array).cloned().unwrap_or_default(),
            priority: object.get("priority").and_then(Value::as_u64).map_or(0, |p| p.min(2) as u8),
        },
        kind::CANCEL => Incoming::Cancel,
        kind::PAUSE_SPEECH => Incoming::PauseSpeech(flag("switch")),
        kind::TONE => Incoming::Tone {
            hz: object.get("hz").and_then(Value::as_f64).unwrap_or(0.0),
            length: as_u32(object.get("length"), 0),
            left: as_u32(object.get("left"), 50),
            right: as_u32(object.get("right"), 50),
        },
        kind::WAVE => Incoming::Wave { file: text("fileName") },
        kind::SET_CLIPBOARD_TEXT => Incoming::Clipboard(text("text")),
        kind::SEND_SAS => Incoming::SendSas,
        kind::SET_BRAILLE_INFO => Incoming::BrailleInfo { origin, name: text("name"), cells: as_u32(object.get("numCells"), 0) },
        kind::SET_DISPLAY_SIZE => {
            Incoming::DisplaySizes(object.get("sizes").and_then(Value::as_array).into_iter().flatten().map(|s| as_u32(Some(s), 0)).take(64).collect())
        }
        kind::DISPLAY => {
            let cells = object.get("cells").and_then(Value::as_array)?;
            // A cell is a byte of dots; a message of more cells than any display has is none.
            if cells.len() > MAX_CELLS {
                return None;
            }
            Incoming::Display(cells.iter().map(|c| c.as_u64().and_then(|c| u8::try_from(c).ok()).unwrap_or(0)).collect())
        }
        kind::BRAILLE_INPUT => Incoming::BrailleInput(crate::BrailleGesture::read(object)),
        other => Incoming::Other(other.to_string()),
    };
    Some((message, origin))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(bytes: Vec<u8>) -> String {
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn a_message_is_one_object_on_one_line() {
        let joined = text(join("1234567", Mode::Leader));
        assert!(joined.ends_with('\n'));
        let value: Value = serde_json::from_str(joined.trim_end()).unwrap();
        assert_eq!(value, json!({ "type": "join", "channel": "1234567", "connection_type": "master" }));
        let version: Value = serde_json::from_slice(&protocol_version()).unwrap();
        assert_eq!(version, json!({ "type": "protocol_version", "version": 2 }));
    }

    #[test]
    fn what_a_server_says_on_joining_is_read() {
        let line = br#"{"type": "channel_joined", "channel": "k", "user_ids": [3], "clients": [{"id": 3, "connection_type": "slave"}]}"#;
        assert_eq!(read(line), Some((Incoming::ChannelJoined { peers: vec![Peer { id: 3, mode: Some(Mode::Follower) }] }, None)));
        let old = br#"{"type": "channel_joined", "channel": "k", "user_ids": [4, 5]}"#;
        assert_eq!(read(old).unwrap().0, Incoming::ChannelJoined { peers: vec![Peer { id: 4, mode: None }, Peer { id: 5, mode: None }] });
        let joined = br#"{"type": "client_joined", "user_id": 7, "client": {"id": 7, "connection_type": "master"}, "origin": 7}"#;
        assert_eq!(read(joined), Some((Incoming::PeerJoined(Peer { id: 7, mode: Some(Mode::Leader) }), Some(7))));
    }

    #[test]
    fn keys_and_speech_from_a_peer_are_read() {
        let key = br#"{"type": "key", "vk_code": 65, "extended": false, "pressed": true, "scan_code": 30, "origin": 2}"#;
        assert_eq!(read(key), Some((Incoming::Key { vk: 65, scan: Some(30), extended: false, pressed: true }, Some(2))));
        // NVDA before the scan code was added, and a key with none.
        let bare = br#"{"type": "key", "vk_code": 13, "extended": true, "pressed": false, "scan_code": null}"#;
        assert_eq!(read(bare).unwrap().0, Incoming::Key { vk: 13, scan: None, extended: true, pressed: false });
        let speak = br#"{"type": "speak", "sequence": ["Hello", ["LangChangeCommand", {"lang": "tr", "isDefault": false}]], "priority": 2}"#;
        let Some((Incoming::Speak { sequence, priority }, None)) = read(speak) else { panic!() };
        assert_eq!((sequence.len(), priority), (2, 2));
        assert_eq!(read(br#"{"type": "tone", "hz": 440.0, "length": 50}"#).unwrap().0, Incoming::Tone { hz: 440.0, length: 50, left: 50, right: 50 });
    }

    #[test]
    fn what_is_not_a_message_is_left_and_unknown_kinds_are_kept() {
        assert_eq!(read(b"not json"), None);
        assert_eq!(read(br#"{"no": "type"}"#), None);
        assert_eq!(read(br#"{"type": "index", "index": 3}"#).unwrap().0, Incoming::Other("index".into()));
        assert_eq!(read(br#"{"type": "error", "message": "incorrect_password"}"#).unwrap().0, Incoming::Error("incorrect_password".into()));
    }

    #[test]
    fn what_only_a_server_says_is_a_forgery_when_a_client_of_the_channel_sent_it() {
        let forged = |line: &[u8]| {
            let (incoming, origin) = read(line).unwrap();
            incoming.forged(origin)
        };
        assert!(forged(br#"{"type": "motd", "motd": "Server notice", "force_display": true, "origin": 2}"#));
        assert!(forged(br#"{"type": "error", "message": "incorrect_password", "origin": 2}"#));
        assert!(forged(br#"{"type": "version_mismatch", "origin": 2}"#));
        assert!(forged(br#"{"type": "channel_joined", "channel": "k", "user_ids": [], "origin": 2}"#));
        assert!(forged(br#"{"type": "client_left", "user_id": 5, "client": {"id": 5}, "origin": 2}"#));
        // From the server itself, and what a server says of a client that comes or goes.
        assert!(!forged(br#"{"type": "motd", "motd": "Welcome"}"#));
        assert!(!forged(br#"{"type": "error", "message": "incorrect_password"}"#));
        assert!(!forged(br#"{"type": "client_joined", "user_id": 7, "client": {"id": 7, "connection_type": "master"}, "origin": 7}"#));
        assert!(!forged(br#"{"type": "speak", "sequence": ["hi"], "origin": 2}"#));
    }

    #[test]
    fn braille_is_read_and_written_as_nvda_s() {
        assert_eq!(read(br#"{"type": "display", "cells": [1, 2, 255]}"#).unwrap().0, Incoming::Display(vec![1, 2, 255]));
        assert_eq!(read(br#"{"type": "set_display_size", "sizes": [40, 0]}"#).unwrap().0, Incoming::DisplaySizes(vec![40, 0]));
        let too_many = format!(r#"{{"type": "display", "cells": [{}]}}"#, vec!["1"; 2000].join(","));
        assert_eq!(read(too_many.as_bytes()), None);
        let shown: Value = serde_json::from_slice(&display(&[3, 0])).unwrap();
        assert_eq!(shown, json!({ "type": "display", "cells": [3, 0] }));
        let key = crate::BrailleGesture::key("brltty", "fwinlt", Some("braille.scroll-back"), None);
        let Some((Incoming::BrailleInput(back), None)) = read(&braille_input(&key)) else { panic!("braille input") };
        assert_eq!(back, key);
    }
}
