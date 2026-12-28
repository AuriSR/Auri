//! Words whose stress no rule finds.
//!
//! Most Turkish words are stressed on the last syllable. These are not: names of places, adverbs and conjunctions,
//! common loanwords, languages, months and days, intensive adjectives. Syllables are counted from 0 (ankara, 0: AN.ka.ra).
//! A word that takes endings keeps its stress with them (Ankara'da is AN.ka.ra.da). Others are here because a rule would
//! take their end for an ending: they are stressed on the last syllable (namaz, tamam, erken).
//!
//! Only words whose stress is certain are listed. Names of places, months and days are matched with a capital only, so
//! that "tokat" (a slap) is not read as Tokat, nor "pazar" (a market) as Sunday.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::letters::{is_vowel, plain};
use crate::suffix::is_suffix_chain;

/// The stress of a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stress {
    /// On this syllable of the stem, counted from 0.
    Fixed(usize),
    /// On the last syllable, endings and all; no rule is tried.
    Regular,
}

struct Entry {
    word: &'static str,
    stress: Stress,
    /// Whether it takes the endings of nouns.
    suffixes: bool,
    /// Whether it is matched with a capital only (a name).
    capital: bool,
}

/// A word without endings.
const fn exact(word: &'static str, syllable: usize) -> Entry {
    Entry { word, stress: Stress::Fixed(syllable), suffixes: false, capital: false }
}

/// A word that takes endings.
const fn inflect(word: &'static str, syllable: usize) -> Entry {
    Entry { word, stress: Stress::Fixed(syllable), suffixes: true, capital: false }
}

/// A name with a capital, which takes endings.
const fn proper(word: &'static str, syllable: usize) -> Entry {
    Entry { word, stress: Stress::Fixed(syllable), suffixes: true, capital: true }
}

/// A word stressed on its end that a rule would take for another.
const fn regular(word: &'static str) -> Entry {
    Entry { word, stress: Stress::Regular, suffixes: true, capital: false }
}

/// Places in Turkey.
const PLACES: &[Entry] = &[
    proper("ankara", 0),
    proper("istanbul", 1),
    proper("izmir", 0),
    proper("adana", 1),
    proper("antalya", 1),
    proper("bursa", 0),
    proper("konya", 0),
    proper("kayseri", 0),
    proper("eskişehir", 2),
    proper("gaziantep", 2),
    proper("diyarbakır", 1),
    proper("samsun", 0),
    proper("trabzon", 0),
    proper("erzurum", 0),
    proper("malatya", 1),
    proper("mersin", 0),
    proper("edirne", 1),
    proper("sivas", 0),
    proper("denizli", 1),
    proper("aydın", 0),
    proper("muğla", 0),
    proper("çanakkale", 1),
    proper("tekirdağ", 1),
    proper("sakarya", 1),
    proper("zonguldak", 1),
    proper("kastamonu", 2),
    proper("rize", 0),
    proper("artvin", 0),
    proper("urfa", 0),
    proper("şanlıurfa", 2),
    proper("mardin", 0),
    proper("ısparta", 1),
    proper("afyon", 0),
    proper("kütahya", 1),
    proper("uşak", 0),
    proper("bolu", 0),
    proper("düzce", 0),
    proper("amasya", 1),
    proper("tokat", 0),
    proper("çorum", 0),
    proper("yozgat", 0),
    proper("kırşehir", 0),
    proper("nevşehir", 0),
    proper("niğde", 0),
    proper("aksaray", 0),
    proper("burdur", 0),
    proper("bartın", 0),
    proper("sinop", 0),
    proper("çankırı", 0),
    proper("kırıkkale", 1),
    proper("siirt", 0),
    proper("bitlis", 0),
    proper("ağrı", 0),
    proper("ığdır", 0),
    proper("ardahan", 0),
    proper("bayburt", 0),
    proper("tunceli", 0),
    proper("bingöl", 0),
    proper("kilis", 0),
    proper("şırnak", 0),
    proper("bodrum", 0),
    proper("alanya", 1),
    proper("marmaris", 0),
];

