//! Translated from `src/delta/delta_lang.h`, `src/delta/delta_lang.c`.

mod image;
mod pack;

use std::sync::Arc;

use crate::machine::{Machine, R};
use crate::mem::Ref;

pub use pack::LoadError;

pub const DG_COMPOUND: i8 = -9;
pub const DG_BASE: i32 = 0xb0;

pub const NO_STRING: u32 = u32::MAX;

pub const GET_HANDLE: i32 = 0x6700_0000;
pub const PUT_HANDLE: i32 = 0x7000_0000;
pub const LANG_HANDLE: i32 = 0x4c00_0000;
const HANDLE_KIND: u32 = 0xff00_0000;

#[derive(Debug, Clone, Default)]
pub struct Rule {
    pub name: String,
    pub object: String,
    pub offset: i32,
    pub length: i32,
    pub frame: i32,
    pub pbase: i32,
    pub params: i32,
}

#[derive(Debug, Clone)]
pub enum Entry {
    Rule(usize),
    Prim(String),
}

#[derive(Debug, Clone, Default)]
pub struct Store {
    pub authored: bool,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct Field {
    pub name: u32,
    pub format: u32,
    pub values: Option<Vec<u32>>,
    pub unknown_0c: i32,
    pub nvalues: i16,
    pub kind: i16,
    pub flag: i8,
    /// `pad_15`
    pub pad: [u8; 3],
    pub get_offset: u32,
    pub put_offset: u32,
    pub put_width: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Stmt {
    pub name: u32,
    pub unknown_18: i32,
    pub unknown_1c: i32,
    pub nfields: i32,
    pub length: i32,
    pub stride: i32,
    pub varlen: i32,
    pub whole_token: i32,
    pub marks: [u8; 2],
    pub walkable: u8,
    pub pad_37: u8,
    pub gen_sel: i32,
    pub unknown_3c: i32,
    pub stride_after: i32,
    pub varlen_after: i32,
    pub deflt: Vec<u8>,
    pub variants: Option<Vec<u8>>,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Link {
    pub fence_room: u8,
    pub fence_chars_bytes: u32,
    pub fence_index_bytes: u32,
    pub fence_marks_bytes: u32,
    pub nstmts: u8,
    pub lang_a: i16,
    pub lang_b: i16,
    pub nlfnames: u8,
    pub nsets: i16,
    pub nactions: i16,
    pub sets_bytes: u32,
    pub act_bytes: u32,
}

#[derive(Debug, Clone, Default)]
pub struct LanguageInfo {
    pub tag: String,
    pub name: String,
    pub id: i32,
    pub library_name: String,
    pub state_bytes: i32,
    pub settings_on_change: bool,
    pub ini: Vec<u8>,
}

#[derive(Debug, Default)]
pub struct Language {
    pub tag: String,
    pub name: String,
    pub id: i32,
    pub rule_code: Vec<u8>,
    pub rule_imm: Vec<i32>,
    pub rule_map: Vec<u8>,
    pub entries: Vec<Entry>,
    pub entry_names: Vec<String>,
    pub entry_argmask: Vec<u32>,
    pub rules: Vec<Rule>,
    pub rule_setjmp: i32,
    pub frame_max: i32,

    pub library_name: String,
    pub state_bytes: i32,
    pub settings_on_change: bool,
    pub ini: Vec<u8>,
    pub stores: Vec<Store>,
    pub syms: Vec<(u32, u32)>,
    pub strings: Vec<Vec<u8>>,
    pub stmts: Vec<Stmt>,
    pub globals: Vec<i8>,
    pub compounds: Vec<(i32, i32)>,
    pub link: Link,
    pub set_table: Vec<u8>,
    pub act_table: Vec<u8>,
    pub setent_store: Vec<u8>,
    pub setent_all: Vec<u32>,
    pub actent_store: Vec<u8>,
    pub actent_all: Vec<u32>,
    pub lfnames: Vec<Vec<u8>>,
    pub dictfile: Vec<u8>,
    pub codepoints: Vec<(u32, u8)>,
}

impl Language {
    pub fn info(&self) -> LanguageInfo {
        LanguageInfo {
            tag: self.tag.clone(),
            name: self.name.clone(),
            id: self.id,
            library_name: self.library_name.clone(),
            state_bytes: self.state_bytes,
            settings_on_change: self.settings_on_change,
            ini: self.ini.clone(),
        }
    }

    pub fn rule_index(&self, name: &str) -> Option<usize> {
        self.rules.iter().position(|rule| rule.name == name)
    }

    pub fn primitive_names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self
            .entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Prim(name) => Some(name.as_str()),
                Entry::Rule(_) => None,
            })
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }
}

