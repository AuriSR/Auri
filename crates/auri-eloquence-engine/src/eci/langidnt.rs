//! Translated from `src/eci/lang/eci_langidnt.c`.

use super::at;

/// `LangIdentifier` (eci_synththread.h)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LangIdentifier {
    pub packed: i32,
    pub text: [u8; 12],
}

impl LangIdentifier {
    pub fn text_str(&self) -> &[u8] {
        super::cstr(&self.text, 0)
    }
}

/// C: `src/eci/lang/eci_langidnt.c`, `isUnicodeCodeSet`.
pub fn isUnicodeCodeSet(a: i32, b: i32) -> i32 {
    ((a & b) > 0) as i32
}

/// C: `src/eci/lang/eci_langidnt.c`, `lidnt_setPackedInt`.
pub fn lidnt_setPackedInt(l: &mut LangIdentifier) {
    let s = &l.text;
    let mut i = 0;
    let mut major: u8 = 0;
    let mut minor: u8 = 0;
    while at(s, i).is_ascii_digit() {
        major = major.wrapping_mul(10).wrapping_add(at(s, i) - b'0');
        i += 1;
    }
    if at(s, i) == b'.' {
        i += 1;
        while at(s, i).is_ascii_digit() {
            minor = minor.wrapping_mul(10).wrapping_add(at(s, i) - b'0');
            i += 1;
        }
    }
    l.packed = ((major as i32) << 16) | minor as i32;
}

/// C: `src/eci/lang/eci_langidnt.c`, `lidnt_setString`.
pub fn lidnt_setString(l: &mut LangIdentifier) {
    let packed = l.packed;
    let s = format!("{}.{}", (packed >> 16) & 0xff, packed & 0xff);
    write_text(l, s.as_bytes());
}

pub(crate) fn write_text(l: &mut LangIdentifier, s: &[u8]) {
    let n = s.len().min(l.text.len() - 1);
    l.text[..n].copy_from_slice(&s[..n]);
    l.text[n] = 0;
}
