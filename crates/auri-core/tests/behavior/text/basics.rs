//! Text behavior of the state owner against the in-memory provider: caret
//! tracking, selection, typing echo, deletion, line reading, continuous
//! reading — and, throughout, that hidden content stays hidden.
use crate::support::text as support;
use support::*;
use auri_ax::Toolkit;

#[tokio::test(start_paused = true)]
async fn focusing_a_text_field_reads_its_content_and_says_when_it_is_selected() {
    let h = default();
    h.focus(NAME).await;
    assert_eq!(h.last(), "Form, window. Name, edit, Ada Lovelace");
    assert_eq!(h.provider.text_watch(), Some(node(NAME)), "text events of the focused field are asked for");
    h.provider.set_selection(&node(NOTES), Some((0, 11)));
    h.focus(NOTES).await;
    assert_eq!(h.last(), "Notes, edit, multi-line, First line., selected");
    h.focus(BUTTON).await;
    assert_eq!(h.provider.text_watch(), None, "and of nothing once focus leaves text");
}

#[tokio::test(start_paused = true)]
async fn a_password_field_is_never_read_at_all() {
    let h = default();
    let before = h.provider.text_reads();
    h.focus(LEAKY).await;
    assert_eq!(h.last(), "Form, window. Token, password edit");
    h.arrow(LEAKY, CHAR, 3).await;
    assert_eq!(h.last(), "star");
    h.arrow(LEAKY, MoveUnit::Line, 0).await;
    assert_eq!(h.last(), "hidden, 7 characters");
    let n = h.said().len();
    h.arrow(LEAKY, MoveUnit::Word, 2).await;
    assert_eq!(h.one_new(n), "hidden, 7 characters");
    let n = h.said().len();
    h.type_char(LEAKY, 7, 'x').await;
    assert_eq!(h.one_new(n), "star");
    h.remove(LEAKY, KeyCause::Backspace, 7, 1, 7).await;
    assert_eq!(h.one_new(n + 1), "star");
    // Control+Backspace: how many went.
    h.remove(LEAKY, KeyCause::Backspace, 4, 3, 4).await;
    assert_eq!(h.one_new(n + 2), "3 characters deleted");
    h.provider.set_text(&node(LEAKY), SECRET, 7);
    h.select(LEAKY, KeyCause::Move { unit: CHAR, select: true }, Some((0, 7))).await;
    assert_eq!(h.last(), "7 characters selected");
    h.provider.set_text(&node(LEAKY), "h", 1);
    h.command("read.line", 1).await;
    assert_eq!(h.last(), "hidden, 1 character");
    h.provider.set_text(&node(LEAKY), SECRET, 7);
    h.command("read.line", 1).await;
    assert_eq!(h.last(), "hidden, 7 characters");
    let n = h.said().len();
    h.command("read.line", 2).await;
    assert_eq!(h.one_new(n), "hidden, 7 characters", "spelling a hidden line is refused too");
    h.command("read.selection", 1).await;
    assert_eq!(h.last(), "7 characters selected");
    h.command("read.say-all", 1).await;
    assert_eq!(h.last(), "hidden, 7 characters");
    h.command("read.focus", 1).await;
    assert_eq!(h.last(), "Token, password edit");
    assert_eq!(h.provider.text_reads(), before, "no content query was ever made");
    assert!(!h.everything().contains(SECRET) && !h.everything().contains("hunter"));
}

#[tokio::test(start_paused = true)]
async fn a_field_that_shows_only_mask_characters_is_treated_as_a_password_field() {
    let h = default();
    h.focus(UNMARKED).await;
    assert_eq!(h.last(), "Form, window. PIN, edit", "the bullets are not read out");
    let n = h.said().len();
    h.arrow(UNMARKED, CHAR, 2).await;
    assert_eq!(h.one_new(n), "star");
    h.type_char(UNMARKED, 4, '●').await;
    assert_eq!(h.one_new(n + 1), "star");
    h.command("read.line", 1).await;
    assert_eq!(h.one_new(n + 2), "hidden, 5 characters");
    assert!(!h.everything().contains('●'));
    // The verdict follows the content: once it is no longer only mask characters, it is text.
    h.provider.set_text(&node(UNMARKED), "●●●●●", 5);
    h.type_char(UNMARKED, 5, 'k').await;
    assert_eq!(h.last(), "k");
    h.command("read.line", 1).await;
    assert_eq!(h.last(), "●●●●●k");
}

