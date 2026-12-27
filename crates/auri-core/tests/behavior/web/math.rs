//! Formulas in a page: said in words where they stand, by line, character
//! and word, and gone into. Against the in-memory provider.
use crate::support::page;
use page::*;

const SENTENCE: u32 = 70;
const INLINE: u32 = 71;
const ALONE: u32 = 72;
const TITLE: u32 = 73;
const IN_TITLE: u32 = 74;
const UNKNOWN: u32 = 75;

/// After the end of the page: a sentence with a formula in it, a formula
/// that stands alone, a heading that is one, and one nothing can read.
fn with_formulas(h: &Harness) {
    let p = &h.provider;
    let document = node(DOCUMENT);
    let sentence = p.add(node(SENTENCE), Some(&document), Role::Paragraph, "", &[]);
    p.set_content(&sentence, "The formula \u{fffc} stands here.");
    p.add(node(INLINE), Some(&sentence), Role::Math, "", &[]);
    p.set_inline(&sentence, 12, 13, &node(INLINE));
    p.set_math(&node(INLINE), HALF);
    let alone = p.add(node(ALONE), Some(&document), Role::Math, "", &[]);
    p.set_content(&alone, "\u{fffc}");
    p.set_inline(&alone, 0, 1, &alone);
    p.set_math(&alone, HALF);
    let title = p.add(node(TITLE), Some(&document), Role::Heading, "ab", &[]);
    p.update(&title, |s| s.level = Some(2));
    p.set_content(&title, "\u{fffc}");
    p.add(node(IN_TITLE), Some(&title), Role::Math, "", &[]);
    p.set_inline(&title, 0, 1, &node(IN_TITLE));
    p.set_math(&node(IN_TITLE), HALF);
    let unknown = p.add(node(UNKNOWN), Some(&document), Role::Math, "", &[]);
    p.set_content(&unknown, "\u{fffc}");
    p.set_inline(&unknown, 0, 1, &unknown);
    p.set_math(&unknown, "<math><mi>x</mi><mo>&lt;</mo><mn>1</mn></math>");
}

#[tokio::test(start_paused = true)]
async fn a_formula_is_said_in_words_where_it_stands() {
    let h = start();
    with_formulas(&h);
    h.focus(END).await;
    let mut said = Vec::new();
    for _ in 0..4 {
        h.command("browse.next").await;
        said.push(h.last());
    }
    assert_eq!(said, ["The formula, a over b, stands here.", "a over b", "heading level 2, a over b", "x < 1"]);
    // One character, and one word.
    h.commands("browse.previous", 3).await;
    h.commands("browse.next-character", 11).await;
    assert_eq!(h.last(), "space");
    h.command("browse.next-character").await;
    assert_eq!(h.last(), "a over b");
    h.command("browse.next-character").await;
    assert_eq!(h.last(), "out of math, space");
    h.command("browse.line-start").await;
    h.commands("browse.next-word", 2).await;
    assert_eq!(h.last(), "a over b");
    // Sent to it, what it is comes after it.
    h.command("browse.top").await;
    h.command("nav.math.next").await;
    assert_eq!(h.last(), "a over b, math, stands here.");
    h.command("nav.math.next").await;
    assert_eq!(h.last(), "a over b, math");
    h.command("nav.heading.next").await;
    assert_eq!(h.last(), "a over b, math, heading level 2");
}

#[tokio::test(start_paused = true)]
async fn a_formula_is_gone_into_moved_in_and_left() {
    let h = start();
    with_formulas(&h);
    h.focus(END).await;
    // Where there is none.
    h.command("math.interact").await;
    assert_eq!(h.last(), "Not math");
    // Its keys do nothing outside one.
    let before = h.said().len();
    h.command("math.next").await;
    assert_eq!(h.said().len(), before);
    h.commands("browse.next", 2).await;
    for enter in ["math.interact", "browse.activate"] {
        h.command(enter).await;
        assert_eq!(h.last(), "math, a over b", "{enter}");
        assert_eq!(h.layers(), layers::MATH);
        h.command("math.next").await;
        assert_eq!(h.last(), "MoveNext");
        h.command("math.set-marker-3").await;
        assert_eq!(h.last(), "SetPlacemarker3");
        h.command("math.end").await;
        assert_eq!(h.last(), "Error in navigating math");
        h.command("math.copy").await;
        assert_eq!(h.copied().as_deref(), Some("MathML"));
        h.command("math.exit").await;
        assert_eq!(h.last(), "a over b", "the line it stands in");
        assert_eq!(h.layers(), layers::MOVE | layers::LETTERS | layers::TAB);
    }
    // A real change of focus leaves it, without a word of its own.
    h.command("math.interact").await;
    h.focus(DOCS).await;
    assert_ne!(h.layers(), layers::MATH);
    assert!(!h.last().contains("math"), "{}", h.last());
}

#[tokio::test(start_paused = true)]
async fn the_words_of_a_formula_are_in_the_language_mathcat_has() {
    let speech = auri_speech::SpeechSettings { auto_language: true, ..Default::default() };
    let h =
        start_as(CoreConfig { announce_lifecycle: false, read_on_load: false, language: auri_i18n::Language::Turkish, speech, ..Default::default() });
    with_formulas(&h);
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "The formula, a over b, stands here.");
    let parts = h.recording.utterances().into_iter().map(|u| (u.text, u.language)).collect::<Vec<_>>();
    assert!(parts.iter().any(|(text, language)| text.contains("a over b") && language.as_deref() == Some("en")), "{parts:?}");
    h.command("math.interact").await;
    assert_eq!(h.last(), "Matematik değil");
}
