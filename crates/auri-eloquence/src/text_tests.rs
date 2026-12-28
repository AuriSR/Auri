use super::*;

fn own() -> EloquenceSettings {
    EloquenceSettings { shorten_pauses: ShortenPauses::Never, ..Default::default() }
}

fn read(text: &str, written: Written, own: &EloquenceSettings) -> String {
    let mut all = Vec::new();
    for piece in pieces(text, &[], written, own) {
        match piece {
            Piece::Text(bytes) => all.extend(bytes),
            Piece::Mark(_) => {}
        }
    }
    encoding_rs::WINDOWS_1252.decode(&all).0.into_owned()
}

fn western(text: &str) -> String {
    read(text, Written::Western, &own())
}

#[test]
fn a_text_is_handed_over_in_the_characters_of_its_language() {
    assert_eq!(encoded("Straße 5 €"), b"Stra\xdfe 5 \x80");
    // A letter and its accent apart are the letter.
    assert_eq!(western("u\u{308}ber"), "über");
}

#[test]
fn what_the_characters_do_not_have_is_the_nearest_or_a_blank() {
    assert_eq!(western("Işık İğne şarkı"), "Isik Igne sarki");
    assert_eq!(western("ǚ ﬁn ｆｕｌｌ"), "ü fin full");
    assert_eq!(western("a\u{202f}b \u{4f60}\u{597d} c"), "a b    c");
    assert_eq!(western("co\u{ad}op\u{200b}er"), "cooper");
    assert_eq!(western("one\u{2028}two\u{1}three"), "one\ntwo three");
}

#[test]
fn a_blank_that_does_not_break_a_line_is_a_blank() {
    assert_eq!(western("My\u{a0}Profile"), "My Profile", "\"My\" is spelled before one");
}

#[test]
fn a_word_is_apart_from_the_digits_after_it() {
    assert_eq!(western("Windows11, python3 and utf8"), "Windows 11, python 3 and utf 8");
    // These are spelled either way.
    assert_eq!(western("A4 COVID19 1st H2O MP4"), "A4 COVID19 1st H2O MP4");
}

#[test]
fn british_english_comes_near_to_the_letters_of_turkish() {
    let british = |text: &str| read(text, Written::British, &own());
    assert_eq!(british("göz müzik kültür masaüstü biçim genç"), "goaz moozik kooltur masaoostu bisim genss");
    assert_eq!(british("Özel ÇÖZÜM hâlâ"), "Oazel SOAZUM hala");
    assert_eq!(british("ö ü"), "ö ü", "a letter by itself keeps its name");
    assert_eq!(western("göz"), "göz", "the others have rules of their own for them");
}

#[test]
fn turkish_is_handed_over_as_its_sounds() {
    let turkish = |text: &str| read(text, Written::Turkish, &own());
    assert_eq!(turkish("Merhaba, ağaç."), " `[.1mer.0ha.0ba], `[.1'a:'C].");
    assert_eq!(turkish("ğ"), turkish("yumuşak ge"), "a letter by itself is its name");
    assert_eq!(turkish(" ... "), "");
    // No backquote of the text comes through.
    assert_eq!(turkish("bir `vv0 iki").matches('`').count(), turkish("bir vv0 iki").matches('`').count());
}

#[test]
fn a_backquote_is_a_blank_unless_tags_are_allowed() {
    let tags = EloquenceSettings { voice_tags: true, ..own() };
    assert_eq!(western("a `vs200 b"), "a  vs 200 b");
    assert_eq!(read("a `vs200 b", Written::Western, &tags), "a  `vs200  b", "a command stays whole");
    assert_eq!(read("bir `vs200 iki", Written::Turkish, &tags), " `[.1bir] `vs200  `[.0i.1ki]");
    assert_eq!(read("\u{ff40}vs200", Written::Western, &tags), " vs 200", "nor one made of another character");
}

#[test]
fn a_pause_is_short_where_the_settings_say() {
    let with = |shorten_pauses, text: &str| read(text, Written::Western, &EloquenceSettings { shorten_pauses, ..own() });
    assert_eq!(with(ShortenPauses::Never, "Save, go"), "Save, go");
    assert_eq!(with(ShortenPauses::AtEnd, "Save, go"), "Save, go `p1 ");
    assert_eq!(with(ShortenPauses::AtEnd, "Save (all.) "), "Save (all.) ", "at its end is punctuation");
    assert_eq!(with(ShortenPauses::AtEnd, " "), " ");
    assert_eq!(
        with(ShortenPauses::Always, "Save, 42: \"go\". www.a.org 3.5 (it), now?"),
        "Save `p1, 42 `p1: \"go\" `p1. www.a.org 3.5 (it), now `p1?"
    );
    let abbreviations = EloquenceSettings { shorten_pauses: ShortenPauses::Always, abbreviations: true, ..own() };
    assert_eq!(read("Dr. Smith, etc.", Written::Western, &abbreviations), "Dr. Smith `p1, etc `p1.");
    let always = EloquenceSettings { shorten_pauses: ShortenPauses::Always, ..own() };
    assert_eq!(read("Evet, hayır.", Written::Turkish, &always), " `[.1e.0vet] `p1, `[.1ha.0jMr] `p1.");
}

/// It is made ready in Auri itself, where nothing can stop it.
#[test]
fn a_long_text_of_one_kind_is_ready_at_once() {
    let always = EloquenceSettings { shorten_pauses: ShortenPauses::Always, ..own() };
    let from = std::time::Instant::now();
    for one in ["h", "a.", "TBMM ", " ", "ü", "1 ", "a, "] {
        for written in [Written::Western, Written::British, Written::Turkish] {
            read(&one.repeat(30_000), written, &always);
        }
    }
    // Not a second, but nine where the time grew with the square of the length.
    assert!(from.elapsed().as_secs() < 5, "{:?}", from.elapsed());
}

#[test]
fn marks_are_where_they_were_in_the_text() {
    let text = |t: &str| Piece::Text(t.as_bytes().to_vec());
    assert_eq!(
        pieces("ab cd", &[(0, 1), (3, 2), (5, 3)], Written::Western, &own()),
        [Piece::Mark(1), text("ab "), Piece::Mark(2), text("cd"), Piece::Mark(3)]
    );
    assert_eq!(pieces("", &[(0, 1)], Written::Western, &own()), [Piece::Mark(1)]);
    // One inside a character is none of Auri's.
    assert_eq!(pieces("ş", &[(1, 1)], Written::Western, &own()), [text("s")]);
    // The short pause is the text's, before the mark at its end.
    let end = EloquenceSettings { shorten_pauses: ShortenPauses::AtEnd, ..own() };
    assert_eq!(pieces("ab", &[(2, 1)], Written::Western, &end), [text("ab `p1 "), Piece::Mark(1)]);
}