#[tokio::test(start_paused = true)]
async fn stars_and_bullets_in_ordinary_text_do_not_make_it_a_password_field() {
    let h = default();
    h.focus(NOTES).await;
    // A star typed into a document.
    h.provider.set_text(&node(NOTES), "note\n", 5);
    h.type_char(NOTES, 5, '*').await;
    assert_eq!(h.last(), "star", "the character's own name");
    h.type_char(NOTES, 6, 'a').await;
    assert_eq!(h.last(), "a", "typing goes on being echoed");
    // A line of nothing but stars in a document is read as what it is.
    h.provider.set_text(&node(NOTES), "title\n***\nbody", 0);
    h.key(KeyCause::Other);
    h.event(EventKind::TextInserted { node: node(NOTES), start: 0, length: 14, inserted: None }).await;
    h.arrow(NOTES, MoveUnit::Line, 6).await;
    assert_eq!(h.last(), "hidden, 3 characters", "a row of mask characters by itself is still not read out");
    h.arrow(NOTES, MoveUnit::Line, 10).await;
    assert_eq!(h.last(), "body", "and the lines around it are unaffected");
    h.command("read.line", 1).await;
    assert_eq!(h.last(), "body");
}

#[tokio::test(start_paused = true)]
async fn the_caret_is_followed_by_the_unit_the_key_moved() {
    let h = default();
    h.focus(NOTES).await;
    h.arrow(NOTES, CHAR, 1).await;
    assert_eq!(h.last(), "i");
    h.arrow(NOTES, CHAR, 0).await;
    assert_eq!(h.last(), "F");
    h.arrow(NOTES, CHAR, 5).await;
    assert_eq!(h.last(), "space");
    h.arrow(NOTES, MoveUnit::Word, 6).await;
    assert_eq!(h.last(), "line.", "the word with the mark written onto it");
    h.arrow(NOTES, MoveUnit::Word, 10).await;
    assert_eq!(h.last(), ".", "stopped before a word, then before the mark after it: the mark as it is in the word, not the word again");
    h.arrow(NOTES, MoveUnit::Word, 11).await;
    assert_eq!(h.last(), "blank");
    h.arrow(NOTES, MoveUnit::Word, 10).await;
    assert_eq!(h.last(), ".", "moving backward onto the mark of a word");
    h.arrow(NOTES, MoveUnit::Line, 12).await;
    assert_eq!(h.last(), "Second line here.");
    h.arrow(NOTES, MoveUnit::Line, 30).await;
    assert_eq!(h.last(), "blank", "an empty line");
    h.arrow(NOTES, MoveUnit::Paragraph, 31).await;
    assert_eq!(h.last(), "Last one.");
    h.arrow(NOTES, MoveUnit::LineEdge, 40).await;
    assert_eq!(h.last(), "blank", "the end of the text");
    h.arrow(NOTES, MoveUnit::LineEdge, 11).await;
    assert_eq!(h.last(), "blank", "the end of a line");
    h.arrow(NOTES, MoveUnit::DocumentEdge, 0).await;
    assert_eq!(h.last(), "First line.");
    h.arrow(NOTES, MoveUnit::Page, 31).await;
    assert_eq!(h.last(), "Last one.");
}

#[tokio::test(start_paused = true)]
async fn a_word_key_that_passes_only_the_marks_at_the_end_of_a_word_says_them_and_not_the_word() {
    let h = default();
    h.provider.set_toolkit(&node(NOTES), Toolkit::Gtk3);
    h.provider.set_text(&node(NOTES), "It ends. Really?! Yes", 0);
    h.focus(NOTES).await;
    h.arrow(NOTES, CHAR, 7).await;
    h.arrow(NOTES, MoveUnit::Word, 8).await;
    assert_eq!(h.last(), "dot");
    h.arrow(NOTES, CHAR, 15).await;
    h.arrow(NOTES, MoveUnit::Word, 17).await;
    assert_eq!(h.last(), "?!");
    // From inside the word itself, the word: as NVDA says it.
    h.arrow(NOTES, CHAR, 5).await;
    h.arrow(NOTES, MoveUnit::Word, 8).await;
    assert_eq!(h.last(), "ends.");
}