#[derive(Debug, Default)]
pub struct LangImage {
    pub sym_ref: Vec<Ref>,
    pub stores: Vec<(Ref, u32)>,
    pub strings: Vec<Ref>,
    pub stmtbl: Ref,
    pub nstmts: i32,
    pub globals: Ref,
    pub globals_n: i32,
    pub compounds: Ref,
    pub compounds_n: i32,
    pub setent_store: Ref,
    pub setent_all: Ref,
    pub actent_store: Ref,
    pub actent_all: Ref,
    pub lfnames: Ref,
    pub dictfile: Ref,
    pub codepoints: Ref,
    pub codepoints_n: i32,
    pub tag: Ref,
    pub name: Ref,
    pub library_name: Ref,
}

#[derive(Debug, Default)]
pub struct LangState {
    pub loaded: Vec<(Arc<Language>, LangImage)>,
    pub current: Option<usize>,
    pub available: Arc<[LanguageInfo]>,
    ini_all: Ref,
    ini_all_size: i32,
}

/// `delta_state` (delta.h)
mod st {
    pub const SETS: i32 = 0x28;
    pub const ACT_TABLE: i32 = 0x2c;
    pub const SET_STORE: i32 = 0x30;
    pub const ACT_STORE: i32 = 0x60;
    pub const FENCE_ROOM: i32 = 0x7c;
    pub const FENCE_CHARS_BASE: i32 = 0x80;
    pub const FENCE_CHARS: i32 = 0x84;
    pub const FENCE_INDEX_BASE: i32 = 0x88;
    pub const FENCE_INDEX: i32 = 0x8c;
    pub const FENCE_MARKS_BASE: i32 = 0x90;
    pub const FENCE_MARKS: i32 = 0x94;
    pub const NSTMTS: i32 = 0x98;
    pub const LANG_A: i32 = 0x9a;
    pub const LANG_B: i32 = 0x9c;
    pub const LFNAMES: i32 = 0xa0;
    pub const NLFNAMES: i32 = 0xa4;
    pub const NSETS: i32 = 0xa6;
    pub const DICTFILE: i32 = 0xa8;
    pub const NACTIONS: i32 = 0xac;
    /// `sizeof(delta_state)`
    pub const SIZE: i32 = 0xb0;
}

/// `delta_stmt` (delta.h)
mod stmt {
    pub const NAME: i32 = 0x00;
    pub const FIELDS: i32 = 0x04;
    pub const GET: i32 = 0x08;
    pub const PUT: i32 = 0x0c;
    pub const VARIANTS: i32 = 0x10;
    pub const DEFLT: i32 = 0x14;
    pub const UNKNOWN_18: i32 = 0x18;
    pub const UNKNOWN_1C: i32 = 0x1c;
    pub const NFIELDS: i32 = 0x20;
    pub const LENGTH: i32 = 0x24;
    pub const STRIDE: i32 = 0x28;
    pub const VARLEN: i32 = 0x2c;
    pub const WHOLE_TOKEN: i32 = 0x30;
    pub const MARKS: i32 = 0x34;
    pub const WALKABLE: i32 = 0x36;
    pub const PAD_37: i32 = 0x37;
    pub const GEN_SEL: i32 = 0x38;
    pub const UNKNOWN_3C: i32 = 0x3c;
    pub const SIZE: i32 = 0x40;
}

/// `delta_fielddesc` (delta.h)
mod fielddesc {
    pub const NAME: i32 = 0x00;
    pub const FORMAT: i32 = 0x04;
    pub const VALUES: i32 = 0x08;
    pub const UNKNOWN_0C: i32 = 0x0c;
    pub const NVALUES: i32 = 0x10;
    pub const KIND: i32 = 0x12;
    pub const FLAG: i32 = 0x14;
    pub const PAD_15: i32 = 0x15;
    pub const SIZE: i32 = 0x18;
}

/// `delta_codepoint` (delta_lang.h)
mod codepoint {
    pub const CP: i32 = 0x00;
    pub const BYTE: i32 = 0x04;
    pub const SIZE: i32 = 0x08;
}

/// `delta_compound_decl` (delta.h)
mod compound_decl {
    pub const INIT: i32 = 0x00;
    pub const BYTES: i32 = 0x04;
    pub const SIZE: i32 = 0x08;
}

pub fn add_language(m: &mut Machine, lang: Arc<Language>) -> usize {
    if let Some(index) = delta_lang_by_id(m, lang.id) {
        return index;
    }
    let image = image::bind(&lang, &mut m.mem);
    m.lang.loaded.push((lang, image));
    m.lang.loaded.len() - 1
}

