//! Translated from `src/eci/lang/eci_iniread.c`.

pub const INI_END: i8 = -1;

/// `IniFileReader` (eci_engine.h)
#[derive(Clone, Debug, Default)]
pub struct IniFileReader {
    pub text: Vec<u8>,
    pub room: i32,
    pub unused_08: i32,
    pub at: i32,
    pub size: i32,
}

/// `AT(r, i)`
fn AT(r: &IniFileReader, i: i32) -> i8 {
    if i < 0 {
        return INI_END;
    }
    r.text.get(i as usize).map_or(INI_END, |&c| c as i8)
}

/// `want[j]`
fn W(want: &[u8], j: i32) -> i8 {
    want.get(j as usize).map_or(0, |&c| c as i8)
}

/// C: `src/eci/lang/eci_iniread.c`, `ini_ctor`.
pub fn ini_ctor(r: &mut IniFileReader, blob: &[u8]) {
    r.text = Vec::new();
    r.room = 0;
    r.unused_08 = 0;
    r.at = 0;
    r.size = 0;
    ini_readFileIntoMemory(r, blob);
}

/// C: `src/eci/lang/eci_iniread.c`, `ini_dtor`.
pub fn ini_dtor(_r: &mut IniFileReader) {}

/// C: `src/eci/lang/eci_iniread.c`, `ini_readFileIntoMemory`.
pub fn ini_readFileIntoMemory(r: &mut IniFileReader, blob: &[u8]) -> i32 {
    r.text = blob.to_vec();
    r.size = blob.len() as i32;
    1
}

/// C: `src/eci/lang/eci_iniread.c`, `ini_doubleBuffer`.
pub fn ini_doubleBuffer(r: &mut IniFileReader) -> i32 {
    let bigger = r.room.wrapping_mul(2);
    let mut fresh = vec![0u8; bigger.max(0) as usize];
    let n = (r.room.max(0) as usize).min(r.text.len()).min(fresh.len());
    fresh[..n].copy_from_slice(&r.text[..n]);
    r.text = fresh;
    r.room = bigger;
    1
}

/// C: `src/eci/lang/eci_iniread.c`, `ini_stringSearch`.
pub fn ini_stringSearch(r: &IniFileReader, want: &[u8], from: i32, limit: i32) -> i32 {
    let want = super::cstr(want, 0);
    let wanted = want.len() as i32;
    let mut found = false;
    let mut i = from;
    let mut j = 0;
    while !found && i < limit {
        if AT(r, i) != W(want, j) {
            while AT(r, i) != 0 && AT(r, i) != b'\n' as i8 && i < limit {
                i += 1;
            }
            if i < limit {
                i += 1;
            }
            continue;
        }
        loop {
            i += 1;
            j += 1;
            if !(W(want, j) == AT(r, i) && i < limit && j < wanted) {
                break;
            }
        }
        if j == wanted && (AT(r, i) == b'=' as i8 || AT(r, i) == b'\n' as i8 || AT(r, i) == 0 || want == b"[") {
            found = true;
            break;
        }
        j = 0;
    }
    if found {
        i - j
    } else {
        i
    }
}

/// C: `src/eci/lang/eci_iniread.c`, `ini_goEndSectionHeader`.
pub fn ini_goEndSectionHeader(r: &mut IniFileReader) -> i32 {
    loop {
        let c = AT(r, r.at);
        if c == INI_END {
            return 0;
        }
        if c == b']' as i8 {
            let next = AT(r, r.at + 1);
            if next == b'\n' as i8 || next == 0 {
                r.at += 1;
                return 1;
            }
        }
        r.at += 1;
    }
}

/// C: `src/eci/lang/eci_iniread.c`, `ini_goEndSection`.
pub fn ini_goEndSection(r: &mut IniFileReader) -> i32 {
    loop {
        let c = AT(r, r.at);
        if c == INI_END {
            return 0;
        }
        if c == b'\n' as i8 || c == 0 {
            let next = AT(r, r.at + 1);
            if next == b'\n' as i8 || next == INI_END || next == b'[' as i8 {
                r.at += 1;
                return 1;
            }
        }
        r.at += 1;
    }
}

/// C: `src/eci/lang/eci_iniread.c`, `ini_goEndKey`.
pub fn ini_goEndKey(r: &mut IniFileReader) -> i32 {
    loop {
        let c = AT(r, r.at);
        if c == INI_END {
            return 0;
        }
        if c == b'=' as i8 {
            r.at += 1;
            return 1;
        }
        r.at += 1;
    }
}

/// C: `src/eci/lang/eci_iniread.c`, `ini_goEndData`.
pub fn ini_goEndData(r: &IniFileReader, at: &mut i32) -> i32 {
    loop {
        let c = AT(r, *at);
        if c == INI_END {
            return 0;
        }
        if c == b'\n' as i8 || c == 0 {
            return 1;
        }
        *at += 1;
    }
}

fn string_at(r: &IniFileReader, start: i32) -> Vec<u8> {
    super::cstr(&r.text, start.max(0) as usize).to_vec()
}

/// C: `src/eci/lang/eci_iniread.c`, `ini_getFirstSection`.
pub fn ini_getFirstSection(r: &mut IniFileReader) -> Option<Vec<u8>> {
    r.at = ini_stringSearch(r, b"[", 0, r.size);
    if AT(r, r.at) == INI_END {
        return None;
    }
    let start = r.at;
    if ini_goEndSectionHeader(r) == 0 {
        return None;
    }
    Some(string_at(r, start))
}

/// C: `src/eci/lang/eci_iniread.c`, `ini_getNextSection`.
pub fn ini_getNextSection(r: &mut IniFileReader) -> Option<Vec<u8>> {
    if ini_goEndSection(r) == 0 || AT(r, r.at) == INI_END {
        return None;
    }
    r.at = ini_stringSearch(r, b"[", r.at, r.size);
    if AT(r, r.at) == INI_END {
        return None;
    }
    let start = r.at;
    if ini_goEndSectionHeader(r) == 0 {
        return None;
    }
    Some(string_at(r, start))
}

/// C: `src/eci/lang/eci_iniread.c`, `ini_getString`.
pub fn ini_getString(r: &mut IniFileReader, section: &[u8], key: &[u8]) -> Option<Vec<u8>> {
    let section = super::cstr(section, 0);
    let mut header = Vec::with_capacity(section.len() + 2);
    header.push(b'[');
    header.extend_from_slice(section);
    header.push(b']');

    r.at = ini_stringSearch(r, &header, 0, r.size);
    if AT(r, r.at) == INI_END {
        return None;
    }
    let body = r.at + section.len() as i32 + 2;
    if ini_goEndSection(r) == 0 {
        return None;
    }
    let end = r.at;

    r.at = ini_stringSearch(r, key, body, end);
    if r.at >= end || AT(r, r.at) == 0 || AT(r, r.at) == b'\n' as i8 || AT(r, r.at) == INI_END {
        return None;
    }
    if ini_goEndKey(r) == 0 {
        return None;
    }
    let mut stop = r.at;
    if ini_goEndData(r, &mut stop) == 0 {
        return None;
    }
    let value = string_at(r, r.at);
    if value.is_empty() {
        return None;
    }
    Some(value)
}
