use super::*;

fn stress(word: &str) -> Option<usize> {
    let chars: Vec<char> = word.chars().collect();
    stressed_syllable(&chars, StressMode::Auto, false)
}

#[test]
fn default_is_final() {
    assert_eq!(stress("hava"), Some(1));
    assert_eq!(stress("güzel"), Some(1));
    assert_eq!(stress("kitaplar"), Some(2));
    assert_eq!(stress("çok"), Some(0));
}

#[test]
fn progressive_stresses_syllable_before_yor() {
    assert_eq!(stress("geliyor"), Some(1));
    assert_eq!(stress("geliyorum"), Some(1));
    assert_eq!(stress("diyor"), Some(0));
    assert_eq!(stress("koyuyor"), Some(1));
    assert_eq!(stress("yorum"), Some(1));
}

#[test]
fn negative_stresses_syllable_before_ma() {
    assert_eq!(stress("gelmedi"), Some(0));
    assert_eq!(stress("anlamadım"), Some(1));
    assert_eq!(stress("gelmez"), Some(0));
    assert_eq!(stress("gelmezler"), Some(0));
    assert_eq!(stress("gelmiyor"), Some(0));
    assert_eq!(stress("anlamıyorum"), Some(1));
    assert_eq!(stress("gelemedim"), Some(1));
    assert_eq!(stress("yemeyecek"), Some(0));
    assert_eq!(stress("gelmemiş"), Some(0));
    assert_eq!(stress("gelmemek"), Some(0));
    assert_eq!(stress("bilmeden"), Some(0));
    assert_eq!(stress("gitmesin"), Some(0));
    assert_eq!(stress("yapmam"), Some(0));
    assert_eq!(stress("gelmeyen"), Some(0));
}

#[test]
fn negative_does_not_match_ordinary_words() {
    assert_eq!(stress("yemek"), Some(1));
    assert_eq!(stress("kalem"), Some(1));
    assert_eq!(stress("anlam"), Some(1));
    assert_eq!(stress("gelmek"), Some(1));
    assert_eq!(stress("gelmesine"), Some(3));
    assert_eq!(stress("zamanı"), Some(2));
    assert_eq!(stress("altmış"), Some(1));
    assert_eq!(stress("masal"), Some(1));
    assert_eq!(stress("mezar"), Some(1));
}

#[test]
fn negative_exceptions_come_from_lexicon() {
    assert_eq!(stress("namaz"), Some(1));
    assert_eq!(stress("ramazan"), Some(2));
    assert_eq!(stress("tamam"), Some(1));
    assert_eq!(stress("komedi"), Some(2));
    assert_eq!(stress("hamama"), Some(2));
}

#[test]
fn unstressed_suffixes() {
    assert_eq!(stress("gelirken"), Some(1));
    assert_eq!(stress("evdeyken"), Some(1));
    assert_eq!(stress("çocukken"), Some(1));
    assert_eq!(stress("sabahleyin"), Some(1));
    assert_eq!(stress("gelmiştir"), Some(1));
    assert_eq!(stress("gelecektir"), Some(2));
    assert_eq!(stress("yapacaktır"), Some(2));
}

#[test]
fn ken_needs_a_consonant_before() {
    assert_eq!(stress("çeken"), Some(1));
    assert_eq!(stress("erken"), Some(1));
}

#[test]
fn question_particle_is_unstressed() {
    for w in ["mi", "mı", "mu", "mü", "misin", "mısın", "musun", "müsün", "miyim", "muyuz", "musunuz", "mıydı", "müydü", "miymiş", "midir"]
    {
        assert_eq!(stress(w), None, "{w}");
    }
    assert_eq!(stress("müdür"), Some(1));
    assert_eq!(stress("mısır"), Some(1));
    assert_eq!(stress("misal"), Some(1));
}