pub fn set_available(m: &mut Machine, available: Arc<[LanguageInfo]>) {
    m.lang.available = available;
    m.lang.ini_all = 0;
    m.lang.ini_all_size = 0;
}

// ---- src/delta/delta_lang.c -----------------------------------------------------------

/// C: `src/delta/delta_lang.c`, `delta_lang_by_id`.
pub fn delta_lang_by_id(m: &Machine, id: i32) -> Option<usize> {
    m.lang.loaded.iter().position(|(lang, _)| lang.id == id)
}

/// C: `src/delta/delta_lang.h`, `delta_lang_now`.
pub fn delta_lang_now(m: &mut Machine) -> R<usize> {
    match m.lang.current {
        Some(index) => Ok(index),
        None => Err(m.fault("a table of the language was read while none was in force")),
    }
}

/// C: `src/delta/delta_lang.h`, `delta_lang_set`.
pub fn delta_lang_set(m: &mut Machine, lang: Option<usize>) -> Option<usize> {
    std::mem::replace(&mut m.lang.current, lang)
}

/// C: `src/delta/delta_lang.c`, `delta_lang_alloc`.
pub fn delta_lang_alloc(m: &mut Machine, lang: usize) -> Ref {
    let Some((language, _)) = m.lang.loaded.get(lang) else {
        return 0;
    };
    let bytes = (language.state_bytes - DG_BASE + st::SIZE) as usize;
    let head = m.mem.alloc(8 + bytes);
    m.mem.set_i32(head, LANG_HANDLE | lang as i32);
    m.mem.set_i32(head + 4, 0);
    head + 8
}

/// C: `src/delta/delta_lang.c`, `delta_lang_free`.
pub fn delta_lang_free(m: &mut Machine, d: Ref) {
    if d != 0 {
        m.mem.free(d - 8);
    }
}

/// C: `src/delta/delta_lang.c`, `delta_lang_of`.
pub fn delta_lang_of(m: &Machine, d: Ref) -> Option<usize> {
    if d == 0 {
        return None;
    }
    let handle = m.mem.i32(d - 8);
    if handle as u32 & HANDLE_KIND != LANG_HANDLE as u32 {
        return None;
    }
    let index = (handle & 0xffff) as usize;
    (index < m.lang.loaded.len()).then_some(index)
}

/// C: `src/delta/delta_lang.c`, `first_language_section`.
fn first_language_section(b: &[u8]) -> usize {
    (0..b.len().saturating_sub(1)).find(|&i| b[i] == b'[' && b[i + 1].is_ascii_digit()).unwrap_or(0)
}

/// C: `src/delta/delta_lang.c`, `body_of`.
fn body_of(b: &[u8]) -> usize {
    b.iter().position(|&byte| byte == 0xff).unwrap_or(b.len())
}

pub fn merged_ini(languages: &[LanguageInfo]) -> Vec<u8> {
    let mut all = Vec::new();
    for (index, language) in languages.iter().enumerate() {
        let body = &language.ini[..body_of(&language.ini)];
        let from = if index == 0 { 0 } else { first_language_section(body) };
        if index != 0 {
            all.extend_from_slice(b"\n\n");
        }
        all.extend_from_slice(&body[from..]);
    }
    all.push(0xff);
    all
}

/// C: `src/delta/delta_lang.c`, `ini_build`.
fn ini_build(m: &mut Machine) {
    let all = if m.lang.available.is_empty() {
        let loaded: Vec<LanguageInfo> = m.lang.loaded.iter().map(|(l, _)| l.info()).collect();
        merged_ini(&loaded)
    } else {
        merged_ini(&m.lang.available)
    };
    let at = m.mem.alloc(all.len());
    m.mem.write(at, &all);
    m.lang.ini_all = at;
    m.lang.ini_all_size = all.len() as i32;
}

/// C: `src/delta/delta_lang.c`, `delta_lang_ini`.
pub fn delta_lang_ini(m: &mut Machine) -> Ref {
    if m.lang.ini_all == 0 {
        ini_build(m);
    }
    m.lang.ini_all
}

/// C: `src/delta/delta_lang.c`, `delta_lang_ini_size`.
pub fn delta_lang_ini_size(m: &mut Machine) -> i32 {
    if m.lang.ini_all == 0 {
        ini_build(m);
    }
    m.lang.ini_all_size
}

/// C: `src/delta/delta_low.c`, `delta_syms_bind`.
pub fn delta_syms_bind(_m: &mut Machine) {}

