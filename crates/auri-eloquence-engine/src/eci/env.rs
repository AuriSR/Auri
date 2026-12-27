//! Translated from `src/eci/api/eci_env.c`, `src/eci/api/eci_old.h`.

use std::sync::OnceLock;

use super::env_defaults::Defaults;
use super::text::{et_processManualQueue, QueueElement};
use super::voicetable::{standard_entry, Voice, VoiceTable, CV_DIALECT_BYTES, CV_FAMILY_BYTES, CV_RATE_BYTES, SV_FIRST};

pub const WHERE_DEVICE: i32 = 0;
pub const WHERE_SAMPLES: i32 = 1;
pub const WHERE_PHONEMES: i32 = 2;

pub const ENV_SYNTHMODE: usize = 0;
pub const ENV_INPUTTYPE: usize = 1;
pub const ENV_TEXTMODE: usize = 2;
pub const ENV_DICTIONARY: usize = 3;
pub const ENV_RATE: usize = 5;
pub const ENV_WANTPHONEMES: usize = 7;
pub const ENV_REALWORLD: usize = 8;
pub const ENV_LANGUAGE: usize = 9;
pub const ENV_NUMBERMODE: usize = 10;
pub const ENV_ROMAN: usize = 12;
pub const ENV_ENV_FIRST: i32 = 13;
pub const ENV_ENV_LAST: i32 = 16;
pub const ENV_VOICENO: usize = 17;
pub const OI_ENV_WORDS: usize = 0x12;
pub const OLD_VOICES: usize = 8;

pub const EV_RATE_MAX_HZ: i32 = 48000;
/// `KLATT_RATE_MIN`, `KLATT_RATE_MAX` (klatt_rates.h).
pub const KLATT_RATE_MIN: i32 = 8000;
pub const KLATT_RATE_MAX: i32 = 44100;
const EV_BASE_HIGH: i32 = 11025;
const EV_BASE_LOW: i32 = 8000;

/// C: `src/eci/api/eci_env.c`, `ev_paramRange`.
pub const ev_paramRange: [[i32; 2]; 0x12] = [
    [0, 1],
    [0, 1],
    [0, 3],
    [0, 1],
    [0, 100],
    [0, EV_RATE_MAX_HZ],
    [0, 100],
    [0, 1],
    [0, 1],
    [0, 0x7fffffff],
    [0, 1],
    [0, 1],
    [0, 1],
    [2, 0x7fffffff],
    [220, 0x7fffffff],
    [0, 0x7fffffff],
    [220, 0x7fffffff],
    [0, 0],
];

/// C: `src/eci/api/eci_env.c`, `ev_voiceParamRange`.
pub const ev_voiceParamRange: [[i32; 2]; 8] = [[0, 1], [0, 100], [0, 100], [0, 100], [0, 100], [0, 100], [0, 250], [0, 100]];

/// C: `src/eci/api/eci_env.c`, `ev_realWorldVoiceParamRange`.
pub const ev_realWorldVoiceParamRange: [[i32; 2]; 8] =
    [[0, 1], [1, 0xffff], [40, 422], [1, 0xffff], [1, 0xffff], [1, 0xffff], [1, 0xffff], [1, 0xffff]];

const ev_rateByCode: [i32; 7] = [8000, 11025, 22050, 16000, 32000, 44100, 48000];

const DEVICE_RATES: i32 = 0x1 | 0x10 | 0x100 | 0x10000 | 0x100000 | 0x1000000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiCall {
    /// `api_set_param(h2, k, p, v)` → `es_setParam` (eci_state.c).
    SetParam { kind: i32, p: i32, v: i32 },
    /// `api_register_samples(h2, buf, bytes, fmt)`
    RegisterSamples { buf: i32, bytes: i32, hz: Option<i32> },
    /// `api_register_phonemes(h2, buf, n, kind)`.
    RegisterPhonemes { buf: i32, n: i32, kind: i32 },
    /// `api_new_audio_format(h2, fmt)`.
    NewAudioFormat { hz: i32, filename: Vec<u8>, blocks: i32, block_bytes: i32, preroll_blocks: i32, preroll_bytes: i32 },
    /// `api_delete_audio_format(h2)`.
    DeleteAudioFormat,
    /// `api_add_text(h2, s, len, 0, annotate, 0)` → `tf_addText`.
    AddText { text: Vec<u8>, annotate: i32 },
    /// `api_insert_index(h2, n)`.
    InsertIndex(i32),
    /// `api_block(h2)`.
    Block,
    /// `api_unblock(h2)`.
    Unblock,
    /// `api_synthesize(h2)`.
    Synthesize,
    /// `api_synchronize(h2)`.
    Synchronize,
}

