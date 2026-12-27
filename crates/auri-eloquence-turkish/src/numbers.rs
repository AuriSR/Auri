//! Numbers as Turkish reads them: whole ones, with a decimal comma, with periods between thousands, times, dates,
//! ordinals, and digits that begin with 0.
//!
//! Digits that begin with 0 (a telephone number, a code) are read so: each 0 at the beginning by itself; three digits or
//! fewer after that as one number (0532 is sıfır beş yüz otuz iki), more in groups of three with the last four in twos,
//! apart by a comma. So are those of more than fifteen digits.

use std::borrow::Cow;

use crate::letters::{harmonic_high, is_vowel, last_vowel};

/// A piece of a number that is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Spoken {
    /// A word.
    Word(Cow<'static, str>),
    /// The name of a month: looked up as with a capital.
    Proper(&'static str),
    /// A pause between groups.
    Pause,
}

const ONES: [&str; 10] = ["", "bir", "iki", "üç", "dört", "beş", "altı", "yedi", "sekiz", "dokuz"];
const TENS: [&str; 10] = ["", "on", "yirmi", "otuz", "kırk", "elli", "altmış", "yetmiş", "seksen", "doksan"];
const SCALES: [&str; 5] = ["", "bin", "milyon", "milyar", "trilyon"];
const MONTHS: [&str; 12] = ["ocak", "şubat", "mart", "nisan", "mayıs", "haziran", "temmuz", "ağustos", "eylül", "ekim", "kasım", "aralık"];

/// The most digits read as one number.
const MAX_DIGITS: usize = 15;

fn below_thousand(n: u64, out: &mut Vec<&'static str>) {
    let (h, t, o) = ((n / 100) as usize, ((n / 10) % 10) as usize, (n % 10) as usize);
    if h > 1 {
        out.push(ONES[h]);
    }
    if h > 0 {
        out.push("yüz");
    }
    if t > 0 {
        out.push(TENS[t]);
    }
    if o > 0 {
        out.push(ONES[o]);
    }
}

/// The words of a whole number below 10^15 ("bin", not "bir bin").
pub(crate) fn integer(n: u64) -> Vec<&'static str> {
    if n == 0 {
        return vec!["sıfır"];
    }
    let mut groups = Vec::new();
    let mut rest = n;
    while rest > 0 {
        groups.push(rest % 1000);
        rest /= 1000;
    }
    let mut out = Vec::new();
    for (scale, &g) in groups.iter().enumerate().rev() {
        if g == 0 {
            continue;
        }
        if !(scale == 1 && g == 1) {
            below_thousand(g, &mut out);
        }
        if let Some(word) = SCALES.get(scale).filter(|w| !w.is_empty()) {
            out.push(word);
        }
    }
    out
}

/// Digits: one number where they do not begin with 0 and are not too many, or else in groups (see above).
pub(crate) fn digits(s: &str) -> Vec<Spoken> {
    let zeros = s.chars().take_while(|&c| c == '0').count();
    if (zeros == 0 || s.len() == 1) && s.len() <= MAX_DIGITS {
        return words(integer(s.parse().unwrap_or(0)));
    }
    let mut out: Vec<Spoken> = Vec::new();
    let leading = zeros;
    for _ in 0..leading {
        out.push(Spoken::Word("sıfır".into()));
    }
    let rest = &s[leading..];
    if rest.is_empty() {
        return out;
    }
    if rest.len() <= 3 {
        out.extend(words(integer(rest.parse().unwrap_or(0))));
        return out;
    }
    for (i, group) in split_groups(rest).into_iter().enumerate() {
        if i > 0 {
            out.push(Spoken::Pause);
        }
        out.extend(digits(group));
    }
    out
}

/// Groups of three from the left, the last four digits in twos.
fn split_groups(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = s;
    while rest.len() > 4 {
        let (head, tail) = rest.split_at(3);
        out.push(head);
        rest = tail;
    }
    if rest.len() == 4 {
        let (a, b) = rest.split_at(2);
        out.push(a);
        out.push(b);
    } else if !rest.is_empty() {
        out.push(rest);
    }
    out
}

fn words(list: Vec<&'static str>) -> Vec<Spoken> {
    list.into_iter().map(|word| Spoken::Word(Cow::Borrowed(word))).collect()
}

/// The ordinal of the word of a number (üç, üçüncü).
pub(crate) fn ordinal(word: &str) -> String {
    let chars: Vec<char> = word.chars().collect();
    let Some(v) = last_vowel(&chars) else {
        return word.to_string();
    };
    let i = harmonic_high(v);
    let mut out = voiced_before_vowel(word);
    if chars.last().is_some_and(|&c| is_vowel(c)) {
        out.push('n');
        out.push('c');
        out.push(i);
    } else {
        out.push(i);
        out.push('n');
        out.push('c');
        out.push(i);
    }
    out
}

/// Before an ending with a vowel only "dört" softens (dördü).
fn voiced_before_vowel(word: &str) -> String {
    if word == "dört" {
        "dörd".to_string()
    } else {
        word.to_string()
    }
}