/// C: `src/delta/delta_low.c`, `delta_low_at`.
pub fn delta_low_at(p: Ref) -> Ref {
    p
}

fn image(m: &Machine) -> Option<&LangImage> {
    m.lang.current.and_then(|index| m.lang.loaded.get(index)).map(|(_, image)| image)
}

/// C: `delta.h`, `vstmtbl`.
pub fn vstmtbl(m: &Machine) -> Ref {
    image(m).map_or(0, |image| image.stmtbl)
}

/// `&vstmtbl[kind]`
pub fn stmt_at(m: &Machine, kind: i32) -> Ref {
    let table = vstmtbl(m);
    if table == 0 {
        return 0;
    }
    table.wrapping_add(kind.wrapping_mul(stmt::SIZE))
}

/// C: `delta.h`, `delta_globals`.
pub fn delta_globals(m: &Machine) -> Ref {
    image(m).map_or(0, |image| image.globals)
}

/// C: `delta.h`, `delta_globals_n`.
pub fn delta_globals_n(m: &Machine) -> i32 {
    image(m).map_or(0, |image| image.globals_n)
}

/// C: `delta.h`, `delta_compounds`.
pub fn delta_compounds(m: &Machine) -> Ref {
    image(m).map_or(0, |image| image.compounds)
}

/// C: `delta_rules_c.h`, `delta_sym_ref`.
pub fn delta_sym_ref(m: &Machine, index: usize) -> Ref {
    image(m).and_then(|image| image.sym_ref.get(index).copied()).unwrap_or(0)
}

pub fn call_get(handle: i32, p: Ref) -> Ref {
    if handle as u32 & HANDLE_KIND != GET_HANDLE as u32 {
        return 0;
    }
    p.wrapping_add(handle & 0xffff)
}

pub fn call_put(m: &mut Machine, handle: i32, p: Ref, v: Ref) {
    let kind_ok = handle as u32 & HANDLE_KIND == PUT_HANDLE as u32;
    let to = if kind_ok { p.wrapping_add(handle & 0xffff) } else { 0 };
    let width = ((handle >> 16) & 0xff) as usize;
    m.mem.copy(to, v, width);
}

pub fn stmt_getter(m: &Machine, e: Ref, f: i32) -> i32 {
    let table = m.mem.i32(e + stmt::GET);
    m.mem.i32(table.wrapping_add(f.wrapping_mul(4)))
}

pub fn stmt_putter(m: &Machine, e: Ref, f: i32) -> i32 {
    let table = m.mem.i32(e + stmt::PUT);
    m.mem.i32(table.wrapping_add(f.wrapping_mul(4)))
}

pub fn stmt_get(m: &Machine, e: Ref, f: i32, p: Ref) -> Ref {
    call_get(stmt_getter(m, e, f), p)
}

pub fn stmt_put(m: &mut Machine, e: Ref, f: i32, p: Ref, v: Ref) {
    let handle = stmt_putter(m, e, f);
    call_put(m, handle, p, v);
}

fn language_of(m: &Machine, lang: usize) -> Option<Arc<Language>> {
    m.lang.loaded.get(lang).map(|(language, _)| Arc::clone(language))
}

pub fn sizes(m: &mut Machine, lang: usize) {
    let Some(language) = language_of(m, lang) else {
        return;
    };
    let table = m.lang.loaded[lang].1.stmtbl;
    for (index, each) in language.stmts.iter().enumerate() {
        if each.stride_after != each.stride || each.varlen_after != each.varlen {
            let e = table + index as i32 * stmt::SIZE;
            m.mem.set_i32(e + stmt::STRIDE, each.stride_after);
            m.mem.set_i32(e + stmt::VARLEN, each.varlen_after);
        }
    }
}

