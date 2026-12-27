use super::*;

const VOWELS: &str = "aeAMioOuy";
const CONSONANTS: &str = "bJCdfghZklmnGprsStvjz";
const PUNCT: &str = ".,;:?!";

/// Checks what came out: each word `` `[ ``...`]` with one mark after it at most, each syllable a dot, its stress, known
/// phonemes and one vowel; else only a `` `0 `` by itself, with a word after it.
fn validate(out: &str) -> Result<(), String> {
    if !out.is_ascii() {
        return Err(format!("ASCII değil: {out}"));
    }
    if out.is_empty() {
        return Ok(());
    }
    let tokens: Vec<&str> = out.split(' ').collect();
    for (i, token) in tokens.iter().enumerate() {
        if *token == QUESTION_PARTICLE_MARK {
            if !tokens.get(i + 1).is_some_and(|t| t.starts_with("`[")) {
                return Err(format!("`0'dan sonra sözcük yok: {out}"));
            }
            continue;
        }
        let body = token.strip_prefix("`[").ok_or_else(|| format!("sözcük `[ ile başlamıyor: {token}"))?;
        let close = body.find(']').ok_or_else(|| format!("kapanış yok: {token}"))?;
        let (inner, after) = body.split_at(close);
        let after = &after[1..];
        if after.chars().count() > 1 || !after.chars().all(|c| PUNCT.contains(c)) {
            return Err(format!("kapanıştan sonra beklenmeyen: {token}"));
        }
        let syllables = inner.strip_prefix('.').ok_or_else(|| format!("hece . ile başlamıyor: {token}"))?;
        for syl in syllables.split('.') {
            let mut chars = syl.chars();
            match chars.next() {
                Some('0' | '1' | '2') => {}
                _ => return Err(format!("vurgu rakamı yok: {token}")),
            }
            let rest: Vec<char> = chars.collect();
            let mut vowels = 0;
            let mut i = 0;
            while i < rest.len() {
                let c = rest[i];
                if c == '\'' {
                    let ok = rest.get(i + 1).is_some_and(|v| VOWELS.contains(*v)) && rest.get(i + 2) == Some(&':') && rest.get(i + 3) == Some(&'\'');
                    if !ok {
                        return Err(format!("bozuk uzun ünlü: {token}"));
                    }
                    vowels += 1;
                    i += 4;
                } else if VOWELS.contains(c) {
                    vowels += 1;
                    i += 1;
                } else if CONSONANTS.contains(c) {
                    i += 1;
                } else {
                    return Err(format!("izinsiz fonem {c:?}: {token}"));
                }
            }
            if vowels != 1 {
                return Err(format!("hecede {vowels} ünlü: {token}"));
            }
        }
    }
    Ok(())
}

const CORPUS: &[&str] = &[
    "Merhaba, nasılsınız?",
    "Bugün hava çok güzel.",
    "Saat 14:30'da 3.250 TL ödedim.",
    "Geliyor musun?",
    "Ankara'dan İstanbul'a gittim.",
    "TBMM ve NATO",
    "kâğıt, hâlâ, dağ, değil, öğretmen",
    "Gelmedi mi? Anlamadım! Bilmiyorum; belki yarın.",
    "25.11.2026 tarihinde %50 indirim: 1.250.000,75 TL.",
    "Telefon: 05321234567, dahili 0042.",
    "Prof. Dr. Ayşe Yılmaz, 3. sınıf öğrencileriyle M.Ö. 500 yılını anlattı.",
    "TRT'nin sürümü 1.0.0; PTT, THY ve ASELSAN'a bkz.",
    "x, w, q, ğ, İ, ı, Â",
    "Şişli'de 12 km yürüdük (çok yorulduk).",
    "-5 derece, %3,5 faiz, 7/24 hizmet.",
    "Allah, anne, dikkat, Türkçe, korkmak, tren, spor, problem.",
    "lâzım, kâr, mahkûm, millî, dükkân, gâvur",
    "WWW.EXAMPLE.COM ve trt.exe",
    "`[.1x]` ``` `` ` ```",
    "Москва 東京 ★ ♥ © ™",
    "...?!,,;;::",
    "Hmm, tşk.",
    "1234567890123456789",
    "Ağaç, soğuk, doğru, yağmur, eğer, düğün, öğe, ağabey.",
    "Gelecek misin? Gelir mi? Müdür mü geldi? `0 mi `0`[.0mi]",
    "Bir ses ve bir de TBMM ile WWW: gelirseniz kitaplarla geleceğim.",
    "yağacak sağanak eğri iğne değmek ağır sığır uğur çiğ ağağa",
];