/// The ending after an apostrophe put to the word of a number (3'te is üçte, 4'ü dördü).
pub(crate) fn attach_suffix(word: &str, suffix: &str) -> String {
    let mut out = if suffix.chars().next().is_some_and(is_vowel) { voiced_before_vowel(word) } else { word.to_string() };
    out.push_str(suffix);
    out
}

/// The value of a group, of fifteen digits at most.
fn value(group: &str) -> Option<u64> {
    if group.is_empty() || group.len() > MAX_DIGITS {
        return None;
    }
    group.parse().ok()
}

/// Whether it is a time: HH:MM or HH:MM:SS, the hour of one digit or two.
fn is_time(groups: &[&str]) -> bool {
    let Some((h, rest)) = groups.split_first() else {
        return false;
    };
    (1..=2).contains(&h.len())
        && value(h).is_some_and(|v| v <= 24)
        && !rest.is_empty()
        && rest.len() <= 2
        && rest.iter().all(|m| m.len() == 2 && value(m).is_some_and(|v| v <= 59))
}

/// A time: on dört otuz, on dört sıfır beş, on dört sıfır sıfır.
fn time(groups: &[&str]) -> Vec<Spoken> {
    let mut out = Vec::new();
    for (i, g) in groups.iter().enumerate() {
        if i == 0 {
            out.extend(words(integer(value(g).unwrap_or(0))));
        } else {
            out.extend(digits(g));
        }
    }
    out
}

/// A date, day.month.year.
fn date(groups: &[&str]) -> Option<Vec<Spoken>> {
    let [d, m, y] = groups else {
        return None;
    };
    if !(1..=2).contains(&d.len()) || !(1..=2).contains(&m.len()) || y.len() != 4 {
        return None;
    }
    let (day, month) = (value(d)?, value(m)?);
    if !(1..=31).contains(&day) || !(1..=12).contains(&month) {
        return None;
    }
    let mut out = words(integer(day));
    let name = MONTHS.get(usize::try_from(month).ok()? - 1)?;
    out.push(Spoken::Proper(name));
    out.extend(digits(y));
    Some(out)
}

/// A whole number with periods between its thousands (1.250.000).
fn thousands(groups: &[&str], seps: &[char]) -> Option<String> {
    let (first, rest) = groups.split_first()?;
    if rest.is_empty()
        || !seps.iter().all(|&s| s == '.')
        || !(1..=3).contains(&first.len())
        || first.starts_with('0')
        || !rest.iter().all(|g| g.len() == 3)
    {
        return None;
    }
    Some(groups.concat())
}

/// What is after the decimal comma: each 0 at its beginning, then one number.
fn fraction(s: &str) -> Vec<Spoken> {
    let zeros = s.chars().take_while(|&c| c == '0').count();
    let mut out: Vec<Spoken> = (0..zeros).map(|_| Spoken::Word("sıfır".into())).collect();
    let rest = &s[zeros..];
    if !rest.is_empty() {
        out.extend(digits(rest));
    }
    out
}

/// A number with separators, read.
pub(crate) struct Reading {
    pub parts: Vec<Spoken>,
    /// Whether it can be an ordinal: whole numbers only.
    pub integer: bool,
}

/// Groups of digits and what is between them (`.`, `,`, `:`, `/`).
pub(crate) fn read(groups: &[&str], seps: &[char]) -> Reading {
    let plain = |parts| Reading { parts, integer: false };
    let Some(first) = groups.first() else {
        return plain(Vec::new());
    };
    if seps.is_empty() {
        return Reading { parts: digits(first), integer: true };
    }
    if seps.iter().all(|&s| s == ':') && is_time(groups) {
        return plain(time(groups));
    }
    if seps.len() == 2 && seps[0] == seps[1] && matches!(seps[0], '.' | '/') {
        if let Some(parts) = date(groups) {
            return plain(parts);
        }
    }
    // The whole part, and a decimal comma where there is one.
    let (int_groups, int_seps, frac) = match seps.last() {
        Some(',') if !seps[..seps.len() - 1].contains(&',') => (&groups[..groups.len() - 1], &seps[..seps.len() - 1], groups.last().copied()),
        _ => (groups, seps, None),
    };
    let int_digits = if int_seps.is_empty() { int_groups.first().map(|g| (*g).to_string()) } else { thousands(int_groups, int_seps) };
    if let Some(int_digits) = int_digits {
        let mut parts = digits(&int_digits);
        let is_integer = frac.is_none();
        if let Some(f) = frac {
            parts.push(Spoken::Word("virgül".into()));
            parts.extend(fraction(f));
        }
        return Reading { parts, integer: is_integer };
    }
    if seps == ['.'] && is_time(groups) {
        return plain(time(groups));
    }
    // Other separators: "nokta" for a period, "bölü" for a slash, a pause for a comma, nothing for a colon.
    let mut parts = Vec::new();
    for (i, g) in groups.iter().enumerate() {
        if i > 0 {
            match seps.get(i - 1) {
                Some('.') => parts.push(Spoken::Word("nokta".into())),
                Some('/') => parts.push(Spoken::Word("bölü".into())),
                Some(',') => parts.push(Spoken::Pause),
                _ => {}
            }
        }
        parts.extend(digits(g));
    }
    plain(parts)
}

#[cfg(test)]
#[path = "numbers_tests.rs"]
mod tests;
