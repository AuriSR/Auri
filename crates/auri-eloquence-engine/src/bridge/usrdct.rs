//! Translated from `src/eci/dict/eci_usrdct.c`.

use crate::bridge::*;
use crate::delta::layout::{owner, state, token};
use crate::delta::libc::{cpp_delete, cpp_new, strcmp, strcpy, strncpy};
use crate::machine::{Machine, R};
use crate::mem::Ref;

use crate::bridge::layout::delta_lang as dl;

/// `UserDict` (eci_usrdct.c)
pub mod user_dict {
    /// `char path[0x108]`
    pub const PATH: i32 = 0x000;
    /// `void *hash`
    pub const HASH: i32 = 0x108;
    /// `int32_t state`
    pub const STATE: i32 = 0x10c;
    /// `HashIter iter`
    pub const ITER: i32 = 0x110;
    /// `char last[0x50]`
    pub const LAST: i32 = 0x11c;
    /// `int32_t unknown_16c`
    pub const UNKNOWN_16C: i32 = 0x16c;
    pub const SIZE: i32 = 0x170;
}

/// `DictionarySet` (eci_usrdct.c)
pub mod dictionary_set {
    /// `UserDict *vol[3]`
    pub const VOL: i32 = 0x00;
    /// `struct DictionarySet **home`
    pub const HOME: i32 = 0x0c;
    /// `delta_state *machine`
    pub const MACHINE: i32 = 0x10;
    /// `int32_t status`
    pub const STATUS: i32 = 0x14;
    pub const SIZE: i32 = 0x18;
}

use self::{dictionary_set as dset, user_dict as ud};

const UD_OK: i32 = 0;
const UD_NO_MEMORY: i32 = 2;
const UD_NO_SPINE: i32 = 3;
const UD_NO_TABLE: i32 = 4;
const UD_NOT_FOUND: i32 = 5;

const UD_FRESH: i32 = 1;
const UD_CHANGED: i32 = 2;

const UD_DEFAULT_BUCKETS: i32 = 0x100;
const UD_BYTES_PER_ENTRY: i32 = 15;

const UD_LINE_ROOM: i32 = 0x2c0;
const UD_WORD_MAX: u32 = 0x80;
const UD_XLAT_MAX: u32 = 0x200;

const UD_LAST_ROOM: u32 = 0x50;

const UD_VOLUMES: i32 = 3;

/// `const uint32_t ds_bytes = sizeof(DictionarySet)`
#[allow(non_upper_case_globals)]
pub const ds_bytes: u32 = dset::SIZE as u32;

/// `p[i] = v`
fn set_ch(m: &mut Machine, p: Ref, i: u32, v: i8) {
    m.mem.set_i8(p.wrapping_add(i as i32), v);
}

fn b(c: u8) -> i8 {
    c as i8
}

/// `isspace((unsigned char)c)`
fn isspace(c: u8) -> bool {
    c == b' ' || (0x09..=0x0d).contains(&c)
}

/// `DT_LANG(d)`
fn dt_lang(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::DLANG)
}

/// `OWNER_MOVED(d) = 1`
fn owner_moved(m: &mut Machine, d: Ref) {
    let o = m.mem.i32(d + state::OWNER);
    m.mem.set_i32(o + owner::CHANGED, 1);
}

/// C: `src/eci/dict/eci_usrdct.c`, `ds_failed`.
pub fn ds_failed(m: &mut Machine, s: Ref) -> R<i32> {
    Ok(m.mem.i32(s + dset::STATUS))
}

