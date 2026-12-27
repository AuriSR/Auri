//! The stress: which syllable of a word has it. In this order:
//!
//! 1. The question particle (mi and its forms), "ki", "de" and "da" written apart, "ve" and "ile" have none; nor has the
//!    article "bir" ([`crate::to_eci`]).
//! 2. The words of [`crate::lexicon`]; with endings the stress stays in the stem.
//! 3. Endings that put the stress before them; of several the one farthest left (Özçelik 2014):
//!    - the negative -mA (GEL.me.di, an.LA.ma.dım), known by what comes after it, so that "yemek" or "kalem" is none;
//!    - -(I)yor (ge.Lİ.yor);
//!    - what follows a tense ([`tense_copula`]): ge.LİR.se, ge.le.CE.ğim, gel.DİY.se;
//!    - -(y)lA for "with" ([`instrumental`]): a.ra.BAY.la, ki.tap.LAR.la;
//!    - -(y)ken (ev.DEY.ken), -leyin (sa.BAH.le.yin), -mIştIr (gel.MİŞ.tir), -AcAktIr (ge.le.CEK.tir).
//! 4. Otherwise the last syllable.
//!
//! -DI and -sA right after the stem of a verb do not put it before them (gel.Dİ, gel.SE; Kabak and Vogel 2001).
//!
//! A name with an ending after an apostrophe keeps its stress in the stem (Ankara'da, Ahmet'e is ah.MET.e); a spelled
//! abbreviation has it on the last letter (TBMM'de is te.be.me.ME.de).

use crate::letters::{harmonic_high, harmonic_low, is_vowel, last_vowel, vowel_count};
use crate::lexicon::{self, Stress};
use crate::suffix::is_one_of;

/// How the stress is found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StressMode {
    /// A word as most are: the dictionary, the rules, or the last syllable.
    Auto,
    /// A name with an ending after an apostrophe: in its first letters, this many; the endings have none.
    Stem(usize),
    /// The names of letters: on the last syllable of the first letters, this many.
    StemFinal(usize),
}

/// The syllable with the stress, from 0. `None`: the word has none.
pub(crate) fn stressed_syllable(word: &[char], mode: StressMode, capitalized: bool) -> Option<usize> {
    match mode {
        StressMode::Auto => auto(word, capitalized),
        StressMode::Stem(n) => {
            let stem = &word[..n.min(word.len())];
            if vowel_count(stem) == 0 {
                return last_syllable(word);
            }
            match lexicon::lookup(stem, capitalized) {
                Some(Stress::Fixed(k)) => Some(k),
                Some(Stress::Regular) | None => last_syllable(stem),
            }
        }
        StressMode::StemFinal(n) => {
            let stem = &word[..n.min(word.len())];
            last_syllable(stem).or_else(|| last_syllable(word))
        }
    }
}

fn auto(word: &[char], capitalized: bool) -> Option<usize> {
    if is_unstressed_word(word) {
        return None;
    }
    match lexicon::lookup(word, capitalized) {
        Some(Stress::Fixed(k)) => return Some(k),
        Some(Stress::Regular) => return last_syllable(word),
        None => {}
    }
    // Of the endings that put it before them, the one farthest left.
    [negative(word), progressive(word), tense_copula(word), instrumental(word), unstressed_suffix(word)]
        .into_iter()
        .flatten()
        .min()
        .or_else(|| last_syllable(word))
}

fn last_syllable(word: &[char]) -> Option<usize> {
    vowel_count(word).checked_sub(1)
}

/// Which syllable the vowel at `p` is in: the vowels before it.
fn syllable_at(word: &[char], p: usize) -> usize {
    vowel_count(&word[..p])
}

/// Where `pattern` ends that begins at `p`, if it is there. `A` is a or e, `I` one of ı, i, u, ü.
fn match_at(word: &[char], p: usize, pattern: &str) -> Option<usize> {
    let mut i = p;
    for t in pattern.chars() {
        let c = *word.get(i)?;
        let ok = match t {
            'A' => matches!(c, 'a' | 'e'),
            'I' => matches!(c, 'ı' | 'i' | 'u' | 'ü'),
            other => c == other,
        };
        if !ok {
            return None;
        }
        i += 1;
    }
    Some(i)
}

/// What may come after a pattern.
#[derive(Clone, Copy)]
enum Tail {
    Any,
    /// Nothing: it ends the word.
    End,
    /// Nothing, or an ending with a consonant (gelmez, gelmezse; not "ramazan").
    EndOrConsonant,
    /// Nothing, or -lAr (gelmesin, gelmesinler; not "gelmesine").
    EndOrPlural,
}