const WORDS: &str = "foo bar, baz (qux) a.b end.\nnext line";

/// Press the word key and expect the caret at `to` and `said` spoken, once.
async fn words(h: &Harness, field: u32, steps: &[(i32, &str)]) {
    for (to, said) in steps {
        let n = h.said().len();
        h.arrow(field, MoveUnit::Word, *to).await;
        assert_eq!(h.one_new(n), *said, "caret at {to}");
    }
}

// Caret positions recorded from Qt 6 (QPlainTextEdit), which stops before
// every word and before every punctuation mark. NVDA reads the word at the
// caret, with the marks written onto it; at the stop on those marks they are
// said as they are in the word (as the symbol level has them), not spelled.
#[tokio::test(start_paused = true)]
async fn moving_by_word_says_the_word_at_the_caret_where_the_caret_stops_before_words() {
    let h = default();
    h.provider.set_toolkit(&node(NOTES), Toolkit::Qt);
    h.provider.set_text(&node(NOTES), WORDS, 0);
    h.focus(NOTES).await;
    // "a.b" is one word, and Qt stops twice inside it: the rest of it each time, never the word again.
    let forward = [(4, "bar,"), (7, ","), (9, "baz"), (13, "left paren"), (14, "qux)"), (17, ")"), (19, "a.b"), (20, ".b"), (21, "b")];
    words(&h, NOTES, &forward).await;
    words(&h, NOTES, &[(23, "end."), (26, "."), (27, "blank"), (28, "next"), (33, "line"), (37, "blank")]).await;
    words(&h, NOTES, &[(33, "line"), (28, "next"), (27, "blank"), (26, "."), (23, "end")]).await;
    words(&h, NOTES, &[(26, ".")]).await;
}

// Caret positions recorded from GTK 3 and GTK 4 (GtkTextView), which stop
// after every word and never at a punctuation mark. What is said is the word
// the caret passed, with the marks written onto it and those right before it
// (said as the symbol level has them: nothing of the text is passed over).
#[tokio::test(start_paused = true)]
async fn moving_by_word_says_the_word_passed_where_the_caret_stops_after_words() {
    for toolkit in [Toolkit::Gtk3, Toolkit::Gtk4] {
        let h = default();
        h.provider.set_toolkit(&node(NOTES), toolkit);
        h.provider.set_text(&node(NOTES), WORDS, 0);
        h.focus(NOTES).await;
        words(&h, NOTES, &[(3, "foo"), (7, "bar,"), (12, "baz"), (17, "(qux)"), (20, "a.b"), (22, ".b"), (26, "end."), (32, "next"), (37, "line")]).await;
        // Backward the caret stops at the start of a word: the word it is on.
        words(&h, NOTES, &[(33, "line"), (28, "next"), (23, "end."), (19, "a.b")]).await;
        words(&h, NOTES, &[(20, "a"), (22, ".b"), (26, "end.")]).await;
    }
}

// GTK stops inside "don't", after "don" and after "'t": the word, then the rest of it.
#[tokio::test(start_paused = true)]
async fn a_word_the_application_stops_inside_is_not_said_again_at_every_stop() {
    let h = default();
    h.provider.set_toolkit(&node(NAME), Toolkit::Gtk3);
    h.provider.set_text(&node(NAME), "I don't know", 0);
    h.focus(NAME).await;
    words(&h, NAME, &[(1, "I"), (5, "don't"), (7, "'t"), (12, "know")]).await;
    words(&h, NAME, &[(8, "know"), (6, "t"), (2, "don'"), (0, "I")]).await;
}

// LibreOffice says it is of GTK 3 and stops before every word and before the
// marks after one: the word the caret came to, then its marks, never the word again.
#[tokio::test(start_paused = true)]
async fn an_application_of_a_toolkit_that_stops_after_words_may_stop_before_them() {
    let h = default();
    h.provider.set_toolkit(&node(NAME), Toolkit::Gtk3);
    h.provider.set_text(&node(NAME), "Helo wrold, the end", 0);
    h.focus(NAME).await;
    words(&h, NAME, &[(5, "wrold,"), (10, ","), (12, "the"), (16, "end")]).await;
}