/// Countries, regions, and cities elsewhere.
const COUNTRIES: &[Entry] = &[
    proper("türkiye", 0),
    proper("avrupa", 1),
    proper("amerika", 1),
    proper("almanya", 1),
    proper("ingiltere", 2),
    proper("fransa", 0),
    proper("italya", 1),
    proper("ispanya", 1),
    proper("rusya", 0),
    proper("yunanistan", 2),
    proper("bulgaristan", 2),
    proper("japonya", 1),
    proper("avustralya", 2),
    proper("hollanda", 1),
    proper("belçika", 0),
    proper("polonya", 1),
    proper("romanya", 1),
    proper("ukrayna", 1),
    proper("suriye", 0),
    proper("iran", 0),
    proper("afrika", 0),
    proper("asya", 0),
    proper("anadolu", 1),
    proper("akdeniz", 0),
    proper("ege", 0),
    proper("marmara", 0),
    proper("kıbrıs", 0),
    proper("londra", 0),
    proper("paris", 0),
    proper("roma", 0),
];

/// Adverbs, conjunctions, postpositions, interjections and pronouns.
const FUNCTION_WORDS: &[Entry] = &[
    inflect("şimdi", 0),
    inflect("sonra", 0),
    inflect("önce", 0),
    inflect("yarın", 0),
    inflect("bugün", 0),
    inflect("dün", 0),
    inflect("nasıl", 0),
    inflect("nere", 0),
    inflect("bura", 0),
    inflect("şura", 0),
    exact("orada", 0),
    exact("oraya", 0),
    exact("oradan", 0),
    exact("orası", 0),
    exact("oralı", 0),
    exact("neden", 0),
    exact("niçin", 0),
    exact("niye", 0),
    exact("belki", 0),
    exact("yalnız", 0),
    exact("hemen", 0),
    inflect("öyle", 0),
    inflect("şöyle", 0),
    inflect("böyle", 0),
    exact("çünkü", 0),
    exact("eğer", 0),
    exact("lütfen", 0),
    inflect("merhaba", 0),
    exact("evet", 0),
    exact("hayır", 0),
    exact("ama", 0),
    exact("fakat", 0),
    exact("hani", 0),
    exact("sanki", 0),
    exact("yine", 0),
    exact("gene", 0),
    exact("ancak", 0),
    exact("henüz", 0),
    exact("şayet", 0),
    exact("madem", 0),
    exact("oysa", 0),
    exact("oysaki", 0),
    exact("hatta", 0),
    exact("yani", 0),
    exact("zaten", 0),
    exact("tabii", 0),
    exact("aslında", 0),
    exact("mesela", 0),
    exact("galiba", 0),
    exact("acaba", 0),
    exact("sadece", 0),
    exact("bile", 0),
    exact("daha", 0),
    inflect("hiçbir", 0),
    exact("gibi", 0),
    exact("kadar", 0),
    exact("için", 0),
    exact("göre", 0),
    // "değil" on its first syllable, whatever follows (DE.ğil.dim).
    inflect("değil", 0),
    // -lA after a consonant: as a rule it would take verbs along (ekle, başla).
    exact("sesle", 0),
    exact("elle", 0),
    exact("hızla", 0),
    exact("rağmen", 0),
    inflect("yukarı", 0),
    inflect("aşağı", 1),
    exact("bazen", 0),
    exact("artık", 0),
    exact("hala", 0),
    inflect("efendi", 1),
    exact("haydi", 0),
    exact("hadi", 0),
    exact("işte", 0),
    exact("ayrıca", 0),
    exact("biraz", 0),
    exact("birçok", 0),
    exact("beraber", 1),
    exact("mutlaka", 0),
    exact("asla", 0),
    exact("sakın", 0),
    exact("aynen", 0),
    exact("tamamen", 1),
    exact("kısmen", 0),
    exact("veya", 0),
    exact("yahut", 0),
    exact("lakin", 0),
    exact("halbuki", 0),
    exact("meğer", 0),
    exact("zira", 0),
    exact("yoksa", 0),
    exact("bari", 0),
    exact("pardon", 0),
    inflect("kimse", 0),
    inflect("hangi", 0),
    inflect("bazı", 0),
    exact("hepsi", 0),
    exact("hepimiz", 0),
    exact("hepiniz", 0),
    exact("bence", 0),
    exact("sence", 0),
    exact("bizce", 0),
    exact("sizce", 0),
];

