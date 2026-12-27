//! Auri's settings as Eloquence counts them.

use crate::languages::{self, Language, LANGUAGES};
use auri_speech::{EloquenceSettings, ShortenPauses, SpeechSettings};

/// How many parameters each voice has.
pub(crate) const PARAMS: usize = 8;
/// A voice's parameters, by their numbers in the library's interface.
pub(crate) type Params = [i32; PARAMS];

const HEAD_SIZE: usize = 1;
const PITCH: usize = 2;
const INFLECTION: usize = 3;
const ROUGHNESS: usize = 4;
const BREATHINESS: usize = 5;
const SPEED: usize = 6;
const VOLUME: usize = 7;

/// The speed Eloquence speaks at by itself, some 190 words a minute, which the middle of Auri's scale comes to.
const NORMAL_SPEED: i32 = 50;
/// The speed of the top of the scale: faster, it can hardly be understood.
const FAST_SPEED: i32 = 156;
/// How much further the rate boost goes, in tenths.
const RATE_BOOST: i32 = 16;
const FASTEST_SPEED: i32 = 250;

/// How a message is spoken: what the library is told, by its own numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voice {
    pub(crate) language: &'static Language,
    /// Which voice of the language, 1 to 8.
    pub(crate) preset: u32,
    /// All its parameters but its gender, which stays its own.
    pub(crate) params: Params,
    pub(crate) own: EloquenceSettings,
}

impl Voice {
    /// The language of the voice, as a tag.
    pub fn language(&self) -> &'static str {
        self.language.tag
    }
}

/// The voices the library has: the parameters of each, by its language.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Presets(pub(crate) Vec<(u32, [Params; languages::PRESETS.len()])>);

impl Presets {
    pub(crate) fn languages(&self) -> impl Iterator<Item = &'static Language> + '_ {
        // In the order they are listed in, whatever that of the library.
        LANGUAGES.iter().filter(|l| self.0.iter().any(|(id, _)| *id == l.id))
    }

    fn of(&self, language: &Language, preset: u32) -> Params {
        let own = self.0.iter().find(|(id, _)| *id == language.id).map(|(_, all)| all);
        own.and_then(|all| all.get(preset as usize - 1)).copied().unwrap_or([0, 50, 65, 30, 0, 0, NORMAL_SPEED, 92])
    }
}

/// `value` of -100 to 100 on a scale of 0 to 100 whose middle is `own`.
fn around(own: i32, value: i32) -> i32 {
    let value = value.clamp(-100, 100);
    if value < 0 {
        own + own * value / 100
    } else {
        own + (100 - own) * value / 100
    }
}

/// The voice `preset` of `language` as the settings `s` have it. `change`:
/// how much higher or lower a part is spoken (a capital that is spelled), in
/// steps of NVDA's pitch of 0 to 100, which is Eloquence's too.
pub(crate) fn voice(presets: &Presets, language: &'static Language, preset: u32, s: &SpeechSettings, change: i8) -> Voice {
    let mut params = presets.of(language, preset);
    let e = &s.eloquence;
    let speed = match i32::from(s.rate.unwrap_or(0)) {
        r if r < 0 => NORMAL_SPEED + NORMAL_SPEED * r / 100,
        r => NORMAL_SPEED + (FAST_SPEED - NORMAL_SPEED) * r / 100,
    };
    let speed = if s.rate_boost { speed * RATE_BOOST / 10 } else { speed };
    params[SPEED] = speed.clamp(0, FASTEST_SPEED);
    params[PITCH] = (around(params[PITCH], i32::from(s.pitch.unwrap_or(0))) + i32::from(change)).clamp(0, 100);
    // The inflection Auri speaks with by itself is the voice's own: 0 to it, then on to 100.
    let (set, middle) = (i32::from(s.inflection.unwrap_or(auri_speech::NVDA_INFLECTION).min(100)), i32::from(auri_speech::NVDA_INFLECTION));
    let own = params[INFLECTION];
    params[INFLECTION] = if set <= middle { own * set / middle } else { own + (100 - own) * (set - middle) / (100 - middle) };
    params[VOLUME] = (i32::from(s.volume.unwrap_or(100)) + 100) / 2;
    params[HEAD_SIZE] = around(params[HEAD_SIZE], i32::from(e.head_size));
    params[ROUGHNESS] = around(params[ROUGHNESS], i32::from(e.roughness));
    params[BREATHINESS] = around(params[BREATHINESS], i32::from(e.breathiness));
    Voice { language, preset, params, own: e.clone() }
}

/// The library's parameters for the engine, by their numbers.
pub(crate) mod engine {
    /// 1: annotations in the text (a backquote and a command) are obeyed.
    pub const ANNOTATIONS: u32 = 1;
    /// 0: abbreviations are spoken as what they stand for.
    pub const ABBREVIATIONS_OFF: u32 = 3;
    pub const RATE: u32 = 5;
    pub const LANGUAGE: u32 = 9;
    pub const WIDEBAND: u32 = 32;
    pub const PAUSES: u32 = 33;
}

/// The number of the engine's parameter for a sample rate, and the rate it is.
pub(crate) fn sample_rate(hertz: u32) -> u32 {
    match hertz {
        8000 => 0,
        16000 => 3,
        22050 => 2,
        32000 => 4,
        44100 => 5,
        48000 => 6,
        _ => 1,
    }
}

/// What the library is told of the pauses it makes.
pub(crate) fn pauses(shorten: ShortenPauses) -> u32 {
    match shorten {
        ShortenPauses::Never => 0,
        ShortenPauses::AtEnd => 1,
        ShortenPauses::Always => 2,
    }
}
