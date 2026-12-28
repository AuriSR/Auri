//! Translated from `src/eci/lang/eci_romanizer.c`.

use super::at;

pub const ConversionTable: [u8; 256] = [
    0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x0a, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20,
    0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x2b, 0x2c, 0x2d, 0x2e, 0x2f,
    0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x3b, 0x3c, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47,
    0x48, 0x49, 0x4a, 0x4b, 0x4c, 0x4d, 0x4e, 0x4f, 0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x5b, 0x5c, 0x5d, 0x5e, 0x5f,
    0x60, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x6b, 0x6c, 0x6d, 0x6e, 0x6f, 0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77,
    0x78, 0x79, 0x7a, 0x7b, 0x7c, 0x7d, 0x7e, 0x20, 0x80, 0x20, 0x20, 0x20, 0x20, 0x85, 0x20, 0x20, 0x20, 0x20, 0x8a, 0x20, 0x8c, 0x20, 0x20, 0x20,
    0x20, 0x27, 0x27, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0x20, 0x9c, 0x20, 0x20, 0x20, 0xa0, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7,
    0xa8, 0xa9, 0xaa, 0xab, 0xac, 0xad, 0xae, 0xaf, 0xb0, 0xb1, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xbb, 0xbc, 0xbd, 0xbe, 0xbf,
    0xc0, 0xc1, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xcb, 0xcc, 0xcd, 0xce, 0xcf, 0xd0, 0xd1, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7,
    0xd8, 0xd9, 0xda, 0xdb, 0xdc, 0xdd, 0xde, 0xdf, 0xe0, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xeb, 0xec, 0xed, 0xee, 0xef,
    0xf0, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa, 0xfb, 0xfc, 0xfd, 0xfe, 0xff,
];

const backSlash: &[u8] = b"\\";
const doubleBackSlash: &[u8] = b"\\\\";
const quadBackSlash: &[u8] = b"\\\\\\\\ ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RomCall {
    /// `stw_addTextToEngine(t, text, n)` (eci_synthwork.c).
    AddTextToEngine(Vec<u8>),
    /// `stw_processRemaining(t)` (eci_synthwork.c).
    ProcessRemaining,
}

