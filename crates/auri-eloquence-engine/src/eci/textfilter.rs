//! Translated from `src/eci/api/eci_textfilter.c`.

use super::at;
use super::langidnt::LangIdentifier;
use super::state::{es_getParam, es_setParam, lang_setString, ECIstate, SynthThread, ThreadCall};

pub const ANN_NONE: u32 = 0;
pub const ANN_PITCH: u32 = 0x07;
pub const ANN_FLUCT: u32 = 0x08;
pub const ANN_SPEED: u32 = 0x0b;
pub const ANN_VOLUME: u32 = 0x0c;
pub const ANN_PAUSE: u32 = 0x0d;
pub const ANN_VOICE: u32 = 0x10;
pub const ANN_MODE: u32 = 0x13;
pub const ANN_LANGUAGE: u32 = 0x14;
pub const ANN_SPEED_S: u32 = 0x1e;
pub const ANN_PITCH_S: u32 = 0x1f;
pub const ANN_FLUCT_S: u32 = 0x20;

const ANNOTATION: u8 = b'`';
const ESCAPE: u8 = b'\\';

#[derive(Clone, Copy, Debug, Default)]
pub struct TextFilter;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Annotation {
    pub skip: i32,
    pub kind: u32,
    pub value: u32,
    pub extra: u32,
    pub name: Vec<u8>,
}

/// C: `src/eci/api/eci_textfilter.c`, `isMultiByte`.
pub fn isMultiByte(lang: i32) -> i32 {
    if lang > 0x80800 {
        if lang < 0xb0000 {
            return 0;
        }
        if lang <= 0xb0001 {
            return 1;
        }
        if lang <= 0xb07ff {
            return 0;
        }
        return (lang <= 0xb0801) as i32;
    }
    if lang == 0x80800 {
        return 1;
    }
    if lang < 0x60000 {
        return 0;
    }
    if lang <= 0x60001 {
        return 1;
    }
    if lang <= 0x607ff {
        return 0;
    }
    if lang <= 0x60801 {
        return 1;
    }
    (lang == 0x80000) as i32
}

/// C: `src/eci/api/eci_textfilter.c`, `currentLanguage`.
fn currentLanguage(state: &ECIstate) -> i32 {
    let mut lang = 0;
    es_getParam(state, 0, 2, &mut lang);
    lang
}

/// C: `src/eci/api/eci_textfilter.c`, `readQuoted`.
fn readQuoted(text: &[u8], from: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = from;
    while at(text, i) != 0 && at(text, i) != b'"' {
        out.push(at(text, i));
        i += 1;
    }
    out
}

fn mark_callback(text: &[u8], start: usize, letters: &[u8], mark: u8, skip: &mut i32, out: &mut Option<Vec<u8>>) -> i32 {
    let mut p = start;
    let mut rc = -1;
    *skip = 0;
    *out = None;
    p += 1;
    for &letter in letters {
        if at(text, p) == 0 || at(text, p) != letter {
            if letter == letters[0] {
                return rc;
            }
            *skip = (p - start) as i32;
            return rc;
        }
        p += 1;
    }
    if at(text, p) != 0 {
        if at(text, p) == mark {
            *out = Some(Vec::new());
        }
        p += 1;
        if at(text, p) != 0 {
            let opened = at(text, p);
            p += 1;
            if opened == b'"' && out.is_some() {
                *out = Some(readQuoted(text, p));
                while at(text, p) != 0 && at(text, p) != b'"' {
                    p += 1;
                }
                if at(text, p) == b'"' {
                    rc = 0;
                    p += 1;
                }
            }
        }
    }
    *skip = (p - start) as i32;
    rc
}

/// C: `src/eci/api/eci_textfilter.c`, `tf_stringCallback`.
pub fn tf_stringCallback(text: &[u8], start: usize, skip: &mut i32, out: &mut Option<Vec<u8>>) -> i32 {
    mark_callback(text, start, b"u", b'i', skip, out)
}

/// C: `src/eci/api/eci_textfilter.c`, `tf_audioCallback`.
pub fn tf_audioCallback(text: &[u8], start: usize, skip: &mut i32, out: &mut Option<Vec<u8>>) -> i32 {
    mark_callback(text, start, b"au", b'd', skip, out)
}