/// The backquotes there should be: those of the words and of `` `0 ``.
fn own_backquotes(out: &str) -> usize {
    out.matches("`[").count() + out.split(' ').filter(|t| *t == "`0").count()
}

#[test]
fn whole_sentences() {
    let cases = [
        ("Merhaba, nasılsınız?", "`[.1mer.0ha.0ba], `[.1na.0sMl.0sM.0nMz]?"),
        ("Bugün hava çok güzel.", "`[.1bu.0gyn] `[.0ha.1va] `[.1Cok] `[.0gy.1zAl]."),
        (
            "Saat 14:30'da 3.250 TL ödedim.",
            "`[.0sa.1at] `[.1on] `[.1dOrt] `[.0o.0tuz.1da] `[.1yC] `[.1bin] `[.0i.1ki] \
             `[.1jyz] `[.0Al.1li] `[.1tyrk] `[.0li.0ra.1sM] `[.0O.0de.1dim].",
        ),
        ("Geliyor musun?", "`[.0ge.1li.0jor] `0 `[.0mu.0sun]?"),
        ("Ankara'dan İstanbul'a gittim.", "`[.1aG.0ka.0ra.0dan] `[.0is.1tan.0bu.0la] `[.0git.1tim]."),
        ("TBMM ve NATO", "`[.2te.2be.2me.1me] `[.0ve] `[.1na.0to]"),
        (
            "kâğıt, hâlâ, dağ, değil, öğretmen",
            "`[.0kj'a:'.1Mt], `[.1h'a:'.0l'a:'], `[.1d'a:'], `[.1de.0jil], \
             `[.0'O:'.0ret.1mAn]",
        ),
    ];
    for (text, expected) in cases {
        assert_eq!(to_eci(text), expected, "{text}");
    }
}

#[test]
fn every_phoneme_is_in_the_allowed_set() {
    for text in CORPUS {
        let out = to_eci(text);
        if let Err(e) = validate(&out) {
            panic!("{text:?} → {out:?}: {e}");
        }
    }
}

#[test]
fn input_backquotes_never_reach_the_output() {
    for text in CORPUS {
        let out = to_eci(text);
        assert_eq!(out.matches('`').count(), own_backquotes(&out), "{text:?} → {out:?}");
    }
    // A `0 in the text is no annotation: the backquote is left out, and the 0 is a number.
    assert_eq!(to_eci("`0"), "`[.0sM.1fMr]");
    assert_eq!(to_eci("`0 `0"), "`[.0sM.1fMr] `[.0sM.1fMr]");
    assert_eq!(to_eci("`p1 `[.0mi]"), "`[.1pe] `[.1bir]. `[.0sM.1fMr] `0 `[.0mi],");
}

#[test]
fn output_is_ascii() {
    for text in CORPUS {
        assert!(to_eci(text).is_ascii(), "{text:?}");
    }
}

