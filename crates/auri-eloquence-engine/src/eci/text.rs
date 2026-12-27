//! Translated from `src/eci/api/eci_text.c`.

use super::convert::realWorld2eci;
use super::env::{
    ev_paramRange, ev_sendChangedActiveVoice, ev_sendChangedEnvironment, ev_sendParameters, ev_voiceParamRange, ApiCall, OldInst, ENV_INPUTTYPE,
    ENV_LANGUAGE, ENV_RATE, ENV_REALWORLD, ENV_SYNTHMODE, ENV_VOICENO, OI_ENV_WORDS,
};
use super::getlangs::lg_splitLanguageString;
use super::voicetable::{concat_entry, standard_entry, voice_block, Voice, VoiceTable, SV_FIRST, VOICE_PRESENT};
use super::{at, scan_i};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueElement {
    pub kind: i32,
    pub text: Vec<u8>,
    pub index: i32,
    pub env: [i32; OI_ENV_WORDS],
    pub voice: Voice,
}

/// `et_present(entry)`
fn et_present(table: &VoiceTable, entry: i32) -> bool {
    table.word(entry + VOICE_PRESENT) != 0
}

/// C: `src/eci/api/eci_text.c`, `et_digits`.
pub fn et_digits(v: i32) -> i32 {
    let mut n = 0;
    let mut v = v;
    loop {
        n += 1;
        v /= 10;
        if v <= 0 {
            break;
        }
    }
    n
}

/// C: `src/eci/api/eci_text.c`, `et_allNines`.
pub fn et_allNines(room: i32) -> i32 {
    let mut v: i32 = 0;
    for _ in 0..room {
        v = v.wrapping_mul(10).wrapping_add(9);
    }
    v
}

/// C: `src/eci/api/eci_text.c`, `et_setVoiceParam`.
fn et_setVoiceParam(voice: &mut Voice, voice2: &mut Option<&mut Voice>, code: i32, value: i32) {
    voice.set_param(code, value);
    if let Some(v2) = voice2.as_deref_mut() {
        v2.set_param(code, value);
    }
}

/// C: `src/eci/api/eci_text.c`, `et_setEnvParam`.
fn et_setEnvParam(env: &mut [i32; OI_ENV_WORDS], env2: &mut Option<&mut [i32; OI_ENV_WORDS]>, idx: usize, value: i32) {
    if value < ev_paramRange[idx][0] || value > ev_paramRange[idx][1] {
        return;
    }
    env[idx] = value;
    if let Some(e2) = env2.as_deref_mut() {
        e2[idx] = value;
    }
}