/// `OldInst` (eci_old.h)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OldInst {
    pub callback: bool,
    pub env: [i32; OI_ENV_WORDS],
    pub env_saved: [i32; OI_ENV_WORDS],
    pub voice: Voice,
    pub voice_saved: Voice,
    pub voices: [Voice; OLD_VOICES],
    pub sampbuf: i32,
    pub sampbuf_saved: i32,
    pub samproom: i32,
    pub samproom_saved: i32,
    pub lastindex: i32,
    pub where_: i32,
    pub filename: Vec<u8>,
    pub filename_saved: Vec<u8>,
    pub queue: Vec<QueueElement>,
    pub ready: i32,
    pub ready2: i32,
    pub refused_all: u32,
    pub refused: u32,
    pub busy: i32,
    pub concat: VoiceTable,
    pub standard: VoiceTable,
    pub languages: Vec<(i32, bool)>,
    pub calls: Vec<ApiCall>,
}

impl Default for OldInst {
    fn default() -> Self {
        OldInst {
            callback: false,
            env: [0; OI_ENV_WORDS],
            env_saved: [0; OI_ENV_WORDS],
            voice: Voice::default(),
            voice_saved: Voice::default(),
            voices: [Voice::default(); OLD_VOICES],
            sampbuf: 0,
            sampbuf_saved: 0,
            samproom: 0,
            samproom_saved: 0,
            lastindex: 0,
            where_: 0,
            filename: Vec::new(),
            filename_saved: Vec::new(),
            queue: Vec::new(),
            ready: 0,
            ready2: 0,
            refused_all: 0,
            refused: 0,
            busy: 0,
            concat: VoiceTable::new(super::voicetable::CV_TABLE_BYTES),
            standard: VoiceTable::new(super::voicetable::VOICE_TABLE_BYTES),
            languages: Vec::new(),
            calls: Vec::new(),
        }
    }
}

impl OldInst {
    /// `OI_RATE(h)`.
    pub fn rate(&self) -> i32 {
        self.env[ENV_RATE]
    }

    /// `OI_LANG(h)`.
    pub fn lang(&self) -> i32 {
        self.env[ENV_LANGUAGE]
    }

    /// `OI_VOICENO(h)`.
    pub fn voiceno(&self) -> i32 {
        self.env[ENV_VOICENO]
    }

    fn refuse(&mut self, bit: u32) {
        self.refused = bit;
        self.refused_all |= bit;
    }
}

fn checkone(have: i32, want: i32) -> bool {
    match have {
        0x60000 => want == 0x60000 || want == 0x60100 || want == 0x60800,
        0x60001 => want == 0x60001 || want == 0x60101 || want == 0x60201 || want == 0x60801,
        0x80000 => want == 0x80000 || want == 0x80100 || want == 0x80200 || want == 0x80300 || want == 0x80400 || want == 0x80800,
        0xa0000 => want == 0xa0000 || want == 0xa0800,
        _ => want == have,
    }
}

/// C: `src/eci/api/eci_env.c`, `ev_checklang`.
pub fn ev_checklang(want: i32, languages: &[(i32, bool)]) -> i32 {
    languages.iter().any(|&(id, _)| checkone(id, want)) as i32
}

/// C: `src/eci/api/eci_env.c`, `ev_rateIsCoded`.
fn ev_rateIsCoded(rate: i32) -> bool {
    rate >= 0 && rate < ev_rateByCode.len() as i32
}