#[test]
fn clitics_are_unstressed() {
    assert_eq!(stress("ki"), None);
    assert_eq!(stress("de"), None);
    assert_eq!(stress("da"), None);
    assert_eq!(stress("ve"), None);
    assert_eq!(stress("ile"), None);
    // Words that are like them and are not.
    assert_eq!(stress("veya"), Some(0));
    assert_eq!(stress("iler"), Some(1));
    assert_eq!(stress("bir"), Some(0));
}

#[test]
fn copula_after_aorist_is_pre_stressing() {
    for (w, k) in [
        ("gelirse", 1),
        ("olursa", 1),
        ("gelirsiniz", 1),
        ("gelirsin", 1),
        ("gelirim", 1),
        ("geliriz", 1),
        ("gelirdi", 1),
        ("gelirmiş", 1),
        ("sanırım", 1),
        ("bilirsiniz", 1),
        ("yaparsa", 1),
        ("yaparsınız", 1),
        ("yaparsın", 1),
        ("yaparız", 1),
        ("isterseniz", 1),
        ("kullanırsanız", 2),
        ("konuşursa", 2),
        ("yapabilirsiniz", 3),
        ("yapabilirim", 3),
        ("okuyabilirdi", 4),
        ("ederim", 1),
        ("kaydederseniz", 2),
        ("gelirlerse", 2),
        ("gelirlerdi", 2),
        ("hazırız", 1),
        ("hazırsınız", 1),
    ] {
        assert_eq!(stress(w), Some(k), "{w}");
    }
}

#[test]
fn copula_after_future_and_evidential_is_pre_stressing() {
    for (w, k) in [
        ("geleceğim", 2),
        ("geleceğiz", 2),
        ("geleceksin", 2),
        ("geleceksiniz", 2),
        ("gelecekti", 2),
        ("gelecektik", 2),
        ("gelecekmiş", 2),
        ("gelecekse", 2),
        ("geleceklerdi", 3),
        ("okuyacağım", 3),
        ("yapacağız", 2),
        ("gelmişim", 1),
        ("gelmişti", 1),
        ("gelmişse", 1),
        ("gelmişsiniz", 1),
        ("gelmişlerdi", 2),
        ("geldiyse", 1),
        ("geldiyseniz", 1),
        ("evdeyse", 1),
    ] {
        assert_eq!(stress(w), Some(k), "{w}");
    }
    // The tense itself, and stressed endings after it: the last syllable.
    assert_eq!(stress("gelecek"), Some(2));
    assert_eq!(stress("gelecekler"), Some(3));
    assert_eq!(stress("gelmiş"), Some(1));
    assert_eq!(stress("gelmişler"), Some(2));
    // A negative or -Iyor before it: the one farthest left.
    assert_eq!(stress("gelmezse"), Some(0));
    assert_eq!(stress("gelmeyeceğim"), Some(0));
    assert_eq!(stress("geliyorsunuz"), Some(1));
    assert_eq!(stress("geliyorsa"), Some(1));
}

/// Words that only end like it set no rule off.
#[test]
fn copula_rules_do_not_match_ordinary_words() {
    for (w, k) in [
        // -sA and -DI right after the stem of a verb.
        ("gelse", 1),
        ("geldi", 1),
        ("gelsem", 1),
        ("gelseniz", 2),
        ("görse", 1),
        // A stem of one vowel: ders+e, kurs+a, koy+sa.
        ("derse", 1),
        ("kursa", 1),
        ("arsa", 1),
        ("borsa", 1),
        ("koysa", 1),
        ("duysa", 1),
        ("neyse", 1),
        // "my" after a noun that ends in r.
        ("kararım", 2),
        ("haberim", 2),
        ("evlerim", 2),
        ("kitaplarımız", 4),
        ("indirim", 2),
        ("kederim", 2),
        ("keder", 1),
        // The imperative and the past of a causative in -r.
        ("getirsin", 2),
        ("değiştirsin", 3),
        ("getirdi", 2),
        ("getirmiş", 2),
        // Nouns that end in -Im, -Iz, -sA, -lA.
        ("resim", 1),
        ("isim", 1),
        ("bilim", 1),
        ("kalem", 1),
        ("deniz", 1),
        ("yıldız", 1),
        ("sınırsız", 2),
        ("ilse", 1),
        ("kele", 1),
        ("yumuşak", 2),
        ("altmış", 1),
        // Participles with a plural or a possessive.
        ("gelirler", 2),
        ("geleceğimiz", 4),
        ("geleceği", 3),
        ("durum", 1),
    ] {
        assert_eq!(stress(w), Some(k), "{w}");
    }
}