/// C: `src/eci/api/eci_textfilter.c`, `tf_languageAnnotation`.
pub fn tf_languageAnnotation(text: &[u8], start: usize, skip: &mut i32) -> Option<LangIdentifier> {
    let mut p = start;
    *skip = 0;
    p += 1;
    if at(text, p) == 0 || at(text, p) != b'l' {
        return None;
    }
    p += 1;
    if !at(text, p).is_ascii_digit() {
        return None;
    }
    let major = super::scan_d(text, p).map_or(0, |(v, _)| v);
    while at(text, p).is_ascii_digit() {
        p += 1;
    }
    let mut minor = 0;
    if at(text, p) == b'.' {
        let after = p + 1;
        if at(text, after).is_ascii_digit() {
            minor = super::scan_d(text, after).map_or(0, |(v, _)| v);
            p = after;
            while at(text, p).is_ascii_digit() {
                p += 1;
            }
        }
    }
    let mut want = LangIdentifier { packed: (major << 16) | minor, ..Default::default() };
    lang_setString(&mut want);
    *skip = (p - start) as i32;
    Some(want)
}

fn scan_how(text: &[u8], p: usize, literal_f: bool, with_number: bool) -> (i32, u8, i32) {
    let mut i = p;
    if literal_f {
        if at(text, i) != b'f' {
            return (0, 0, 0);
        }
        i += 1;
    }
    let how = at(text, i);
    if how == 0 {
        return (-1, 0, 0);
    }
    i += 1;
    if !with_number {
        return (1, how, 0);
    }
    match super::scan_d(text, i) {
        Some((v, _)) => (2, how, v),
        None => (1, how, 0),
    }
}

/// `sscanf(p, "%s%n", name, &n)`
fn scan_word(text: &[u8], p: usize) -> Vec<u8> {
    let mut i = p;
    while matches!(at(text, i), b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r') {
        i += 1;
    }
    let mut out = Vec::new();
    while at(text, i) != 0 && !matches!(at(text, i), b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r') {
        out.push(at(text, i));
        i += 1;
    }
    out
}

/// C: `src/eci/api/eci_textfilter.c`, `tf_annotations`.
pub fn tf_annotations(text: &[u8], start: usize, a: &mut Annotation) -> i32 {
    let mut p = start;
    let mut rc = 0;
    *a = Annotation::default();

    p += 1;
    if at(text, p) == 0 {
        return rc;
    }

    if (b'0'..=b'4').contains(&at(text, p)) {
        if at(text, p) == b'0' && at(text, p + 1) == b'0' {
            p += 1;
        }
        p += 1;
        a.kind = ANN_PAUSE;
        a.skip = (p - start) as i32;
        return rc;
    }

    if at(text, p) == b'g' || at(text, p) == b'f' {
        let lang = at(text, p) == b'g';
        p += 1;
        if at(text, p) == 0 {
            rc = -1;
        } else {
            let (got, how, v) = scan_how(text, p, lang, true);
            if got == 2 {
                p += 2;
                while at(text, p).is_ascii_digit() {
                    p += 1;
                }
                if how != b'a' && how != b'd' {
                    rc = -1;
                } else {
                    a.kind = if lang { ANN_LANGUAGE } else { ANN_MODE };
                    a.value = v as u32;
                    a.extra = if how == b'd' { 0 } else { 1 };
                }
            } else {
                let (got, how, _) = scan_how(text, p, lang, false);
                if got == 1 {
                    if how != b'a' && how != b'd' {
                        rc = -1;
                    } else {
                        a.kind = if lang { ANN_LANGUAGE } else { ANN_MODE };
                        a.value = 0;
                        a.extra = if how == b'd' { 0 } else { 1 };
                        p += 2;
                    }
                } else {
                    rc = -1;
                }
            }
        }
        a.skip = (p - start) as i32;
        return rc;
    }

    if at(text, p) != b'v' {
        a.skip = (p - start) as i32;
        return rc;
    }

    p += 1;
    if at(text, p) == 0 {
        return rc;
    }

    if at(text, p).is_ascii_digit() {
        match super::scan_d(text, p) {
            Some((v, _)) => {
                while at(text, p).is_ascii_digit() {
                    p += 1;
                }
                a.kind = ANN_VOICE;
                a.value = v as u32;
            }
            None => rc = -1,
        }
    } else {
        let (as_number, as_name) = match at(text, p) {
            b'v' => (ANN_VOLUME, 0),
            b's' => (ANN_SPEED, ANN_SPEED_S),
            b'b' => (ANN_PITCH, ANN_PITCH_S),
            b'f' => (ANN_FLUCT, ANN_FLUCT_S),
            _ => (0, 0),
        };
        if as_number != 0 {
            p += 1;
            if let Some((v, _)) = super::scan_d(text, p) {
                while at(text, p).is_ascii_digit() {
                    p += 1;
                }
                a.kind = as_number;
                a.value = v as u32;
            } else if as_name != 0 {
                a.name = scan_word(text, p);
                a.kind = as_name;
            } else {
                rc = -1;
            }
        }
    }
    a.skip = (p - start) as i32;
    rc
}

