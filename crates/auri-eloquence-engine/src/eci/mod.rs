//! The state behind the interface IBM published (ECI): settings, voices, the filter of the text. Translated from
//! `src/eci` of OpenEVV. What it has the engine do is returned as data, and done in [`crate::api`].

#![allow(non_upper_case_globals, unused_assignments)]

pub mod convert;
pub mod env;
pub mod env_defaults;
pub mod getlangs;
pub mod iniread;
pub mod langidnt;
pub mod misc;
pub mod romanizer;
pub mod state;
pub mod text;
pub mod textfilter;
pub mod voice;
pub mod voicetable;

/// `s[i]`
pub(crate) fn at(s: &[u8], i: usize) -> u8 {
    s.get(i).copied().unwrap_or(0)
}

pub(crate) fn cstrlen(s: &[u8], from: usize) -> usize {
    s.get(from..).map_or(0, |t| t.iter().position(|&c| c == 0).unwrap_or(t.len()))
}

pub(crate) fn cstr(s: &[u8], from: usize) -> &[u8] {
    let n = cstrlen(s, from);
    s.get(from..from + n).unwrap_or(&[])
}

/// `isspace`
fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r')
}

/// `sscanf(s, "%d%n", ...)`
pub(crate) fn scan_d(s: &[u8], from: usize) -> Option<(i32, usize)> {
    scan_int(s, from, false)
}

/// `sscanf(s, "%i%n", ...)`
pub(crate) fn scan_i(s: &[u8], from: usize) -> Option<(i32, usize)> {
    scan_int(s, from, true)
}

fn scan_int(s: &[u8], from: usize, any_base: bool) -> Option<(i32, usize)> {
    let mut i = from;
    while is_space(at(s, i)) {
        i += 1;
    }
    let mut negative = false;
    if at(s, i) == b'+' || at(s, i) == b'-' {
        negative = at(s, i) == b'-';
        i += 1;
    }
    let mut base = 10u32;
    if any_base && at(s, i) == b'0' {
        if (at(s, i + 1) | 0x20) == b'x' && (at(s, i + 2) as char).is_ascii_hexdigit() {
            base = 16;
            i += 2;
        } else {
            base = 8;
        }
    }
    let start = i;
    let mut v: i32 = 0;
    while let Some(d) = (at(s, i) as char).to_digit(base) {
        v = v.wrapping_mul(base as i32).wrapping_add(d as i32);
        i += 1;
    }
    if i == start {
        return None;
    }
    Some((if negative { v.wrapping_neg() } else { v }, i - from))
}

/// `sprintf("%i"/"%d", v)`.
pub(crate) fn fmt_i(v: i32) -> Vec<u8> {
    v.to_string().into_bytes()
}

/// `sprintf("%u", (unsigned)v)`.
pub(crate) fn fmt_u(v: i32) -> Vec<u8> {
    (v as u32).to_string().into_bytes()
}

/// `atoi(s + from)`.
pub(crate) fn atoi(s: &[u8], from: usize) -> i32 {
    scan_d(s, from).map_or(0, |(v, _)| v)
}

pub(crate) fn strcmp(a: &[u8], b: &[u8]) -> i32 {
    let (a, b) = (cstr(a, 0), cstr(b, 0));
    for i in 0..=a.len().max(b.len()) {
        let (x, y) = (at(a, i), at(b, i));
        if x != y {
            return x as i32 - y as i32;
        }
        if x == 0 {
            break;
        }
    }
    0
}
