//! A language pack read: everything a language is to the engine, in one file. `eloquence/pack.c` writes them, and says
//! what is in each section.

use std::collections::HashMap;
use std::fmt;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::interp::FRAME_STACK;

use super::{Entry, Field, Language, LanguageInfo, Link, Rule, Stmt, Store};

const MAGIC: &[u8; 7] = b"AURIELQ";
const VERSION: u8 = 1;

#[derive(Debug)]
pub enum LoadError {
    Io(std::io::Error),
    NotAPack,
    Version(u8),
    Truncated(&'static str),
    Missing(&'static str),
    Invalid(&'static str),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "the language pack could not be read: {error}"),
            Self::NotAPack => write!(f, "the file is no language pack"),
            Self::Version(version) => write!(f, "a version of the language pack that is not known: {version}"),
            Self::Truncated(section) => write!(f, "the language pack is cut off: {section}"),
            Self::Missing(section) => write!(f, "the language pack has no section {section}"),
            Self::Invalid(what) => write!(f, "the language pack contradicts itself: {what}"),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<std::io::Error> for LoadError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

type Loaded<T> = Result<T, LoadError>;

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
    section: &'static str,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8], section: &'static str) -> Self {
        Self { bytes, at: 0, section }
    }

    fn take(&mut self, count: usize) -> Loaded<&'a [u8]> {
        let end = self.at.checked_add(count).filter(|&end| end <= self.bytes.len()).ok_or(LoadError::Truncated(self.section))?;
        let taken = &self.bytes[self.at..end];
        self.at = end;
        Ok(taken)
    }

    fn u8(&mut self) -> Loaded<u8> {
        Ok(self.take(1)?[0])
    }

    fn i8(&mut self) -> Loaded<i8> {
        Ok(self.u8()? as i8)
    }

    fn i16(&mut self) -> Loaded<i16> {
        let b = self.take(2)?;
        Ok(i16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Loaded<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn i32(&mut self) -> Loaded<i32> {
        Ok(self.u32()? as i32)
    }

    fn count(&mut self) -> Loaded<usize> {
        let count = self.u32()? as usize;
        if count > self.bytes.len() - self.at {
            return Err(LoadError::Truncated(self.section));
        }
        Ok(count)
    }

    fn bytes(&mut self) -> Loaded<&'a [u8]> {
        let count = self.u32()? as usize;
        self.take(count)
    }

    fn string(&mut self) -> Loaded<String> {
        Ok(self.bytes()?.iter().map(|&byte| char::from(byte)).collect())
    }

    fn done(&self) -> Loaded<()> {
        if self.at == self.bytes.len() {
            Ok(())
        } else {
            Err(LoadError::Invalid("bytes left over at the end of a section"))
        }
    }
}

fn check_head(bytes: &[u8]) -> Loaded<()> {
    match bytes.split_first_chunk::<8>() {
        Some((head, _)) if head[..7] == MAGIC[..] => {
            if head[7] == VERSION {
                Ok(())
            } else {
                Err(LoadError::Version(head[7]))
            }
        }
        _ => Err(LoadError::NotAPack),
    }
}

const HEADINGS: &str = "the headings of the sections";

fn sections(bytes: &[u8]) -> Loaded<HashMap<[u8; 4], &[u8]>> {
    check_head(bytes)?;
    let mut found = HashMap::new();
    let mut cursor = Cursor::new(&bytes[8..], HEADINGS);
    loop {
        let tag = cursor.take(4)?;
        let tag = [tag[0], tag[1], tag[2], tag[3]];
        let body = cursor.bytes()?;
        if &tag == b"END\0" {
            return Ok(found);
        }
        found.insert(tag, body);
    }
}

fn section<'a>(found: &HashMap<[u8; 4], &'a [u8]>, tag: &[u8; 4], name: &'static str) -> Loaded<Cursor<'a>> {
    found.get(tag).map(|body| Cursor::new(body, name)).ok_or(LoadError::Missing(name))
}

fn read_whole(file: &mut impl Read, buffer: &mut [u8], section: &'static str) -> Loaded<()> {
    file.read_exact(buffer).map_err(|error| {
        if error.kind() == std::io::ErrorKind::UnexpectedEof {
            LoadError::Truncated(section)
        } else {
            LoadError::Io(error)
        }
    })
}

fn info_section(file: &mut (impl Read + Seek), size: u64) -> Loaded<Vec<u8>> {
    let mut head = [0u8; 8];
    if size < 8 {
        return Err(LoadError::NotAPack);
    }
    read_whole(file, &mut head, HEADINGS)?;
    check_head(&head)?;
    let mut at = 8u64;
    let mut info = None;
    loop {
        read_whole(file, &mut head, HEADINGS)?;
        let [a, b, c, d, length @ ..] = head;
        let length = u32::from_le_bytes(length);
        let body = at + 8;
        at = body + u64::from(length);
        if at > size {
            return Err(LoadError::Truncated(HEADINGS));
        }
        match &[a, b, c, d] {
            b"END\0" => break,
            b"INFO" => info = Some((body, length)),
            _ => {}
        }
        file.seek(SeekFrom::Start(at))?;
    }
    let (body, length) = info.ok_or(LoadError::Missing("INFO"))?;
    file.seek(SeekFrom::Start(body))?;
    let mut bytes = vec![0; length as usize];
    read_whole(file, &mut bytes, "INFO")?;
    Ok(bytes)
}

/// The most a language may have set aside for its machine or for one of its tables; the largest there is takes 21 KB.
const MOST_ROOM: u32 = 1024 * 1024;

fn read_info(c: &mut Cursor<'_>) -> Loaded<LanguageInfo> {
    Ok(LanguageInfo {
        tag: c.string()?,
        name: c.string()?,
        id: c.i32()?,
        library_name: c.string()?,
        state_bytes: c.i32()?,
        settings_on_change: c.u8()? != 0,
        ini: c.bytes()?.to_vec(),
    })
}

fn read_rules(c: &mut Cursor<'_>, lang: &mut Language) -> Loaded<()> {
    lang.rule_setjmp = c.i32()?;
    lang.frame_max = c.i32()?;
    let frame_max = i64::from(lang.frame_max);
    if frame_max < 0 || frame_max > FRAME_STACK as i64 {
        return Err(LoadError::Invalid("the size of the frame of a rule"));
    }
    lang.rule_code = c.bytes()?.to_vec();
    let count = c.count()?;
    lang.rule_imm = Vec::with_capacity(count);
    for _ in 0..count {
        lang.rule_imm.push(c.i32()?);
    }
    lang.rule_map = c.bytes()?.to_vec();

    let count = c.count()?;
    lang.entry_names = Vec::with_capacity(count);
    lang.entry_argmask = Vec::with_capacity(count);
    for _ in 0..count {
        lang.entry_names.push(c.string()?);
        lang.entry_argmask.push(c.u32()?);
    }

    let count = c.count()?;
    lang.rules = Vec::with_capacity(count);
    for _ in 0..count {
        let rule =
            Rule { name: c.string()?, object: c.string()?, offset: c.i32()?, length: c.i32()?, frame: c.i32()?, pbase: c.i32()?, params: c.i32()? };
        let end = i64::from(rule.offset) + i64::from(rule.length);
        if rule.offset < 0 || rule.length < 0 || end > lang.rule_code.len() as i64 {
            return Err(LoadError::Invalid("a rule reaches out of the bytecode"));
        }
        let base = i64::from(rule.frame);
        let arguments = base + i64::from(rule.pbase);
        if !(0..=frame_max).contains(&base) || rule.params < 0 || arguments < 0 || arguments + 4 * i64::from(rule.params) > frame_max {
            return Err(LoadError::Invalid("a rule reaches out of its frame"));
        }
        lang.rules.push(rule);
    }

    let mut by_name: HashMap<&str, usize> = HashMap::with_capacity(lang.rules.len());
    for (index, rule) in lang.rules.iter().enumerate() {
        if by_name.insert(rule.name.as_str(), index).is_some() {
            return Err(LoadError::Invalid("two rules of one name"));
        }
    }
    lang.entries = lang
        .entry_names
        .iter()
        .map(|name| match by_name.get(name.as_str()) {
            Some(&index) => Entry::Rule(index),
            None => Entry::Prim(name.clone()),
        })
        .collect();
    if lang.rule_setjmp < 0 || lang.rule_setjmp as usize >= lang.entries.len() {
        return Err(LoadError::Invalid("no entry that plants a landing"));
    }
    c.done()
}

fn read_syms(c: &mut Cursor<'_>, lang: &mut Language) -> Loaded<()> {
    let count = c.count()?;
    lang.stores = Vec::with_capacity(count);
    for _ in 0..count {
        lang.stores.push(Store { authored: c.u8()? != 0, bytes: c.bytes()?.to_vec() });
    }
    let count = c.count()?;
    lang.syms = Vec::with_capacity(count);
    for _ in 0..count {
        let store = c.u32()?;
        let offset = c.u32()?;
        let inside = lang.stores.get(store as usize).is_some_and(|s| offset as usize <= s.bytes.len());
        if !inside {
            return Err(LoadError::Invalid("a symbol points out of its store"));
        }
        lang.syms.push((store, offset));
    }
    c.done()
}

fn string_id(c: &mut Cursor<'_>, strings: usize) -> Loaded<u32> {
    let id = c.u32()?;
    if id != super::NO_STRING && id as usize >= strings {
        return Err(LoadError::Invalid("a text that is not in the table of texts"));
    }
    Ok(id)
}

fn read_stmts(c: &mut Cursor<'_>, lang: &mut Language) -> Loaded<()> {
    let count = c.count()?;
    lang.strings = Vec::with_capacity(count);
    for _ in 0..count {
        lang.strings.push(c.bytes()?.to_vec());
    }
    let strings = lang.strings.len();

    let count = c.count()?;
    lang.stmts = Vec::with_capacity(count);
    for _ in 0..count {
        let mut stmt = Stmt {
            name: string_id(c, strings)?,
            unknown_18: c.i32()?,
            unknown_1c: c.i32()?,
            nfields: c.i32()?,
            length: c.i32()?,
            stride: c.i32()?,
            varlen: c.i32()?,
            whole_token: c.i32()?,
            marks: [c.u8()?, c.u8()?],
            walkable: c.u8()?,
            pad_37: c.u8()?,
            gen_sel: c.i32()?,
            unknown_3c: c.i32()?,
            stride_after: c.i32()?,
            varlen_after: c.i32()?,
            deflt: c.bytes()?.to_vec(),
            variants: None,
            fields: Vec::new(),
        };
        let has_variants = c.u8()? != 0;
        let variants = c.bytes()?.to_vec();
        if has_variants {
            stmt.variants = Some(variants);
        }
        if stmt.nfields < 0 || stmt.nfields as usize > c.bytes.len() {
            return Err(LoadError::Invalid("the number of fields of a statement"));
        }
        for _ in 0..stmt.nfields {
            let name = string_id(c, strings)?;
            let format = string_id(c, strings)?;
            let has_values = c.u8()? != 0;
            let unknown_0c = c.i32()?;
            let nvalues = c.i16()?;
            let kind = c.i16()?;
            let flag = c.i8()?;
            let pad = [c.u8()?, c.u8()?, c.u8()?];
            let values = if has_values {
                let mut values = Vec::with_capacity(nvalues.max(0) as usize);
                for _ in 0..nvalues.max(0) {
                    values.push(string_id(c, strings)?);
                }
                Some(values)
            } else {
                None
            };
            let field =
                Field { name, format, values, unknown_0c, nvalues, kind, flag, pad, get_offset: c.u32()?, put_offset: c.u32()?, put_width: c.u32()? };
            if field.get_offset > 0xffff || field.put_offset > 0xffff || field.put_width > 0xff {
                return Err(LoadError::Invalid("the offset or the width of a field is too large"));
            }
            stmt.fields.push(field);
        }
        lang.stmts.push(stmt);
    }
    c.done()
}

fn read_globals(c: &mut Cursor<'_>, lang: &mut Language) -> Loaded<()> {
    let count = c.count()?;
    lang.globals = c.take(count)?.iter().map(|&kind| kind as i8).collect();
    let count = c.count()?;
    lang.compounds = Vec::with_capacity(count);
    for _ in 0..count {
        lang.compounds.push((c.i32()?, c.i32()?));
    }
    c.done()
}

fn read_offsets(c: &mut Cursor<'_>, store: usize) -> Loaded<Vec<u32>> {
    let count = c.count()?;
    let mut offsets = Vec::with_capacity(count);
    for _ in 0..count {
        let offset = c.u32()?;
        if offset as usize > store {
            return Err(LoadError::Invalid("a set or an action points out of its store"));
        }
        offsets.push(offset);
    }
    Ok(offsets)
}

fn read_sets(c: &mut Cursor<'_>, lang: &mut Language) -> Loaded<()> {
    lang.link = Link {
        fence_room: c.u8()?,
        fence_chars_bytes: c.u32()?,
        fence_index_bytes: c.u32()?,
        fence_marks_bytes: c.u32()?,
        nstmts: c.u8()?,
        lang_a: c.i16()?,
        lang_b: c.i16()?,
        nlfnames: c.u8()?,
        nsets: c.i16()?,
        nactions: c.i16()?,
        sets_bytes: c.u32()?,
        act_bytes: c.u32()?,
    };
    lang.set_table = c.bytes()?.to_vec();
    lang.act_table = c.bytes()?.to_vec();
    lang.setent_store = c.bytes()?.to_vec();
    lang.setent_all = read_offsets(c, lang.setent_store.len())?;
    lang.actent_store = c.bytes()?.to_vec();
    lang.actent_all = read_offsets(c, lang.actent_store.len())?;
    let count = c.count()?;
    lang.lfnames = Vec::with_capacity(count);
    for _ in 0..count {
        lang.lfnames.push(c.bytes()?.to_vec());
    }
    lang.dictfile = c.bytes()?.to_vec();

    let link = &lang.link;
    let rooms = [link.fence_chars_bytes, link.fence_index_bytes, link.fence_marks_bytes, link.sets_bytes, link.act_bytes];
    if rooms.iter().any(|room| *room > MOST_ROOM) {
        return Err(LoadError::Invalid("a table is too large"));
    }
    if (link.sets_bytes as usize) < lang.set_table.len()
        || (link.act_bytes as usize) < lang.act_table.len()
        || link.nsets as usize != lang.setent_all.len()
        || link.nactions as usize != lang.actent_all.len()
        || usize::from(link.nlfnames) != lang.lfnames.len()
    {
        return Err(LoadError::Invalid("the sizes of the tables of sets and actions"));
    }
    c.done()
}

fn read_codepoints(c: &mut Cursor<'_>, lang: &mut Language) -> Loaded<()> {
    let count = c.count()?;
    lang.codepoints = Vec::with_capacity(count);
    for _ in 0..count {
        lang.codepoints.push((c.u32()?, c.u8()?));
    }
    c.done()
}

/// `DICT`
fn read_dict(c: &mut Cursor<'_>) -> Loaded<()> {
    if c.u8()? != 0 {
        return Err(LoadError::Invalid("it carries a built-in dictionary, which the engine does not read"));
    }
    c.done()
}

impl LanguageInfo {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, LoadError> {
        let found = sections(bytes)?;
        let mut c = section(&found, b"INFO", "INFO")?;
        let info = read_info(&mut c)?;
        c.done()?;
        Ok(info)
    }

    pub fn load(path: &Path) -> Result<Self, LoadError> {
        let mut file = std::fs::File::open(path)?;
        let size = file.metadata()?.len();
        let body = info_section(&mut file, size)?;
        let mut c = Cursor::new(&body, "INFO");
        let info = read_info(&mut c)?;
        c.done()?;
        Ok(info)
    }
}

impl Language {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, LoadError> {
        let found = sections(bytes)?;
        let mut lang = Language::default();

        let mut c = section(&found, b"INFO", "INFO")?;
        let info = read_info(&mut c)?;
        c.done()?;
        lang.tag = info.tag;
        lang.name = info.name;
        lang.id = info.id;
        lang.library_name = info.library_name;
        lang.state_bytes = info.state_bytes;
        lang.settings_on_change = info.settings_on_change;
        lang.ini = info.ini;
        if lang.state_bytes < super::DG_BASE {
            return Err(LoadError::Invalid("the machine is smaller than its fields"));
        }
        if lang.state_bytes as u32 > MOST_ROOM {
            return Err(LoadError::Invalid("the machine is too large"));
        }

        read_rules(&mut section(&found, b"RULE", "RULE")?, &mut lang)?;
        read_syms(&mut section(&found, b"SYMS", "SYMS")?, &mut lang)?;
        read_stmts(&mut section(&found, b"STMT", "STMT")?, &mut lang)?;
        read_globals(&mut section(&found, b"GLOB", "GLOB")?, &mut lang)?;
        read_sets(&mut section(&found, b"SETS", "SETS")?, &mut lang)?;
        read_codepoints(&mut section(&found, b"CODP", "CODP")?, &mut lang)?;
        read_dict(&mut section(&found, b"DICT", "DICT")?)?;

        if usize::from(lang.link.nstmts) != lang.stmts.len() {
            return Err(LoadError::Invalid("the number of statements"));
        }
        let compounds = lang.globals.iter().filter(|&&kind| kind == super::DG_COMPOUND).count();
        if compounds != lang.compounds.len() {
            return Err(LoadError::Invalid("the number of compound variables"));
        }
        Ok(lang)
    }

    pub fn load(path: &Path) -> Result<Self, LoadError> {
        Self::from_bytes(&std::fs::read(path)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_language_is_refused_and_takes_no_memory() {
        let Some(folder) = crate::testing::data() else { return };
        let good = std::fs::read(folder.join("enus.evl")).unwrap();
        assert!(Language::from_bytes(&good).is_ok());
        let sets = good.windows(4).position(|w| w == b"SETS").unwrap() + 8;
        // The room for the characters of a fence, that for the sets and that for the actions.
        for at in [sets + 1, sets + 23, sets + 27] {
            let mut bad = good.clone();
            bad[at..at + 4].copy_from_slice(&0x2000_0000u32.to_le_bytes());
            assert!(matches!(Language::from_bytes(&bad), Err(LoadError::Invalid(_))), "{at}");
        }
        for end in [0, 7, 8, 100, good.len() / 2, good.len() - 1] {
            assert!(Language::from_bytes(&good[..end]).is_err(), "{end}");
        }
    }
}
