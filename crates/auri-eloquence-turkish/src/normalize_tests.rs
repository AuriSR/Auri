use super::*;

/// What was made of a text, as it can be read.
fn words(text: &str) -> String {
    let mut out = String::new();
    for item in normalize(text) {
        match item {
            Item::Word(w) => {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.extend(w.chars.iter());
            }
            Item::Punct(p) => out.push(p),
        }
    }
    out
}

fn modes(text: &str) -> Vec<StressMode> {
    normalize(text)
        .into_iter()
        .filter_map(|i| match i {
            Item::Word(w) => Some(w.mode),
            Item::Punct(_) => None,
        })
        .collect()
}

#[test]
fn plain_words_are_folded() {
    assert_eq!(words("Bugün HAVA güzel."), "bugün hava güzel.");
    assert_eq!(words("IŞIK İÇİN"), "ışık için");
}

#[test]
fn numbers_with_suffixes() {
    assert_eq!(words("14:30'da"), "on dört otuzda");
    assert_eq!(words("3'te"), "üçte");
    assert_eq!(words("4'ü"), "dördü");
    assert_eq!(words("1990'larda"), "bin dokuz yüz doksanlarda");
}

#[test]
fn negative_and_percent() {
    assert_eq!(words("-5 derece"), "eksi beş derece");
    assert_eq!(words("(-3)"), ", eksi üç,");
    assert_eq!(words("5-3"), "beş üç");
    assert_eq!(words("%50"), "yüzde elli");
    assert_eq!(words("% 50"), "yüzde elli");
    assert_eq!(words("50%"), "yüzde elli");
    assert_eq!(words("%3,5'i"), "yüzde üç virgül beşi");
}

#[test]
fn ordinals_only_before_lowercase() {
    assert_eq!(words("3. sınıf"), "üçüncü sınıf");
    assert_eq!(words("3.sınıf"), "üçüncü sınıf");
    assert_eq!(words("Cumhuriyetin 100. yılı"), "cumhuriyetin yüzüncü yılı");
    assert_eq!(words("Saat 3. Sonra"), "saat üç. sonra");
    assert_eq!(words("Toplam 3."), "toplam üç.");
}

#[test]
fn dates_times_and_thousands() {
    assert_eq!(words("25.11.2026"), "yirmi beş kasım iki bin yirmi altı");
    assert_eq!(words("3.250 TL"), "üç bin iki yüz elli türk lirası");
    assert_eq!(words("Saat 14.30"), "saat on dört otuz");
}

#[test]
fn phone_numbers_with_leading_zero() {
    assert_eq!(words("05321234567"), "sıfır beş yüz otuz iki, yüz yirmi üç, kırk beş, altmış yedi");
    assert_eq!(words("0532 123 45 67"), "sıfır beş yüz otuz iki yüz yirmi üç kırk beş altmış yedi");
}

#[test]
fn period_abbreviations() {
    assert_eq!(words("elma, armut vb. meyveler"), "elma, armut ve benzeri meyveler");
    assert_eq!(words("elma, armut vb."), "elma, armut ve benzeri.");
    assert_eq!(words("Prof. Dr. Ayşe"), "profesör doktor ayşe");
    assert_eq!(words("No. 5"), "numara beş");
    assert_eq!(words("bkz. sayfa"), "bakınız sayfa");
    assert_eq!(words("19. yy."), "on dokuzuncu yüzyıl");
    // A title is one before a name only.
    assert_eq!(words("Bugün av."), "bugün av.");
}

#[test]
fn units() {
    assert_eq!(words("5 km"), "beş kilometre");
    assert_eq!(words("5km"), "beş kilometre");
    assert_eq!(words("10 km'ye"), "on kilometreye");
    assert_eq!(words("2 m"), "iki metre");
    assert_eq!(words("30 sn"), "otuz saniye");
    assert_eq!(words("16 GB"), "on altı gigabayt");
    // A unit at the end of a sentence is no title, also with a capital after it.
    assert_eq!(words("5 sn. Sonra"), "beş saniye. sonra");
    assert_eq!(words("50 Hz. Gerilim"), "elli hertz. gerilim");
    assert_eq!(words("Sn. Yılmaz"), "sayın yılmaz");
    assert_eq!(words("Hz. Ali"), "hazreti ali");
    // Without a number "m" is a letter.
    assert_eq!(words("m harfi"), "me harfi");
    assert_eq!(words("50 TL'ye"), "elli teleye");
}