/// C: `src/eci/api/eci_textfilter.c`, `flushWords`.
fn flushWords(text: &[u8], last: &mut usize, p: usize, flag: i32, thread: &mut SynthThread) -> i32 {
    if p == *last {
        return 0;
    }
    thread.calls.push(ThreadCall::AddText { text: text[*last..p].to_vec(), flag });
    *last = p;
    0
}

/// C: `src/eci/api/eci_textfilter.c`, `blankOut`.
fn blankOut(text: &mut [u8], last: usize, skip: i32, p: &mut usize) {
    for i in 0..skip.max(0) as usize {
        if let Some(c) = text.get_mut(last + i) {
            *c = b' ';
        }
    }
    *p = (last as i64 + skip as i64 - 1).max(0) as usize;
}

/// `text[from..to]`
fn span(text: &[u8], from: usize, to: usize) -> Vec<u8> {
    let to = to.min(text.len());
    text.get(from..to).map_or_else(Vec::new, <[u8]>::to_vec)
}

/// C: `src/eci/api/eci_textfilter.c`, `tf_processText`.
pub fn tf_processText(text: &mut Vec<u8>, len: u32, flag: i32, state: &mut ECIstate, thread: &mut SynthThread) -> i32 {
    if text.last() != Some(&0) {
        text.push(0);
    }
    let mut rc = 0;
    let stop = false;
    let mut p = 0usize;
    let mut last = 0usize;
    let mbcs = isMultiByte(currentLanguage(state));

    while !stop && at(text, p) != 0 && (p as u32) < len {
        if flag != 0 && at(text, p) == ANNOTATION && (p == 0 || at(text, p - 1) != ESCAPE) {
            let mut a = Annotation::default();
            let mut set = false;
            tf_annotations(text, p, &mut a);
            match a.kind {
                ANN_MODE | ANN_LANGUAGE => {
                    flushWords(text, &mut last, p, flag, thread);
                    rc = es_setParam(state, 0, a.kind as i32, a.value as i32, &[], thread, a.extra as i32);
                    if rc == 0 {
                        blankOut(text, last, a.skip, &mut p);
                    }
                    set = true;
                }
                ANN_VOICE => {
                    flushWords(text, &mut last, p, flag, thread);
                    rc = es_setParam(state, 0, ANN_VOICE as i32, a.value as i32, &[], thread, 0);
                    set = true;
                }
                ANN_VOLUME => {
                    flushWords(text, &mut last, p, flag, thread);
                    rc = es_setParam(state, 1, ANN_VOLUME as i32, a.value as i32, &[], thread, 0);
                    set = true;
                }
                ANN_SPEED | ANN_PITCH | ANN_FLUCT | ANN_SPEED_S | ANN_PITCH_S | ANN_FLUCT_S => {
                    flushWords(text, &mut last, p, flag, thread);
                    rc = es_setParam(state, 1, a.kind as i32, a.value as i32, &a.name, thread, a.extra as i32);
                    set = true;
                }
                _ => {}
            }

            if !set {
                let mut skip = 0;
                let mut mark = None;
                let got = tf_stringCallback(text, p, &mut skip, &mut mark);
                if got == 0 && skip > 0 && mark.is_some() {
                    flushWords(text, &mut last, p, flag, thread);
                    thread.calls.push(ThreadCall::InsertStringIndex(mark.unwrap_or_default()));
                    blankOut(text, last, skip, &mut p);
                } else {
                    let got = tf_audioCallback(text, p, &mut skip, &mut mark);
                    if got == 0 && skip > 0 && mark.is_some() {
                        flushWords(text, &mut last, p, flag, thread);
                        thread.calls.push(ThreadCall::InsertAudioIndex(mark.unwrap_or_default()));
                        blankOut(text, last, skip, &mut p);
                    }
                }
            }
        }

        if mbcs != 0 && at(text, p) > 0x80 {
            p += 1;
        }
        if at(text, p) != 0 {
            p += 1;
        }
    }

    if (at(text, p) == 0 || p as u32 >= len) && p > last {
        thread.calls.push(ThreadCall::AddText { text: span(text, last, p), flag });
    }
    rc
}

