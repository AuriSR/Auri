//! Translated from `src/eci/api/eci_voice.c`.

use super::convert::{eci2RealWorld, realWorld2eci, PARAM_PITCH, PARAM_SPEED, PARAM_VOLUME};
use super::env::{ev_realWorldVoiceParamRange, ev_voiceParamRange, OldInst, ENV_LANGUAGE, ENV_REALWORLD};
use super::voicetable::{concat_entry, standard_entry, Voice, SV_FIRST, VOICE_PRESENT};

const VOICE_PITCH_HZ: usize = 0x44 / 4;
const VOICE_SPEED_WPM: usize = 0x48 / 4;
const VOICE_VOLUME_RW: usize = 0x4c / 4;
const VOICE_NAME_ROOM: usize = 0x1e;

pub const EDITABLE_FIRST: i32 = 9;
pub const EDITABLE_LAST: i32 = 16;
pub const STANDARD_LAST: i32 = 8;

pub const VOICE_OK: i32 = 0;
pub const VOICE_FAILED: i32 = 1;
pub const VOICE_BAD_ARG: i32 = 2;
pub const VOICE_NO_ROOM: i32 = 3;

/// C: `src/eci/api/eci_voice.c`, `getRealWorldVoiceParam`.
pub fn getRealWorldVoiceParam(v: &Voice, which: i32) -> i32 {
    match which {
        PARAM_PITCH => v.word(VOICE_PITCH_HZ),
        PARAM_SPEED => v.word(VOICE_SPEED_WPM),
        PARAM_VOLUME => v.word(VOICE_VOLUME_RW),
        _ => v.param(which),
    }
}

/// C: `src/eci/api/eci_voice.c`, `setRealWorldVoiceParam`.
pub fn setRealWorldVoiceParam(voice: &mut Voice, which: i32, value: i32) -> i32 {
    let was = getRealWorldVoiceParam(voice, which);
    match which {
        PARAM_PITCH => voice.set_word(VOICE_PITCH_HZ, value),
        PARAM_SPEED => voice.set_word(VOICE_SPEED_WPM, value),
        PARAM_VOLUME => voice.set_word(VOICE_VOLUME_RW, value),
        _ => {}
    }
    was
}

/// C: `src/eci/api/eci_voice.c`, `setRealWorldParamsFromECIParams`.
pub fn setRealWorldParamsFromECIParams(voice: &mut Voice, which: i32) {
    if which == -1 {
        for p in [PARAM_PITCH, PARAM_SPEED, PARAM_VOLUME] {
            let v = eci2RealWorld(1, p, voice.param(p));
            setRealWorldVoiceParam(voice, p, v);
        }
        return;
    }
    if which != PARAM_PITCH && (which <= 5 || which > PARAM_VOLUME) {
        return;
    }
    let v = eci2RealWorld(1, which, voice.param(which));
    setRealWorldVoiceParam(voice, which, v);
}

fn vc_family(h: &OldInst) -> i32 {
    ((h.env[ENV_LANGUAGE] & 0xff0000) >> 16) as i8 as i32
}

fn vc_dialect(h: &OldInst) -> i32 {
    (h.env[ENV_LANGUAGE] & 0xff) as i8 as i32
}

/// C: `src/eci/api/eci_voice.c`, `vc_languageVoice`.
fn vc_languageVoice(h: &OldInst, voiceno: i32) -> Voice {
    let (family, dialect) = (vc_family(h), vc_dialect(h));
    let entry = concat_entry(family, dialect, h.rate(), voiceno);
    if h.concat.word(entry + VOICE_PRESENT) != 0 {
        return h.concat.voice(entry + SV_FIRST);
    }
    h.standard.voice(standard_entry(family, dialect, voiceno) + SV_FIRST)
}

/// C: `src/eci/api/eci_voice.c`, `vc_editableVoice`.
fn vc_editable(voiceno: i32) -> usize {
    (voiceno - EDITABLE_FIRST) as usize
}

/// C: `src/eci/api/eci_voice.c`, `vc_rc_to_VoiceError`.
pub fn vc_rc_to_VoiceError(rc: i32) -> i32 {
    if rc == -24 {
        return VOICE_NO_ROOM;
    }
    if rc < -24 {
        return VOICE_FAILED;
    }
    if rc <= -22 {
        return VOICE_BAD_ARG;
    }
    if rc == -20 {
        return VOICE_BAD_ARG;
    }
    if rc == 0 {
        return VOICE_OK;
    }
    VOICE_FAILED
}

fn vc_reentered(h: &mut OldInst) -> bool {
    if h.busy == 0 {
        return false;
    }
    h.refused = 0x800;
    h.refused_all |= 0x800;
    true
}

/// C: `src/eci/api/eci_voice.c`, `vc_writable`.
fn vc_writable(voiceno: i32) -> bool {
    voiceno == 0 || (voiceno > STANDARD_LAST && voiceno <= EDITABLE_LAST)
}