/// C: `src/eci/api/eci_text.c`, `et_processAnnotations`.
pub fn et_processAnnotations(
    concat: &VoiceTable,
    standard: &VoiceTable,
    voice: &mut Voice,
    env: &mut [i32; OI_ENV_WORDS],
    mut voice2: Option<&mut Voice>,
    mut env2: Option<&mut [i32; OI_ENV_WORDS]>,
    realWorld: i32,
    text: &mut Vec<u8>,
) {
    let end = super::cstrlen(text, 0);
    text.truncate(end);
    text.push(0);
    let (mut w, mut r, mut n) = (0usize, 0usize, 0usize);
    let mut value: i32 = 0;

    while at(text, r) != 0 {
        text[w] = text[r];
        if text[r] != b'`' {
            r += 1;
            w += 1;
            continue;
        }
        w += 1;
        r += 1;
        if w != r {
            text[w] = text[r];
        }
        n = 0;

        match text[r] {
            b'l' => {
                let (mut family, mut dialect, mut extra) = (0u8, 0u8, 0u8);
                w += 1;
                r += 1;
                let used = lg_splitLanguageString(&text[r..], &mut family, &mut dialect, &mut extra);
                n = used.max(0) as usize;
                if used <= 0 {
                    continue;
                }
                'lang: {
                    if !(1..=0x12).contains(&family) {
                        break 'lang;
                    }
                    if dialect as i32 + 1 > 2 {
                        break 'lang;
                    }
                    let (f, d) = (family as i32, dialect as i32);
                    if !et_present(concat, concat_entry(f, d, env[ENV_RATE], env[ENV_VOICENO])) && standard.word(voice_block(f, d)) != 1 {
                        break 'lang;
                    }
                    let lang = (f << 16) | ((extra as i32) << 8) | d;
                    if env[ENV_LANGUAGE] != lang {
                        let oldFamily = ((env[ENV_LANGUAGE] & 0xff0000) >> 16) as i8 as i32;
                        let oldDialect = (env[ENV_LANGUAGE] & 0xff) as i8 as i32;
                        let was = concat_entry(oldFamily, oldDialect, env[ENV_RATE], env[ENV_VOICENO]);
                        let now = concat_entry(f, d, env[ENV_RATE], env[ENV_VOICENO]);
                        if et_present(concat, was) || et_present(concat, now) {
                            if et_present(concat, now) {
                                *voice = concat.voice(now + SV_FIRST);
                            } else {
                                *voice = standard.voice(standard_entry(f, d, env[ENV_VOICENO]) + SV_FIRST);
                            }
                        }
                        env[ENV_LANGUAGE] = lang;
                        if let Some(e2) = env2.as_deref_mut() {
                            e2[ENV_LANGUAGE] = lang;
                        }
                    }
                }
            }

            b'v' => {
                r += 1;
                w += 1;
                text[w] = text[r];

                if text[r] == b'g' {
                    r += 1;
                    w += 1;
                    let Some((v, k)) = scan_i(text, r) else {
                        continue;
                    };
                    (value, n) = (v, k);
                    if value >= ev_voiceParamRange[0][0] && value <= ev_voiceParamRange[0][1] {
                        et_setVoiceParam(voice, &mut voice2, 0, value);
                    }
                } else if matches!(text[r], b'h' | b'f' | b'r' | b'y') {
                    let code = match text[r] {
                        b'h' => 1,
                        b'f' => 3,
                        b'r' => 4,
                        _ => 5,
                    };
                    r += 1;
                    w += 1;
                    let Some((v, k)) = scan_i(text, r) else {
                        continue;
                    };
                    (value, n) = (v, k);
                    if value > ev_voiceParamRange[code][1] {
                        value = ev_voiceParamRange[code][1];
                    }
                    if value >= ev_voiceParamRange[code][0] {
                        et_setVoiceParam(voice, &mut voice2, code as i32, value);
                    }
                } else if matches!(text[r], b'b' | b's' | b'v') {
                    let code = match text[r] {
                        b'b' => 2,
                        b's' => 6,
                        _ => 7,
                    };
                    r += 1;
                    w += 1;
                    let Some((v, k)) = scan_i(text, r) else {
                        continue;
                    };
                    (value, n) = (v, k);
                    if value < 0 {
                        for i in 0..n {
                            text[w + i] = text[r + i];
                        }
                        w += n;
                        r += n;
                        continue;
                    }
                    let mut v = realWorld2eci(realWorld, code as i32, value, 0, 250);
                    if v > ev_voiceParamRange[code][1] {
                        v = ev_voiceParamRange[code][1];
                    }
                    let mut room = et_digits(v) as usize;
                    if room > n {
                        room = n;
                        v = et_allNines(n as i32);
                    }
                    et_setVoiceParam(voice, &mut voice2, code as i32, v);
                    let digits = super::fmt_i(v);
                    for (i, &c) in digits.iter().take(room).enumerate() {
                        text[w + i] = c;
                    }
                    w += room;
                    r += n;
                    continue;
                } else {
                    let Some((v, k)) = scan_i(text, r) else {
                        continue;
                    };
                    (value, n) = (v, k);
                    let family = ((env[ENV_LANGUAGE] & 0xff0000) >> 16) as i8 as i32;
                    let dialect = (env[ENV_LANGUAGE] & 0xff) as i8 as i32;
                    'voice: {
                        if value <= 0 || value > 8 {
                            break 'voice;
                        }
                        let wanted = concat_entry(family, dialect, env[ENV_RATE], value);
                        let std = standard_entry(family, dialect, value);
                        if !et_present(concat, wanted) && !et_present(standard, std) {
                            break 'voice;
                        }
                        let current = concat_entry(family, dialect, env[ENV_RATE], env[ENV_VOICENO]);
                        if et_present(concat, wanted) || et_present(concat, current) {
                            if et_present(concat, wanted) {
                                *voice = concat.voice(wanted + SV_FIRST);
                            } else {
                                *voice = standard.voice(std + SV_FIRST);
                            }
                        }
                        if let Some(v2) = voice2.as_deref_mut() {
                            *v2 = *voice;
                        }
                        env[ENV_VOICENO] = value;
                        if let Some(e2) = env2.as_deref_mut() {
                            e2[ENV_VOICENO] = value;
                        }
                    }
                }
            }

            b't' | b'd' | b'p' => {
                let lead = text[r];
                r += 1;
                w += 1;
                text[w] = text[r];
                let idx = match (lead, text[r]) {
                    (b't', b's') => 2,
                    (b't', b'y') => 10,
                    (b'd', b'a') => 3,
                    (b'p', b'p') => 11,
                    _ => continue,
                };
                r += 1;
                w += 1;
                let Some((v, k)) = scan_i(text, r) else {
                    continue;
                };
                (value, n) = (v, k);
                et_setEnvParam(env, &mut env2, idx, value);
            }

            _ => continue,
        }

        if w == r {
            w += n;
            r += n;
        }
    }

    text[w] = text[r];
    let end = super::cstrlen(text, 0);
    text.truncate(end);
}

