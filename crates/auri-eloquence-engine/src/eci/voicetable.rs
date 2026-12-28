//! Translated from `src/eci/lang/eci_voicetable.c`.

use super::getlangs::lg_splitLanguageString;
use super::iniread::{ini_ctor, ini_getFirstSection, ini_getNextSection, ini_getString, IniFileReader};
use super::voice::setRealWorldParamsFromECIParams;

pub const CV_FAMILY_BYTES: i32 = 0x1e18;
pub const CV_DIALECT_BYTES: i32 = 0x0f0c;
pub const CV_RATE_BYTES: i32 = 0x0504;
pub const FAMILIES: i32 = 18;
pub const CV_TABLE_BYTES: i32 = FAMILIES * CV_FAMILY_BYTES;
pub const RATES: i32 = 3;
pub const SV_FAMILY_BYTES: i32 = 0x0a08;
pub const SV_DIALECT_BYTES: i32 = 0x0504;
pub const SV_FIRST: i32 = 4;
pub const VOICE_BYTES: usize = 0x50;
pub const VOICE_PARAMS: usize = 0x20;
pub const VOICE_PRESENT: i32 = 0x44;
pub const VOICE_TABLE_BYTES: i32 = FAMILIES * SV_FAMILY_BYTES;
pub const VOICES: i32 = 8;
pub const PARAMS: usize = 8;
pub const ALL_PARAMS: i32 = -1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Voice(pub [u8; VOICE_BYTES]);

impl Default for Voice {
    fn default() -> Self {
        Voice([0; VOICE_BYTES])
    }
}

impl Voice {
    /// `i`
    pub fn word(&self, i: usize) -> i32 {
        let b = &self.0[i * 4..i * 4 + 4];
        i32::from_le_bytes([b[0], b[1], b[2], b[3]])
    }