/// C: `src/eci/api/eci_env.c`, `ev_sampleRateSupported`.
pub fn ev_sampleRateSupported(rate: i32) -> i32 {
    if ev_rateHz(rate) == 0 {
        return 0;
    }
    if !ev_rateIsCoded(rate) {
        return 1;
    }
    let caps5 = DEVICE_RATES;
    let bit = match rate {
        0 => 0x00000001,
        1 => 0x00000010,
        2 => 0x00000100,
        3 => 0x00010000,
        4 => 0x00100000,
        5 => 0x01000000,
        _ => return 1,
    };
    ((caps5 & bit) != 0) as i32
}

/// C: `src/eci/api/eci_env.c`, `ev_rateHz`.
pub fn ev_rateHz(rate: i32) -> i32 {
    if ev_rateIsCoded(rate) {
        return ev_rateByCode[rate as usize];
    }
    if (KLATT_RATE_MIN..=EV_RATE_MAX_HZ).contains(&rate) {
        return rate;
    }
    0
}

/// C: `src/eci/api/eci_env.c`, `ev_holding`.
fn ev_holding() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("EVV_UPSAMPLE").map_or(true, |v| v != "none"))
}

/// C: `src/eci/api/eci_env.c`, `ev_engineHz`.
pub fn ev_engineHz(hz: i32) -> i32 {
    if !(KLATT_RATE_MIN..=EV_RATE_MAX_HZ).contains(&hz) {
        return 0;
    }
    if hz == EV_BASE_LOW || hz == EV_BASE_HIGH {
        return hz;
    }
    if hz > EV_BASE_HIGH {
        if ev_holding() {
            return EV_BASE_HIGH;
        }
        return if hz <= KLATT_RATE_MAX { hz } else { 0 };
    }
    0
}

/// C: `src/eci/api/eci_env.c`, `ev_setOutputToDevice`.
pub fn ev_setOutputToDevice(h: &mut OldInst, rate: i32, blocks: i32, blockBytes: i32, prerollBlocks: i32, prerollBytes: i32) -> i32 {
    if ev_rateHz(rate) == 0 {
        return 0;
    }
    if h.where_ == WHERE_SAMPLES {
        h.calls.push(ApiCall::RegisterSamples { buf: 0, bytes: 0, hz: None });
        h.samproom = 0;
        h.sampbuf = 0;
    } else if h.where_ == WHERE_PHONEMES {
        h.calls.push(ApiCall::RegisterPhonemes { buf: 0, n: 0, kind: 7 });
    }
    h.calls.push(ApiCall::NewAudioFormat {
        hz: ev_rateHz(rate),
        filename: h.filename.clone(),
        blocks,
        block_bytes: blockBytes,
        preroll_blocks: prerollBlocks,
        preroll_bytes: prerollBytes,
    });
    h.where_ = WHERE_DEVICE;
    1
}

/// C: `src/eci/api/eci_env.c`, `ev_setOutputToSampleCallback`.
pub fn ev_setOutputToSampleCallback(h: &mut OldInst, rate: i32) -> i32 {
    if ev_rateHz(rate) == 0 {
        return 0;
    }
    if h.where_ == WHERE_DEVICE {
        h.calls.push(ApiCall::DeleteAudioFormat);
    } else if h.where_ == WHERE_PHONEMES {
        h.calls.push(ApiCall::RegisterPhonemes { buf: 0, n: 0, kind: 7 });
    }
    h.calls.push(ApiCall::RegisterSamples { buf: h.sampbuf, bytes: h.samproom.wrapping_mul(2), hz: Some(ev_rateHz(rate)) });
    h.where_ = WHERE_SAMPLES;
    1
}

/// C: `src/eci/api/eci_env.c`, `ev_setOutputToPhonemeCallback`.
pub fn ev_setOutputToPhonemeCallback(h: &mut OldInst, n: i32, buf: i32) -> i32 {
    if h.where_ == WHERE_DEVICE {
        h.calls.push(ApiCall::DeleteAudioFormat);
    } else if h.where_ == WHERE_SAMPLES {
        h.calls.push(ApiCall::RegisterSamples { buf: 0, bytes: 0, hz: None });
    }
    h.calls.push(ApiCall::RegisterPhonemes { buf, n, kind: 7 });
    h.where_ = WHERE_PHONEMES;
    1
}

