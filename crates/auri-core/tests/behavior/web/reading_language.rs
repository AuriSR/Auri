//! What a page says in a language of its own is spoken in that language,
//! as NVDA's automatic language switching speaks it: the language of each
//! piece, as the browser gives it (inherited from the element that names
//! it), and Auri's own words (roles, states, messages) in the voice set.
//! Against the in-memory provider.
use crate::support::page;
use page::*;

fn switching(on: bool) -> CoreConfig {
    CoreConfig { announce_lifecycle: false, speech: auri_speech::SpeechSettings { auto_language: on, ..Default::default() }, ..Default::default() }
}

/// The parts handed to the speech backend from the `n`th on, each with its language.
fn parts_since(h: &Harness, n: usize) -> Vec<(String, Option<String>)> {
    h.recording.utterances().into_iter().skip(n).map(|r| (r.text, r.language)).collect()
}

fn part(text: &str, language: Option<&str>) -> (String, Option<String>) {
    (text.to_string(), language.map(str::to_string))
}

#[tokio::test(start_paused = true)]
async fn what_the_page_says_is_spoken_in_its_language_and_auris_words_are_not() {
    let h = start_as(switching(true));
    // The page is in English; its last paragraph says it is in Turkish.
    h.provider.set_language(&node(DOCUMENT), "en");
    h.provider.set_language(&node(END), "tr");
    h.focus(AGREE).await;
    let before = h.recording.utterances().len();
    h.command("browse.top").await;
    // What it is (a heading of level 1) in the voice set, its words in English.
    assert_eq!(parts_since(&h, before), [part("heading level 1, ", None), part("Welcome", Some("en"))]);
    assert_eq!(h.last(), "heading level 1, Welcome", "what is said stays one utterance");
    let before = h.recording.utterances().len();
    h.command("browse.next").await;
    // A line with a link in it: the link is said to be one in the voice set.
    assert_eq!(
        parts_since(&h, before),
        [part("Auri reads the screen. See", Some("en")), part(", link, ", None), part("the manual, for more.", Some("en"))]
    );
    let before = h.recording.utterances().len();
    h.command("browse.bottom").await;
    assert_eq!(parts_since(&h, before), [part("The end.", Some("tr"))]);
    // A word is in the language of its piece; the name of a mark is Auri's.
    let before = h.recording.utterances().len();
    h.command("browse.next-word").await;
    h.command("browse.next-word").await;
    h.commands("browse.previous-word", 3).await;
    assert_eq!(
        parts_since(&h, before),
        [part("end", Some("tr")), part("dot", None), part("end", Some("tr")), part("The", Some("tr")), part("dot", None)]
    );
    // The last of the English paragraph before it.
    h.command("browse.previous-word").await;
    assert_eq!(parts_since(&h, before).last(), Some(&part("dog", Some("en"))));
    // The line asked for is said in its language too.
    h.command("browse.bottom").await;
    let before = h.recording.utterances().len();
    h.command("read.line").await;
    assert_eq!(parts_since(&h, before), [part("The end.", Some("tr"))]);
}

#[tokio::test(start_paused = true)]
async fn a_phrase_in_another_language_is_spoken_in_it_without_a_break() {
    let h = start_as(switching(true));
    let p = &h.provider;
    p.set_language(&node(DOCUMENT), "tr");
    let paragraph = p.add(node(60), Some(&node(DOCUMENT)), Role::Paragraph, "", &[]);
    p.set_content(&paragraph, "Buna full screen denir, yani tam ekran.");
    p.set_phrase_language(&paragraph, 0, 5, "tr");
    p.set_phrase_language(&paragraph, 5, 16, "en");
    p.set_phrase_language(&paragraph, 16, 39, "tr");
    let heading = p.add(node(61), Some(&node(DOCUMENT)), Role::Heading, "Kısaca UI", &[]);
    p.set_content(&heading, "Kısaca UI");
    p.set_phrase_language(&heading, 7, 9, "en");
    h.focus(END).await;
    let before = h.recording.utterances().len();
    h.command("browse.next").await;
    assert_eq!(h.last(), "Buna full screen denir, yani tam ekran.", "what is said stays one sentence");
    let said = parts_since(&h, before);
    let said: Vec<(&str, Option<&str>)> = said.iter().map(|(text, language)| (text.trim(), language.as_deref())).collect();
    assert_eq!(said, [("Buna", Some("tr")), ("full screen", Some("en")), ("denir, yani tam ekran.", Some("tr"))]);
    // A word of it by itself.
    let before = h.recording.utterances().len();
    h.command("browse.next-word").await;
    h.commands("browse.next-word", 2).await;
    assert_eq!(parts_since(&h, before), [part("full", Some("en")), part("screen", Some("en")), part("denir", Some("tr"))]);
    // What it is comes first in Auri's words, and its name does not hide the phrase.
    let before = h.recording.utterances().len();
    h.command("browse.next").await;
    let said = parts_since(&h, before);
    assert_eq!(said.iter().map(|(_, language)| language.as_deref()).collect::<Vec<_>>(), [None, Some("tr"), Some("en")], "{said:?}");
}

#[tokio::test(start_paused = true)]
async fn a_combo_box_around_a_field_is_called_in_the_language_of_the_page() {
    let h = start_as(switching(true));
    let p = &h.provider;
    let place = p.add(node(60), Some(&node(DOCUMENT)), Role::ComboBox, "Yer", &[State::Expandable]);
    p.set_language(&place, "tr");
    p.set_content(&place, "Ko");
    let town = p.add(node(61), Some(&place), Role::Entry, "Kent", &[State::Focusable, State::Editable]);
    p.set_inline(&place, 0, 2, &town);
    h.focus(END).await;
    let before = h.recording.utterances().len();
    h.command("browse.next").await;
    assert_eq!(h.last(), "Yer, combo box, collapsed, Kent, edit, Ko");
    let said = parts_since(&h, before);
    let turkish: Vec<&str> = said.iter().filter(|(_, l)| l.as_deref() == Some("tr")).map(|(t, _)| t.trim_matches([',', ' '])).collect();
    assert_eq!(turkish, ["Yer", "Kent", "Ko"], "{said:?}");
}

#[tokio::test(start_paused = true)]
async fn without_automatic_language_switching_no_language_is_asked_or_spoken() {
    let h = start_as(switching(false));
    h.provider.set_language(&node(DOCUMENT), "en");
    h.focus(AGREE).await;
    let before = h.recording.utterances().len();
    h.command("browse.top").await;
    h.command("browse.next").await;
    assert!(parts_since(&h, before).iter().all(|(_, language)| language.is_none()), "{:?}", parts_since(&h, before));
    assert!(h.provider.languages_asked().is_empty(), "the language costs no question");
}

#[tokio::test(start_paused = true)]
async fn a_page_that_names_no_language_is_spoken_as_before() {
    let h = start_as(switching(true));
    h.focus(AGREE).await;
    let before = h.recording.utterances().len();
    h.command("browse.top").await;
    assert_eq!(parts_since(&h, before), [part("heading level 1, Welcome", None)]);
}

#[tokio::test(start_paused = true)]
async fn quick_navigation_says_the_page_in_its_language() {
    let h = start_as(switching(true));
    h.provider.set_language(&node(DOCUMENT), "en");
    h.focus(AGREE).await;
    let before = h.recording.utterances().len();
    h.command("nav.heading.previous").await;
    let parts = parts_since(&h, before);
    assert!(parts.contains(&part("Install", Some("en"))), "{parts:?}");
    assert!(parts.iter().any(|(text, language)| text.contains("heading") && language.is_none()), "{parts:?}");
}
