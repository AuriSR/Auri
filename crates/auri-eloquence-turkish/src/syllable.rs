//! Syllables as Turkish divides them.
//!
//! Each has one vowel. Of the consonants between two vowels only the last goes to the next syllable (ka.pı, kap.lan,
//! Türk.çe); with none, the vowels are two syllables (sa.at). All consonants at the beginning of a word are in the first
//! syllable (tren), those at its end in the last.

use std::ops::Range;

use crate::g2p::Seg;

/// The syllables of the phonemes, as ranges; none without a vowel.
pub(crate) fn split(segs: &[Seg]) -> Vec<Range<usize>> {
    let vowels: Vec<usize> = segs.iter().enumerate().filter(|(_, s)| s.is_vowel()).map(|(i, _)| i).collect();
    if vowels.is_empty() {
        return Vec::new();
    }
    let mut ranges = Vec::with_capacity(vowels.len());
    let mut start = 0;
    for pair in vowels.windows(2) {
        let (v1, v2) = (pair[0], pair[1]);
        let consonants = v2 - v1 - 1;
        let boundary = if consonants == 0 { v2 } else { v2 - 1 };
        ranges.push(start..boundary);
        start = boundary;
    }
    ranges.push(start..segs.len());
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::g2p::segments;

    fn hyphenate(word: &str) -> String {
        let chars: Vec<char> = word.chars().collect();
        let segs = segments(&chars, false);
        split(&segs)
            .into_iter()
            .map(|r| {
                let mut s = String::new();
                for seg in &segs[r] {
                    seg.write(&mut s);
                }
                s
            })
            .collect::<Vec<_>>()
            .join(".")
    }

    #[test]
    fn single_consonant_goes_to_next_syllable() {
        assert_eq!(hyphenate("kapı"), "ka.pM");
        assert_eq!(hyphenate("merhaba"), "mer.ha.ba");
    }

    #[test]
    fn two_consonants_split() {
        assert_eq!(hyphenate("anne"), "an.ne");
        assert_eq!(hyphenate("dikkat"), "dik.kat");
        assert_eq!(hyphenate("allah"), "al.lah");
        assert_eq!(hyphenate("problem"), "prob.lAm");
    }

    #[test]
    fn three_consonants_keep_two_in_first_syllable() {
        assert_eq!(hyphenate("türkçe"), "tyrk.Ce");
        assert_eq!(hyphenate("korkmak"), "kork.mak");
    }

    #[test]
    fn word_initial_clusters_stay() {
        assert_eq!(hyphenate("tren"), "trAn");
        assert_eq!(hyphenate("spor"), "spor");
        assert_eq!(hyphenate("plan"), "plan");
        assert_eq!(hyphenate("kral"), "kral");
    }

    #[test]
    fn adjacent_vowels_are_separate_syllables() {
        assert_eq!(hyphenate("saat"), "sa.at");
        assert_eq!(hyphenate("soğuk"), "s'o:'.uk");
        assert_eq!(hyphenate("şiir"), "Si.ir");
        // Two vowels ğ made one are one syllable.
        assert_eq!(hyphenate("ağaç"), "'a:'C");
        assert_eq!(hyphenate("yağacak"), "j'a:'.Jak");
    }

    #[test]
    fn palatalized_consonant_stays_together() {
        assert_eq!(hyphenate("dükkân"), "dyk.kj'a:'n");
        assert_eq!(hyphenate("kâğıt"), "kj'a:'.Mt");
    }

    #[test]
    fn no_vowel_no_syllable() {
        let segs = segments(&['h', 'm', 'm'], false);
        assert!(split(&segs).is_empty());
    }
}