/// `RomanizerManager`
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RomanizerManager {
    pub last_flag: i32,
    pub stopped: i32,
    pub family: i32,
    pub dialect: i32,
    pub pending: Vec<u8>,
    pub pending_len: i32,
    pub has_thread: bool,
    /// `ST_CORPORA(thread)`.
    pub corpora: u32,
    /// `stw_isOldEngine(thread)`
    pub old_engine: bool,
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_isRomExist`.
pub fn rz_isRomExist(family: i32, dialect: i32) -> i32 {
    let yes = match family {
        6 => dialect == 0 || dialect == 1,
        8 => dialect == 0,
        10 => dialect == 0,
        11 => dialect == 0 || dialect == 1,
        16 => dialect == 0,
        _ => false,
    };
    yes as i32
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_forgetAll`.
fn rz_forgetAll(m: &mut RomanizerManager) {
    m.family = 0;
    m.dialect = 0;
    m.pending_len = 0;
    m.last_flag = 0;
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_ctor`.
pub fn rz_ctor(has_thread: bool, corpora: u32, old_engine: bool) -> RomanizerManager {
    let mut m = RomanizerManager { has_thread, corpora, old_engine, ..Default::default() };
    rz_forgetAll(&mut m);
    m.stopped = 0;
    m
}

/// C: `src/eci/lang/eci_romanizer.c`, `rzb_addParam`.
fn rzb_addParam(_m: &mut RomanizerManager, s: &[u8], n: i32, out: &mut Vec<RomCall>) -> i32 {
    let n = (n.max(0) as usize).min(s.len());
    out.push(RomCall::AddTextToEngine(s[..n].to_vec()));
    1
}

/// C: `src/eci/lang/eci_romanizer.c`, `rzb_insertIndex`.
fn rzb_insertIndex(_m: &mut RomanizerManager, out: &mut Vec<RomCall>) -> i32 {
    out.push(RomCall::AddTextToEngine(b"`ui".to_vec()));
    1
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_clear`.
pub fn rz_clear(m: &mut RomanizerManager) {
    m.pending.clear();
    m.pending_len = 0;
}

/// C: `src/eci/lang/eci_romanizer.c`, `rzb_resume`.
fn rzb_resume(m: &mut RomanizerManager) -> i32 {
    m.stopped = 0;
    1
}

/// C: `src/eci/lang/eci_romanizer.c`, `rzb_stop`.
fn rzb_stop(m: &mut RomanizerManager) -> i32 {
    m.stopped = 1;
    1
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_romProgStatus`.
pub fn rz_romProgStatus(_m: &RomanizerManager) -> u32 {
    0
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_romErrorMessage`.
pub fn rz_romErrorMessage(_m: &RomanizerManager) -> Vec<u8> {
    b"No Romanizer Error".to_vec()
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_removeUnusedByCode`.
pub fn rz_removeUnusedByCode(_m: &mut RomanizerManager, _f: u8, _d: u8) {}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_convertText`.
pub fn rz_convertText(m: &RomanizerManager, text: &mut [u8]) {
    if m.corpora != 0 {
        return;
    }
    for c in text.iter_mut() {
        if *c == 0 {
            break;
        }
        *c = ConversionTable[*c as usize];
    }
}

/// `strncmp(text + i, s, s.len()) == 0`.
fn starts(text: &[u8], i: usize, s: &[u8]) -> bool {
    s.iter().enumerate().all(|(k, &c)| at(text, i + k) == c)
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_countAdditionSpace`.
pub fn rz_countAdditionSpace(m: &RomanizerManager, text: &[u8], annotated: i32) -> i32 {
    let mut extra = 0i32;
    let mut i = 0usize;
    while at(text, i) != 0 {
        let c = at(text, i);
        if c == b'|' {
            if m.has_thread && m.old_engine {
                extra += backSlash.len() as i32;
            }
            i += 1;
            continue;
        }
        if c == b'\\' {
            extra += quadBackSlash.len() as i32;
            if at(text, i + 1) == b'`' {
                extra += doubleBackSlash.len() as i32 - 1;
                i += 1;
            }
            i += 1;
            continue;
        }
        if c == b'^' {
            extra += doubleBackSlash.len() as i32;
            i += 1;
            continue;
        }
        if c == b'`' && (annotated == 0 || starts(text, i, b"`g") || starts(text, i, b"`i") || starts(text, i, b"`ui")) {
            extra += doubleBackSlash.len() as i32;
        }
        i += 1;
    }
    extra
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_processSpecial`.
#[allow(clippy::if_same_then_else)]
pub fn rz_processSpecial(m: &RomanizerManager, text: &[u8], runStart: &mut usize, pp: &mut usize, out: &mut Vec<u8>, annotated: i32) -> i32 {
    let mut q = *runStart;
    let c = at(text, q);
    if c == b'|' {
        if m.has_thread && m.old_engine {
            out.extend_from_slice(backSlash);
        }
    } else if c == b'\\' {
        out.extend_from_slice(quadBackSlash);
        if at(text, q + 1) != b'`' {
            // Not as in C, which hands over what follows as it is: a `|` would be the end of what the rules read, and
            // all after it lost.
            *pp = q + 1;
            *runStart = q + 1;
            return 0;
        }
        out.extend_from_slice(doubleBackSlash);
        q += 1;
    } else if c == b'^' {
        out.extend_from_slice(doubleBackSlash);
    } else if c == b'`' && (annotated == 0 || starts(text, q, b"`g") || starts(text, q, b"`i") || starts(text, q, b"`ui")) {
        out.extend_from_slice(doubleBackSlash);
    }
    if at(text, q) != 0 {
        out.push(at(text, q));
    }
    q += 1;
    *pp = q;
    *runStart = q;
    0
}

/// `strncat(out, text + from, n)`
fn strncat(out: &mut Vec<u8>, text: &[u8], from: usize, n: usize) {
    for k in 0..n {
        let c = at(text, from + k);
        if c == 0 {
            break;
        }
        out.push(c);
    }
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_processText`.
pub fn rz_processText(m: &mut RomanizerManager, text: &mut Vec<u8>, len: u32, annotated: i32) -> (i32, Option<Vec<u8>>) {
    let added = text.last() != Some(&0);
    if added {
        text.push(0);
    }
    let start = text;
    let mut p = 0usize;
    let mut runStart = 0usize;
    let rc = 0;

    rz_convertText(m, start);
    let _extra = rz_countAdditionSpace(m, start, annotated);
    let mut out: Vec<u8> = Vec::new();

    while (p as u32) < len {
        if m.stopped != 0 {
            if added {
                start.pop();
            }
            return (0, None);
        }
        let c = at(start, p);
        if c == b'\n' {
            if p == 0 || at(start, p - 1) != b' ' {
                if let Some(slot) = start.get_mut(p) {
                    *slot = b' ';
                }
            } else {
                if p > runStart {
                    strncat(&mut out, start, runStart, p - runStart);
                }
                p += 1;
                runStart = p;
            }
            continue;
        }
        if c == b'^' || c == b'|' || (annotated == 0 && (c == b'`' || c == b'\\')) {
            if p > runStart {
                strncat(&mut out, start, runStart, p - runStart);
                runStart = p;
            }
            rz_processSpecial(m, start, &mut runStart, &mut p, &mut out, annotated);
            continue;
        }
        if annotated != 0 && (c == b'\\' || c == b'`') {
            if p > runStart {
                strncat(&mut out, start, runStart, p - runStart);
                runStart = p;
            }
            rz_processSpecial(m, start, &mut runStart, &mut p, &mut out, annotated);
            continue;
        }
        p += 1;
    }
    if p > runStart {
        strncat(&mut out, start, runStart, p - runStart);
    }
    if added {
        start.pop();
    }
    (rc, Some(out))
}

