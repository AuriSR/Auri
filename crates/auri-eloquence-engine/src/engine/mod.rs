//! What runs the rules of a language and makes sound of their answer, and what the two tell the program that uses them.

pub mod core;
pub mod engsyn;
pub mod pcm;
pub mod synth;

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
    /// Any other message: its number, such as `APP_ENGINE_ERROR`, and its value.
    Other(i32, i32),
}

pub const DATA_ABORT: i32 = 2;

pub type Receiver = Box<dyn for<'a> FnMut(Message<'a>) -> i32 + Send>;

#[derive(Default)]
pub struct Host {
    pub ew: EngineWrapper,
    pub st: SynthThread,
    /// The rules gave a text up, so what was left of it is not spoken. From then on nothing is told any more: what came
    /// before is all that was spoken, up to that place and without a hole.
    pub text_lost: bool,
    pub receiver: Option<Receiver>,
    pub abort_requested: bool,
}

impl std::fmt::Debug for Host {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Host").field("ew", &self.ew).field("st", &self.st).field("receiver", &self.receiver.is_some()).finish_non_exhaustive()
    }
}