/// C: `src/eci/api/eci_env.c`, `ev_saveInstanceData`.
pub fn ev_saveInstanceData(h: &mut OldInst) {
    h.filename_saved = h.filename.clone();
    h.samproom_saved = h.samproom;
    h.sampbuf_saved = h.sampbuf;
}

/// C: `src/eci/api/eci_env.c`, `ev_restoreInstanceData`.
pub fn ev_restoreInstanceData(h: &mut OldInst) {
    h.filename = h.filename_saved.clone();
    h.samproom = h.samproom_saved;
    h.sampbuf = h.sampbuf_saved;
}

/// C: `src/eci/api/eci_env.c`, `ev_setDefaultEnvironment`.
pub fn ev_setDefaultEnvironment(h: &mut OldInst, _unused: i32) -> i32 {
    const SEND: [(usize, i32); 6] = [(2, 0), (3, 3), (7, 4), (10, 1), (11, 0x0d), (12, 0x0e)];
    for (env, param) in SEND {
        h.calls.push(ApiCall::SetParam { kind: 0, p: param, v: h.env[env] });
    }
    1
}

/// C: `src/eci/api/eci_env.c`, `ev_mayForce`.
fn ev_mayForce(h: &OldInst, force: i32) -> i32 {
    let lang = h.env[ENV_LANGUAGE];
    let on_change = h.languages.iter().find(|&&(id, _)| id == lang).is_some_and(|&(_, on_change)| on_change);
    (force != 0 && !on_change) as i32
}

/// C: `src/eci/api/eci_env.c`, `ev_sendChangedActiveVoice`.
pub fn ev_sendChangedActiveVoice(h: &mut OldInst, v: &Voice, force: i32) -> i32 {
    let force = ev_mayForce(h, force);
    for i in 5..=12 {
        let word = 3 + i;
        let want = v.word(word);
        let sent = h.voice_saved.word(word);
        if force == 0 && want == sent {
            continue;
        }
        h.calls.push(ApiCall::SetParam { kind: 1, p: i as i32, v: want });
        h.voice_saved.set_word(word, want);
    }
    1
}

/// C: `src/eci/api/eci_env.c`, `ev_sendChangedEnvironment`.
pub fn ev_sendChangedEnvironment(h: &mut OldInst, e: &[i32; OI_ENV_WORDS], force: i32) -> i32 {
    const SEND: [(usize, i32); 7] = [(17, 0x10), (2, 0), (3, 3), (11, 0x0d), (7, 4), (9, 2), (10, 1)];
    let mut langMoved = false;

    if force != 0
        || e[ENV_RATE] != h.env_saved[ENV_RATE]
        || e[13] != h.env_saved[13]
        || e[14] != h.env_saved[14]
        || e[15] != h.env_saved[15]
        || e[16] != h.env_saved[16]
    {
        if h.where_ == WHERE_DEVICE {
            let (r, a, b, c, d) = (h.rate(), h.env[13], h.env[14], h.env[15], h.env[16]);
            if ev_setOutputToDevice(h, r, a, b, c, d) != 0 {
                h.env_saved[ENV_RATE] = e[ENV_RATE];
                h.env_saved[13] = e[13];
                h.env_saved[14] = e[14];
                h.env_saved[15] = e[15];
                h.env_saved[16] = e[16];
            }
        } else if h.where_ == WHERE_SAMPLES {
            if ev_setOutputToSampleCallback(h, e[ENV_RATE]) != 0 {
                h.env_saved[ENV_RATE] = e[ENV_RATE];
            }
        }
    }

    if h.ready2 == 1 {
        ev_setDefaultEnvironment(h, 0);
        h.ready2 = 0;
    }

    if force != 0 || e[ENV_LANGUAGE] != h.env_saved[ENV_LANGUAGE] {
        h.calls.push(ApiCall::SetParam { kind: 0, p: 2, v: e[ENV_LANGUAGE] });
        if ((h.env_saved[ENV_LANGUAGE] & 0xff0000) >> 16) != ((e[ENV_LANGUAGE] & 0xff0000) >> 16) {
            langMoved = true;
        }
        h.env_saved[ENV_LANGUAGE] = e[ENV_LANGUAGE];
    }

    for (n, param) in SEND {
        if ev_mayForce(h, force) == 0 && e[n] == h.env_saved[n] {
            continue;
        }
        h.calls.push(ApiCall::SetParam { kind: 0, p: param, v: e[n] });
        h.env_saved[n] = e[n];
    }

    if force != 0 || langMoved || e[ENV_ROMAN] != h.env_saved[ENV_ROMAN] {
        h.calls.push(ApiCall::SetParam { kind: 0, p: 0x0e, v: e[ENV_ROMAN] });
        h.env_saved[ENV_ROMAN] = e[ENV_ROMAN];
    }
    1
}