/// How the negative goes on, and what may come after that.
const NEGATIVE: &[(&str, Tail)] = &[
    ("mAdI", Tail::Any),
    ("mAz", Tail::EndOrConsonant),
    ("mAyAcA", Tail::Any),
    ("mAmIş", Tail::Any),
    ("mAmA", Tail::Any),
    ("mAdAn", Tail::End),
    ("mAsA", Tail::Any),
    ("mAyAn", Tail::Any),
    ("mAyIn", Tail::Any),
    ("mAyIz", Tail::Any),
    ("mAyIp", Tail::Any),
    ("mAm", Tail::End),
    ("mAsIn", Tail::EndOrPlural),
    ("mIyor", Tail::Any),
];

fn tail_ok(word: &[char], end: usize, tail: Tail) -> bool {
    let rest = &word[end..];
    match tail {
        Tail::Any => true,
        Tail::End => rest.is_empty(),
        Tail::EndOrConsonant => rest.first().is_none_or(|&c| !is_vowel(c)),
        Tail::EndOrPlural => rest.is_empty() || matches!(rest, ['l', 'a' | 'e', 'r']),
    }
}

/// The negative -mA: the syllable before it. There has to be a vowel before.
fn negative(word: &[char]) -> Option<usize> {
    // The vowels of `word[..p]`.
    let mut vowels_before = 0;
    for p in 0..word.len() {
        if word[p] == 'm' && vowels_before > 0 {
            for &(pattern, tail) in NEGATIVE {
                if match_at(word, p, pattern).is_some_and(|end| tail_ok(word, end, tail)) {
                    return Some(vowels_before - 1);
                }
            }
        }
        if is_vowel(word[p]) {
            vowels_before += 1;
        }
    }
    None
}

/// -(I)yor: the high vowel before "yor".
fn progressive(word: &[char]) -> Option<usize> {
    (1..word.len()).find_map(|p| {
        let before = word[p - 1];
        (match_at(word, p, "yor").is_some() && matches!(before, 'ı' | 'i' | 'u' | 'ü')).then(|| syllable_at(word, p - 1))
    })
}

/// The thirteen roots of one syllable that take -Ir in the aorist (gelir, alır, bilir ...). The others take -Ar; with -Ir they
/// are a causative stem (bitir, geçir).
const IR_AORIST_ROOTS: &[&str] = &["al", "bil", "bul", "dur", "gel", "gör", "kal", "ol", "öl", "san", "var", "ver", "vur"];

/// The persons after the aorist.
const PERSON: &[&str] = &["Im", "sIn", "Iz", "sInIz"];
/// The past copula, with its persons.
const PAST_COPULA: &[&str] = &["DI", "DIm", "DIn", "DIk", "DInIz", "DIlAr"];
/// The evidential copula, with its persons.
const EVIDENTIAL_COPULA: &[&str] = &["mIş", "mIşIm", "mIşsIn", "mIşIz", "mIşsInIz", "mIşlAr"];
/// The conditional copula, with its persons.
const CONDITIONAL_COPULA: &[&str] = &["sA", "sAm", "sAn", "sAk", "sAnIz", "sAlAr"];
/// The letters of the longest of these ("mişsiniz").
const MAX_TENSE_TAIL: usize = 8;

/// What a tense or a copula is, by which endings after it put the stress before them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tense {
    /// An aorist for certain: one of [`IR_AORIST_ROOTS`] and -Ir, -(y)Abilir, "eder" and what is made with et- (kaydeder).
    AoristSure,
    /// An aorist by its form: a low vowel and r, with two vowels at least (yapar, ister). It may be a noun (karar, haber), so -Im,
    /// which could be "my", does not count.
    AoristWide,
    /// An aorist by its form: a high vowel and r, with two vowels at least (konuşur). Nor does -sIn count, which could be the
    /// imperative of a causative (getirsin).
    AoristNarrow,
    /// The future before a consonant (geleceksin).
    FutureK,
    /// The future before a vowel (geleceğim).
    FutureG,
    /// -mIş (gelmişim, gelmişti).
    Evidential,
    /// y after a vowel, with two vowels at least: -(y)sA (geldiyse, evdeyse).
    CopulaY,
    /// A tense and -lAr (gelirler): only a copula after it (gelirlerse).
    Plural,
}