#[test]
fn instrumental_is_pre_stressing() {
    for (w, k) in [
        ("arabayla", 2),
        ("kediyle", 1),
        ("annesiyle", 2),
        ("kitaplarla", 2),
        ("onlarla", 1),
        ("özellikle", 2),
        ("genellikle", 2),
        ("kesinlikle", 2),
        ("kolaylıkla", 2),
        ("mutlulukla", 2),
        ("benimle", 1),
        ("onunla", 1),
        ("bununla", 1),
        ("sesle", 0),
        ("elle", 0),
        ("hızla", 0),
    ] {
        assert_eq!(stress(w), Some(k), "{w}");
    }
}

/// Verbs and nouns in -lA, and the dative.
#[test]
fn instrumental_does_not_match_la_verbs_and_nouns() {
    for (w, k) in [
        ("ekle", 1),
        ("başla", 1),
        ("temizle", 2),
        ("tıkla", 1),
        ("söyle", 1),
        ("bekle", 1),
        ("düzenle", 2),
        ("kopyala", 2),
        ("kele", 1),
        ("hele", 1),
        ("lale", 1),
        ("okula", 2),
        ("kalemle", 2),
        ("leyla", 1),
    ] {
        assert_eq!(stress(w), Some(k), "{w}");
    }
}

#[test]
fn degil_and_intensives_stress_the_first_syllable() {
    for w in [
        "değil",
        "değilim",
        "değildi",
        "değilse",
        "değilsiniz",
        "bembeyaz",
        "bembeyazdı",
        "kapkara",
        "masmavi",
        "yemyeşil",
        "simsiyah",
        "tertemiz",
        "upuzun",
        "bomboş",
    ] {
        assert_eq!(stress(w), Some(0), "{w}");
    }
    // Of the same form, and not intensive.
    assert_eq!(stress("mermer"), Some(1));
    assert_eq!(stress("durdular"), Some(2));
    assert_eq!(stress("serseri"), Some(2));
    assert_eq!(stress("arama"), Some(2));
    assert_eq!(stress("apartman"), Some(2));
}

#[test]
fn lexicon_words() {
    assert_eq!(stress("merhaba"), Some(0));
    assert_eq!(stress("nasılsınız"), Some(0));
    assert_eq!(stress("lokantada"), Some(1));
    assert_eq!(stress("şimdi"), Some(0));
}

#[test]
fn proper_noun_with_apostrophe_keeps_stem_stress() {
    let w: Vec<char> = "ankarada".chars().collect();
    assert_eq!(stressed_syllable(&w, StressMode::Stem(6), true), Some(0));
    let w: Vec<char> = "istanbula".chars().collect();
    assert_eq!(stressed_syllable(&w, StressMode::Stem(8), true), Some(1));
    // Not in the dictionary: the last syllable of the stem.
    let w: Vec<char> = "ahmete".chars().collect();
    assert_eq!(stressed_syllable(&w, StressMode::Stem(5), true), Some(1));
}

#[test]
fn spelled_acronym_stresses_last_letter() {
    let w: Vec<char> = "tebememede".chars().collect();
    assert_eq!(stressed_syllable(&w, StressMode::StemFinal(8), false), Some(3));
    let w: Vec<char> = "de".chars().collect();
    assert_eq!(stressed_syllable(&w, StressMode::StemFinal(2), false), Some(0));
}