/// C: `src/eci/api/eci_env.c`, `ev_sendParameters`.
pub fn ev_sendParameters(h: &mut OldInst) -> i32 {
    let force = (h.ready != 0) as i32;
    let env = h.env;
    if ev_sendChangedEnvironment(h, &env, force) == 0 {
        return 0;
    }
    let voice = h.voice;
    if ev_sendChangedActiveVoice(h, &voice, force) == 0 {
        return 0;
    }
    if force != 0 {
        h.ready = 0;
    }
    1
}

const CV_RATES: i32 = 3;

/// C: `src/eci/api/eci_env.c`, `ev_concatVoice`.
fn ev_concatVoice(h: &OldInst, family: i32, dialect: i32, rate: i32) -> Option<i32> {
    if !(0..CV_RATES).contains(&rate) {
        return None;
    }
    Some(
        (family - 1) * CV_FAMILY_BYTES
            + dialect * CV_DIALECT_BYTES
            + rate * CV_RATE_BYTES
            + (h.voiceno() - 1) * super::voicetable::VOICE_BYTES as i32,
    )
}

/// C: `src/eci/api/eci_env.c`, `ev_standardVoice`.
fn ev_standardVoice(h: &OldInst, family: i32, dialect: i32) -> i32 {
    standard_entry(family, dialect, h.voiceno())
}

fn present(table: &VoiceTable, entry: Option<i32>) -> bool {
    entry.is_some_and(|e| table.word(e + super::voicetable::VOICE_PRESENT) != 0)
}

/// C: `src/eci/api/eci_env.c`, `ev_setParam`.
pub fn ev_setParam(h: &mut OldInst, which: i32, value: i32) -> i32 {
    if h.busy != 0 {
        h.refuse(0x800);
        return -1;
    }
    let mut v = value;
    let mut old;

    if which >= 0x11 || which == 0x0b || !(0..0x12).contains(&which) {
        return -1;
    }
    let w = which as usize;
    if value < ev_paramRange[w][0] || value > ev_paramRange[w][1] {
        return -1;
    }

    'done: {
        if w == ENV_LANGUAGE {
            if ev_checklang(value, &h.languages) != 0 {
                old = h.env[w];
                h.env[w] = v;
            } else {
                old = -1;
            }
            break 'done;
        }

        old = h.env[w];
        if w == ENV_DICTIONARY {
            v = if value == 1 { 0 } else { 1 };
        }

        if w == ENV_RATE {
            let mut made = 1;
            if h.where_ == WHERE_DEVICE {
                let (a, b, c, d) = (h.env[13], h.env[14], h.env[15], h.env[16]);
                made = ev_setOutputToDevice(h, value, a, b, c, d);
            } else if h.where_ == WHERE_SAMPLES {
                made = ev_setOutputToSampleCallback(h, value);
            }
            if made != 0 {
                h.env[w] = value;
            } else {
                old = -1;
            }
        }

        if w == ENV_RATE && h.env[w] != value {
            let family = ((h.lang() & 0xff0000) >> 16) as i8 as i32;
            let dialect = (h.lang() & 0xff) as i8 as i32;
            let was = ev_concatVoice(h, family, dialect, h.rate());
            let entry = ev_concatVoice(h, family, dialect, value);
            let useConcat = present(&h.concat, was) || present(&h.concat, entry);
            if useConcat {
                if let (true, Some(e)) = (present(&h.concat, entry), entry) {
                    h.voice = h.concat.voice(e + SV_FIRST);
                } else {
                    let s = ev_standardVoice(h, family, dialect);
                    h.voice = h.standard.voice(s + SV_FIRST);
                }
            }
        }

        if (ENV_ENV_FIRST..=ENV_ENV_LAST).contains(&which) {
            let mut n = [h.env[13], h.env[14], h.env[15], h.env[16]];
            n[(which - ENV_ENV_FIRST) as usize] = value;
            old = -1;
            if h.where_ != WHERE_DEVICE {
                h.env[w] = value;
                old = 0;
            } else {
                let r = h.rate();
                if ev_setOutputToDevice(h, r, n[0], n[1], n[2], n[3]) != 0 {
                    h.env[w] = value;
                    old = 0;
                }
            }
        } else {
            h.env[w] = v;
        }
    }

    if w == ENV_DICTIONARY {
        if old == 1 {
            old = 0;
        } else if old == 0 {
            old = 1;
        }
    }
    old
}