/// C: `src/eci/api/eci_text.c`, `et_createTextElement`.
pub fn et_createTextElement(h: &mut OldInst, text: &[u8], len: i32, annotate: i32) -> QueueElement {
    let n = (len.max(0) as usize).min(super::cstrlen(text, 0));
    let mut e = QueueElement { kind: 0, text: text[..n].to_vec(), index: 0, env: h.env, voice: h.voice };
    if annotate == 1 {
        let rw = e.env[ENV_REALWORLD];
        et_processAnnotations(&h.concat, &h.standard, &mut h.voice, &mut h.env, None, None, rw, &mut e.text);
    }
    e
}

/// C: `src/eci/api/eci_text.c`, `et_createIndexElement`.
pub fn et_createIndexElement(h: &OldInst, n: i32) -> QueueElement {
    QueueElement { kind: 1, text: Vec::new(), index: n, env: h.env, voice: h.voice }
}

/// C: `src/eci/api/eci_text.c`, `et_addToManualQueue`.
pub fn et_addToManualQueue(h: &mut OldInst, e: QueueElement) {
    h.queue.push(e);
}

/// C: `src/eci/api/eci_text.c`, `et_processManualQueue`.
pub fn et_processManualQueue(h: &mut OldInst) -> i32 {
    if h.queue.is_empty() {
        return 1;
    }
    h.calls.push(ApiCall::Block);
    let queue = std::mem::take(&mut h.queue);
    for e in queue {
        if h.ready != 0 {
            ev_sendChangedEnvironment(h, &e.env, 1);
            ev_sendChangedActiveVoice(h, &e.voice, 1);
            h.ready = 0;
        } else {
            ev_sendChangedEnvironment(h, &e.env, 0);
            ev_sendChangedActiveVoice(h, &e.voice, 0);
        }
        if e.kind == 0 {
            let annotate = (e.env[ENV_INPUTTYPE] == 1) as i32;
            let mut text = e.text;
            if annotate != 0 {
                let OldInst { concat, standard, voice_saved, env_saved, .. } = h;
                et_processAnnotations(concat, standard, voice_saved, env_saved, None, None, 0, &mut text);
            }
            h.calls.push(ApiCall::AddText { text, annotate });
        } else if e.kind == 1 {
            h.calls.push(ApiCall::InsertIndex(e.index));
        }
    }
    h.calls.push(ApiCall::Unblock);
    1
}

/// C: `src/eci/api/eci_text.c`, `et_reentered`.
fn et_reentered(h: &mut OldInst, bit: u32) -> bool {
    if h.busy == 0 {
        return false;
    }
    h.refused = bit;
    h.refused_all |= bit;
    true
}

/// C: `src/eci/api/eci_text.c`, `et_insertIndex`.
pub fn et_insertIndex(h: &mut OldInst, n: i32) -> i32 {
    if et_reentered(h, 0x800) {
        return 0;
    }
    if h.env[ENV_SYNTHMODE] == 1 {
        let e = et_createIndexElement(h, n);
        et_addToManualQueue(h, e);
        return 1;
    }
    if ev_sendParameters(h) == 0 {
        return 0;
    }
    h.calls.push(ApiCall::InsertIndex(n));
    1
}

/// C: `src/eci/api/eci_text.c`, `et_synthesize`.
pub fn et_synthesize(h: &mut OldInst) -> i32 {
    if et_reentered(h, 0x800) {
        return 0;
    }
    if et_processManualQueue(h) == 0 {
        return 0;
    }
    h.calls.push(ApiCall::Synthesize);
    1
}

/// C: `src/eci/api/eci_text.c`, `et_addText`.
pub fn et_addText(h: &mut OldInst, text: &[u8]) -> i32 {
    if et_reentered(h, 0x800) {
        return 0;
    }
    let s = super::cstr(text, 0);
    if s.is_empty() {
        return 1;
    }
    let bom = s.len() > 2 && s[0] == 0xef && s[1] == 0xbb && s[2] == 0xbf;
    let annotate = (h.env[ENV_INPUTTYPE] == 1) as i32;
    let body = if bom { &s[3..] } else { s };
    let len = body.len() as i32;
    if len == 0 {
        return 1;
    }

    if h.env[ENV_SYNTHMODE] == 1 {
        let anno = h.env[ENV_INPUTTYPE];
        let e = et_createTextElement(h, body, len, anno);
        et_addToManualQueue(h, e);
        return 1;
    }

    if et_processManualQueue(h) == 0 {
        return 0;
    }
    if ev_sendParameters(h) == 0 {
        return 0;
    }

    if annotate != 0 {
        let mut copy = body.to_vec();
        let rw = h.env[ENV_REALWORLD];
        let OldInst { concat, standard, voice, voice_saved, env, env_saved, .. } = h;
        et_processAnnotations(concat, standard, voice, env, Some(voice_saved), Some(env_saved), rw, &mut copy);
        h.calls.push(ApiCall::AddText { text: copy, annotate });
    } else {
        h.calls.push(ApiCall::AddText { text: s.to_vec(), annotate });
    }
    1
}
