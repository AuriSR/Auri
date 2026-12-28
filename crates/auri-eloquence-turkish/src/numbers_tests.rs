use super::*;

fn say(parts: &[Spoken]) -> String {
    parts
        .iter()
        .map(|p| match p {
            Spoken::Word(w) => w.to_string(),
            Spoken::Proper(w) => (*w).to_string(),
            Spoken::Pause => ",".to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn int(n: u64) -> String {
    integer(n).join(" ")
}

fn reading(text: &str) -> String {
    let mut groups = Vec::new();
    let mut seps = Vec::new();
    let mut start = 0;
    for (i, c) in text.char_indices() {
        if !c.is_ascii_digit() {
            groups.push(&text[start..i]);
            seps.push(c);
            start = i + 1;
        }
    }
    groups.push(&text[start..]);
    say(&read(&groups, &seps).parts)
}

#[test]
fn integers() {
    assert_eq!(int(0), "sıfır");
    assert_eq!(int(7), "yedi");
    assert_eq!(int(14), "on dört");
    assert_eq!(int(100), "yüz");
    assert_eq!(int(250), "iki yüz elli");
    assert_eq!(int(1000), "bin");
    assert_eq!(int(1001), "bin bir");
    assert_eq!(int(2026), "iki bin yirmi altı");
    assert_eq!(int(3250), "üç bin iki yüz elli");
    assert_eq!(int(101_000), "yüz bir bin");
    assert_eq!(int(1_000_000), "bir milyon");
    assert_eq!(int(1_250_000), "bir milyon iki yüz elli bin");
    assert_eq!(int(2_000_000_000), "iki milyar");
    assert_eq!(int(5_000_000_000_000), "beş trilyon");
}

#[test]
fn leading_zero_strings() {
    assert_eq!(say(&digits("0")), "sıfır");
    assert_eq!(say(&digits("007")), "sıfır sıfır yedi");
    assert_eq!(say(&digits("0532")), "sıfır beş yüz otuz iki");
    assert_eq!(say(&digits("05321234567")), "sıfır beş yüz otuz iki , yüz yirmi üç , kırk beş , altmış yedi");
    assert_eq!(say(&digits("000")), "sıfır sıfır sıfır");
}

#[test]
fn very_long_numbers_are_grouped() {
    assert_eq!(say(&digits("1234567890123456")), "yüz yirmi üç , dört yüz elli altı , yedi yüz seksen dokuz , sıfır on iki , otuz dört , elli altı");
}

#[test]
fn thousands_dots_and_decimal_comma() {
    assert_eq!(reading("3.250"), "üç bin iki yüz elli");
    assert_eq!(reading("1.250.000"), "bir milyon iki yüz elli bin");
    assert_eq!(reading("3,5"), "üç virgül beş");
    assert_eq!(reading("3,05"), "üç virgül sıfır beş");
    assert_eq!(reading("1.250,75"), "bin iki yüz elli virgül yetmiş beş");
    assert_eq!(reading("0,5"), "sıfır virgül beş");
}

#[test]
fn times() {
    assert_eq!(reading("14:30"), "on dört otuz");
    assert_eq!(reading("14:05"), "on dört sıfır beş");
    assert_eq!(reading("9:00"), "dokuz sıfır sıfır");
    assert_eq!(reading("14.30"), "on dört otuz");
    assert_eq!(reading("10:15:20"), "on on beş yirmi");
}

#[test]
fn dates() {
    assert_eq!(reading("25.11.2026"), "yirmi beş kasım iki bin yirmi altı");
    assert_eq!(reading("1/1/2000"), "bir ocak iki bin");
    // No such month: no date.
    assert_eq!(reading("25.13.2026"), "yirmi beş nokta on üç nokta iki bin yirmi altı");
}

#[test]
fn other_separators() {
    assert_eq!(reading("1.0.0"), "bir nokta sıfır nokta sıfır");
    assert_eq!(reading("2.5"), "iki nokta beş");
    assert_eq!(reading("1/2"), "bir bölü iki");
    assert_eq!(reading("3:1"), "üç bir");
}

#[test]
fn ordinals() {
    let cases = [
        ("bir", "birinci"),
        ("iki", "ikinci"),
        ("üç", "üçüncü"),
        ("dört", "dördüncü"),
        ("beş", "beşinci"),
        ("altı", "altıncı"),
        ("yedi", "yedinci"),
        ("sekiz", "sekizinci"),
        ("dokuz", "dokuzuncu"),
        ("on", "onuncu"),
        ("yirmi", "yirminci"),
        ("kırk", "kırkıncı"),
        ("yüz", "yüzüncü"),
        ("bin", "bininci"),
        ("milyon", "milyonuncu"),
    ];
    for (n, o) in cases {
        assert_eq!(ordinal(n), o);
    }
}

#[test]
fn suffix_after_number() {
    assert_eq!(attach_suffix("üç", "te"), "üçte");
    assert_eq!(attach_suffix("dört", "ü"), "dördü");
    assert_eq!(attach_suffix("dört", "te"), "dörtte");
    assert_eq!(attach_suffix("otuz", "da"), "otuzda");
}

#[test]
fn only_plain_integers_can_be_ordinal() {
    assert!(read(&["3"], &[]).integer);
    assert!(read(&["1", "000"], &['.']).integer);
    assert!(!read(&["3", "5"], &[',']).integer);
    assert!(!read(&["14", "30"], &[':']).integer);
}