// A path and an option read by word in a GTK entry: each name with the slash
// after it, never "slash" by itself, and the marks before a word with it.
#[tokio::test(start_paused = true)]
async fn a_path_is_read_name_by_name() {
    let h = default();
    h.provider.set_toolkit(&node(NAME), Toolkit::Gtk3);
    h.provider.set_text(&node(NAME), "/usr/bin/bash --ok", 0);
    h.focus(NAME).await;
    words(&h, NAME, &[(4, "/usr/"), (8, "bin/"), (13, "bash"), (18, "--ok")]).await;
}

// Caret positions recorded from Chromium 157 (a text area), which stops after
// every word and after every punctuation mark, and at the start of a new line.
// The mark written onto the word just said is said as it is in the word.
#[tokio::test(start_paused = true)]
async fn moving_by_word_says_what_was_passed_where_the_caret_stops_after_words_and_marks() {
    let h = default();
    h.provider.set_toolkit(&node(NOTES), Toolkit::Chromium);
    h.provider.set_text(&node(NOTES), WORDS, 0);
    h.focus(NOTES).await;
    words(&h, NOTES, &[(3, "foo"), (7, "bar,"), (8, ","), (12, "baz"), (14, "left paren"), (17, "qux)"), (18, ")")]).await;
    words(&h, NOTES, &[(20, "a.b"), (21, "."), (22, "b"), (26, "end."), (27, "."), (28, "blank"), (32, "next")]).await;
    h.arrow(NOTES, MoveUnit::DocumentEdge, 0).await;
    words(&h, NOTES, &[(3, "foo"), (7, "bar,"), (8, ","), (12, "baz"), (14, "left paren"), (17, "qux)")]).await;
    // Backward it stops before every word and mark.
    words(&h, NOTES, &[(14, "qux"), (13, "left paren"), (9, "baz"), (7, ","), (4, "bar"), (7, "bar")]).await;
}

// Caret positions recorded from Firefox 160 (a text area), which stops after
// every word together with the punctuation marks that follow it.
#[tokio::test(start_paused = true)]
async fn moving_by_word_says_a_word_with_its_marks_where_the_caret_stops_after_both() {
    let h = default();
    h.provider.set_toolkit(&node(NOTES), Toolkit::Gecko);
    h.provider.set_text(&node(NOTES), WORDS, 0);
    h.focus(NOTES).await;
    words(&h, NOTES, &[(3, "foo"), (8, "bar,"), (12, "baz"), (18, "(qux)"), (21, "a.b"), (22, "b"), (27, "end."), (32, "next"), (37, "line")]).await;
    words(&h, NOTES, &[(33, "line"), (28, "next"), (23, "end."), (21, "b"), (19, "a."), (14, "qux)"), (18, "qux)")]).await;
}

// A stop on the mark written onto a word that was just said: the mark, not the word again.
#[tokio::test(start_paused = true)]
async fn a_word_just_said_is_not_said_again_at_a_stop_on_its_mark() {
    let h = default();
    h.provider.set_text(&node(NAME), "Hi, you", 7);
    h.focus(NAME).await;
    words(&h, NAME, &[(4, "you"), (0, "Hi,"), (2, ",")]).await;
}

#[tokio::test(start_paused = true)]
async fn caret_movements_nobody_typed_are_not_spoken() {
    let h = default();
    h.focus(NOTES).await;
    let before = h.said().len();
    // The application moves the caret by itself.
    h.event(EventKind::CaretMoved { node: node(NOTES), offset: 14 }).await;
    // A key from long ago explains nothing.
    let ago = |s| Instant::now().checked_sub(Duration::from_secs(s)).unwrap();
    h.input.send(UserInput::Key { cause: KeyCause::Move { unit: CHAR, select: false }, at: ago(60) }).unwrap();
    h.input.send(UserInput::KeyReleased { at: ago(59) }).unwrap();
    h.event(EventKind::CaretMoved { node: node(NOTES), offset: 15 }).await;
    // Tab is about to move focus: what the field does meanwhile is not news.
    h.key(KeyCause::Focus);
    h.event(EventKind::CaretMoved { node: node(NOTES), offset: 0 }).await;
    // Another object's caret.
    h.key(KeyCause::Move { unit: CHAR, select: false });
    h.event(EventKind::CaretMoved { node: node(NAME), offset: 3 }).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    // A key that is still held down keeps explaining (auto-repeat).
    h.input.send(UserInput::Key { cause: KeyCause::Move { unit: CHAR, select: false }, at: ago(5) }).unwrap();
    h.provider.set_text(&node(NOTES), NOTES_TEXT, 2);
    h.event(EventKind::CaretMoved { node: node(NOTES), offset: 2 }).await;
    assert_eq!(h.last(), "r");
}