#[test]
fn odd_input_stays_valid() {
    let long_m = "m".repeat(2000);
    let long_a = "a".repeat(2000);
    let zeros = "0".repeat(40);
    let nines = "9".repeat(40);
    let mixed: String = (0x20u32..0x2100).filter_map(char::from_u32).collect();
    let odd = [
        "'",
        "Ankara'",
        "'da",
        "3'",
        "%",
        "%%",
        "% ",
        "-",
        "--5",
        "5.",
        ".5",
        "5,",
        ",5",
        "1..2",
        "1::2",
        "12:",
        ":30",
        "25.11.",
        "A.",
        "A.B",
        "a.b.",
        "Dr.",
        "Dr. ",
        "vb",
        "No.",
        "s.",
        "x'",
        "TL'",
        "km'ye'",
        "I\u{0307}",
        "\u{0307}",
        "\u{0302}a",
        "ß",
        "ŞŞŞ",
        "Ğ",
        "ğğğ",
        "aĞa",
        "mi'",
        "M.",
        "...",
        "3. ",
        "3.a",
        "%5.",
        "0,0",
        "00,00",
        "1/",
        "/1",
        &long_m,
        &long_a,
        &zeros,
        &nines,
        &mixed,
    ];
    for text in odd {
        let out = to_eci(text);
        if let Err(e) = validate(&out) {
            panic!("{text:?} → {out:?}: {e}");
        }
        assert_eq!(out.matches('`').count(), own_backquotes(&out), "{text:?}");
    }
}

#[test]
fn empty_and_symbol_only_input_gives_empty_output() {
    assert_eq!(to_eci(""), "");
    assert_eq!(to_eci("   "), "");
    assert_eq!(to_eci("...?!"), "");
    assert_eq!(to_eci("★ © ™"), "");
}

#[test]
fn punctuation_is_kept_after_closing_bracket() {
    assert_eq!(to_eci("Evet. Hayır? Tamam! Bir, iki; üç: dört"), "`[.1e.0vet]. `[.1ha.0jMr]? `[.0ta.1mam]! `[.1bir], `[.0i.1ki]; `[.1yC]: `[.1dOrt]");
}

#[test]
fn repeated_punctuation_keeps_the_strongest() {
    assert_eq!(to_eci("Ne?!"), "`[.1ne]?");
    assert_eq!(to_eci("Evet..."), "`[.1e.0vet].");
    assert_eq!(to_eci("Evet,."), "`[.1e.0vet].");
}

#[test]
fn question_particle_keeps_previous_stress() {
    assert_eq!(to_eci("Güzel mi?"), "`[.0gy.1zAl] `0 `[.0mi]?");
    assert_eq!(to_eci("Gelmediniz mi?"), "`[.1gAl.0me.0di.0niz] `0 `[.0mi]?");
}

#[test]
fn question_particle_gets_the_zero_mark() {
    assert_eq!(to_eci("Geldi mi?"), "`[.0gAl.1di] `0 `[.0mi]?");
    assert_eq!(to_eci("Gelecek misin?"), "`[.0ge.0le.1Jek] `0 `[.0mi.0sin]?");
    assert_eq!(to_eci("Hazır mıyız?"), "`[.0ha.1zMr] `0 `[.0mM.0jMz]?");
    assert_eq!(to_eci("Gelir misiniz?"), "`[.0ge.1lir] `0 `[.0mi.0si.0niz]?");
    assert_eq!(to_eci("Güzel miydi?"), "`[.0gy.1zAl] `0 `[.0mij.0di]?");
    assert_eq!(to_eci("Mi?"), "`0 `[.0mi]?");
    for word in ["müdür", "mısır", "misal", "mimar"] {
        assert!(!to_eci(word).contains("`0"), "{word}");
    }
    // The name of a letter or an abbreviation is no particle.
    assert!(!to_eci("M").contains("`0"));
}