/// C: `src/eci/api/eci_voice.c`, `vc_copyVoice`.
pub fn vc_copyVoice(h: &mut OldInst, from: i32, to: i32) -> i32 {
    if vc_reentered(h) {
        return 0;
    }
    let (family, dialect) = (vc_family(h), vc_dialect(h));
    if !vc_writable(to) {
        return 0;
    }
    if from != 0 {
        if from <= 0 || from > EDITABLE_LAST {
            return 0;
        }
        if from <= STANDARD_LAST && h.standard.word(standard_entry(family, dialect, from) + VOICE_PRESENT) == 0 {
            return 0;
        }
    }
    let buf = if from == 0 {
        h.voice
    } else if from > STANDARD_LAST {
        let entry = concat_entry(family, dialect, h.rate(), from);
        if h.concat.word(entry + VOICE_PRESENT) != 0 {
            h.concat.voice(entry + SV_FIRST)
        } else {
            h.voices[vc_editable(from)]
        }
    } else {
        vc_languageVoice(h, from)
    };
    if to == 0 {
        h.voice = buf;
        h.env_saved[super::env::ENV_VOICENO] = h.voiceno();
        h.env[super::env::ENV_VOICENO] = from;
        h.ready = 1;
    } else {
        h.voices[vc_editable(to)] = buf;
    }
    1
}

/// C: `src/eci/api/eci_voice.c`, `vc_getVoiceParam`.
pub fn vc_getVoiceParam(h: &OldInst, voiceno: i32, which: i32) -> i32 {
    if which == 8 || !(0..=EDITABLE_LAST).contains(&voiceno) || !(0..=8).contains(&which) {
        return -1;
    }
    let realWorld = h.env[ENV_REALWORLD] == 1;
    let v = if voiceno == 0 {
        h.voice
    } else if voiceno > STANDARD_LAST {
        h.voices[vc_editable(voiceno)]
    } else {
        vc_languageVoice(h, voiceno)
    };
    if realWorld {
        getRealWorldVoiceParam(&v, which)
    } else {
        v.param(which)
    }
}

/// C: `src/eci/api/eci_voice.c`, `vc_setVoiceParam`.
pub fn vc_setVoiceParam(h: &mut OldInst, voiceno: i32, which: i32, value: i32) -> i32 {
    if vc_reentered(h) {
        return -1;
    }
    let realWorld = h.env[ENV_REALWORLD] == 1;
    if realWorld {
        let Some(range) = ev_realWorldVoiceParamRange.get(which as usize) else {
            return -1;
        };
        if value > range[1] || value < range[0] {
            return -1;
        }
    }
    let old = -1;
    if !vc_writable(voiceno) {
        return old;
    }
    if !(0..8).contains(&which) {
        return old;
    }
    let rw = h.env[ENV_REALWORLD];
    if value < eci2RealWorld(rw, which, ev_voiceParamRange[which as usize][0]) {
        return old;
    }
    if value > eci2RealWorld(rw, which, ev_voiceParamRange[which as usize][1]) {
        return old;
    }
    let v = if voiceno == 0 { &mut h.voice } else { &mut h.voices[vc_editable(voiceno)] };
    if realWorld {
        let old = setRealWorldVoiceParam(v, which, value);
        v.set_param(which, realWorld2eci(1, which, value, 0, 250));
        old
    } else {
        let old = v.param(which);
        v.set_param(which, value);
        setRealWorldParamsFromECIParams(v, which);
        old
    }
}

/// C: `src/eci/api/eci_voice.c`, `vc_getVoiceName`.
pub fn vc_getVoiceName(h: &OldInst, voiceno: i32) -> Option<Vec<u8>> {
    if !(0..=EDITABLE_LAST).contains(&voiceno) {
        return None;
    }
    let v = if voiceno == 0 {
        h.voice
    } else if voiceno > STANDARD_LAST {
        h.voices[vc_editable(voiceno)]
    } else {
        vc_languageVoice(h, voiceno)
    };
    if super::langidnt::isUnicodeCodeSet(0x800, h.env[ENV_LANGUAGE]) != 0 {
        return None;
    }
    Some(v.name().to_vec())
}

/// C: `src/eci/api/eci_voice.c`, `vc_setVoiceName`.
pub fn vc_setVoiceName(h: &mut OldInst, voiceno: i32, name: &[u8]) -> i32 {
    if vc_reentered(h) {
        return 0;
    }
    if vc_writable(voiceno) {
        let v = if voiceno == 0 { &mut h.voice } else { &mut h.voices[vc_editable(voiceno)] };
        let s = super::cstr(name, 0);
        for i in 0..VOICE_NAME_ROOM {
            v.0[i] = s.get(i).copied().unwrap_or(0);
        }
        v.0[VOICE_NAME_ROOM] = 0;
    }
    1
}
