use super::*;
use crate::letters::vowel_count;

fn look(word: &str, capitalized: bool) -> Option<Stress> {
    let chars: Vec<char> = word.chars().collect();
    lookup(&chars, capitalized)
}

/// By the index as by trying the whole list in order.
#[test]
fn the_index_finds_what_a_full_scan_finds() {
    let scan = |word: &[char], capitalized: bool| {
        let key: Vec<char> = word.iter().map(|&c| plain(c)).collect();
        let mut best: Option<(&Entry, usize)> = None;
        for entry in ALL.iter().flat_map(|list| list.iter()) {
            let len = entry.word.chars().count();
            assert!(len >= 2, "{}", entry.word);
            if (!entry.capital || capitalized) && matches_entry(entry, len, &key) && best.is_none_or(|(_, l)| len > l) {
                best = Some((entry, len));
            }
        }
        best.map(|(e, _)| e.stress)
    };
    for entry in ALL.iter().flat_map(|list| list.iter()) {
        for ending in ["", "da", "de", "ta", "lar", "ler", "ı", "i", "ü", "nın", "x"] {
            let mut word: Vec<char> = entry.word.chars().chain(ending.chars()).collect();
            for _ in 0..2 {
                for capitalized in [false, true] {
                    assert_eq!(lookup(&word, capitalized), scan(&word, capitalized));
                }
                // The last consonant softened (müzik, müziği).
                let last = entry.word.chars().count() - 1;
                if let Some(soft) = softened(word[last]) {
                    word[last] = soft;
                }
            }
        }
    }
    assert_eq!(lookup(&[], true), None);
}

#[test]
fn exact_words_are_found() {
    assert_eq!(look("merhaba", false), Some(Stress::Fixed(0)));
    assert_eq!(look("istanbul", true), Some(Stress::Fixed(1)));
    assert_eq!(look("lokanta", false), Some(Stress::Fixed(1)));
    assert_eq!(look("evet", false), Some(Stress::Fixed(0)));
}

#[test]
fn inflected_words_keep_stem_stress() {
    assert_eq!(look("ankarada", true), Some(Stress::Fixed(0)));
    assert_eq!(look("masalar", false), Some(Stress::Fixed(0)));
    assert_eq!(look("nasılsınız", false), Some(Stress::Fixed(0)));
    assert_eq!(look("sonradan", false), Some(Stress::Fixed(0)));
    assert_eq!(look("türkçede", false), Some(Stress::Fixed(0)));
}

#[test]
fn exact_entries_do_not_take_suffixes() {
    // "hanım" is not hani and m, "aman" not ama and n.
    assert_eq!(look("hanım", false), None);
    assert_eq!(look("aman", false), None);
}

#[test]
fn softened_stem_is_found() {
    assert_eq!(look("müziği", false), Some(Stress::Fixed(0)));
    assert_eq!(look("müzikte", false), Some(Stress::Fixed(0)));
}

#[test]
fn proper_names_need_a_capital() {
    assert_eq!(look("tokat", false), None);
    assert_eq!(look("tokat", true), Some(Stress::Fixed(0)));
    assert_eq!(look("pazar", false), None);
}

#[test]
fn circumflex_is_ignored_in_lookup() {
    assert_eq!(look("hâlâ", false), Some(Stress::Fixed(0)));
}

#[test]
fn degil_and_intensives_take_suffixes() {
    assert_eq!(look("değilim", false), Some(Stress::Fixed(0)));
    assert_eq!(look("değildir", false), Some(Stress::Fixed(0)));
    assert_eq!(look("bembeyazdı", false), Some(Stress::Fixed(0)));
    assert_eq!(look("koskocaman", false), Some(Stress::Fixed(0)));
    // "ile" is not listed (it has no stress); "sesle" is.
    assert_eq!(look("ile", false), None);
    assert_eq!(look("sesler", false), None);
}

#[test]
fn regular_words_block_rules() {
    assert_eq!(look("namaz", false), Some(Stress::Regular));
    assert_eq!(look("ramazanda", false), Some(Stress::Regular));
}

#[test]
fn unrelated_words_are_not_found() {
    assert_eq!(look("dünya", false), None);
    assert_eq!(look("masal", false), None);
    assert_eq!(look("kitap", false), None);
}

#[test]
fn every_fixed_stress_is_inside_the_word() {
    for entry in ALL.iter().flat_map(|l| l.iter()) {
        let chars: Vec<char> = entry.word.chars().collect();
        if let Stress::Fixed(k) = entry.stress {
            assert!(k < vowel_count(&chars), "{}", entry.word);
        }
        assert!(entry.word.chars().all(|c| c.is_lowercase()), "{}", entry.word);
    }
}

#[test]
fn no_duplicate_entries() {
    let mut words: Vec<&str> = ALL.iter().flat_map(|l| l.iter()).map(|e| e.word).collect();
    let n = words.len();
    words.sort_unstable();
    words.dedup();
    assert_eq!(words.len(), n);
}

#[test]
fn every_list_has_words() {
    for (name, n) in entry_counts() {
        assert!(n > 0, "{name}");
    }
}

#[test]
fn hala_with_circumflex_marks_length_only() {
    let w: Vec<char> = "hâlâ".chars().collect();
    assert!(length_only_circumflex(&w));
    let k: Vec<char> = "kâr".chars().collect();
    assert!(!length_only_circumflex(&k));
}
