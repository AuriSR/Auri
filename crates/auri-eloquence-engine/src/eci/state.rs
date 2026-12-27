//! Translated from `src/eci/api/eci_state.c`.

use super::iniread::{ini_ctor, ini_getFirstSection, ini_getNextSection, IniFileReader};
use super::langidnt::{lidnt_setPackedInt, write_text, LangIdentifier};
use super::{fmt_u, strcmp};

pub const ECI_FAILED: i32 = -2;
pub const ECI_BAD_PARAM: i32 = -6;
pub const ECI_NO_LANG: i32 = -14;

/// `ECIstate` (eci_instance.h)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ECIstate {
    pub param: [i32; 20],
    pub spr: i32,
    pub lang: Option<LangIdentifier>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThreadCall {
    /// `st_addText(t, s, n, flag)`
    AddText {
        text: Vec<u8>,
        flag: i32,
    },
    /// `st_addParam(t, s, n)`
    AddParam(Vec<u8>),
    /// `st_changeRomParam(t, p, v)`.
    ChangeRomParam {
        p: i32,
        v: i32,
    },
    /// `st_changeLanguage(t, l)`.
    ChangeLanguage(LangIdentifier),
    /// `st_changeVoice(t, v)`.
    ChangeVoice(i32),
    /// `st_setPhonemeIndicies(t, v)`.
    SetPhonemeIndicies(i32),
    /// `st_changeFilter(t, a, b, c, d)`.
    ChangeFilter {
        a: i32,
        b: i32,
        c: i32,
        d: i8,
    },
    /// `stm_newFilter(t, a, b, &made)`
    NewFilter {
        a: i32,
        b: i32,
    },
    /// `stm_activateFilterByIdFlag(t, id, on)`.
    ActivateFilter {
        id: u32,
        on: i8,
    },
    /// `stm_deactivateFilterByIdFlag(t, id, on)`.
    DeactivateFilter {
        id: u32,
        on: i8,
    },
    /// `stm_deleteFilterByNumbers(t, a, b)`.
    DeleteFilter {
        a: i32,
        b: i32,
    },
    /// `st_changePitch(t, p, v)`
    ChangePitch {
        p: i32,
        v: i32,
    },
    /// `st_changePitchString(t, p, v)`
    ChangePitchString {
        p: i32,
        name: Vec<u8>,
    },
    ChangeFluctuation {
        p: i32,
        v: i32,
    },
    ChangeFluctuationString {
        p: i32,
        name: Vec<u8>,
    },
    ChangeSpeed {
        p: i32,
        v: i32,
    },
    ChangeSpeedString {
        p: i32,
        name: Vec<u8>,
    },
    ChangeVolume {
        p: i32,
        v: i32,
    },
    /// `st_changeETIEmphasis(t)`.
    ChangeETIEmphasis,
    /// `st_insertStringIndex(t, s)` (`` `ui"..." ``).
    InsertStringIndex(Vec<u8>),
    /// `st_insertAudioIndex(t, s)` (`` `aud"..." ``).
    InsertAudioIndex(Vec<u8>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SynthThread {
    /// `ST_CORPORA(t)`
    pub corpora: u32,
    pub calls: Vec<ThreadCall>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineCall {
    ProcessRemaining(Vec<u8>),
    WantPhonemeIndices(i32),
}

/// `"`%s%u"`.
fn anno_int(code: &[u8], value: i32) -> Vec<u8> {
    let mut buf = vec![b'`'];
    buf.extend_from_slice(code);
    buf.extend_from_slice(&fmt_u(value));
    buf
}

/// C: `src/eci/api/eci_state.c`, `lang_ctor`.
pub fn lang_ctor(s: &[u8]) -> LangIdentifier {
    let mut l = LangIdentifier::default();
    let s = super::cstr(s, 0);
    let n = s.len().min(12);
    l.text[..n].copy_from_slice(&s[..n]);
    lidnt_setPackedInt(&mut l);
    l
}

/// C: `src/eci/api/eci_state.c`, `lang_setString`.
pub fn lang_setString(l: &mut LangIdentifier) {
    let s = format!("{}.{}", (l.packed >> 16) & 0xff, l.packed & 0xff);
    write_text(l, s.as_bytes());
}

/// C: `src/eci/api/eci_state.c`, `es_sendAnnotationInt`.
pub fn es_sendAnnotationInt(_s: &ECIstate, code: &[u8], value: i32, thread: &mut SynthThread) -> i32 {
    thread.calls.push(ThreadCall::AddParam(anno_int(code, value)));
    0
}

/// C: `src/eci/api/eci_state.c`, `es_sendAnnotationStr`.
pub fn es_sendAnnotationStr(_s: &ECIstate, code: &[u8], text: &[u8], thread: &mut SynthThread) -> i32 {
    let mut buf = vec![b'`'];
    buf.extend_from_slice(code);
    buf.extend_from_slice(super::cstr(text, 0));
    thread.calls.push(ThreadCall::AddParam(buf));
    0
}

/// C: `src/eci/api/eci_state.c`, `es_setStandardVoice`.
pub fn es_setStandardVoice(s: &ECIstate, v: i32, thread: &mut SynthThread) -> i32 {
    es_sendAnnotationInt(s, b"v", v, thread)
}

/// C: `src/eci/api/eci_state.c`, `es_paramToEngine`.
pub fn es_paramToEngine(s: &ECIstate, p: i32, engine: &mut Vec<EngineCall>) -> i32 {
    let mut buf: Vec<u8> = Vec::new();
    let mut say = true;
    let code: Option<&[u8]> = match p {
        0 => Some(b"ts"),
        1 => Some(b"ty"),
        3 => Some(b"da"),
        4 => {
            engine.push(EngineCall::WantPhonemeIndices(s.param[p as usize]));
            say = false;
            None
        }
        5 => Some(b"vg"),
        6 => Some(b"vh"),
        7 => Some(b"vb"),
        8 => Some(b"vf"),
        9 => Some(b"vr"),
        10 => Some(b"vy"),
        11 => Some(b"vs"),
        12 => Some(b"vv"),
        13 => Some(b"pp"),
        16 => {
            if s.param[16] <= 8 {
                let v = if s.param[16] != 0 { s.param[16] } else { 1 };
                buf = anno_int(b"v", v);
            }
            None
        }
        _ => {
            say = false;
            None
        }
    };
    if let Some(code) = code {
        buf = anno_int(code, s.param[p as usize]);
    }
    if say {
        engine.push(EngineCall::ProcessRemaining(buf));
    }
    1
}

/// C: `src/eci/api/eci_state.c`, `es_setCurrentState`.
pub fn es_setCurrentState(s: &ECIstate, engine: &mut Vec<EngineCall>, with_voice: i32) -> i32 {
    let mut ok = 1;
    let mut i = 0;
    while ok != 0 && i < 20 {
        if i == 16 {
            if with_voice != 0 {
                ok = es_paramToEngine(s, i, engine);
            }
        } else {
            ok = es_paramToEngine(s, i, engine);
        }
        i += 1;
    }
    if ok != 0 && s.spr != 0 {
        engine.push(EngineCall::ProcessRemaining(b"`espr1 `esp0".to_vec()));
    } else if ok != 0 && s.spr == 0 {
        engine.push(EngineCall::ProcessRemaining(b"`espr0 `esp1".to_vec()));
    }
    ok
}

/// C: `src/eci/api/eci_state.c`, `es_paramFromEngine`.
pub fn es_paramFromEngine(s: &mut ECIstate, p: i32, v: i32) {
    s.param[p as usize] = v;
}

/// C: `src/eci/api/eci_state.c`, `es_getParam`.
pub fn es_getParam(s: &ECIstate, kind: i32, p: i32, out: &mut i32) -> i32 {
    let mut rc = 0;
    *out = -1;
    if kind == 0 {
        if p >= 0 && (p <= 4 || (p > 12 && p <= 16)) {
            *out = s.param[p as usize];
        } else {
            rc = ECI_BAD_PARAM;
        }
    } else if kind == 1 {
        if (5..=12).contains(&p) {
            *out = s.param[p as usize];
        } else {
            rc = ECI_BAD_PARAM;
        }
    } else {
        rc = ECI_BAD_PARAM;
    }
    rc
}

/// C: `src/eci/api/eci_state.c`, `setGeneral`.
fn setGeneral(s: &mut ECIstate, p: i32, v: i32, thread: &mut SynthThread, extra: i32) -> i32 {
    let rc;
    match p {
        0 => {
            if !(0..=3).contains(&v) {
                return ECI_BAD_PARAM;
            }
            rc = es_sendAnnotationInt(s, b"ts", v, thread);
            thread.calls.push(ThreadCall::ChangeRomParam { p, v });
            rc
        }
        1 => {
            if !(0..=1).contains(&v) {
                return ECI_BAD_PARAM;
            }
            es_sendAnnotationInt(s, b"ty", v, thread)
        }
        2 => {
            let mut want = LangIdentifier { packed: v, ..Default::default() };
            lang_setString(&mut want);
            thread.calls.push(ThreadCall::ChangeLanguage(want));
            0
        }
        3 => {
            if !(0..=1).contains(&v) {
                return ECI_BAD_PARAM;
            }
            thread.calls.push(ThreadCall::ChangeRomParam { p, v });
            es_sendAnnotationInt(s, b"da", v, thread)
        }
        4 => {
            if !(0..=1).contains(&v) {
                return ECI_BAD_PARAM;
            }
            thread.calls.push(ThreadCall::SetPhonemeIndicies(v));
            0
        }
        13 => {
            if !(0..=1).contains(&v) {
                return ECI_BAD_PARAM;
            }
            es_sendAnnotationInt(s, b"pp", v, thread)
        }
        14 => {
            s.param[p as usize] = v;
            thread.calls.push(ThreadCall::ChangeRomParam { p, v });
            0
        }
        15 => {
            thread.calls.push(ThreadCall::ChangeRomParam { p, v });
            0
        }
        16 => {
            if v > 8 {
                return 0;
            }
            thread.calls.push(ThreadCall::ChangeVoice(v));
            rc = es_sendAnnotationInt(s, b"v", v, thread);
            s.param[p as usize] = v;
            rc
        }
        19 => {
            thread.calls.push(ThreadCall::ChangeFilter { a: p, b: v, c: extra, d: 0 });
            0
        }
        20 => {
            if extra == 1 {
                thread.calls.push(ThreadCall::NewFilter { a: 0, b: v });
                thread.calls.push(ThreadCall::ActivateFilter { id: v as u32, on: 1 });
                return 0;
            }
            thread.calls.push(ThreadCall::DeactivateFilter { id: v as u32, on: 1 });
            thread.calls.push(ThreadCall::DeleteFilter { a: 0, b: v });
            0
        }
        _ => ECI_BAD_PARAM,
    }
}

/// C: `src/eci/api/eci_state.c`, `setVoice`.
fn setVoice(s: &mut ECIstate, p: i32, v: i32, name: &[u8], thread: &mut SynthThread) -> i32 {
    let mut rc = 0;
    match p {
        5 => {
            if !(0..=1).contains(&v) {
                return ECI_BAD_PARAM;
            }
            es_sendAnnotationInt(s, b"vg", v, thread)
        }
        6 => es_sendAnnotationInt(s, b"vh", v, thread),
        7 => {
            thread.calls.push(ThreadCall::ChangePitch { p, v });
            es_sendAnnotationInt(s, b"vb", v, thread)
        }
        8 => {
            thread.calls.push(ThreadCall::ChangeFluctuation { p, v });
            es_sendAnnotationInt(s, b"vf", v, thread)
        }
        9 => es_sendAnnotationInt(s, b"vr", v, thread),
        10 => es_sendAnnotationInt(s, b"vy", v, thread),
        11 => {
            thread.calls.push(ThreadCall::ChangeSpeed { p, v });
            es_sendAnnotationInt(s, b"vs", v, thread)
        }
        12 => {
            if thread.corpora == 0 {
                thread.calls.push(ThreadCall::ChangeVolume { p, v });
            }
            if rc == 0 {
                rc = es_sendAnnotationInt(s, b"vv", v, thread);
            }
            if thread.corpora != 0 {
                thread.calls.push(ThreadCall::ChangeVolume { p, v });
                rc = 0;
            }
            rc
        }
        13 => {
            thread.calls.push(ThreadCall::ChangeETIEmphasis);
            0
        }
        30 => {
            let copy = super::cstr(name, 0).to_vec();
            thread.calls.push(ThreadCall::ChangeSpeedString { p, name: copy.clone() });
            es_sendAnnotationStr(s, b"vs", &copy, thread)
        }
        31 => {
            let copy = super::cstr(name, 0).to_vec();
            thread.calls.push(ThreadCall::ChangePitchString { p, name: copy.clone() });
            es_sendAnnotationStr(s, b"vb", &copy, thread)
        }
        32 => {
            let copy = super::cstr(name, 0).to_vec();
            thread.calls.push(ThreadCall::ChangeFluctuationString { p, name: copy.clone() });
            es_sendAnnotationStr(s, b"vf", &copy, thread)
        }
        _ => ECI_BAD_PARAM,
    }
}

/// C: `src/eci/api/eci_state.c`, `es_setParam`.
pub fn es_setParam(s: &mut ECIstate, kind: i32, p: i32, v: i32, name: &[u8], thread: &mut SynthThread, extra: i32) -> i32 {
    match kind {
        0 => setGeneral(s, p, v, thread, extra),
        1 => setVoice(s, p, v, name, thread),
        _ => ECI_BAD_PARAM,
    }
}

/// C: `src/eci/api/eci_state.c`, `es_iniToIntTimes10`.
pub fn es_iniToIntTimes10(name: Option<&[u8]>) -> i32 {
    let Some(name) = name else {
        return 0;
    };
    if super::at(name, 0) == 0 {
        return 0;
    }
    let mut v = super::atoi(name, 1).wrapping_mul(10);
    let body = super::cstr(name, 1);
    if let Some(dot) = body.iter().position(|&c| c == b'.') {
        v = v.wrapping_add(super::atoi(body, dot + 1));
    }
    v
}

/// C: `src/eci/api/eci_state.c`, `langFromSection`.
fn langFromSection(section: &[u8]) -> LangIdentifier {
    lang_ctor(&super::getlangs::section_name(section))
}

/// C: `src/eci/api/eci_state.c`, `es_setInitialState`, `stl_initialize`.
pub fn es_setInitialState(s: &mut ECIstate, ini: &[u8], lang: i32) -> Vec<LangIdentifier> {
    let mut reader = IniFileReader::default();
    ini_ctor(&mut reader, ini);
    let mut tries = Vec::new();
    s.lang = None;
    if lang != 0 {
        let mut l = LangIdentifier { packed: lang, ..Default::default() };
        lang_setString(&mut l);
        s.lang = Some(l);
        tries.push(l);
        return tries;
    }

    if let Some(mut first) = ini_getFirstSection(&mut reader) {
        while let Some(next) = ini_getNextSection(&mut reader) {
            if strcmp(&next, &first) < 0 {
                first = next;
            }
        }
        let l = langFromSection(&first);
        s.lang = Some(l);
        tries.push(l);
    }

    let high: Vec<u8> = b"[10.0]".to_vec();
    let mut low: [u8; 8] = [0; 8];
    low[..5].copy_from_slice(b"[0.0]");
    let mut found = false;
    let mut turns = 0;
    loop {
        if found || turns > 4096 {
            break;
        }
        turns += 1;
        let mut high_name = high.clone();
        let mut sec = ini_getFirstSection(&mut reader);
        let mut here = es_iniToIntTimes10(sec.as_deref());
        let mut hi = es_iniToIntTimes10(Some(&high_name));
        let lo = es_iniToIntTimes10(Some(&low));
        while let Some(name) = sec {
            if here > lo && here < hi {
                high_name.clone_from(&name);
                hi = es_iniToIntTimes10(Some(&high_name));
            }
            sec = ini_getNextSection(&mut reader);
            here = es_iniToIntTimes10(sec.as_deref());
        }
        if strcmp(&high_name, &low) == 0 {
            found = true;
        }
        if found {
            continue;
        }
        let n = super::cstrlen(&high_name, 0).min(low.len());
        low[..n].copy_from_slice(&high_name[..n]);
        let l = langFromSection(&high_name);
        s.lang = Some(l);
        tries.push(l);
    }
    tries
}