/// C: `src/eci/api/eci_env.c`, `ev_reentered`.
fn ev_reentered(h: &mut OldInst) -> bool {
    if h.busy == 0 {
        return false;
    }
    h.refuse(0x800);
    true
}

/// C: `src/eci/api/eci_env.c`, `ev_setOutputDevice`.
pub fn ev_setOutputDevice(h: &mut OldInst, dev: i32) -> i32 {
    if ev_reentered(h) {
        return 0;
    }
    let n = if dev > 0 { dev } else { 0 };
    ev_saveInstanceData(h);
    h.filename = n.to_string().into_bytes();
    let (r, a, b, c, d) = (h.rate(), h.env[13], h.env[14], h.env[15], h.env[16]);
    if ev_setOutputToDevice(h, r, a, b, c, d) == 0 {
        ev_restoreInstanceData(h);
        return 0;
    }
    h.env_saved[ENV_RATE] = h.rate();
    h.env_saved[13] = h.env[13];
    h.env_saved[14] = h.env[14];
    h.env_saved[15] = h.env[15];
    h.env_saved[16] = h.env[16];
    1
}

/// C: `src/eci/api/eci_env.c`, `ev_setOutputBuffer`.
pub fn ev_setOutputBuffer(h: &mut OldInst, n: i32, buf: i32, defaults: &Defaults) -> i32 {
    if ev_reentered(h) {
        return 0;
    }
    if !h.callback {
        return 0;
    }
    if n == 0 || buf == 0 {
        h.env[ENV_RATE] = defaults.env[ENV_RATE];
        return (ev_setOutputDevice(h, 0) != 0) as i32;
    }
    ev_saveInstanceData(h);
    h.sampbuf = buf;
    h.samproom = n;
    let r = h.rate();
    if ev_setOutputToSampleCallback(h, r) == 0 {
        ev_restoreInstanceData(h);
        return 0;
    }
    h.env_saved[ENV_RATE] = h.rate();
    1
}

/// C: `src/eci/api/eci_env.c`, `ev_generatePhonemes`.
pub fn ev_generatePhonemes(h: &mut OldInst, n: i32, buf: i32) -> i32 {
    if ev_reentered(h) {
        return 0;
    }
    h.busy = 1;
    if !h.callback || h.env[ENV_SYNTHMODE] != 1 {
        h.busy = 0;
        return 0;
    }
    let wasWhere = h.where_;
    if ev_setOutputToPhonemeCallback(h, n, buf) == 0 || et_processManualQueue(h) == 0 {
        h.busy = 0;
        return 0;
    }
    h.calls.push(ApiCall::Synthesize);
    h.calls.push(ApiCall::Synchronize);
    if wasWhere == WHERE_DEVICE {
        let (r, a, b, c, d) = (h.rate(), h.env[13], h.env[14], h.env[15], h.env[16]);
        if ev_setOutputToDevice(h, r, a, b, c, d) == 0 {
            h.busy = 0;
            return 0;
        }
    } else if wasWhere == WHERE_SAMPLES {
        let r = h.rate();
        if ev_setOutputToSampleCallback(h, r) == 0 {
            h.busy = 0;
            return 0;
        }
    }
    h.env_saved[ENV_RATE] = h.rate();
    h.busy = 0;
    1
}