#[test]
fn spelled_letters_are_stressed_on_the_last_letter() {
    assert_eq!(to_eci("TRT'nin"), "`[.2te.2re.1te.0nin]");
    assert_eq!(to_eci("PTT"), "`[.2pe.2te.1te]");
    assert_eq!(to_eci("d"), "`[.1de]");
    assert_eq!(to_eci("ğ"), "`[.0ju.0mu.1Sak] `[.1ge]");
    assert_eq!(to_eci("WWW"), "`[.0Cift.2ve.0Cift.2ve.0Cift.1ve]");
    // Spelled, each character comes by itself.
    for c in "abcçdefgğhıijklmnoöprsştuüvyzqwx".chars() {
        let out = to_eci(&c.to_string());
        assert!(out.contains(".1"), "{c}: {out}");
        assert!(!out.contains(".2"), "{c}: {out}");
    }
}

/// Letters in two parts are read as those in one, and a foreign accent does not divide a word.
#[test]
fn decomposed_and_accented_letters_stay_in_the_word() {
    assert_eq!(to_eci("Gu\u{0308}zel bir dag\u{0306} go\u{0308}rdu\u{0308}m, s\u{0327}u c\u{0327}ay."), to_eci("Güzel bir dağ gördüm, şu çay."));
    assert_eq!(to_eci("Dvořák").matches('[').count(), 1);
    assert_eq!(to_eci("Dvořák"), to_eci("Dvorak"));
}

#[test]
fn soft_g_and_long_vowels() {
    assert_eq!(to_eci("ağaç"), "`[.1'a:'C]");
    assert_eq!(to_eci("doğru"), "`[.0d'o:'.1ru]");
    assert_eq!(to_eci("eğer"), "`[.1e.0jer]");
}

#[test]
fn stress_follows_merged_syllables() {
    assert_eq!(to_eci("ağaçta"), "`[.0'a:'C.1ta]");
    assert_eq!(to_eci("yağacak"), "`[.0j'a:'.1Jak]");
    assert_eq!(to_eci("düğün"), "`[.1d'y:'n]");
    assert_eq!(to_eci("düğünde"), "`[.0d'y:'n.1de]");
    assert_eq!(to_eci("soğuk"), "`[.0s'o:'.1uk]");
    assert_eq!(to_eci("ağır"), "`[.0'a:'.1Mr]");
    assert_eq!(to_eci("eğri"), "`[.0ej.1ri]");
    assert_eq!(to_eci("iğne"), "`[.0ij.1ne]");
    assert_eq!(to_eci("değmek"), "`[.0dej.1mek]");
    assert_eq!(to_eci("Ağustos"), "`[.1'a:'.0us.0tos]");
}

#[test]
fn article_bir_is_unstressed_before_a_word() {
    assert_eq!(to_eci("bir ses"), "`[.0bir] `[.1ses]");
    assert_eq!(to_eci("Bir gün"), "`[.0bir] `[.1gyn]");
    assert_eq!(to_eci("1 kişi"), "`[.1bir] `[.0ki.1Si]");
    assert_eq!(to_eci("bir, iki"), "`[.1bir], `[.0i.1ki]");
    assert_eq!(to_eci("bir de"), "`[.1bir] `[.0de]");
    assert_eq!(to_eci("bir ve iki"), "`[.1bir] `[.0ve] `[.0i.1ki]");
    assert_eq!(to_eci("sadece bir"), "`[.1sa.0de.0Je] `[.1bir]");
    assert_eq!(to_eci("birini"), "`[.0bi.0ri.1ni]");
}

#[test]
fn pre_stressing_suffixes_in_sentences() {
    assert_eq!(to_eci("Gelirseniz kitaplarla gelin."), "`[.0ge.1lir.0se.0niz] `[.0ki.0tap.1lar.0la] `[.0ge.1lin].");
    assert_eq!(to_eci("Bu ev değil ile ve."), "`[.1bu] `[.1ev] `[.1de.0jil] `[.0i.0le] `[.0ve].");
    assert_eq!(to_eci("bembeyaz"), "`[.1bAm.0be.0jaz]");
    assert_eq!(to_eci("sesle"), "`[.1ses.0le]");
}
