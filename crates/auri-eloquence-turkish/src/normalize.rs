//! A text as the words and the punctuation to read.
//!
//! - Numbers are read by [`crate::numbers`], with a minus before them ("-5"), a percent sign on either side and an ending after an
//!   apostrophe ("14:30'da"). "3." before a word in small letters is an ordinal ("3. sınıf"); before a capital or at the
//!   end it ends the sentence.
//! - Abbreviations are written out: [`PERIOD_ABBREVIATIONS`], [`UNITS`], [`DOTTED_ABBREVIATIONS`].
//! - One letter by itself is read by its name.
//! - Capitals: two letters are spelled (AB, TV) unless they are a common word ([`TWO_LETTER_WORDS`]). Three or more are read as
//!   a word where they can be (NATO, ODTÜ), and else spelled (TBMM, PTT). They can be with a vowel, no more than one
//!   consonant or a cluster such as tr or sp at the beginning, one consonant or a pair such as rk or nt at the end, and
//!   three between vowels. Small letters without a vowel are spelled too.
//! - An ending after an apostrophe is put to its word (Ankara'da); after a capital the stress stays in the stem.
//! - Of the punctuation `. , ; : ? !` stay, brackets and long dashes are a comma, quotes and other symbols are left out: Auri
//!   has said those by then.

use std::borrow::Cow;

use crate::letters::{fold_word, is_ignorable, is_letter, is_vowel, letter_name, vowel_count};
use crate::numbers::{self, Spoken};
use crate::stress::StressMode;

/// A word to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SpokenWord {
    /// Its letters made small, stem and ending.
    pub chars: Vec<char>,
    pub mode: StressMode,
    /// It began with a capital (a name).
    pub capitalized: bool,
    /// It is a number written in digits: "bir" is no article then.
    pub numeral: bool,
    /// Vowels with a second stress, by their order: in a spelled abbreviation the names of all letters but the last
    /// (te.be.me.ME).
    pub secondary: Vec<usize>,
}

impl SpokenWord {
    /// A word as most are: no second stress, no number.
    fn new(chars: Vec<char>, mode: StressMode, capitalized: bool) -> Self {
        Self { chars, mode, capitalized, numeral: false, secondary: Vec::new() }
    }
}

/// A piece of the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Item {
    Word(SpokenWord),
    Punct(char),
}

/// When the period after an abbreviation is its own.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AbbrevKind {
    /// A title: before a name with a capital only (Dr. Ahmet).
    Title,
    /// Before a number only (No. 5, s. 12).
    BeforeNumber,
    /// Everywhere, and it may end the sentence (vb., vs.).
    MaySentenceEnd,
    /// Everywhere, and it never ends one (bkz., örn.).
    Inline,
}

/// Abbreviations with a period: in small letters, written out, and when.
const PERIOD_ABBREVIATIONS: &[(&str, &str, AbbrevKind)] = &[
    ("dr", "doktor", AbbrevKind::Title),
    ("prof", "profesör", AbbrevKind::Title),
    ("doç", "doçent", AbbrevKind::Title),
    ("yrd", "yardımcı", AbbrevKind::Title),
    ("uzm", "uzman", AbbrevKind::Title),
    ("op", "operatör", AbbrevKind::Title),
    ("av", "avukat", AbbrevKind::Title),
    ("sn", "sayın", AbbrevKind::Title),
    ("hz", "hazreti", AbbrevKind::Title),
    ("no", "numara", AbbrevKind::BeforeNumber),
    ("s", "sayfa", AbbrevKind::BeforeNumber),
    ("sf", "sayfa", AbbrevKind::BeforeNumber),
    ("md", "madde", AbbrevKind::BeforeNumber),
    ("vb", "ve benzeri", AbbrevKind::MaySentenceEnd),
    ("vs", "vesaire", AbbrevKind::MaySentenceEnd),
    ("vd", "ve diğerleri", AbbrevKind::MaySentenceEnd),
    ("ltd", "limited", AbbrevKind::MaySentenceEnd),
    ("şti", "şirketi", AbbrevKind::MaySentenceEnd),
    ("bkz", "bakınız", AbbrevKind::Inline),
    ("örn", "örneğin", AbbrevKind::Inline),
    ("tel", "telefon", AbbrevKind::Inline),
    ("sok", "sokak", AbbrevKind::Inline),
    ("cad", "cadde", AbbrevKind::Inline),
    ("mah", "mahalle", AbbrevKind::Inline),
    ("apt", "apartman", AbbrevKind::Inline),
    ("blv", "bulvar", AbbrevKind::Inline),
    ("yy", "yüzyıl", AbbrevKind::Inline),
];

