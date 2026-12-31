//! What the text under the cells of a display is like: how it stands out,
//! shown as NVDA shows it, and what the keys over a cell say of it and
//! select. Against the in-memory provider.
use crate::support::page;
use auri_ax::{TextFormat, TextStyle};
use auri_braille::Key;
use auri_control::{BrailleSettings, FormattingDisplay, TextWrap};
use page::*;

const FIELD: u32 = 60;
const LINE: &str = "One bold word.";

fn bold() -> TextFormat {
    TextFormat { bold: true, font: Some("Serif".into()), ..TextFormat::default() }
}

/// A field with a word in bold on a display of 40 cells, the focus in it.
async fn field(braille: BrailleSettings) -> Harness {
    let h = beside(braille).await;
    h.focus(FIELD).await;
    h
}

/// The same with the focus still elsewhere.
async fn beside(braille: BrailleSettings) -> Harness {
    let h = start_as(CoreConfig { announce_lifecycle: false, read_on_load: false, braille, ..Default::default() });
    let p = &h.provider;
    let field = p.add(node(FIELD), Some(&node(2)), Role::Entry, "Notes", &[State::Focusable, State::Editable, State::MultiLine]);
    p.set_text(&field, &format!("First.\n{LINE}\nThe last."), 7);
    p.set_text_format(&field, 0, 11, TextFormat::default());
    p.set_text_format(&field, 15, 40, TextFormat::default());
    p.set_text_format(&field, 11, 15, bold());
    h.connect_display(40).await;
    h
}

#[tokio::test(start_paused = true)]
async fn a_word_in_bold_has_marks_around_it_and_the_keys_go_where_its_letters_are() {
    let h = field(BrailleSettings { formatting_display: FormattingDisplay::Tags, ..Default::default() }).await;
    assert_eq!(h.braille(), "One ⣋⠃⣙ bold ⣋⡃⣙ word.");
    // Over a letter of the word, and over the mark before it, which stands for its first.
    for (cell, caret) in [(9, 12), (5, 11), (0, 7)] {
        h.display_key(Key::Route(cell)).await;
        assert_eq!(h.provider.caret(&node(FIELD)), Some(caret), "the key over cell {cell}");
        h.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(FIELD), offset: caret }));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    // Past the line: its end.
    h.display_key(Key::Route(39)).await;
    assert_eq!(h.provider.caret(&node(FIELD)), Some(7 + LINE.len() as i32));
}

#[tokio::test(start_paused = true)]
async fn how_a_line_is_formatted_is_asked_for_once_and_not_at_all_where_it_is_not_shown() {
    let h = field(BrailleSettings::default()).await;
    assert_eq!(h.braille(), LINE);
    // A misspelt word is marked where that is wanted, whatever is shown of the fonts.
    let h = field(BrailleSettings { spelling_errors: true, ..Default::default() }).await;
    assert_eq!(h.braille(), LINE);
    h.provider.set_text_format(&node(FIELD), 11, 15, TextFormat { spelling_error: true, ..bold() });
    // The text changed: its formatting is looked at again.
    h.provider.set_text(&node(FIELD), &format!("Now.\n\n\n{LINE}"), 7);
    h.queue.push(AxEvent::now(EventKind::TextInserted { node: node(FIELD), start: 0, length: 7, inserted: None }));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.braille(), "One ⣋⠑⣙ bold ⣋⡑⣙ word.");
}

#[tokio::test(start_paused = true)]
async fn a_page_shows_what_stands_out_of_its_text() {
    let h = start_as(CoreConfig {
        announce_lifecycle: false,
        read_on_load: false,
        braille: BrailleSettings { formatting_display: FormattingDisplay::Tags, ..Default::default() },
        ..Default::default()
    });
    let style = |bold: bool, italic: bool| TextStyle { bold, italic, ..TextStyle::default() };
    h.provider.set_styles(&node(END), &[(0, 4, style(true, false)), (4, 100, style(true, true))]);
    h.connect_display(80).await;
    h.focus(END).await;
    h.command("browse.bottom").await;
    assert_eq!(h.braille(), "⣋⠃⣙ The ⣋⠊⣙ end.");
}