impl Tense {
    /// The endings after it that put the stress before them.
    fn tails(self) -> &'static [&'static [&'static str]] {
        match self {
            Tense::AoristSure => &[PERSON, PAST_COPULA, EVIDENTIAL_COPULA, CONDITIONAL_COPULA],
            Tense::AoristWide => &[&["sIn", "Iz", "sInIz"], CONDITIONAL_COPULA],
            Tense::AoristNarrow => &[&["Iz", "sInIz"], CONDITIONAL_COPULA],
            Tense::FutureK => &[&["sIn", "sInIz"], PAST_COPULA, EVIDENTIAL_COPULA, CONDITIONAL_COPULA],
            Tense::FutureG => &[&["Im", "Iz"]],
            Tense::Evidential => &[PERSON, PAST_COPULA, CONDITIONAL_COPULA],
            Tense::CopulaY => &[CONDITIONAL_COPULA],
            Tense::Plural => &[PAST_COPULA, EVIDENTIAL_COPULA, CONDITIONAL_COPULA],
        }
    }
}

/// Whether `stem` is an aorist for certain.
fn is_sure_aorist(stem: &[char]) -> bool {
    let n = stem.len();
    let root_ir = IR_AORIST_ROOTS.iter().any(|root| {
        let k = root.chars().count();
        n == k + 2
            && root.chars().eq(stem[..k].iter().copied())
            && last_vowel(&stem[..k]).is_some_and(|v| stem[k] == harmonic_high(v))
            && stem[k + 1] == 'r'
    });
    // -(y)Abilir: an a or e that goes with the vowel before it, and "bilir".
    let abilir = n > 6 && stem[n - 5..] == ['b', 'i', 'l', 'i', 'r'] && last_vowel(&stem[..n - 6]).is_some_and(|v| stem[n - 6] == harmonic_low(v));
    // "eder" by itself, or after two letters or more of which the last is a consonant (kaydeder; not "keder").
    let eder = stem.ends_with(&['e', 'd', 'e', 'r']) && (n == 4 || (n >= 6 && !is_vowel(stem[n - 5])));
    root_ir || abilir || eder
}

/// Which tense `stem` ends in, or a vowel and y.
fn direct_tense(stem: &[char]) -> Option<Tense> {
    let n = stem.len();
    let last = *stem.last()?;
    match last {
        'r' => {
            let v = stem[..n - 1].last().copied().filter(|&c| is_vowel(c))?;
            if is_sure_aorist(stem) {
                Some(Tense::AoristSure)
            } else if vowel_count(stem) < 2 {
                None
            } else if matches!(v, 'a' | 'e') {
                Some(Tense::AoristWide)
            } else {
                Some(Tense::AoristNarrow)
            }
        }
        'k' | 'ğ' => {
            let body = stem.get(n.checked_sub(4)?..)?;
            let a = harmonic_low(last_vowel(&stem[..n - 4])?);
            (body == [a, 'c', a, last]).then_some(if last == 'k' { Tense::FutureK } else { Tense::FutureG })
        }
        'ş' => {
            let body = stem.get(n.checked_sub(3)?..)?;
            let i = harmonic_high(last_vowel(&stem[..n - 3])?);
            (body == ['m', i, 'ş']).then_some(Tense::Evidential)
        }
        'y' => {
            let v = stem[..n - 1].last().copied()?;
            (is_vowel(v) && vowel_count(stem) >= 2).then_some(Tense::CopulaY)
        }
        _ => None,
    }
}

/// Whether `stem` ends in a tense and -lAr (gelirler, gelmişler).
fn plural_tense(stem: &[char]) -> Option<Tense> {
    let n = stem.len();
    let inner = &stem[..n.checked_sub(3)?];
    let a = harmonic_low(last_vowel(inner)?);
    if stem[n - 3..] != ['l', a, 'r'] {
        return None;
    }
    matches!(direct_tense(inner)?, Tense::AoristSure | Tense::AoristWide | Tense::AoristNarrow | Tense::FutureK | Tense::Evidential)
        .then_some(Tense::Plural)
}

/// Copula and person after a tense put the stress on the syllable before them (ge.LİR.se, ge.le.CE.ğim, gel.MİŞ.ti; Kabak
/// and Vogel 2001). They end the word; the tense that ends farthest left counts.
fn tense_copula(word: &[char]) -> Option<usize> {
    let n = word.len();
    for p in n.saturating_sub(MAX_TENSE_TAIL).max(1)..n {
        let (stem, rest) = word.split_at(p);
        let Some(prev_vowel) = last_vowel(stem) else {
            continue;
        };
        let prev_char = stem[p - 1];
        let matched = [direct_tense(stem), plural_tense(stem)]
            .into_iter()
            .flatten()
            .any(|tense| tense.tails().iter().any(|tails| is_one_of(rest, prev_vowel, prev_char, tails)));
        if matched {
            return last_syllable(stem);
        }
    }
    None
}

