//! Translated from `src/eci/lang/eci_getlangs.c`.

use super::at;
use super::iniread::{ini_ctor, ini_getFirstSection, ini_getNextSection, IniFileReader};

/// `ECI_PARAMETER_ERROR`.
pub const ECI_PARAMETER_ERROR: i32 = 0x80;

/// C: `src/eci/lang/eci_getlangs.c`, `lg_splitLanguageString`.
pub fn lg_splitLanguageString(s: &[u8], first: &mut u8, second: &mut u8, third: &mut u8) -> i32 {
    let mut used = 0;
    let mut i = 0;
    *first = 0;
    *second = 0;
    while at(s, i) != 0 && at(s, i).is_ascii_digit() {
        *first = first.wrapping_mul(10).wrapping_add(at(s, i) - b'0');
        used += 1;
        i += 1;
    }
    if at(s, i) == b'.' {
        used += 1;
        i += 1;
        while at(s, i) != 0 && at(s, i).is_ascii_digit() {
            *second = second.wrapping_mul(10).wrapping_add(at(s, i) - b'0');
            used += 1;
            i += 1;
        }
        if at(s, i) == b'.' {
            used += 1;
            i += 1;
            while at(s, i) != 0 && at(s, i).is_ascii_digit() {
                *third = third.wrapping_mul(10).wrapping_add(at(s, i) - b'0');
                used += 1;
                i += 1;
            }
        }
    }
    used
}

pub(crate) fn section_name(section: &[u8]) -> Vec<u8> {
    let n = section.len();
    if n < 2 {
        return Vec::new();
    }
    let body = &section[1..n - 1];
    super::cstr(body, 0).to_vec()
}

/// C: `src/eci/lang/eci_getlangs.c`, `lg_eciGetAvailableLanguages2`.
pub fn lg_eciGetAvailableLanguages2(ini: &[u8], mut languages: Option<&mut [u32]>, count: &mut i32) -> i32 {
    if *count < 0 || (languages.is_none() && *count != 0) {
        return ECI_PARAMETER_ERROR;
    }
    let mut reader = IniFileReader::default();
    ini_ctor(&mut reader, ini);
    let room = *count;
    let mut found = 0;
    let mut section = ini_getFirstSection(&mut reader);
    while let Some(sec) = section {
        let name = section_name(&sec);
        let (mut major, mut minor, mut third) = (0u8, 0u8, 0u8);
        if lg_splitLanguageString(&name, &mut major, &mut minor, &mut third) != 0 {
            found += 1;
            if *count != 0 {
                if let Some(out) = languages.as_deref_mut() {
                    out[(room - *count) as usize] = ((major as u32) << 16) | minor as u32;
                    *count -= 1;
                }
            }
        }
        section = ini_getNextSection(&mut reader);
    }
    if room == 0 {
        *count = found;
    } else {
        *count = room - *count;
    }
    0
}