#[tokio::test(start_paused = true)]
async fn a_key_says_how_the_text_under_its_cell_is_formatted() {
    let h = field(BrailleSettings::default()).await;
    h.display_key(Key::AtCell("descchar", 5)).await;
    assert_eq!(h.last(), "Serif, bold");
    assert_eq!(h.braille(), "Serif, bold", "it is for who reads only braille too");
    assert_eq!(h.provider.caret(&node(FIELD)), Some(7), "it goes nowhere");
    // The message covers the text: the next key sends it away, and the one after it is over the text again.
    h.display_key(Key::AtCell("descchar", 0)).await;
    assert_eq!((h.last().as_str(), h.braille().as_str()), ("Serif, bold", LINE));
    h.display_key(Key::AtCell("descchar", 0)).await;
    assert_eq!(h.last(), "No formatting information");
}

#[tokio::test(start_paused = true)]
async fn formatting_that_could_not_be_read_is_not_called_none() {
    let h = field(BrailleSettings::default()).await;
    let before = h.last();
    h.provider.set_gone(&node(FIELD));
    h.display_key(Key::AtCell("descchar", 5)).await;
    assert_eq!(h.last(), before);
}

#[tokio::test(start_paused = true)]
async fn the_character_said_is_the_one_the_caret_goes_to_and_not_a_mark_around_it() {
    let braille = BrailleSettings { formatting_display: FormattingDisplay::Tags, speak_on_routing: true, ..Default::default() };
    let h = field(braille).await;
    // Over the mark before "bold", and over the "o" in it.
    for (cell, said) in [(5, "b"), (9, "o")] {
        h.display_key(Key::Route(cell)).await;
        assert_eq!(h.last(), said, "the key over cell {cell}");
    }
}

#[tokio::test(start_paused = true)]
async fn two_keys_select_from_the_one_cell_to_the_other() {
    let h = field(BrailleSettings { messages: auri_control::BrailleMessages::Off, ..Default::default() }).await;
    h.display_key(Key::AtCell("txtsel_set", 7)).await;
    assert_eq!(h.last(), "No start marker set");
    h.display_key(Key::AtCell("txtsel_start", 7)).await;
    assert_eq!(h.last(), "Start marked");
    h.display_key(Key::AtCell("txtsel_set", 4)).await;
    // Both characters are in it, whichever was marked first.
    assert_eq!(h.provider.selection(&node(FIELD)), Some((11, 15)));
    // The start is of no use any more.
    h.display_key(Key::AtCell("txtsel_set", 4)).await;
    assert_eq!(h.last(), "No start marker set");
}

#[tokio::test(start_paused = true)]
async fn that_the_start_is_marked_does_not_cover_the_text() {
    let h = field(BrailleSettings::default()).await;
    h.display_key(Key::AtCell("txtsel_start", 4)).await;
    assert_eq!((h.last().as_str(), h.braille().as_str()), ("Start marked", LINE));
    h.display_key(Key::AtCell("txtsel_set", 7)).await;
    assert_eq!(h.provider.selection(&node(FIELD)), Some((11, 15)));
}

#[tokio::test(start_paused = true)]
async fn in_a_document_two_keys_select_its_text() {
    let h = start_as(CoreConfig {
        announce_lifecycle: false,
        read_on_load: false,
        braille: BrailleSettings { messages: auri_control::BrailleMessages::Off, ..Default::default() },
        ..Default::default()
    });
    h.connect_display(80).await;
    h.focus(END).await;
    h.command("browse.top").await;
    h.command("browse.next").await;
    // "Auri reads the screen."
    h.display_key(Key::AtCell("txtsel_start", 5)).await;
    h.display_key(Key::AtCell("txtsel_set", 9)).await;
    assert_eq!(h.last(), "selected reads");
    assert!(h.braille().starts_with("Auri reads"));
}

#[tokio::test(start_paused = true)]
async fn a_word_is_divided_in_the_language_of_auri_where_the_table_names_none() {
    let h = beside(BrailleSettings { text_wrap: TextWrap::Syllable, ..Default::default() }).await;
    h.provider.set_text(&node(FIELD), "What does not fit goes on in an extensively long word", 0);
    h.focus(FIELD).await;
    assert!(h.braille().starts_with("What does not fit goes on in an exten"), "{}", h.braille());
}