/// Pronouns before -lA for "with" (benimle, onunla).
const INSTRUMENTAL_PRONOUNS: &[&str] = &["benim", "senin", "onun", "bunun", "şunun", "bizim", "sizin", "kimin"];

/// -(y)lA for "with" puts the stress before it, where it cannot be another ending:
/// - -ylA after a vowel, with two vowels before it at least (a.ra.BAY.la; not "söyle");
/// - after a plural (ki.tap.LAR.la) and after -lIk (ö.zel.LİK.le);
/// - with pronouns (be.NİM.le).
///
/// After a consonant it looks like the imperative of a verb in -lA (ekle, başla): of those only "sesle", "elle" and "hızla" are
/// in the dictionary.
fn instrumental(word: &[char]) -> Option<usize> {
    let n = word.len();
    let stem = &word[..n.checked_sub(2)?];
    let prev_vowel = last_vowel(stem)?;
    if word[n - 2..] != ['l', harmonic_low(prev_vowel)] {
        return None;
    }
    let m = stem.len();
    let after_vowel_y = m >= 2 && stem[m - 1] == 'y' && is_vowel(stem[m - 2]) && vowel_count(stem) >= 2;
    let ends_with =
        |middle: fn(char) -> char, last: char| m > 3 && last_vowel(&stem[..m - 3]).is_some_and(|v| stem[m - 3..] == ['l', middle(v), last]);
    let plural = ends_with(harmonic_low, 'r');
    let lik = ends_with(harmonic_high, 'k');
    let pronoun = INSTRUMENTAL_PRONOUNS.iter().any(|p| p.chars().eq(stem.iter().copied()));
    if after_vowel_y || plural || lik || pronoun {
        last_syllable(stem)
    } else {
        None
    }
}

/// Endings without stress: the syllable before them.
fn unstressed_suffix(word: &[char]) -> Option<usize> {
    let n = word.len();
    // -(y)ken after a consonant (gelirken, evdeyken; not "seken").
    if n > 3 && match_at(word, n - 3, "ken").is_some() && !is_vowel(word[n - 4]) {
        if let Some(k) = last_syllable(&word[..n - 3]) {
            return Some(k);
        }
    }
    if n > 5 && match_at(word, n - 5, "leyin").is_some() {
        if let Some(k) = last_syllable(&word[..n - 5]) {
            return Some(k);
        }
    }
    if n > 6 && match_at(word, n - 6, "mIştIr").is_some() && vowel_count(&word[..n - 6]) > 0 {
        return Some(syllable_at(word, n - 5));
    }
    if n > 7 && match_at(word, n - 7, "AcAktIr").is_some() && vowel_count(&word[..n - 7]) > 0 {
        return Some(syllable_at(word, n - 5));
    }
    None
}

/// Words without stress: the question particle, "ki", "de", "da", "ve" and "ile".
pub(crate) fn is_unstressed_word(word: &[char]) -> bool {
    matches!(word, ['k', 'i'] | ['d', 'a'] | ['d', 'e'] | ['v', 'e'] | ['i', 'l', 'e']) || is_question_particle(word)
}

/// The question particle with its forms (misin, mıyım, müydü ...), but not "müdür" (a director).
pub(crate) fn is_question_particle(word: &[char]) -> bool {
    const ENDINGS: &[&str] = &["", "sIn", "yIm", "yIz", "sInIz", "ydI", "ydIm", "ydIn", "ydIk", "ydInIz", "ymIş", "dIr"];
    let [m, v, rest @ ..] = word else {
        return false;
    };
    if *m != 'm' || !matches!(v, 'ı' | 'i' | 'u' | 'ü') {
        return false;
    }
    if word == ['m', 'ü', 'd', 'ü', 'r'] {
        return false;
    }
    // Here the vowels go with the first one of the ending, not each with the one before it.
    ENDINGS.iter().any(|e| {
        e.chars()
            .map(|c| match c {
                'I' => harmonic_high(*v),
                'A' => harmonic_low(*v),
                other => other,
            })
            .eq(rest.iter().copied())
    })
}

#[cfg(test)]
#[path = "stress_tests.rs"]
mod tests;