/// C: `src/eci/api/eci_textfilter.c`, `runThroughFilters`.
fn runThroughFilters(text: &[u8], from: usize, to: usize, flag: i32, state: &mut ECIstate, thread: &mut SynthThread) -> i32 {
    let mut copy = super::cstr(&span(text, from, to), 0).to_vec();
    let n = copy.len() as u32;
    tf_processText(&mut copy, n, flag, state, thread)
}

/// C: `src/eci/api/eci_textfilter.c`, `tf_globalFilters`.
fn tf_globalFilters(text: &mut Vec<u8>, len: i32, flag: i32, state: &mut ECIstate, thread: &mut SynthThread) -> i32 {
    if text.last() != Some(&0) {
        text.push(0);
    }
    let mut err = 0;
    let mut stop = false;
    let mut p = 0usize;
    let mut last = 0usize;
    let mbcs = isMultiByte(currentLanguage(state));

    while !stop && at(text, p) != 0 && (p as i64) < len as i64 {
        if flag != 0 && at(text, p) == ANNOTATION && (p == 0 || at(text, p - 1) != ESCAPE) {
            let mut a = Annotation::default();
            tf_annotations(text, p, &mut a);
            if a.kind == ANN_LANGUAGE {
                if p != last {
                    err = runThroughFilters(text, last, p, flag, state, thread);
                    if err != 0 {
                        stop = true;
                    }
                    last = p;
                }
                let rc = es_setParam(state, 0, ANN_LANGUAGE as i32, a.value as i32, &[], thread, a.extra as i32);
                if rc == 0 {
                    blankOut(text, last, a.skip, &mut p);
                }
            }
        }
        if mbcs != 0 && at(text, p) > 0x80 {
            p += 1;
        }
        if at(text, p) != 0 {
            p += 1;
        }
    }

    if (at(text, p) == 0 || p as i64 >= len as i64) && p > last {
        err = runThroughFilters(text, last, p, flag, state, thread);
    }
    err
}

/// C: `src/eci/api/eci_textfilter.c`, `tf_ctor`.
pub fn tf_ctor() -> TextFilter {
    TextFilter
}

/// C: `src/eci/api/eci_textfilter.c`, `tf_dtor`.
pub fn tf_dtor(_f: &mut TextFilter) {}

pub const ECI_WRONG_TYPE: i32 = -8;

/// C: `src/eci/api/eci_textfilter.c`, `tf_addText`.
pub fn tf_addText(_f: &mut TextFilter, text: &mut Vec<u8>, len: i32, flag: i32, kind: i32, state: &mut ECIstate, thread: &mut SynthThread) -> i32 {
    if kind != 0 {
        return ECI_WRONG_TYPE;
    }
    let had_zero = text.last() == Some(&0);
    let rc = tf_globalFilters(text, len, flag, state, thread);
    if !had_zero && text.last() == Some(&0) {
        text.pop();
    }
    rc
}