/// Common loanwords, and other nouns not stressed on their end.
const LOANWORDS: &[Entry] = &[
    inflect("masa", 0),
    inflect("lokanta", 1),
    inflect("radyo", 0),
    inflect("dosya", 0),
    inflect("fabrika", 0),
    inflect("lamba", 0),
    inflect("banka", 0),
    inflect("tiyatro", 1),
    inflect("sinema", 0),
    inflect("makine", 0),
    inflect("kamera", 0),
    inflect("pencere", 0),
    inflect("kilise", 1),
    inflect("fasulye", 1),
    inflect("domates", 1),
    inflect("patates", 1),
    inflect("portakal", 1),
    inflect("salata", 1),
    inflect("sandalye", 1),
    inflect("bira", 0),
    inflect("politika", 1),
    inflect("müzik", 0),
    inflect("gazete", 1),
    inflect("lise", 0),
    inflect("doktor", 0),
    inflect("sigara", 1),
    inflect("pasta", 0),
    inflect("piyango", 1),
    inflect("kasa", 0),
    inflect("tablo", 0),
    inflect("fırtına", 0),
    inflect("karınca", 1),
    inflect("nato", 0),
    inflect("nasa", 0),
];

/// Languages: the syllable before -cA is stressed.
const LANGUAGES: &[Entry] = &[
    inflect("türkçe", 0),
    inflect("ingilizce", 2),
    inflect("almanca", 1),
    inflect("fransızca", 1),
    inflect("arapça", 1),
    inflect("rusça", 0),
    inflect("japonca", 1),
    inflect("çince", 0),
    inflect("ispanyolca", 2),
    inflect("italyanca", 2),
    inflect("yunanca", 1),
    inflect("farsça", 0),
    inflect("kürtçe", 0),
    inflect("korece", 1),
    inflect("portekizce", 2),
];

/// Months and days.
const CALENDAR: &[Entry] = &[
    proper("ocak", 0),
    proper("şubat", 0),
    proper("nisan", 0),
    proper("mayıs", 0),
    proper("haziran", 0),
    proper("temmuz", 0),
    proper("ağustos", 0),
    proper("eylül", 0),
    proper("ekim", 0),
    proper("kasım", 0),
    proper("aralık", 0),
    proper("pazartesi", 1),
    proper("salı", 0),
    proper("çarşamba", 1),
    proper("perşembe", 1),
    proper("cuma", 0),
    proper("cumartesi", 1),
    proper("pazar", 0),
];

/// Intensive adjectives: the first syllable (BEM.be.yaz). No rule finds them: other words have the same form (mermer, serseri).
const INTENSIVES: &[Entry] = &[
    inflect("apaçık", 0),
    inflect("apayrı", 0),
    inflect("basbayağı", 0),
    inflect("bembeyaz", 0),
    inflect("besbelli", 0),
    inflect("bomboş", 0),
    inflect("büsbütün", 0),
    inflect("çarçabuk", 0),
    inflect("çepçevre", 0),
    inflect("darmadağın", 0),
    inflect("dımdızlak", 0),
    inflect("dipdiri", 0),
    inflect("dopdolu", 0),
    inflect("dosdoğru", 0),
    inflect("dümdüz", 0),
    inflect("gepgeniş", 0),
    inflect("gepgenç", 0),
    inflect("gömgök", 0),
    inflect("ipince", 0),
    inflect("kapkara", 0),
    inflect("kapkaranlık", 0),
    inflect("kaskatı", 0),
    inflect("kıpkırmızı", 0),
    inflect("kıpkızıl", 0),
    inflect("kopkoyu", 0),
    inflect("koskoca", 0),
    inflect("koskocaman", 0),
    inflect("kupkuru", 0),
    inflect("masmavi", 0),
    inflect("mosmor", 0),
    inflect("pespembe", 0),
    inflect("sapasağlam", 0),
    inflect("sapsarı", 0),
    inflect("sımsıcak", 0),
    inflect("sımsıkı", 0),
    inflect("simsiyah", 0),
    inflect("sırsıklam", 0),
    inflect("taptaze", 0),
    inflect("tastamam", 0),
    inflect("tertemiz", 0),
    inflect("tostoparlak", 0),
    inflect("upuzun", 0),
    inflect("yamyassı", 0),
    inflect("yapayalnız", 0),
    inflect("yemyeşil", 0),
    inflect("yepyeni", 0),
    inflect("yusyuvarlak", 0),
];