pub fn link_new(m: &mut Machine, lang: usize, d: Ref) {
    let Some(language) = language_of(m, lang) else {
        return;
    };
    let link = language.link;
    let (lfnames, dictfile) = {
        let image = &m.lang.loaded[lang].1;
        (image.lfnames, image.dictfile)
    };

    m.mem.set_u8(d + st::FENCE_ROOM, link.fence_room);

    let at = m.mem.alloc(link.fence_chars_bytes as usize);
    m.mem.set_i32(d + st::FENCE_CHARS, at);
    m.mem.set_i32(d + st::FENCE_CHARS_BASE, at);
    let at = m.mem.alloc(link.fence_index_bytes as usize);
    m.mem.set_i32(d + st::FENCE_INDEX, at);
    m.mem.set_i32(d + st::FENCE_INDEX_BASE, at);
    let at = m.mem.alloc(link.fence_marks_bytes as usize);
    m.mem.set_i32(d + st::FENCE_MARKS, at);
    m.mem.set_i32(d + st::FENCE_MARKS_BASE, at);

    m.mem.set_u8(d + st::NSTMTS, link.nstmts);
    m.mem.set_i16(d + st::LANG_A, link.lang_a);
    m.mem.set_i16(d + st::LANG_B, link.lang_b);
    m.mem.set_i32(d + st::LFNAMES, lfnames);
    m.mem.set_u8(d + st::NLFNAMES, link.nlfnames);
    m.mem.set_i16(d + st::NSETS, link.nsets);
    m.mem.set_i32(d + st::DICTFILE, dictfile);
    m.mem.set_i16(d + st::NACTIONS, link.nactions);

    let at = m.mem.alloc(link.sets_bytes as usize);
    m.mem.set_i32(d + st::SETS, at);
    m.mem.write(at, &language.set_table);

    let at = m.mem.alloc(link.act_bytes as usize);
    m.mem.set_i32(d + st::ACT_TABLE, at);
    m.mem.write(at, &language.act_table);
}

/// C: `<lang>_link_delete` (`lang->link_delete(d)`).
pub fn link_delete(m: &mut Machine, _lang: usize, d: Ref) {
    if d == 0 {
        return;
    }
    for field in [st::FENCE_INDEX_BASE, st::FENCE_CHARS_BASE, st::FENCE_MARKS_BASE, st::SETS, st::ACT_TABLE] {
        let at = m.mem.i32(d + field);
        m.mem.free(at);
        m.mem.set_i32(d + field, 0);
    }
}

pub fn set_dict_new(m: &mut Machine, lang: usize, d: Ref) {
    if let Some((_, image)) = m.lang.loaded.get(lang) {
        let all = image.setent_all;
        m.mem.set_i32(d + st::SET_STORE, all);
    }
}

/// C: `<lang>_set_dict_delete` (`lang->set_dict_delete(d)`).
pub fn set_dict_delete(m: &mut Machine, _lang: usize, d: Ref) {
    if d != 0 {
        m.mem.set_i32(d + st::SET_STORE, 0);
    }
}

pub fn act_dict_new(m: &mut Machine, lang: usize, d: Ref) {
    if let Some((_, image)) = m.lang.loaded.get(lang) {
        let all = image.actent_all;
        m.mem.set_i32(d + st::ACT_STORE, all);
    }
}

/// C: `<lang>_act_dict_delete` (`lang->act_dict_delete(d)`).
pub fn act_dict_delete(m: &mut Machine, _lang: usize, d: Ref) {
    if d != 0 {
        m.mem.set_i32(d + st::ACT_STORE, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(ini: &[u8]) -> LanguageInfo {
        LanguageInfo { ini: ini.to_vec(), ..LanguageInfo::default() }
    }

    #[test]
    fn merged_settings_keep_one_independent_section() {
        let first = info(b"[LanguageIndependent]\0A=1\0\n\n[1.0]\0Path=a\0\xff");
        let second = info(b"[LanguageIndependent]\0A=1\0\n\n[4.0]\0Path=b\0\xff");
        let all = merged_ini(&[first, second]);
        assert_eq!(all, b"[LanguageIndependent]\0A=1\0\n\n[1.0]\0Path=a\0\n\n[4.0]\0Path=b\0\xff");
        let odd = merged_ini(&[info(b"x"), info(b"[y]\0")]);
        assert_eq!(odd, b"x\n\n[y]\0\xff");
        assert_eq!(merged_ini(&[]), b"\xff");
    }

    #[test]
    fn handles_reach_fields_by_offset_and_width() {
        let mut m = Machine::new();
        let record = m.mem.alloc(16);
        let value = m.mem.alloc(4);
        m.mem.set_i32(value, 0x1122_3344);
        assert_eq!(call_get(GET_HANDLE | 6, record), record + 6);
        assert_eq!(call_get(PUT_HANDLE | 6, record), 0);
        call_put(&mut m, PUT_HANDLE | (2 << 16) | 6, record, value);
        assert_eq!(m.mem.slice(record, 16)[6..9], [0x44, 0x33, 0]);
    }

    #[test]
    fn nothing_is_in_force_until_a_language_is_set() {
        let mut m = Machine::new();
        assert_eq!(vstmtbl(&m), 0);
        assert_eq!(delta_globals_n(&m), 0);
        assert_eq!(delta_sym_ref(&m, 3), 0);
        assert!(delta_lang_now(&mut m).is_err());
        assert_eq!(delta_lang_of(&m, 0), None);
        assert_eq!(delta_lang_alloc(&mut m, 0), 0);
    }
}
