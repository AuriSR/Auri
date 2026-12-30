//! How the messages are written in frames and read from them: a frame's
//! length, its type, its fields; each value by its code.

use super::*;

macro_rules! codes {
    ($type:ty { $($variant:ident = $code:expr),+ $(,)? }) => {
        impl $type {
            fn code(self) -> u8 {
                match self { $(Self::$variant => $code),+ }
            }
            fn of(code: u8) -> Result<Self, Malformed> {
                match code { $($code => Ok(Self::$variant),)+ _ => Err(Malformed) }
            }
        }
    };
}

codes!(KeyValue { Release = 0, Press = 1, Repeat = 2 });
codes!(DeviceState { Held = 1, Ignored = 2, Busy = 3, Gone = 4, Program = 5 });
codes!(Goodbye { Version = 1, Refused = 2, Busy = 3, Replaced = 4, Silent = 5, Malformed = 6, Unanswered = 7, Shutdown = 8, Failed = 9 });
codes!(Released { Stopped = 1, Emergency = 2, Background = 3, Sleep = 4, VirtualKeyboard = 5, Failed = 6 });
codes!(Pointed { Done = 1, NotCapturing = 2, NotReady = 3, Unavailable = 4, TooMany = 5, Refused = 6 });
codes!(Button { Left = 1, Right = 2, Middle = 3 });
codes!(Direction { Up = 1, Down = 2, Left = 3, Right = 4 });
codes!(Emitted { Out = 1, NotCapturing = 2, RefusedKey = 3, TooMany = 4 });

/// A frame under way: the type, then the fields as they are added.
struct Frame(Vec<u8>);

impl Frame {
    fn new(kind: u8) -> Frame {
        Frame(vec![0, kind])
    }
    fn u8(mut self, v: u8) -> Frame {
        self.0.push(v);
        self
    }
    fn u16(mut self, v: u16) -> Frame {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    fn u32(mut self, v: u32) -> Frame {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    /// The features end a frame, and are left out when there are none: such
    /// a frame is the one it was before there were any.
    fn features(self, features: Features) -> Frame {
        if features == Features::NONE {
            self
        } else {
            self.u32(features.bits())
        }
    }
    /// Text ends a frame: as much of it as fits, cut between characters.
    fn text(mut self, text: &str) -> Frame {
        let mut end = text.len().min(MAX_TEXT);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        self.0.extend_from_slice(&text.as_bytes()[..end]);
        self
    }
    fn done(mut self) -> Vec<u8> {
        self.0[0] = u8::try_from(self.0.len() - 1).unwrap_or(u8::MAX);
        self.0
    }
}

/// The fields of a frame, read in turn.
struct Fields<'a>(&'a [u8]);

impl<'a> Fields<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Malformed> {
        if self.0.len() < n {
            return Err(Malformed);
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }
    fn u8(&mut self) -> Result<u8, Malformed> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, Malformed> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, Malformed> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn flag(&mut self) -> Result<bool, Malformed> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Malformed),
        }
    }
    /// The features at the end of a frame, or none.
    fn features(&mut self) -> Result<Features, Malformed> {
        if self.0.is_empty() {
            Ok(Features::NONE)
        } else {
            Ok(Features::from_bits(self.u32()?))
        }
    }
    fn text(&mut self) -> Result<String, Malformed> {
        let rest = std::mem::take(&mut self.0);
        if rest.len() > MAX_TEXT {
            return Err(Malformed);
        }
        String::from_utf8(rest.to_vec()).map_err(|_| Malformed)
    }
    /// Nothing may be left over: a message is exactly its fields.
    fn end<T>(self, message: T) -> Result<T, Malformed> {
        if self.0.is_empty() {
            Ok(message)
        } else {
            Err(Malformed)
        }
    }
}

impl ClientMessage {
    /// The message as a frame, its length byte first.
    pub fn encode(&self) -> Vec<u8> {
        match *self {
            ClientMessage::Hello { version, features } => Frame::new(0x01).u16(version).features(features),
            ClientMessage::Start => Frame::new(0x02),
            ClientMessage::Stop => Frame::new(0x03),
            ClientMessage::Verdict { seq, keep } => Frame::new(0x04).u32(seq).u8(u8::from(keep)),
            ClientMessage::Heartbeat { count } => Frame::new(0x05).u32(count),
            ClientMessage::Emit { tag, code, pressed } => Frame::new(0x06).u32(tag).u16(code).u8(u8::from(pressed)),
            ClientMessage::Point { tag, act: Point::MoveTo { x, y } } => Frame::new(0x07).u32(tag).u16(x).u16(y),
            ClientMessage::Point { tag, act: Point::Button { button, pressed } } => {
                Frame::new(0x08).u32(tag).u8(button.code()).u8(u8::from(pressed))
            }
            ClientMessage::Point { tag, act: Point::Wheel { direction } } => Frame::new(0x09).u32(tag).u8(direction.code()),
        }
        .done()
    }

