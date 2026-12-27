//! Translated from `src/eci/api/eci_misc.c`.

use super::env::{ev_checklang, ev_paramRange, ev_sampleRateSupported, OldInst, ENV_DICTIONARY, ENV_LANGUAGE, ENV_RATE};
use super::env_defaults::Defaults;

const ENV_WORDS: i32 = 0x12;

/// C: `src/eci/api/eci_misc.c`, `es_reentered`.
fn es_reentered(h: &mut OldInst) -> bool {
    if h.busy == 0 {
        return false;
    }
    h.refused = 0x800;
    h.refused_all |= 0x800;
    true
}

/// C: `src/eci/api/eci_misc.c`, `es_flipDictionary`.
pub fn es_flipDictionary(v: i32) -> i32 {
    if v == 0 {
        1
    } else {
        0
    }
}

/// C: `src/eci/api/eci_misc.c`, `eo_getParam`.
pub fn eo_getParam(h: &OldInst, which: i32) -> i32 {
    if which >= 0x11 || which == 0x0b || !(0..ENV_WORDS).contains(&which) {
        return -1;
    }
    let mut v = h.env[which as usize];
    if which as usize == ENV_DICTIONARY {
        v = es_flipDictionary(v);
    }
    v
}

/// C: `src/eci/api/eci_misc.c`, `es_getDefaultParam`.
pub fn es_getDefaultParam(d: &Defaults, which: i32, first_language: i32) -> i32 {
    if !(0..ENV_WORDS).contains(&which) {
        return -1;
    }
    let mut v = d.env[which as usize];
    if which as usize == ENV_DICTIONARY {
        v = es_flipDictionary(v);
    }
    if v == 0 && which as usize == ENV_LANGUAGE {
        return first_language;
    }
    v
}

/// C: `src/eci/api/eci_misc.c`, `es_setDefaultParam`.
pub fn es_setDefaultParam(d: &mut Defaults, which: i32, value: i32, languages: &[(i32, bool)]) -> i32 {
    let v = value;
    if !(0..ENV_WORDS).contains(&which) {
        return -1;
    }
    let w = which as usize;
    if value < ev_paramRange[w][0] || value > ev_paramRange[w][1] {
        return -1;
    }
    if w == ENV_LANGUAGE {
        if ev_checklang(value, languages) != 0 {
            let old = d.env[w];
            d.env[w] = v;
            return old;
        }
        return -1;
    }
    let mut old = d.env[w];
    if w == ENV_DICTIONARY {
        let v = if value == 1 { 0 } else { 1 };
        old = es_flipDictionary(old);
        d.env[w] = v;
        return old;
    }
    if w == ENV_RATE {
        if ev_sampleRateSupported(v) != 0 {
            d.env[w] = v;
        } else {
            old = -1;
        }
        return old;
    }
    d.env[w] = v;
    old
}

/// C: `src/eci/api/eci_misc.c`, `es_setOutputFilename`.
pub fn es_setOutputFilename(h: &mut OldInst, _name: &[u8]) -> i32 {
    es_reentered(h);
    0
}

/// C: `src/eci/api/eci_misc.c`, `es_synthesizeFile`.
pub fn es_synthesizeFile(h: &mut OldInst, _name: &[u8]) -> i32 {
    es_reentered(h);
    0
}

/// C: `src/eci/api/eci_misc.c`, `es_isBeingReentered`.
pub fn es_isBeingReentered(_h: &OldInst) -> i32 {
    0
}

/// C: `src/eci/api/eci_misc.c`, `es_progStatus`.
pub fn es_progStatus(_h: &OldInst) -> i32 {
    0
}

/// C: `src/eci/api/eci_misc.c`, `es_requestLicense`.
pub fn es_requestLicense() -> i32 {
    0
}

/// C: `src/eci/api/eci_misc.c`, `es_errorMessage`.
pub fn es_errorMessage(_h: &OldInst) {}

/// C: `src/eci/api/eci_misc.c`, `es_startLogging`.
pub fn es_startLogging(_what: i32) {}

/// C: `src/eci/api/eci_misc.c`, `es_stopLogging`.
pub fn es_stopLogging(_what: i32) {}

/// C: `src/eci/api/eci_misc.c`, `es_getLog`.
pub fn es_getLog() -> i32 {
    0
}

/// C: `src/eci/api/eci_misc.c`, `es_getIntLog`.
pub fn es_getIntLog() -> i32 {
    0
}

/// C: `src/eci/api/eci_misc.c`, `es_dialogBox`.
pub fn es_dialogBox() -> i32 {
    1
}