/// C: `src/eci/dict/eci_usrdct.c`, `ud_ctor`.
pub fn ud_ctor(m: &mut Machine, u: Ref) -> R<Ref> {
    m.mem.set_i32(u + ud::HASH, 0);
    m.mem.set_i32(u + ud::STATE, 0);
    m.mem.set_i8(u + ud::PATH, 0);
    m.mem.set_i8(u + ud::LAST, 0);
    Ok(u)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ud_ctor_sized`.
pub fn ud_ctor_sized(m: &mut Machine, u: Ref, want: u32) -> R<Ref> {
    ud_ctor(m, u)?;
    ud_buildHashTable(m, u, want)?;
    Ok(u)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ud_dtor`.
pub fn ud_dtor(m: &mut Machine, u: Ref) -> R<()> {
    let h = m.mem.i32(u + ud::HASH);
    hashDelete(m, h, 1, 1)?;
    Ok(())
}

/// C: `src/eci/dict/eci_usrdct.c`, `ud_buildHashTable`.
pub fn ud_buildHashTable(m: &mut Machine, u: Ref, want: u32) -> R<i32> {
    let n = if want != 0 { want as i32 } else { UD_DEFAULT_BUCKETS };

    let h = hashNew(m, n, 1, 1)?;
    m.mem.set_i32(u + ud::HASH, h);
    if m.mem.i32(u + ud::HASH) == 0 {
        return Ok(0);
    }

    m.mem.set_i32(u + ud::STATE, UD_FRESH);
    Ok(1)
}

/// The text of a dictionary, read as the original reads a file.
#[derive(Debug, Default)]
pub struct TextFile {
    bytes: Vec<u8>,
    at: usize,
    eof: bool,
}

impl TextFile {
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self { bytes, at: 0, eof: false }
    }

    /// `feof(f)`.
    pub fn feof(&self) -> bool {
        self.eof
    }

    /// `fgets(line, n, f)`
    pub fn fgets(&mut self, n: usize) -> Option<Vec<u8>> {
        if n == 0 {
            return None;
        }
        let mut out = Vec::new();
        while out.len() + 1 < n {
            let Some(&c) = self.bytes.get(self.at) else {
                self.eof = true;
                break;
            };
            self.at += 1;
            out.push(c);
            if c == b'\n' {
                break;
            }
        }
        if out.is_empty() {
            None
        } else {
            Some(out)
        }
    }
}

