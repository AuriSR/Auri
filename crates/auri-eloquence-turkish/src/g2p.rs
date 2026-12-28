//! Letters to sounds: a Turkish word in small letters as the phonemes of the Turkish pack.
//!
//! - ğ after e and i is `j` everywhere (değil, eğer, iğne, çiğ). After another vowel it makes that one long; where the
//!   same vowel follows, the two are one long vowel and one syllable (ağaç is `'a:'C`; düğün, sığır), another vowel stays
//!   in a syllable of its own (soğuk is `s'o:'.uk`; ağır, öğe). At the beginning of a word or after a consonant (a slip of the
//!   pen) it is nothing. The stress is found by the vowels as written; [`Transcription::vowel_map`] tells their syllables.
//! - n is `G` before k and g (Ankara, renk).
//! - â, î and û are long. â and û make the k, g or l before them light: a `j` after the consonant (kâr, kâğıt, mahkûm),
//!   one piece with it when syllables are divided (dük.kjân). In "hâlâ" the hat tells length only.
//! - q, w and x are k, v and ks.
//! - A short e whose syllable ends in l, m, n or ŋ is open, `A` in the pack (gel, ben, elma, renk), but not where a
//!   vowel follows (selam), nor before r (her).

use crate::letters::{is_vowel, plain};

/// A phoneme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Seg {
    /// A vowel: its name in the pack, and whether it is long.
    Vowel { name: char, long: bool },
    /// A consonant by its name in the pack. A light one is two names (`kj`) and one piece in its syllable.
    Consonant(&'static str),
}

impl Seg {
    /// As it is written for the engine: a long vowel `'a:'`, the others by their names.
    pub(crate) fn write(&self, out: &mut String) {
        match *self {
            Seg::Vowel { name, long: true } => {
                out.push('\'');
                out.push(name);
                out.push_str(":'");
            }
            Seg::Vowel { name, long: false } => out.push(name),
            Seg::Consonant(name) => out.push_str(name),
        }
    }

    pub(crate) fn is_vowel(&self) -> bool {
        matches!(self, Seg::Vowel { .. })
    }
}

fn vowel_phoneme(c: char) -> Option<(char, bool)> {
    Some(match c {
        'a' => ('a', false),
        'e' => ('e', false),
        'ı' => ('M', false),
        'i' => ('i', false),
        'o' => ('o', false),
        'ö' => ('O', false),
        'u' => ('u', false),
        'ü' => ('y', false),
        'â' => ('a', true),
        'î' => ('i', true),
        'û' => ('u', true),
        _ => return None,
    })
}

fn consonant_phoneme(c: char) -> Option<&'static str> {
    Some(match c {
        'b' => "b",
        'c' => "J",
        'ç' => "C",
        'd' => "d",
        'f' => "f",
        'g' => "g",
        'h' => "h",
        'j' => "Z",
        'k' => "k",
        'l' => "l",
        'm' => "m",
        'n' => "n",
        'p' => "p",
        'r' => "r",
        's' => "s",
        'ş' => "S",
        't' => "t",
        'v' => "v",
        'y' => "j",
        'z' => "z",
        _ => return None,
    })
}

/// The light one: k, g and l before â and û.
fn palatalized(name: &str) -> Option<&'static str> {
    match name {
        "k" => Some("kj"),
        "g" => Some("gj"),
        "l" => Some("lj"),
        _ => None,
    }
}

/// q, w and x as k, v and ks.
fn expand_foreign(word: &[char]) -> Vec<char> {
    let mut out = Vec::with_capacity(word.len() + 2);
    for &c in word {
        match c {
            'q' => out.push('k'),
            'w' => out.push('v'),
            'x' => out.extend(['k', 's']),
            _ => out.push(c),
        }
    }
    out
}

/// The phonemes of a word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Transcription {
    pub segs: Vec<Seg>,
    /// For each vowel letter of the word, in order, which vowel (and so syllable) of the phonemes it is. Two that ğ made one
    /// have the same (ağaç: 0, 0).
    pub vowel_map: Vec<usize>,
}

/// The phonemes alone ([`transcribe`]).
#[cfg(test)]
pub(crate) fn segments(word: &[char], length_only_circumflex: bool) -> Vec<Seg> {
    transcribe(word, length_only_circumflex).segs
}