/// C: `src/eci/lang/eci_romanizer.c`, `rzb_processSentence`.
fn rzb_processSentence(m: &mut RomanizerManager, out: &mut Option<Vec<u8>>, _annotated: i32) -> i32 {
    *out = None;
    if m.stopped != 0 || m.pending_len == 0 {
        return 0;
    }
    let mut text = std::mem::take(&mut m.pending);
    let n = super::cstrlen(&text, 0) as u32;
    let flag = m.last_flag;
    let (_, done) = rz_processText(m, &mut text, n, flag);
    m.pending_len = 0;
    let text = done.unwrap_or(text);
    let len = super::cstrlen(&text, 0) as i32;
    *out = Some(text);
    len
}

/// C: `src/eci/lang/eci_romanizer.c`, `rzb_processRemaining`.
fn rzb_processRemaining(m: &mut RomanizerManager, out: &mut Option<Vec<u8>>) -> i32 {
    rzb_processSentence(m, out, 1)
}

/// C: `src/eci/lang/eci_romanizer.c`, `rzb_addText`.
fn rzb_addText(m: &mut RomanizerManager, text: &[u8], len: i32, flag: i32, calls: &mut Vec<RomCall>) -> i32 {
    let rc = 1;
    if m.stopped != 0 {
        return rc;
    }
    if flag != m.last_flag {
        let mut held = None;
        rzb_processRemaining(m, &mut held);
        if let Some(held) = held {
            calls.push(RomCall::AddTextToEngine(super::cstr(&held, 0).to_vec()));
        }
    }
    m.pending = super::cstr(text, 0).to_vec();
    m.pending_len = len;
    m.last_flag = flag;
    rc
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_setActiveLanguage`.
pub fn rz_setActiveLanguage(_m: &mut RomanizerManager, family: u8, dialect: u8) -> i32 {
    if rz_isRomExist(family as i32, dialect as i32) == 0 {
        return 0;
    }
    -1
}

/// C: `src/eci/lang/eci_romanizer.c`, `rzb_setParam`.
fn rzb_setParam(m: &mut RomanizerManager, which: i32, value: i32, calls: &mut Vec<RomCall>) -> i32 {
    let mut rc = 0;
    if rc != value {
        calls.push(RomCall::ProcessRemaining);
    }
    if which == 2 {
        let family = ((value & 0xff0000) >> 16) as u8;
        let dialect = (value & 0xff) as u8;
        rc = ((m.family & 0xff) << 16) | (m.dialect & 0xff);
        if rz_setActiveLanguage(m, family, dialect) != 0 {
            return -1;
        }
        m.family = family as i32;
        m.dialect = dialect as i32;
        return rc;
    }
    if which == 0 {
        m.last_flag = value;
        return rc;
    }
    rc
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_addText`.
pub fn rz_addText(m: &mut RomanizerManager, text: &[u8], len: i32, flag: i32, calls: &mut Vec<RomCall>) -> i32 {
    rzb_addText(m, text, len, flag, calls)
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_addParam`.
pub fn rz_addParam(m: &mut RomanizerManager, s: &[u8], n: i32, calls: &mut Vec<RomCall>) -> i32 {
    rzb_addParam(m, s, n, calls)
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_insertIndex`.
pub fn rz_insertIndex(m: &mut RomanizerManager, calls: &mut Vec<RomCall>) -> i32 {
    rzb_insertIndex(m, calls)
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_processSentence`.
pub fn rz_processSentence(m: &mut RomanizerManager, out: &mut Option<Vec<u8>>, annotated: i32) -> i32 {
    rzb_processSentence(m, out, annotated)
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_processRemaining`.
pub fn rz_processRemaining(m: &mut RomanizerManager, out: &mut Option<Vec<u8>>) -> i32 {
    rzb_processRemaining(m, out)
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_setParam`.
pub fn rz_setParam(m: &mut RomanizerManager, which: i32, value: i32, calls: &mut Vec<RomCall>) -> i32 {
    rzb_setParam(m, which, value, calls)
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_stop`.
pub fn rz_stop(m: &mut RomanizerManager) -> i32 {
    rzb_stop(m)
}

/// C: `src/eci/lang/eci_romanizer.c`, `rz_resume`.
pub fn rz_resume(m: &mut RomanizerManager) -> i32 {
    rzb_resume(m)
}