/// C: `src/eci/dict/eci_usrdct.c`, `ud_readNextLine`.
pub fn ud_readNextLine(m: &mut Machine, u: Ref, f: &mut TextFile, line: Ref) -> R<i32> {
    let _ = u;
    if f.feof() {
        return Ok(0);
    }
    if let Some(got) = f.fgets(UD_LINE_ROOM as usize) {
        m.mem.write(line, &got);
        m.mem.set_u8(line + got.len() as i32, 0);
    }
    if f.feof() {
        return Ok(0);
    }
    Ok((m.mem.u8(line) != 0) as i32)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ud_parseNextLine`.
pub fn ud_parseNextLine(m: &mut Machine, u: Ref, d: Ref, line: Ref, word: Ref, xlat: Ref) -> R<i32> {
    let _ = u;
    let word_start = word;
    let xlat_start = xlat;
    let mut word = word;
    let mut xlat = xlat;
    let mut p = line;
    let stream = m.mem.i8(dt_lang(m, d) + dl::STREAM);

    while m.mem.u8(p) != 0 && isspace(m.mem.u8(p)) {
        p += 1;
    }
    if m.mem.u8(p) == 0 {
        return Ok(0);
    }

    let mark = m.mem.stack_mark();
    let one = m.mem.stack_alloc(2);
    let name = m.mem.stack_alloc(4);
    let value = m.mem.stack_alloc(4);

    let mut room = UD_LINE_ROOM;
    while m.mem.u8(p) != 0 && m.mem.u8(p) != b'\t' && room != 0 {
        m.mem.set_i8(one, m.mem.i8(p));
        m.mem.set_i8(one + 1, 0);
        if non_unique_value(m, d, stream, 0, one, name, value)? == 0 {
            m.mem.stack_release(mark);
            return Ok(0);
        }

        m.mem.set_i8(word, m.mem.i8(p));
        word += 1;
        p += 1;
        room -= 1;
    }

    m.mem.set_i8(word, 0);
    while word > word_start && isspace(m.mem.u8(word - 1)) {
        word -= 1;
    }
    m.mem.set_i8(word, 0);

    while m.mem.u8(p) != 0 && (m.mem.u8(p) == b'\t' || m.mem.u8(p) == b' ') {
        p += 1;
    }
    if m.mem.u8(p) == 0 {
        m.mem.stack_release(mark);
        return Ok(0);
    }

    room = UD_LINE_ROOM;
    while m.mem.u8(p) != 0 && room != 0 {
        if isspace(m.mem.u8(p)) {
            m.mem.set_i8(xlat, b(b' '));
            xlat += 1;
            p += 1;
        } else {
            m.mem.set_i8(one, m.mem.i8(p));
            m.mem.set_i8(one + 1, 0);
            if non_unique_value(m, d, stream, 0, one, name, value)? == 0 {
                m.mem.stack_release(mark);
                return Ok(0);
            }

            m.mem.set_i8(xlat, m.mem.i8(p));
            xlat += 1;
            p += 1;
        }
        room -= 1;
    }

    xlat -= 1;
    while m.mem.i8(xlat) == b(b' ') && xlat != xlat_start {
        xlat -= 1;
    }
    m.mem.set_i8(xlat + 1, 0);

    m.mem.stack_release(mark);
    Ok(1)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ud_addOneEntry`.
pub fn ud_addOneEntry(m: &mut Machine, u: Ref, word: Ref, xlat: Ref) -> R<i32> {
    let key = if m.mem.strlen(word) as u32 > UD_WORD_MAX { m.mem.alloc(UD_WORD_MAX as usize + 1) } else { m.mem.alloc(m.mem.strlen(word) + 1) };
    if key == 0 {
        return Ok(UD_NO_MEMORY);
    }

    if m.mem.strlen(word) as u32 > UD_WORD_MAX {
        strncpy(m, key, word, UD_WORD_MAX)?;
        if m.mem.strlen(word) as u32 >= UD_WORD_MAX {
            set_ch(m, key, UD_WORD_MAX, 0);
        }
    } else {
        strcpy(m, key, word)?;
    }

    let value = if m.mem.strlen(xlat) as u32 > UD_XLAT_MAX { m.mem.alloc(UD_XLAT_MAX as usize + 1) } else { m.mem.alloc(m.mem.strlen(xlat) + 1) };
    if value == 0 {
        return Ok(UD_NO_MEMORY);
    }

    if m.mem.strlen(xlat) as u32 > UD_XLAT_MAX {
        strncpy(m, value, xlat, UD_XLAT_MAX)?;
        if m.mem.strlen(xlat) as u32 >= UD_XLAT_MAX {
            set_ch(m, value, UD_XLAT_MAX, 0);
        }
    } else {
        strcpy(m, value, xlat)?;
    }

    let h = m.mem.i32(u + ud::HASH);
    if hashInsertString(m, h, key, value)? == 0 {
        return Ok(UD_NO_MEMORY);
    }

    m.mem.set_i32(u + ud::STATE, UD_CHANGED);
    Ok(UD_OK)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ud_loadHashTable`, over a text that is in memory already. `word` and `xlat` have room for
/// a whole line, which they do not have there: what is said for a long one ran over into the word.
fn ud_loadLines(m: &mut Machine, u: Ref, d: Ref, f: &mut TextFile) -> R<i32> {
    let mark = m.mem.stack_mark();
    let line = m.mem.stack_alloc(0x2cc);
    let word = m.mem.stack_alloc(0x2cc);
    let xlat = m.mem.stack_alloc(0x2cc);
    while ud_readNextLine(m, u, f, line)? != 0 {
        if ud_parseNextLine(m, u, d, line, word, xlat)? != 0 {
            ud_addOneEntry(m, u, word, xlat)?;
        }
    }
    m.mem.stack_release(mark);
    Ok(1)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ud_update`.
pub fn ud_update(m: &mut Machine, u: Ref, word: Ref, xlat: Ref) -> R<i32> {
    if m.mem.i32(u + ud::HASH) == 0 && ud_buildHashTable(m, u, UD_DEFAULT_BUCKETS as u32)? == 0 {
        return Ok(UD_NO_MEMORY);
    }

    let h = m.mem.i32(u + ud::HASH);
    if hashLookupString(m, h, word)? != 0 {
        let h = m.mem.i32(u + ud::HASH);
        hashDeleteString(m, h, word, 1, 1)?;
        if xlat != 0 {
            return ud_addOneEntry(m, u, word, xlat);
        }
        m.mem.set_i32(u + ud::STATE, UD_CHANGED);
        return Ok(UD_OK);
    }

    if xlat == 0 {
        return Ok(UD_OK);
    }
    ud_addOneEntry(m, u, word, xlat)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ud_lookup`.
pub fn ud_lookup(m: &mut Machine, u: Ref, word: Ref) -> R<Ref> {
    if word == 0 || m.mem.i8(word) == 0 {
        return Ok(0);
    }
    if m.mem.i32(u + ud::HASH) == 0 {
        return Ok(0);
    }
    let h = m.mem.i32(u + ud::HASH);
    hashLookupString(m, h, word)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ud_findFirst`.
pub fn ud_findFirst(m: &mut Machine, u: Ref, word: Ref, xlat: Ref) -> R<i32> {
    if m.mem.i32(u + ud::HASH) == 0 {
        return Ok(UD_NO_TABLE);
    }
    let h = m.mem.i32(u + ud::HASH);
    if hashIterConstruct(m, u + ud::ITER, h)? == 0 {
        return Ok(UD_NO_TABLE);
    }

    let w = hashIterString(m, u + ud::ITER)?;
    m.mem.set_i32(word, w);
    let x = hashIterRef(m, u + ud::ITER)?;
    m.mem.set_i32(xlat, x);
    Ok(UD_OK)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ud_findNext`.
pub fn ud_findNext(m: &mut Machine, u: Ref, word: Ref, xlat: Ref) -> R<i32> {
    if hashIterNext(m, u + ud::ITER)? == 0 {
        return Ok(UD_NO_TABLE);
    }

    let w = hashIterString(m, u + ud::ITER)?;
    m.mem.set_i32(word, w);
    let x = hashIterRef(m, u + ud::ITER)?;
    m.mem.set_i32(xlat, x);
    Ok(UD_OK)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ud_lookupAndTranslate`.
pub fn ud_lookupAndTranslate(m: &mut Machine, u: Ref, d: Ref, l: i32, r: i32) -> R<i32> {
    let stream = m.mem.i8(dt_lang(m, d) + dl::STREAM);

    if m.mem.i32(u + ud::HASH) == 0 {
        return Ok(UD_NO_MEMORY);
    }

    if sync_in_stm(m, d, stream, l)? == 0 {
        return Ok(UD_NO_SPINE);
    }
    if sync_in_stm(m, d, stream, r)? == 0 {
        return Ok(UD_NO_SPINE);
    }

    if extract_string(m, d, stream, l, r, u + ud::LAST, UD_LAST_ROOM as i32)? == 0 {
        return Ok(UD_NO_SPINE);
    }

    let h = m.mem.i32(u + ud::HASH);
    let xlat = hashLookupString(m, h, u + ud::LAST)?;
    if xlat == 0 {
        return Ok(UD_NOT_FOUND);
    }

    del_two_point(m, d, stream, l, r)?;
    owner_moved(m, d);

    if insert_string(m, d, stream, r, xlat)? == 0 {
        return Ok(UD_NO_SPINE);
    }

    Ok(UD_OK)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ud_lookupUndo`.
pub fn ud_lookupUndo(m: &mut Machine, u: Ref, d: Ref, l: i32, r: i32) -> R<i32> {
    let stream = m.mem.i8(dt_lang(m, d) + dl::STREAM);

    if m.mem.i8(u + ud::LAST) == 0 {
        return Ok(UD_NOT_FOUND);
    }

    del_two_point(m, d, stream, l, r)?;
    owner_moved(m, d);

    if insert_string(m, d, stream, r, u + ud::LAST)? == 0 {
        return Ok(UD_NO_SPINE);
    }

    Ok(UD_OK)
}

/// `s->vol[i]`
fn vol_of(m: &Machine, s: Ref, i: i32) -> Ref {
    m.mem.i32(s + dset::VOL + 4 * i)
}

/// C: `eci_usrdct.c`, `ds_finish` (static).
fn ds_finish(m: &mut Machine, s: Ref) -> R<()> {
    if vol_of(m, s, 0) != 0 && vol_of(m, s, 1) != 0 && vol_of(m, s, 2) != 0 {
        m.mem.set_i32(s + dset::STATUS, UD_OK);
    } else {
        m.mem.set_i32(s + dset::STATUS, UD_NO_MEMORY);
    }

    let machine = m.mem.i32(s + dset::MACHINE);
    let home = dt_lang(m, machine) + dl::CURRENT;
    m.mem.set_i32(s + dset::HOME, home);
    Ok(())
}

/// C: `src/eci/dict/eci_usrdct.c`, `ds_ctor`.
pub fn ds_ctor(m: &mut Machine, s: Ref, d: Ref) -> R<Ref> {
    m.mem.set_i32(s + dset::MACHINE, d);
    for i in 0..UD_VOLUMES {
        let p = cpp_new(m, ud::SIZE as u32)?;
        let v = if p != 0 { ud_ctor(m, p)? } else { 0 };
        m.mem.set_i32(s + dset::VOL + 4 * i, v);
    }
    ds_finish(m, s)?;
    Ok(s)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ds_ctor_sized`.
pub fn ds_ctor_sized(m: &mut Machine, s: Ref, d: Ref, a: u32, b_: u32, c: u32) -> R<Ref> {
    let want = [a, b_, c];

    m.mem.set_i32(s + dset::MACHINE, d);
    for i in 0..UD_VOLUMES {
        let p = cpp_new(m, ud::SIZE as u32)?;
        let v = if p != 0 { ud_ctor_sized(m, p, want[i as usize])? } else { 0 };
        m.mem.set_i32(s + dset::VOL + 4 * i, v);
    }
    ds_finish(m, s)?;
    Ok(s)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ds_dtor`.
pub fn ds_dtor(m: &mut Machine, s: Ref) -> R<()> {
    for i in 0..UD_VOLUMES {
        if vol_of(m, s, i) != 0 {
            let v = vol_of(m, s, i);
            ud_dtor(m, v)?;
            let v = vol_of(m, s, i);
            cpp_delete(m, v)?;
        }
    }

    let home = m.mem.i32(s + dset::HOME);
    let machine = m.mem.i32(s + dset::MACHINE);
    let lang = dt_lang(m, machine);
    if m.mem.i32(home) == m.mem.i32(lang + dl::CURRENT) {
        m.mem.set_i32(lang + dl::CURRENT, 0);
    }
    Ok(())
}

/// C: `src/eci/dict/eci_usrdct.c`, `ds_load`, but of the text of a dictionary and not of the name of its file: the engine opens
/// no file but those of its languages.
pub fn ds_loadText(m: &mut Machine, s: Ref, vol: i32, text: &[u8]) -> R<i32> {
    if m.mem.i32(s + dset::STATUS) != 0 {
        return Ok(m.mem.i32(s + dset::STATUS));
    }
    let u = vol_of(m, s, vol);
    let d = m.mem.i32(s + dset::MACHINE);
    let mut lines = text.to_vec();
    // The original leaves out a last line that has no line end.
    lines.push(b'\n');
    if m.mem.i32(u + ud::HASH) == 0 && ud_buildHashTable(m, u, lines.len() as u32 / UD_BYTES_PER_ENTRY as u32)? == 0 {
        return Ok(UD_NO_MEMORY);
    }
    ud_loadLines(m, u, d, &mut TextFile::from_bytes(lines))?;
    Ok(UD_OK)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ds_updateEntry`.
pub fn ds_updateEntry(m: &mut Machine, s: Ref, vol: i32, word: Ref, xlat: Ref) -> R<i32> {
    if m.mem.i32(s + dset::STATUS) != 0 {
        return Ok(m.mem.i32(s + dset::STATUS));
    }
    let u = vol_of(m, s, vol);
    ud_update(m, u, word, xlat)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ds_findFirst`.
pub fn ds_findFirst(m: &mut Machine, s: Ref, vol: i32, word: Ref, xlat: Ref) -> R<i32> {
    if m.mem.i32(s + dset::STATUS) != 0 {
        return Ok(m.mem.i32(s + dset::STATUS));
    }
    let u = vol_of(m, s, vol);
    ud_findFirst(m, u, word, xlat)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ds_findNext`.
pub fn ds_findNext(m: &mut Machine, s: Ref, vol: i32, word: Ref, xlat: Ref) -> R<i32> {
    if m.mem.i32(s + dset::STATUS) != 0 {
        return Ok(m.mem.i32(s + dset::STATUS));
    }
    let u = vol_of(m, s, vol);
    ud_findNext(m, u, word, xlat)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ds_lookup`.
pub fn ds_lookup(m: &mut Machine, s: Ref, vol: i32, word: Ref) -> R<Ref> {
    if m.mem.i32(s + dset::STATUS) != 0 {
        return Ok(0);
    }
    let u = vol_of(m, s, vol);
    ud_lookup(m, u, word)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ds_lookupAndTranslate`.
pub fn ds_lookupAndTranslate(m: &mut Machine, s: Ref, vol: i32, l: i32, r: i32) -> R<i32> {
    if m.mem.i32(s + dset::STATUS) != 0 {
        return Ok(m.mem.i32(s + dset::STATUS));
    }
    let u = vol_of(m, s, vol);
    let d = m.mem.i32(s + dset::MACHINE);
    ud_lookupAndTranslate(m, u, d, l, r)
}

/// C: `src/eci/dict/eci_usrdct.c`, `ds_lookupUndo`.
pub fn ds_lookupUndo(m: &mut Machine, s: Ref, vol: i32, l: i32, r: i32) -> R<i32> {
    if m.mem.i32(s + dset::STATUS) != 0 {
        return Ok(m.mem.i32(s + dset::STATUS));
    }
    let u = vol_of(m, s, vol);
    let d = m.mem.i32(s + dset::MACHINE);
    ud_lookupUndo(m, u, d, l, r)
}

/// C: `src/eci/dict/eci_usrdct.c`, `setUserDictInputStream`.
pub fn setUserDictInputStream(m: &mut Machine, d: Ref, name: Ref) -> R<i32> {
    if name == 0 || m.mem.i8(name) == 0 {
        return Ok(UD_NO_SPINE);
    }

    let mut i = 0;
    while i < num_streams(m, d)? {
        let s = stream_name(m, i as i8)?;
        if strcmp(m, s, name)? == 0 {
            break;
        }
        i += 1;
    }

    if i == num_streams(m, d)? {
        return Ok(UD_NO_SPINE);
    }

    let lang = dt_lang(m, d);
    m.mem.set_i8(lang + dl::STREAM, i as i8);

    let lang = dt_lang(m, d);
    let f = m.mem.i8(lang + dl::STREAM);
    if single_letter_stream(m, f)? == 0 {
        return Ok(UD_NO_SPINE);
    }

    Ok(UD_OK)
}

/// C: `src/eci/dict/eci_usrdct.c`, `getCurrentUserDict`.
pub fn getCurrentUserDict(m: &mut Machine, d: Ref) -> R<Ref> {
    Ok(m.mem.i32(dt_lang(m, d) + dl::CURRENT))
}

/// C: `src/eci/dict/eci_usrdct.c`, `setCurrentUserDict`.
pub fn setCurrentUserDict(m: &mut Machine, d: Ref, s: Ref) -> R<i32> {
    let lang = dt_lang(m, d);
    m.mem.set_i32(lang + dl::CURRENT, s);
    Ok(0)
}

/// C: `src/eci/dict/eci_usrdct.c`, `callUserDictLookup`.
pub fn callUserDictLookup(m: &mut Machine, d: Ref, volume: Ref, l: Ref, r: Ref) -> R<i32> {
    let s = m.mem.i32(dt_lang(m, d) + dl::CURRENT);

    if s == 0 {
        return Ok(1);
    }

    let vol = m.mem.i16(volume + 2) as i32;
    let (lv, rv) = (m.mem.i32(l + token::VALUE), m.mem.i32(r + token::VALUE));
    Ok((ds_lookupAndTranslate(m, s, vol, lv, rv)? != 0) as i32)
}

/// C: `src/eci/dict/eci_usrdct.c`, `callInsertLastDictString`.
pub fn callInsertLastDictString(m: &mut Machine, d: Ref, volume: Ref, l: Ref, r: Ref) -> R<i32> {
    let s = m.mem.i32(dt_lang(m, d) + dl::CURRENT);

    if s == 0 {
        return Ok(1);
    }

    let vol = m.mem.i16(volume + 2) as i32;
    let (lv, rv) = (m.mem.i32(l + token::VALUE), m.mem.i32(r + token::VALUE));
    Ok((ds_lookupUndo(m, s, vol, lv, rv)? != 0) as i32)
}