/// The phonemes of a word. `length_only_circumflex`: a hat leaves the consonant before it as it is ("hâlâ").
pub(crate) fn transcribe(word: &[char], length_only_circumflex: bool) -> Transcription {
    let letters = expand_foreign(word);
    let mut segs: Vec<Seg> = Vec::with_capacity(letters.len() + 1);
    let mut vowel_map = Vec::new();
    // The vowels among the phonemes.
    let mut vowels = 0usize;
    let mut i = 0;
    while let Some(&c) = letters.get(i) {
        let next = letters.get(i + 1).copied();
        i += 1;
        if let Some((name, long)) = vowel_phoneme(c) {
            if let (true, Some(Seg::Consonant(prev))) = (matches!(c, 'â' | 'û') && !length_only_circumflex, segs.last_mut()) {
                *prev = palatalized(prev).unwrap_or(prev);
            }
            segs.push(Seg::Vowel { name, long });
            vowel_map.push(vowels);
            vowels += 1;
            continue;
        }
        match c {
            'ğ' => {
                let prev_letter = i.checked_sub(2).and_then(|p| letters.get(p).copied());
                let Some(prev) = prev_letter.filter(|&p| is_vowel(p)) else {
                    continue;
                };
                if matches!(plain(prev), 'e' | 'i') {
                    segs.push(Seg::Consonant("j"));
                    continue;
                }
                if let Some(Seg::Vowel { long, .. }) = segs.last_mut() {
                    *long = true;
                }
                // The same vowel after it: the two are one long vowel, in one syllable.
                if next.is_some_and(|n| is_vowel(n) && plain(n) == plain(prev)) {
                    vowel_map.push(vowels.saturating_sub(1));
                    i += 1;
                }
            }
            'n' if matches!(next, Some('k' | 'g')) => segs.push(Seg::Consonant("G")),
            _ => {
                if let Some(name) = consonant_phoneme(c) {
                    segs.push(Seg::Consonant(name));
                }
            }
        }
    }
    open_e(&mut segs);
    Transcription { segs, vowel_map }
}

