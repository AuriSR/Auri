//! Translated from `src/eci/api/eci_engsyn.c`.

pub mod core;
pub mod engsyn;
pub mod pcm;
pub mod synth;

use std::fmt::Write as _;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub use self::core::Core;
pub use self::engsyn::EngineWrapper;
pub use self::synth::{IndexManager, SynthThread};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message<'a> {
    /// `APP_SAMPLES`
    Waveform(&'a [i16]),
    /// `APP_INDEX`
    Index(i32),
    /// `APP_WORD_INDEX` (8).
    WordIndex(i32),
    /// `APP_STRING_INDEX`
    StringIndex(&'a [u8]),
    /// `APP_AUDIO_INDEX`
    AudioIndex(&'a [u8]),
    /// `APP_PHONEME_INDEX` (3).
    PhonemeIndex(i32),
    /// `APP_SPEAKING_DONE`
    Done,
    /// `APP_ENGINE_ERROR`
    Other(i32, i32),
}

pub const DATA_ABORT: i32 = 2;

pub type Receiver = Box<dyn for<'a> FnMut(Message<'a>) -> i32 + Send>;

#[derive(Default)]
pub struct Host {
    pub ew: EngineWrapper,
    pub st: SynthThread,
    pub cancel: Arc<AtomicBool>,
    pub receiver: Option<Receiver>,
    pub abort_requested: bool,
    pub recording: bool,
}

impl std::fmt::Debug for Host {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Host")
            .field("ew", &self.ew)
            .field("st", &self.st)
            .field("receiver", &self.receiver.is_some())
            .field("recording", &self.recording)
            .finish_non_exhaustive()
    }
}

pub fn record(m: &mut crate::machine::Machine, line: std::fmt::Arguments<'_>) {
    if m.host.recording {
        let _ = writeln!(m.vm.trace_out, "# record {line}");
    }
}

pub struct Hex<'a>(Option<&'a [u8]>);

impl std::fmt::Display for Hex<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            None => f.write_str("-"),
            Some([]) => f.write_str("\"\""),
            Some(t) => t.iter().try_for_each(|b| write!(f, "{b:02x}")),
        }
    }
}

pub fn hex(text: Option<&[u8]>) -> Hex<'_> {
    Hex(text)
}

pub fn fnv(samples: &[i16]) -> u32 {
    let mut h: u32 = 2_166_136_261;
    for &s in samples {
        let v = s as u16;
        h = (h ^ (v & 0xff) as u32).wrapping_mul(16_777_619);
        h = (h ^ (v >> 8) as u32).wrapping_mul(16_777_619);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hexadecimal_number_is_written_as_c_writes_it() {
        assert_eq!(hex(None).to_string(), "-");
        assert_eq!(hex(Some(b"")).to_string(), "\"\"");
        assert_eq!(hex(Some(b"`p1")).to_string(), "607031");
        assert_eq!(hex(Some(b"A`\x00\xff")).to_string(), "416000ff");
    }

    #[test]
    fn the_hash_of_nothing_is_its_seed() {
        assert_eq!(fnv(&[]), 2_166_136_261);
    }
}