/// Letters with periods (M.Ö.), written out. Others are spelled.
const DOTTED_ABBREVIATIONS: &[(&str, &str)] = &[("mö", "milattan önce"), ("ms", "milattan sonra"), ("aş", "anonim şirketi")];

/// A unit: as it is written, written out, after a number only, and whether an ending goes to what is written out (km'ye is
/// kilometreye). Where it does not, the unit is spelled with it (TL'ye is te leye: who wrote it chose the ending by the name
/// of the letter).
const UNITS: &[(&str, &str, bool, bool)] = &[
    ("TL", "Türk lirası", false, false),
    ("km", "kilometre", false, true),
    ("kg", "kilogram", false, true),
    ("cm", "santimetre", false, true),
    ("mm", "milimetre", false, true),
    ("ml", "mililitre", false, true),
    ("lt", "litre", false, true),
    ("KB", "kilobayt", false, true),
    ("MB", "megabayt", false, true),
    ("GB", "gigabayt", false, true),
    ("TB", "terabayt", false, true),
    ("Hz", "hertz", false, true),
    ("kHz", "kilohertz", false, true),
    ("MHz", "megahertz", false, true),
    ("GHz", "gigahertz", false, true),
    ("kW", "kilovat", false, true),
    ("m", "metre", true, true),
    ("g", "gram", true, true),
    ("sn", "saniye", true, true),
    ("dk", "dakika", true, true),
    ("sa", "saat", true, true),
    ("W", "vat", true, true),
    ("V", "volt", true, true),
];

/// Words of two letters, also in capitals.
const TWO_LETTER_WORDS: &[&str] = &[
    "bu", "şu", "ve", "de", "da", "ki", "mi", "mı", "mu", "mü", "ne", "ya", "on", "ev", "el", "at", "iş", "iz", "ağ", "ay", "su", "ön", "öz", "üç",
    "ip", "iç", "uç", "en", "eş", "ek", "ad", "al", "an", "az", "ok", "ol", "oy",
];

/// Pairs of consonants a word can begin with.
const ONSETS: &[&str] = &["tr", "pr", "kr", "br", "gr", "dr", "fr", "pl", "kl", "bl", "gl", "fl", "sp", "st", "sk", "sl"];

pub(crate) fn normalize(text: &str) -> Vec<Item> {
    let chars: Vec<char> = text.chars().collect();
    let mut s = Scanner { chars: &chars, pos: 0, items: Vec::new(), number_end: None };
    s.run();
    s.items
}

fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}' | '\u{2018}' | '`' | '\u{00B4}')
}

fn chars_eq(a: &[char], b: &str) -> bool {
    b.chars().eq(a.iter().copied())
}

/// Whether capitals can be read as a word (see above).
fn pronounceable(w: &[char]) -> bool {
    let vowels: Vec<usize> = (0..w.len()).filter(|&i| is_vowel(w[i])).collect();
    let (Some(&first), Some(&last)) = (vowels.first(), vowels.last()) else {
        return false;
    };
    let onset = &w[..first];
    let coda = &w[last + 1..];
    let onset_ok = onset.len() <= 1 || ONSETS.iter().any(|o| chars_eq(onset, o));
    let coda_ok = match coda {
        [] | [_] => true,
        [a, b] => a != b && (("rlnmysşfh".contains(*a) && "tkpçs".contains(*b)) || ("kp".contains(*a) && "ts".contains(*b))),
        _ => false,
    };
    let inner_ok = vowels.windows(2).all(|p| p[1] - p[0] - 1 <= 3);
    onset_ok && coda_ok && inner_ok
}

/// Of several marks in one place the strongest stays.
pub(crate) fn punct_rank(c: char) -> u8 {
    match c {
        '?' => 5,
        '!' => 4,
        '.' => 3,
        ':' | ';' => 2,
        _ => 1,
    }
}

struct Scanner<'a> {
    chars: &'a [char],
    pos: usize,
    items: Vec<Item>,
    /// Where the last number ended, for the units.
    number_end: Option<usize>,
}

impl Scanner<'_> {
    fn at(&self, i: usize) -> Option<char> {
        self.chars.get(i).copied()
    }

    /// The next character from `from` on that is no blank.
    fn next_non_space(&self, from: usize) -> Option<char> {
        self.chars[from.min(self.chars.len())..].iter().copied().find(|c| !c.is_whitespace())
    }

    fn run(&mut self) {
        while let Some(c) = self.at(self.pos) {
            if c.is_ascii_digit() {
                self.read_number(false);
                continue;
            }
            let next_is_digit = self.at(self.pos + 1).is_some_and(|n| n.is_ascii_digit());
            if matches!(c, '-' | '\u{2212}') && next_is_digit && self.at_boundary() {
                self.pos += 1;
                self.push_word("eksi");
                self.read_number(false);
                continue;
            }
            if c == '%' {
                self.pos += 1;
                if self.at(self.pos) == Some(' ') && self.at(self.pos + 1).is_some_and(|n| n.is_ascii_digit()) {
                    self.pos += 1;
                }
                if self.at(self.pos).is_some_and(|n| n.is_ascii_digit()) {
                    self.read_number(true);
                }
                continue;
            }
            if is_letter(c) {
                self.read_word();
                continue;
            }
            match c {
                '.' | ',' | ';' | ':' | '?' | '!' => self.items.push(Item::Punct(c)),
                '\u{2026}' => self.items.push(Item::Punct('.')),
                '(' | ')' | '[' | ']' | '{' | '}' | '\u{2013}' | '\u{2014}' => {
                    self.items.push(Item::Punct(','));
                }
                _ => {}
            }
            self.pos += 1;
        }
    }

    /// Whether nothing is right before a minus ("-5", "(-5)", but not "5-3").
    fn at_boundary(&self) -> bool {
        self.pos == 0 || self.at(self.pos - 1).is_none_or(|p| !p.is_alphanumeric())
    }

    fn push_word(&mut self, text: &str) {
        let chars: Vec<char> = text.chars().collect();
        let capitalized = chars.first().is_some_and(|c| c.is_uppercase());
        self.items.push(Item::Word(SpokenWord::new(fold_word(&chars), StressMode::Auto, capitalized)));
    }

    /// Each word of what an abbreviation stands for; an ending goes to the last.
    fn push_expansion(&mut self, expansion: &str, suffix: Option<&[char]>) {
        let parts: Vec<&str> = expansion.split(' ').collect();
        for part in parts {
            self.push_word(part);
        }
        if let (Some(sfx), Some(Item::Word(w))) = (suffix, self.items.last_mut()) {
            w.chars.extend_from_slice(sfx);
        }
    }

    /// A number as it is read; an ending goes to its last word.
    fn push_spoken(&mut self, parts: &[Spoken], suffix: Option<&[char]>) {
        let last_word = parts.iter().rposition(|p| matches!(p, Spoken::Word(_) | Spoken::Proper(_)));
        for (i, part) in parts.iter().enumerate() {
            let (text, capitalized): (&str, bool) = match part {
                Spoken::Word(w) => (w, false),
                Spoken::Proper(w) => (w, true),
                Spoken::Pause => {
                    self.items.push(Item::Punct(','));
                    continue;
                }
            };
            let chars = match suffix {
                Some(sfx) if Some(i) == last_word => numbers::attach_suffix(text, &sfx.iter().collect::<String>()).chars().collect(),
                _ => text.chars().collect(),
            };
            let mut word = SpokenWord::new(chars, StressMode::Auto, capitalized);
            word.numeral = true;
            self.items.push(Item::Word(word));
        }
    }

    fn read_digits(&mut self) -> String {
        let mut out = String::new();
        while let Some(c) = self.at(self.pos).filter(char::is_ascii_digit) {
            out.push(c);
            self.pos += 1;
        }
        out
    }

    /// The ending after an apostrophe (Ankara'da, 3'te); where there is none the place stays.
    fn read_suffix(&mut self) -> Option<Vec<char>> {
        let c = self.at(self.pos)?;
        let next = self.at(self.pos + 1)?;
        if !is_apostrophe(c) || !is_letter(next) {
            return None;
        }
        self.pos += 1;
        let run = self.collect_run();
        Some(fold_word(&run))
    }

    /// A run of letters as it is written, with what is passed over in it.
    fn collect_run(&mut self) -> Vec<char> {
        let mut run = Vec::new();
        while let Some(c) = self.at(self.pos) {
            if is_letter(c) || (is_ignorable(c) && !run.is_empty()) {
                run.push(c);
                self.pos += 1;
            } else {
                break;
            }
        }
        run
    }

    fn read_number(&mut self, percent_before: bool) {
        let mut groups = vec![self.read_digits()];
        let mut seps = Vec::new();
        while let (Some(sep), Some(next)) = (self.at(self.pos), self.at(self.pos + 1)) {
            if matches!(sep, '.' | ',' | ':' | '/') && next.is_ascii_digit() {
                self.pos += 1;
                seps.push(sep);
                groups.push(self.read_digits());
            } else {
                break;
            }
        }
        let percent_after = self.at(self.pos) == Some('%');
        if percent_after {
            self.pos += 1;
        }
        let suffix = self.read_suffix();
        let refs: Vec<&str> = groups.iter().map(String::as_str).collect();
        let reading = numbers::read(&refs, &seps);
        let mut parts = reading.parts;
        let percent = percent_before || percent_after;
        if suffix.is_none() && !percent && reading.integer && self.ordinal_dot_follows() {
            self.pos += 1;
            if let Some(Spoken::Word(w)) = parts.last_mut() {
                *w = Cow::Owned(numbers::ordinal(w));
            }
        }
        if percent {
            parts.insert(0, Spoken::Word("yüzde".into()));
        }
        self.push_spoken(&parts, suffix.as_deref());
        self.number_end = Some(self.pos);
    }

    /// Whether the period after a number makes it an ordinal ("3. sınıf").
    fn ordinal_dot_follows(&self) -> bool {
        if self.at(self.pos) != Some('.') {
            return false;
        }
        match self.at(self.pos + 1) {
            Some(c) if c.is_whitespace() => self.next_non_space(self.pos + 1).is_some_and(|n| is_letter(n) && n.is_lowercase()),
            Some(c) => is_letter(c) && c.is_lowercase(),
            None => false,
        }
    }

    fn read_word(&mut self) {
        let start = self.pos;
        let run = self.collect_run();
        if self.at(self.pos) == Some('.') && self.at(self.pos + 1).is_some_and(is_letter) {
            self.read_dotted(run);
            return;
        }
        let suffix = self.read_suffix();
        let folded = fold_word(&run);
        let after_number = self.number_end.is_some_and(|end| end <= start && self.chars[end..start].iter().all(|c| c.is_whitespace()));
        let written: String = run.iter().filter(|c| !is_ignorable(**c)).collect();
        // After a number "5 sn." and "50 Hz." are units, not "sayın" and "hazreti", and the period is the sentence's.
        let is_unit = after_number && UNITS.iter().any(|(w, ..)| *w == written);
        if suffix.is_none() && !is_unit && self.at(self.pos) == Some('.') && self.period_abbreviation(&folded) {
            return;
        }
        if let Some(&(_, expansion, _, takes_suffix)) = UNITS.iter().find(|(w, _, needs_number, _)| *w == written && (after_number || !needs_number))
        {
            if suffix.is_none() || takes_suffix {
                self.push_expansion(expansion, suffix.as_deref());
            } else {
                self.push_spelled(&folded, suffix);
            }
            return;
        }
        self.push_lexical(&run, suffix);
    }

    /// Write an abbreviation with a period out, and take the period.
    fn period_abbreviation(&mut self, folded: &[char]) -> bool {
        let Some(&(_, expansion, kind)) = PERIOD_ABBREVIATIONS.iter().find(|(key, _, _)| chars_eq(folded, key)) else {
            return false;
        };
        let after = self.next_non_space(self.pos + 1);
        let applies = match kind {
            AbbrevKind::Title => after.is_some_and(|c| is_letter(c) && c.is_uppercase()),
            AbbrevKind::BeforeNumber => after.is_some_and(|c| c.is_ascii_digit()),
            AbbrevKind::MaySentenceEnd | AbbrevKind::Inline => true,
        };
        if !applies {
            return false;
        }
        self.pos += 1;
        self.push_expansion(expansion, None);
        let sentence_end = after.is_none_or(|c| is_letter(c) && c.is_uppercase());
        if kind == AbbrevKind::MaySentenceEnd && sentence_end {
            self.items.push(Item::Punct('.'));
        }
        true
    }

    /// Runs of letters apart by periods: M.Ö. (an abbreviation) or trt.exe (words, with "nokta" between).
    fn read_dotted(&mut self, first: Vec<char>) {
        let mut runs = vec![first];
        while self.at(self.pos) == Some('.') && self.at(self.pos + 1).is_some_and(is_letter) {
            self.pos += 1;
            runs.push(self.collect_run());
        }
        if runs.iter().all(|r| fold_word(r).len() == 1) {
            let trailing = self.at(self.pos) == Some('.');
            if trailing {
                self.pos += 1;
            }
            let letters: Vec<char> = runs.iter().flat_map(|r| fold_word(r)).collect();
            let suffix = self.read_suffix();
            match DOTTED_ABBREVIATIONS.iter().find(|(key, _)| chars_eq(&letters, key)) {
                Some(&(_, expansion)) => self.push_expansion(expansion, suffix.as_deref()),
                None => self.push_spelled(&letters, suffix),
            }
            if trailing && self.next_non_space(self.pos).is_none() {
                self.items.push(Item::Punct('.'));
            }
            return;
        }
        let last = runs.len() - 1;
        for (i, run) in runs.into_iter().enumerate() {
            if i > 0 {
                self.push_word("nokta");
            }
            let suffix = if i == last { self.read_suffix() } else { None };
            self.push_lexical(&run, suffix);
        }
    }

    /// A run of letters as a word, one letter or a spelled abbreviation.
    fn push_lexical(&mut self, run: &[char], suffix: Option<Vec<char>>) {
        let letters: Vec<char> = run.iter().copied().filter(|c| !is_ignorable(*c)).collect();
        let folded = fold_word(run);
        if folded.is_empty() {
            return;
        }
        let capitalized = letters.first().is_some_and(|c| c.is_uppercase());
        let all_upper = letters.iter().all(|c| c.is_uppercase());
        if folded.len() == 1 {
            self.push_letter(folded[0], suffix.as_deref());
            return;
        }
        let spelled = if all_upper {
            let word_like = if folded.len() == 2 { TWO_LETTER_WORDS.iter().any(|w| chars_eq(&folded, w)) } else { pronounceable(&folded) };
            !word_like
        } else {
            vowel_count(&folded) == 0
        };
        if spelled {
            self.push_spelled(&folded, suffix);
            return;
        }
        let stem_len = folded.len();
        let mode = if suffix.is_some() && capitalized { StressMode::Stem(stem_len) } else { StressMode::Auto };
        let mut chars = folded;
        if let Some(sfx) = suffix {
            chars.extend(sfx);
        }
        self.items.push(Item::Word(SpokenWord::new(chars, mode, capitalized)));
    }

    /// One letter: its name.
    fn push_letter(&mut self, c: char, suffix: Option<&[char]>) {
        let parts: Vec<&str> = letter_name(c).split(' ').collect();
        for (i, part) in parts.iter().enumerate() {
            let mut chars: Vec<char> = part.chars().collect();
            let stem_len = chars.len();
            let last = i + 1 == parts.len();
            if let Some(sfx) = suffix.filter(|_| last) {
                chars.extend_from_slice(sfx);
            }
            let mode = if last { StressMode::StemFinal(stem_len) } else { StressMode::Auto };
            self.items.push(Item::Word(SpokenWord::new(chars, mode, false)));
        }
    }

    /// A spelled abbreviation: the names of its letters as one word, the last with the stress and the others with a second one
    /// (te.be.me.ME).
    fn push_spelled(&mut self, letters: &[char], suffix: Option<Vec<char>>) {
        let mut chars: Vec<char> = Vec::new();
        let mut secondary = Vec::new();
        let mut vowels = 0usize;
        for &c in letters {
            let name: Vec<char> = letter_name(c).chars().filter(|ch| *ch != ' ').collect();
            let more = vowel_count(&name);
            if more == 0 {
                continue;
            }
            // The last vowel of the name before has a second stress.
            secondary.extend(vowels.checked_sub(1));
            vowels += more;
            chars.extend(name);
        }
        if chars.is_empty() {
            return;
        }
        let stem_len = chars.len();
        if let Some(sfx) = suffix {
            chars.extend(sfx);
        }
        let mut word = SpokenWord::new(chars, StressMode::StemFinal(stem_len), false);
        word.secondary = secondary;
        self.items.push(Item::Word(word));
    }
}

#[cfg(test)]
#[path = "normalize_tests.rs"]
mod tests;