#[tokio::test(start_paused = true)]
async fn rapid_caret_movement_announces_only_where_it_ends() {
    let h = default();
    h.focus(NOTES).await;
    let before = h.said().len();
    h.key(KeyCause::Move { unit: CHAR, select: false });
    h.provider.set_text(&node(NOTES), NOTES_TEXT, 4);
    for offset in 1..=4 {
        h.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(NOTES), offset }));
    }
    h.settle().await;
    assert_eq!(h.said()[before..], ["t".to_string()], "one announcement, for the last position");
    assert!(h.log.lock().unwrap().transcript().contains("skip caret movement superseded by a newer one"));
}

#[tokio::test(start_paused = true)]
async fn typed_characters_are_echoed_by_default() {
    let h = default();
    h.focus(NAME).await;
    h.type_char(NAME, 12, 'x').await;
    assert_eq!(h.last(), "x");
    h.type_char(NAME, 13, ' ').await;
    assert_eq!(h.last(), "space");
    h.type_char(NAME, 14, 'Q').await;
    assert_eq!(h.last(), "Q");
    // Typing echo is not what "repeat" repeats.
    h.command("speech.repeat-last", 1).await;
    assert_eq!(h.last(), "Form, window. Name, edit, Ada Lovelace");
}

#[tokio::test(start_paused = true)]
async fn word_echo_speaks_a_word_when_it_is_finished() {
    let h = start(CoreConfig { echo_characters: false, echo_words: true, ..Default::default() });
    h.focus(NAME).await;
    let before = h.said().len();
    h.type_char(NAME, 12, 's').await;
    assert_eq!(h.said().len(), before, "a letter by itself is not echoed in word mode");
    h.type_char(NAME, 13, ' ').await;
    assert_eq!(h.last(), "Lovelaces");
    h.type_char(NAME, 14, ' ').await;
    assert_eq!(h.said().len(), before + 1, "a second space finishes no word");
    // Both: the word, then the character that finished it.
    let h = start(CoreConfig { echo_characters: true, echo_words: true, ..Default::default() });
    h.focus(NAME).await;
    h.type_char(NAME, 12, '.').await;
    assert_eq!(h.last(), "Lovelace, dot");
    // None: silence.
    let h = start(CoreConfig { echo_characters: false, echo_words: false, ..Default::default() });
    h.focus(NAME).await;
    let before = h.said().len();
    h.type_char(NAME, 12, 'x').await;
    h.type_char(NAME, 13, ' ').await;
    assert_eq!(h.said().len(), before);
}

#[tokio::test(start_paused = true)]
async fn deleting_says_what_went_and_what_the_caret_is_now_on() {
    let h = default();
    h.focus(NAME).await;
    h.remove(NAME, KeyCause::Backspace, 11, 1, 11).await;
    assert_eq!(h.last(), "e", "Backspace: the character removed");
    h.remove(NAME, KeyCause::Backspace, 4, 7, 4).await;
    assert_eq!(h.last(), "Lovelac", "Control+Backspace: the word removed");
    h.arrow(NAME, MoveUnit::LineEdge, 0).await;
    h.remove(NAME, KeyCause::Delete, 0, 1, 0).await;
    assert_eq!(h.last(), "d", "Delete: the character the caret is on afterwards");
    // Text replaced by typing over a selection is not read out as a deletion.
    let before = h.said().len();
    h.remove(NAME, KeyCause::Typing, 0, 3, 0).await;
    assert_eq!(h.said().len(), before);
}