#[test]
fn dotted_abbreviations() {
    assert_eq!(words("M.Ö. 500"), "milattan önce beş yüz");
    assert_eq!(words("T.C."), "tece.");
    assert_eq!(words("A.Ş.'nin hissesi"), "anonim şirketinin hissesi");
    assert_eq!(words("trt.exe"), "terete nokta exe");
}

#[test]
fn single_letters_by_name() {
    assert_eq!(words("a b c ç"), "a be ce çe");
    assert_eq!(words("ğ"), "yumuşak ge");
    assert_eq!(words("q w x"), "kü çift ve iks");
    assert_eq!(words("B'yi"), "beyi");
}

#[test]
fn acronyms() {
    assert_eq!(words("TBMM"), "tebememe");
    assert_eq!(words("PTT THY"), "petete teheye");
    assert_eq!(words("NATO ASELSAN ODTÜ"), "nato aselsan odtü");
    assert_eq!(words("AKP ABD"), "akepe abede");
    assert_eq!(words("AB TV"), "abe teve");
    assert_eq!(words("BU EV"), "bu ev");
    assert_eq!(words("TRT'nin"), "teretenin");
    assert_eq!(words("TÜRKÇE"), "türkçe");
}

/// A second stress is only on the names of the letters before the last of a spelled abbreviation.
#[test]
fn spelled_acronyms_mark_secondary_stress() {
    let first = |text: &str| match normalize(text).into_iter().next() {
        Some(Item::Word(w)) => (w.secondary, w.numeral),
        other => panic!("{other:?}"),
    };
    assert_eq!(first("TBMM"), (vec![0, 1, 2], false));
    assert_eq!(first("TRT'nin"), (vec![0, 1], false));
    assert_eq!(first("WW"), (vec![1], false));
    assert_eq!(first("B'yi"), (vec![], false));
    assert_eq!(first("NATO"), (vec![], false));
    assert_eq!(first("5"), (vec![], true));
    assert_eq!(first("bir"), (vec![], false));
}

#[test]
fn vowelless_lowercase_is_spelled() {
    assert_eq!(words("tşk"), "teşeke");
}

#[test]
fn apostrophe_stress_modes() {
    assert_eq!(modes("Ankara'da"), vec![StressMode::Stem(6)]);
    assert_eq!(modes("TRT'nin"), vec![StressMode::StemFinal(6)]);
    assert_eq!(modes("hava"), vec![StressMode::Auto]);
    // In small letters the stem is no name.
    assert_eq!(modes("kitap'ta"), vec![StressMode::Auto]);
}

#[test]
fn brackets_become_commas_and_quotes_vanish() {
    assert_eq!(words("Ali (benim kardeşim) geldi"), "ali, benim kardeşim, geldi");
    assert_eq!(words("\u{201C}Evet\u{201D} dedi"), "evet dedi");
    assert_eq!(words("'merhaba' dedi"), "merhaba dedi");
}

#[test]
fn backquote_and_unknown_symbols_are_dropped() {
    assert_eq!(words("`[.1x] & @ #"), ",. bir iks,");
    assert_eq!(words("Жук"), "");
}

#[test]
fn hyphen_splits_words() {
    assert_eq!(words("e-posta"), "e posta");
}

#[test]
fn pronounceability_rule() {
    let p = |s: &str| pronounceable(&s.chars().collect::<Vec<_>>());
    assert!(p("nato"));
    assert!(p("odtü"));
    assert!(p("türk"));
    assert!(p("spor"));
    assert!(!p("tbmm"));
    assert!(!p("akp"));
    assert!(!p("abd"));
    assert!(!p("öss"));
    assert!(!p("trt"));
}