    pub fn set_word(&mut self, i: usize, v: i32) {
        self.0[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// `VOICE_PARAM(v, i)`
    pub fn param(&self, i: i32) -> i32 {
        self.word(VOICE_PARAMS / 4 + i as usize)
    }

    pub fn set_param(&mut self, i: i32, v: i32) {
        self.set_word(VOICE_PARAMS / 4 + i as usize, v);
    }

    pub fn name(&self) -> &[u8] {
        super::cstr(&self.0, 0)
    }

    /// `strcpy(voice, name)`
    pub fn set_name(&mut self, name: &[u8]) {
        let name = super::cstr(name, 0);
        self.0[..name.len()].copy_from_slice(name);
        self.0[name.len()] = 0;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceTable(pub Vec<u8>);

impl VoiceTable {
    pub fn new(bytes: i32) -> Self {
        VoiceTable(vec![0; bytes as usize])
    }

    pub fn word(&self, at: i32) -> i32 {
        if at < 0 {
            return 0;
        }
        let at = at as usize;
        match self.0.get(at..at + 4) {
            Some(b) => i32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            None => 0,
        }
    }

    pub fn set_word(&mut self, at: i32, v: i32) {
        if at < 0 {
            return;
        }
        let at = at as usize;
        if let Some(b) = self.0.get_mut(at..at + 4) {
            b.copy_from_slice(&v.to_le_bytes());
        }
    }

    /// `memcpy(voice, table + at, VOICE_BYTES)`.
    pub fn voice(&self, at: i32) -> Voice {
        let mut v = Voice::default();
        for (i, b) in v.0.iter_mut().enumerate() {
            let p = at as i64 + i as i64;
            if p >= 0 {
                *b = self.0.get(p as usize).copied().unwrap_or(0);
            }
        }
        v
    }

    /// `memcpy(table + at, voice, VOICE_BYTES)`.
    pub fn set_voice(&mut self, at: i32, v: &Voice) {
        for (i, b) in v.0.iter().enumerate() {
            let p = at as i64 + i as i64;
            if p >= 0 {
                if let Some(slot) = self.0.get_mut(p as usize) {
                    *slot = *b;
                }
            }
        }
    }
}

pub fn voice_block(family: i32, dialect: i32) -> i32 {
    (family - 1) * SV_FAMILY_BYTES + dialect * SV_DIALECT_BYTES
}

pub fn standard_entry(family: i32, dialect: i32, voiceno: i32) -> i32 {
    voice_block(family, dialect) + (voiceno - 1) * VOICE_BYTES as i32
}

pub fn concat_entry(family: i32, dialect: i32, rate: i32, voiceno: i32) -> i32 {
    (family - 1) * CV_FAMILY_BYTES + dialect * CV_DIALECT_BYTES + rate * CV_RATE_BYTES + (voiceno - 1) * VOICE_BYTES as i32
}

pub const voice_names: [&[u8]; 8] =
    [b"Adult Male 1", b"Adult Female 1", b"Child 1", b"Adult Male 2", b"Adult Male 3", b"Adult Female 2", b"Elderly Female 1", b"Elderly Male 1"];

/// `sscanf(section, "%d . %d", ...) == 2`.
fn two_numbers(section: &[u8]) -> bool {
    let Some((_, n)) = super::scan_d(section, 0) else {
        return false;
    };
    let mut i = n;
    while matches!(super::at(section, i), b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r') {
        i += 1;
    }
    if super::at(section, i) != b'.' {
        return false;
    }
    super::scan_d(section, i + 1).is_some()
}

fn read_params(line: &[u8], v: &mut Voice) {
    let line = super::cstr(line, 0);
    let mut tokens = line.split(|&c| c == b' ').filter(|t| !t.is_empty());
    for i in 0..PARAMS {
        let Some(tok) = tokens.next() else {
            break;
        };
        if let Some((value, _)) = super::scan_d(tok, 0) {
            v.set_param(i as i32, value);
        }
    }
}

/// C: `src/eci/lang/eci_voicetable.c`, `loadStandardVoice`.
fn loadStandardVoice(table: &mut VoiceTable, section: &[u8], ini: &mut IniFileReader) {
    if !two_numbers(section) {
        return;
    }
    let (mut family, mut dialect, mut third) = (0u8, 0u8, 0u8);
    lg_splitLanguageString(section, &mut family, &mut dialect, &mut third);
    let (family, dialect) = (family as i32, dialect as i32);
    table.set_word(voice_block(family, dialect), 1);

    for voice in 1..=VOICES {
        let key = format!("Voice{voice}");
        let Some(value) = ini_getString(ini, section, key.as_bytes()) else {
            continue;
        };
        let entry = standard_entry(family, dialect, voice);
        let record = entry + SV_FIRST;
        let mut v = table.voice(record);
        read_params(&value, &mut v);
        setRealWorldParamsFromECIParams(&mut v, ALL_PARAMS);
        v.set_name(voice_names[(voice - 1) as usize]);
        table.set_voice(record, &v);
        table.set_word(entry + VOICE_PRESENT, 1);
    }
}

/// C: `src/eci/lang/eci_voicetable.c`, `loadStandardConcatenativeVoice`.
fn loadStandardConcatenativeVoice(table: &mut VoiceTable, section: &[u8], ini: &mut IniFileReader) {
    const rates: [i32; RATES as usize] = [8000, 11025, 22050];
    if !two_numbers(section) {
        return;
    }
    let (mut family, mut dialect, mut third) = (0u8, 0u8, 0u8);
    lg_splitLanguageString(section, &mut family, &mut dialect, &mut third);
    let (family, dialect) = (family as i32, dialect as i32);
    for voice in 1..=VOICES {
        for rate in 0..RATES {
            let key = format!("Voice{voice}Dataset{family}.{dialect}.{}", rates[rate as usize]);
            let entry = concat_entry(family, dialect, rate, voice);
            let record = entry + SV_FIRST;
            let Some(value) = ini_getString(ini, section, key.as_bytes()) else {
                table.set_word(entry + VOICE_PRESENT, 0);
                continue;
            };
            let mut v = table.voice(record);
            read_params(&value, &mut v);
            setRealWorldParamsFromECIParams(&mut v, ALL_PARAMS);
            v.set_name(voice_names[(voice - 1) as usize]);
            table.set_voice(record, &v);
            table.set_word(entry + VOICE_PRESENT, 0);
        }
    }
}

type Loader = fn(&mut VoiceTable, &[u8], &mut IniFileReader);

/// C: `src/eci/lang/eci_voicetable.c`, `walk_sections`.
fn walk_sections(table: &mut VoiceTable, ini: &mut IniFileReader, load: Loader) {
    let Some(name) = ini_getFirstSection(ini) else {
        return;
    };
    let section = super::getlangs::section_name(&name);
    load(table, &section, ini);
    loop {
        let Some(name) = ini_getNextSection(ini) else {
            return;
        };
        if name == b"[LanguageIndependent]" {
            continue;
        }
        let section = super::getlangs::section_name(&name);
        load(table, &section, ini);
    }
}

/// C: `src/eci/lang/eci_voicetable.c`, `scv_ctor`.
pub fn scv_ctor(ini: &[u8]) -> VoiceTable {
    let mut reader = IniFileReader::default();
    ini_ctor(&mut reader, ini);
    let mut table = VoiceTable::new(CV_TABLE_BYTES);
    walk_sections(&mut table, &mut reader, loadStandardConcatenativeVoice);
    table
}

/// C: `src/eci/lang/eci_voicetable.c`, `isv_ctor`.
pub fn isv_ctor(ini: &[u8]) -> VoiceTable {
    let mut reader = IniFileReader::default();
    ini_ctor(&mut reader, ini);
    let mut table = VoiceTable::new(VOICE_TABLE_BYTES);
    walk_sections(&mut table, &mut reader, loadStandardVoice);
    table
}