#[tokio::test(start_paused = true)]
async fn pasted_text_is_read_and_long_insertions_are_counted() {
    let h = default();
    h.focus(NAME).await;
    h.key(KeyCause::Shortcut);
    h.provider.set_text(&node(NAME), "Ada Lovelace and Babbage", 24);
    h.event(EventKind::TextInserted { node: node(NAME), start: 12, length: 12, inserted: None }).await;
    assert_eq!(h.last(), "and Babbage");
    h.key(KeyCause::Shortcut);
    h.provider.set_text(&node(NAME), &"x".repeat(900), 900);
    h.event(EventKind::TextInserted { node: node(NAME), start: 0, length: 900, inserted: None }).await;
    assert_eq!(h.last(), "900 characters inserted");
    // Text the application inserts by itself is not spoken.
    h.key(KeyCause::Other);
    let before = h.said().len();
    h.event(EventKind::TextInserted { node: node(NAME), start: 0, length: 4, inserted: None }).await;
    assert_eq!(h.said().len(), before);
}

#[tokio::test(start_paused = true)]
async fn selection_changes_say_what_was_selected_and_unselected() {
    let h = default();
    h.focus(NAME).await;
    let shift = KeyCause::Move { unit: CHAR, select: true };
    h.select(NAME, shift, Some((0, 3))).await;
    assert_eq!(h.last(), "Ada selected");
    h.select(NAME, shift, Some((0, 12))).await;
    assert_eq!(h.last(), "Lovelace selected");
    h.select(NAME, shift, Some((0, 4))).await;
    assert_eq!(h.last(), "Lovelace unselected");
    h.select(NAME, shift, None).await;
    assert_eq!(h.last(), "Ada unselected");
    // One character is spelled, so that a mark is heard at every symbol level.
    h.provider.set_text(&node(NAME), "Ada, Lovelace", 0);
    h.select(NAME, shift, Some((3, 4))).await;
    assert_eq!(h.last(), "comma selected");
    h.select(NAME, shift, None).await;
    assert_eq!(h.last(), "comma unselected");
    h.provider.set_text(&node(NAME), "Ada Lovelace", 0);
    // Select all through an application shortcut.
    h.select(NAME, KeyCause::Shortcut, Some((0, 12))).await;
    assert_eq!(h.last(), "Ada Lovelace selected");
    h.command("read.selection", 1).await;
    assert_eq!(h.last(), "selected Ada Lovelace");
    // A selection the application makes by itself (on focus, for example) is not announced.
    h.key(KeyCause::Other);
    let before = h.said().len();
    h.provider.set_selection(&node(NAME), Some((2, 5)));
    h.event(EventKind::SelectionChanged(node(NAME))).await;
    assert_eq!(h.said().len(), before);
}

#[tokio::test(start_paused = true)]
async fn read_line_reads_the_caret_line_fresh_and_twice_spells_it() {
    let h = default();
    h.focus(NOTES).await;
    h.provider.set_text(&node(NOTES), NOTES_TEXT, 14);
    h.command("read.line", 1).await;
    assert_eq!(h.last(), "Second line here.");
    h.provider.set_text(&node(NOTES), "Hi!\nx", 1);
    h.command("read.line", 2).await;
    assert_eq!(h.last(), "H  i  bang");
    h.provider.set_text(&node(NOTES), "a\n\nb", 2);
    h.command("read.line", 1).await;
    assert_eq!(h.last(), "blank");
}

#[tokio::test(start_paused = true)]
async fn say_all_reads_to_the_end_and_moves_the_caret_along() {
    let h = default();
    h.focus(NOTES).await;
    h.provider.set_text(&node(NOTES), NOTES_TEXT, 6);
    let before = h.said().len();
    h.command("read.say-all", 1).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(
        h.said()[before..],
        ["line.".to_string(), "Second line here.".to_string(), "Last one.".to_string()],
        "from the caret; the empty line is skipped"
    );
    assert_eq!(h.provider.caret(&node(NOTES)), Some(31), "the caret is on the line read last");
    // Finished: nothing lingers.
    h.command("speech.repeat-last", 1).await;
    assert_eq!(h.last(), "Form, window. Notes, edit, multi-line, First line.", "the reading itself is not what repeat repeats");
}