/// Words stressed on their end that look like a negative or like -ken.
const REGULAR: &[Entry] = &[
    regular("komedi"),
    regular("namaz"),
    regular("ramazan"),
    regular("tamam"),
    regular("hamam"),
    regular("imam"),
    regular("elmas"),
    regular("erken"),
];

const ALL: &[&[Entry]] = &[PLACES, COUNTRIES, FUNCTION_WORDS, LOANWORDS, LANGUAGES, CALENDAR, INTENSIVES, REGULAR];

/// The entries by their first letters, in the order of [`ALL`], each with how many letters it has. An ending changes the last
/// letter of a stem only ([`softened`]), so the first is the same in every match.
static INDEX: LazyLock<HashMap<char, Vec<(&'static Entry, usize)>>> = LazyLock::new(|| {
    let mut index: HashMap<char, Vec<(&'static Entry, usize)>> = HashMap::new();
    for entry in ALL.iter().flat_map(|list| list.iter()) {
        if let Some(first) = entry.word.chars().next() {
            let length = entry.word.chars().count();
            index.entry(first).or_default().push((entry, length));
        }
    }
    index
});

#[cfg(test)]
pub(crate) fn entry_counts() -> [(&'static str, usize); 8] {
    [
        ("yer", PLACES.len()),
        ("ülke", COUNTRIES.len()),
        ("zarf ve bağlaç", FUNCTION_WORDS.len()),
        ("alıntı", LOANWORDS.len()),
        ("dil", LANGUAGES.len()),
        ("takvim", CALENDAR.len()),
        ("pekiştirme", INTENSIVES.len()),
        ("olağan", REGULAR.len()),
    ]
}

/// The last consonant of a stem before a vowel (müzik, müziği).
fn softened(c: char) -> Option<char> {
    match c {
        'k' => Some('ğ'),
        'p' => Some('b'),
        't' => Some('d'),
        'ç' => Some('c'),
        _ => None,
    }
}

/// Whether `word` is `entry`, by itself or with endings. `len`: the letters of the entry.
fn matches_entry(entry: &Entry, len: usize, word: &[char]) -> bool {
    let Some((head, rest)) = word.split_at_checked(len) else {
        return false;
    };
    let mut body = entry.word.chars();
    let Some(last) = body.next_back() else {
        return false;
    };
    let Some((&head_last, head_body)) = head.split_last() else {
        return false;
    };
    if !body.eq(head_body.iter().copied()) {
        return false;
    }
    let softened_match = !rest.is_empty() && rest.first().is_some_and(|&c| is_vowel(c)) && softened(last) == Some(head_last);
    if head_last != last && !softened_match {
        return false;
    }
    if rest.is_empty() {
        return true;
    }
    if !entry.suffixes {
        return false;
    }
    let Some(v) = entry.word.chars().rev().find(|&c| is_vowel(c)) else {
        return false;
    };
    is_suffix_chain(rest, v, head_last)
}

/// The stress `word` (small letters) is listed with. `capitalized`: it began with a capital. Of several, the longest stem.
pub(crate) fn lookup(word: &[char], capitalized: bool) -> Option<Stress> {
    let key: Vec<char> = word.iter().map(|&c| plain(c)).collect();
    let mut best: Option<(&Entry, usize)> = None;
    for &(entry, len) in INDEX.get(key.first()?)? {
        if entry.capital && !capitalized {
            continue;
        }
        if best.is_none_or(|(_, l)| len > l) && matches_entry(entry, len, &key) {
            best = Some((entry, len));
        }
    }
    best.map(|(e, _)| e.stress)
}

/// Words whose hat tells length only ("hâlâ").
pub(crate) fn length_only_circumflex(word: &[char]) -> bool {
    const WORDS: &[&str] = &["hâlâ"];
    WORDS.iter().any(|w| w.chars().eq(word.iter().copied()))
}

#[cfg(test)]
#[path = "lexicon_tests.rs"]
mod tests;