    /// The message a frame holds: `frame` is what follows the length byte.
    pub fn decode(frame: &[u8]) -> Result<ClientMessage, Malformed> {
        let (&kind, fields) = frame.split_first().ok_or(Malformed)?;
        let mut f = Fields(fields);
        let message = match kind {
            0x01 => ClientMessage::Hello { version: f.u16()?, features: f.features()? },
            0x02 => ClientMessage::Start,
            0x03 => ClientMessage::Stop,
            0x04 => ClientMessage::Verdict { seq: f.u32()?, keep: f.flag()? },
            0x05 => ClientMessage::Heartbeat { count: f.u32()? },
            0x06 => ClientMessage::Emit { tag: f.u32()?, code: f.u16()?, pressed: f.flag()? },
            0x07 => ClientMessage::Point { tag: f.u32()?, act: Point::MoveTo { x: f.u16()?, y: f.u16()? } },
            0x08 => ClientMessage::Point { tag: f.u32()?, act: Point::Button { button: Button::of(f.u8()?)?, pressed: f.flag()? } },
            0x09 => ClientMessage::Point { tag: f.u32()?, act: Point::Wheel { direction: Direction::of(f.u8()?)? } },
            _ => return Err(Malformed),
        };
        f.end(message)
    }
}

impl HelperMessage {
    /// The message as a frame, its length byte first.
    pub fn encode(&self) -> Vec<u8> {
        match self {
            HelperMessage::Welcome { version, verdict_ms, heartbeat_ms, silence_ms, features } => {
                Frame::new(0x81).u16(*version).u16(*verdict_ms).u16(*heartbeat_ms).u16(*silence_ms).features(*features)
            }
            HelperMessage::Goodbye { reason, text } => Frame::new(0x82).u8(reason.code()).text(text),
            HelperMessage::Device { id, state, name } => Frame::new(0x83).u32(*id).u8(state.code()).text(name),
            HelperMessage::Key { seq, device, code, value, asks } => {
                Frame::new(0x84).u32(*seq).u32(*device).u16(*code).u8(value.code()).u8(u8::from(*asks))
            }
            HelperMessage::Locks { num, caps, scroll } => Frame::new(0x85).u8(u8::from(*num) | u8::from(*caps) << 1 | u8::from(*scroll) << 2),
            HelperMessage::Expired { seq } => Frame::new(0x86).u32(*seq),
            HelperMessage::Released { reason } => Frame::new(0x87).u8(reason.code()),
            HelperMessage::Heartbeat { count } => Frame::new(0x88).u32(*count),
            HelperMessage::Emitted { tag, outcome } => Frame::new(0x89).u32(*tag).u8(outcome.code()),
            HelperMessage::Pointed { tag, outcome } => Frame::new(0x8a).u32(*tag).u8(outcome.code()),
        }
        .done()
    }

    /// The message a frame holds: `frame` is what follows the length byte.
    pub fn decode(frame: &[u8]) -> Result<HelperMessage, Malformed> {
        let (&kind, fields) = frame.split_first().ok_or(Malformed)?;
        let mut f = Fields(fields);
        let message = match kind {
            0x81 => HelperMessage::Welcome {
                version: f.u16()?,
                verdict_ms: f.u16()?,
                heartbeat_ms: f.u16()?,
                silence_ms: f.u16()?,
                features: f.features()?,
            },
            0x82 => HelperMessage::Goodbye { reason: Goodbye::of(f.u8()?)?, text: f.text()? },
            0x83 => HelperMessage::Device { id: f.u32()?, state: DeviceState::of(f.u8()?)?, name: f.text()? },
            0x84 => HelperMessage::Key { seq: f.u32()?, device: f.u32()?, code: f.u16()?, value: KeyValue::of(f.u8()?)?, asks: f.flag()? },
            0x85 => {
                let lights = f.u8()?;
                if lights > 7 {
                    return Err(Malformed);
                }
                HelperMessage::Locks { num: lights & 1 != 0, caps: lights & 2 != 0, scroll: lights & 4 != 0 }
            }
            0x86 => HelperMessage::Expired { seq: f.u32()? },
            0x87 => HelperMessage::Released { reason: Released::of(f.u8()?)? },
            0x88 => HelperMessage::Heartbeat { count: f.u32()? },
            0x89 => HelperMessage::Emitted { tag: f.u32()?, outcome: Emitted::of(f.u8()?)? },
            0x8a => HelperMessage::Pointed { tag: f.u32()?, outcome: Pointed::of(f.u8()?)? },
            _ => return Err(Malformed),
        };
        f.end(message)
    }
}

/// The frames of a stream, as its bytes come in.
#[derive(Debug, Default)]
pub struct Frames {
    waiting: Vec<u8>,
}

impl Frames {
    /// Bytes read from the stream.
    pub fn push(&mut self, bytes: &[u8]) {
        self.waiting.extend_from_slice(bytes);
    }

    /// The next whole frame, without its length byte: `None` until all of
    /// it has come. A frame of no bytes is never sent, and is malformed.
    pub fn next_frame(&mut self) -> Option<Result<Vec<u8>, Malformed>> {
        let length = usize::from(*self.waiting.first()?);
        if length == 0 {
            return Some(Err(Malformed));
        }
        if self.waiting.len() < 1 + length {
            return None;
        }
        let frame = self.waiting[1..1 + length].to_vec();
        self.waiting.drain(..1 + length);
        Some(Ok(frame))
    }
}