/// A short e whose syllable ends in l, m, n or ŋ is the open one.
fn open_e(segs: &mut [Seg]) {
    for i in 0..segs.len() {
        let closes = matches!(segs.get(i + 1), Some(Seg::Consonant("l" | "m" | "n" | "G"))) && !segs.get(i + 2).is_some_and(Seg::is_vowel);
        match &mut segs[i] {
            Seg::Vowel { name, long: false } if closes && *name == 'e' => *name = 'A',
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phon(word: &str) -> String {
        let chars: Vec<char> = word.chars().collect();
        let mut out = String::new();
        for s in segments(&chars, false) {
            s.write(&mut out);
        }
        out
    }

    #[test]
    fn plain_letters_map_to_module_names() {
        assert_eq!(phon("ışık"), "MSMk");
        assert_eq!(phon("cüce"), "JyJe");
        assert_eq!(phon("çöp"), "COp");
        assert_eq!(phon("jüri"), "Zyri");
        assert_eq!(phon("şey"), "Sej");
        assert_eq!(phon("büyük"), "byjyk");
    }

    fn map(word: &str) -> Vec<usize> {
        let chars: Vec<char> = word.chars().collect();
        transcribe(&chars, false).vowel_map
    }

    #[test]
    fn soft_g_lengthens_before_consonant_and_at_end() {
        assert_eq!(phon("dağ"), "d'a:'");
        assert_eq!(phon("doğru"), "d'o:'ru");
        assert_eq!(phon("öğretmen"), "'O:'retmAn");
        assert_eq!(phon("yağmur"), "j'a:'mur");
        assert_eq!(phon("ığdır"), "'M:'dMr");
    }

    #[test]
    fn soft_g_after_e_and_i_is_j_everywhere() {
        assert_eq!(phon("değil"), "dejil");
        assert_eq!(phon("eğer"), "ejer");
        assert_eq!(phon("eğri"), "ejri");
        assert_eq!(phon("iğne"), "ijne");
        assert_eq!(phon("değmek"), "dejmek");
        assert_eq!(phon("diğer"), "dijer");
        assert_eq!(phon("çiğ"), "Cij");
    }

    #[test]
    fn soft_g_between_same_vowels_makes_one_long_vowel() {
        assert_eq!(phon("ağaç"), "'a:'C");
        assert_eq!(phon("yağacak"), "j'a:'Jak");
        assert_eq!(phon("sağanak"), "s'a:'nak");
        assert_eq!(phon("düğün"), "d'y:'n");
        assert_eq!(phon("sığır"), "s'M:'r");
        assert_eq!(phon("uğur"), "'u:'r");
        assert_eq!(map("ağaç"), [0, 0]);
        assert_eq!(map("yağacak"), [0, 0, 1]);
        assert_eq!(map("düğünde"), [0, 0, 1]);
    }

    #[test]
    fn soft_g_between_different_vowels_lengthens_the_first() {
        assert_eq!(phon("soğuk"), "s'o:'uk");
        assert_eq!(phon("ağır"), "'a:'Mr");
        assert_eq!(phon("dağı"), "d'a:'M");
        assert_eq!(phon("öğe"), "'O:'e");
        assert_eq!(phon("doğa"), "d'o:'a");
        assert_eq!(phon("kâğıt"), "kj'a:'Mt");
        assert_eq!(map("soğuk"), [0, 1]);
    }

    #[test]
    fn soft_g_without_vowel_before_is_dropped() {
        assert_eq!(phon("ğa"), "a");
        assert_eq!(phon("ağğa"), "'a:'a");
    }

    #[test]
    fn n_before_k_and_g_is_velar() {
        assert_eq!(phon("ankara"), "aGkara");
        assert_eq!(phon("renk"), "rAGk");
        assert_eq!(phon("ingiltere"), "iGgiltere");
        assert_eq!(phon("anne"), "anne");
    }

    #[test]
    fn circumflex_vowels_are_long_and_soften_k_g_l() {
        assert_eq!(phon("kâr"), "kj'a:'r");
        assert_eq!(phon("kâğıt"), "kj'a:'Mt");
        assert_eq!(phon("lâzım"), "lj'a:'zMm");
        assert_eq!(phon("gâvur"), "gj'a:'vur");
        assert_eq!(phon("mahkûm"), "mahkj'u:'m");
        assert_eq!(phon("millî"), "mill'i:'");
        assert_eq!(phon("hâl"), "h'a:'l");
    }

    #[test]
    fn length_only_circumflex_does_not_soften() {
        let chars: Vec<char> = "hâlâ".chars().collect();
        let mut out = String::new();
        for s in segments(&chars, true) {
            s.write(&mut out);
        }
        assert_eq!(out, "h'a:'l'a:'");
    }

    #[test]
    fn e_before_a_closing_l_m_n_is_open() {
        assert_eq!(phon("gel"), "gAl");
        assert_eq!(phon("geldi"), "gAldi");
        assert_eq!(phon("ben"), "bAn");
        assert_eq!(phon("kendi"), "kAndi");
        assert_eq!(phon("elma"), "Alma");
        assert_eq!(phon("temmuz"), "tAmmuz");
        assert_eq!(phon("renk"), "rAGk");
    }

    #[test]
    fn e_stays_when_the_consonant_opens_the_next_syllable_or_is_r() {
        assert_eq!(phon("selam"), "selam");
        assert_eq!(phon("yemek"), "jemek");
        assert_eq!(phon("deniz"), "deniz");
        assert_eq!(phon("her"), "her");
        assert_eq!(phon("ders"), "ders");
        assert_eq!(phon("mehmet"), "mehmet");
        // No long e; î, â and û stay.
        assert_eq!(phon("millî"), "mill'i:'");
    }

    #[test]
    fn foreign_letters() {
        assert_eq!(phon("quiz"), "kuiz");
        assert_eq!(phon("web"), "veb");
        assert_eq!(phon("taksi"), phon("taxi"));
    }

    #[test]
    fn every_written_vowel_maps_to_a_syllable() {
        for w in ["ağaç", "değil", "dağ", "kâğıt", "öğretmen", "saat", "taxi", "yağacak", "ağağa", "ğ"] {
            let chars: Vec<char> = w.chars().collect();
            let t = transcribe(&chars, false);
            let n = t.segs.iter().filter(|s| s.is_vowel()).count();
            assert_eq!(t.vowel_map.len(), crate::letters::vowel_count(&chars), "{w}");
            assert!(t.vowel_map.iter().all(|&k| k < n), "{w}");
            assert!(t.vowel_map.windows(2).all(|p| p[0] <= p[1]), "{w}");
        }
        assert_eq!(map("saat"), [0, 1]);
        assert_eq!(map("değil"), [0, 1]);
    }
}