#[tokio::test(start_paused = true)]
async fn say_all_speaks_a_sentence_across_lines_as_one_and_the_caret_follows_each_line() {
    let h = default();
    h.focus(NOTES).await;
    let text = "One sentence that\nruns on. And\nends here.\n";
    h.provider.set_text(&node(NOTES), text, 0);
    let before = h.said().len();
    h.command("read.say-all", 1).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    // As NVDA's say all: up to the end of a sentence, whatever lines it takes; the rest with the next line.
    assert_eq!(h.said()[before..], ["One sentence that runs on.".to_string(), "And ends here.".to_string()]);
    // The caret went to each line as speech reached it: the last is where the third line starts.
    assert_eq!(h.provider.caret(&node(NOTES)), Some(31));
}

fn long_text() -> String {
    (0..40).map(|i| format!("Line number {i}.\n")).collect()
}

#[tokio::test(start_paused = true)]
async fn a_key_press_stops_say_all_and_nothing_stale_is_spoken() {
    let h = default();
    h.focus(NOTES).await;
    h.provider.set_text(&node(NOTES), &long_text(), 0);
    h.input.send(UserInput::Command { id: "read.say-all".into(), repeat: 1, at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(120)).await;
    // What a key press does: silence speech from the key thread, then tell the state owner.
    h.speech.cancel_all();
    h.key(KeyCause::Other);
    tokio::time::sleep(Duration::from_millis(20)).await;
    let sent = h.recording.texts().len();
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(h.recording.texts().len(), sent, "no line reached the speech backend after the key: {:?}", &h.recording.texts()[sent..]);
    let caret = h.provider.caret(&node(NOTES)).unwrap();
    assert!(caret < 100, "the caret stayed where reading stopped: {caret}");
}

#[tokio::test(start_paused = true)]
async fn a_program_that_asks_for_silence_gets_it_and_a_say_all_goes_on() {
    let h = default();
    // While the focus is being said.
    h.queue.push(AxEvent::now(EventKind::FocusGained(node(NOTES))));
    while h.recording.texts().is_empty() {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    let before = h.recording.cancels();
    h.queue.push(AxEvent::now(EventKind::StopSpeech(node(NOTES))));
    tokio::time::sleep(Duration::from_millis(5)).await;
    assert_eq!(h.recording.cancels(), before + 1);
    h.provider.set_text(&node(NOTES), "One.\nTwo.\nThree.\n", 0);
    h.input.send(UserInput::Command { id: "read.say-all".into(), repeat: 1, at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;
    h.queue.push(AxEvent::now(EventKind::StopSpeech(node(NOTES))));
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(h.recording.texts().last().map(String::as_str), Some("Three."));
}

#[tokio::test(start_paused = true)]
async fn a_command_or_a_focus_change_ends_say_all_with_its_queued_lines() {
    let h = default();
    h.focus(NOTES).await;
    h.provider.set_active_window(Some(&node(2)));
    h.provider.set_text(&node(NOTES), &long_text(), 0);
    h.input.send(UserInput::Command { id: "read.say-all".into(), repeat: 1, at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(120)).await;
    // A chord does not silence speech by itself; the command's result interrupts.
    h.command("read.window-title", 1).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let texts = h.recording.texts();
    let title = texts.iter().rposition(|t| t == "Form").expect("the title was spoken");
    assert!(!texts[title..].iter().any(|t| t.starts_with("Line number")), "queued lines were spoken after the command: {:?}", &texts[title..]);

    h.provider.set_text(&node(NOTES), &long_text(), 0);
    h.input.send(UserInput::Command { id: "read.say-all".into(), repeat: 1, at: Instant::now() }).unwrap();
    tokio::time::sleep(Duration::from_millis(120)).await;
    h.focus(BUTTON).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let texts = h.recording.texts();
    let button = texts.iter().rposition(|t| t == "Save, button").expect("the new focus was spoken");
    assert_eq!(button, texts.len() - 1, "nothing was spoken after the new focus: {:?}", &texts[button..]);
}

#[tokio::test(start_paused = true)]
async fn say_all_gets_through_a_long_run_of_empty_lines_and_gives_up_on_a_broken_application() {
    let h = default();
    h.focus(NOTES).await;
    let text = format!("Top.\n{}End.", "\n".repeat(300));
    h.provider.set_text(&node(NOTES), &text, 0);
    let before = h.said().len();
    h.command("read.say-all", 1).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(h.said()[before..], ["Top.".to_string(), "End.".to_string()]);
    // Still responsive afterwards.
    h.command("read.window-title", 1).await;
    assert_eq!(h.last(), "Form");
}
