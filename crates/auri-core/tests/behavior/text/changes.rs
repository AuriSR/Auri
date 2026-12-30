//! Text behavior at its edges: changes handled late, offsets that cannot be, text
//! that goes away, spin buttons, fields hidden while focused, held keys.
use crate::support::text as support;
use support::*;

#[tokio::test(start_paused = true)]
async fn deletions_handled_late_still_name_the_right_characters() {
    let h = default();
    h.focus(NAME).await;
    h.provider.set_text(&node(NAME), "abcdef", 3);
    h.command("read.line", 1).await;
    // Two Backspaces arrive before either is handled: the application's text is already "adef".
    h.key(KeyCause::Backspace);
    h.provider.set_text(&node(NAME), "adef", 1);
    h.queue.push(AxEvent::now(EventKind::TextDeleted { node: node(NAME), start: 2, length: 1, removed: None }));
    h.queue.push(AxEvent::now(EventKind::TextDeleted { node: node(NAME), start: 1, length: 1, removed: None }));
    tokio::time::sleep(Duration::from_secs(1)).await;
    let log = h.log.lock().unwrap().transcript();
    assert!(log.contains("say  \"c\"") || h.recording.texts().contains(&"c".to_string()), "first removed character: {log}");
    assert_eq!(h.last(), "b", "the second one is b, not what the newer text has at that place");
}

#[tokio::test(start_paused = true)]
async fn text_of_a_window_that_lost_focus_is_no_longer_followed() {
    let h = default();
    h.focus(NAME).await;
    h.event(EventKind::WindowDeactivated(node(2))).await;
    assert_eq!(h.provider.text_watch(), None);
    let before = h.said().len();
    // The user types elsewhere; the old field changes by itself.
    h.key(KeyCause::Typing);
    h.event(EventKind::TextInserted { node: node(NAME), start: 0, length: 1, inserted: None }).await;
    assert_eq!(h.said().len(), before);
}

#[tokio::test(start_paused = true)]
async fn events_with_impossible_offsets_are_ignored() {
    let h = default();
    h.focus(NAME).await;
    let before = h.said().len();
    h.key(KeyCause::Typing);
    h.event(EventKind::TextInserted { node: node(NAME), start: i32::MAX, length: i32::MAX, inserted: None }).await;
    h.event(EventKind::TextInserted { node: node(NAME), start: -5, length: 1, inserted: None }).await;
    h.key(KeyCause::Backspace);
    h.event(EventKind::TextDeleted { node: node(NAME), start: i32::MAX, length: 2, removed: None }).await;
    h.event(EventKind::TextDeleted { node: node(NAME), start: -1, length: 1, removed: None }).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    h.type_char(NAME, 12, 'x').await;
    assert_eq!(h.last(), "x", "the state owner is still running");
}

#[tokio::test(start_paused = true)]
async fn text_is_forgotten_when_its_object_or_application_goes_away() {
    let h = default();
    h.focus(NAME).await;
    h.event(EventKind::Defunct(node(NAME))).await;
    assert_eq!(h.provider.text_watch(), None);
    h.command("read.line", 1).await;
    assert_eq!(h.last(), "No text here");
}

#[tokio::test(start_paused = true)]
async fn lines_reported_without_their_line_break_read_the_same() {
    let h = default();
    h.provider.set_lines_without_break(true);
    h.focus(NOTES).await;
    h.arrow(NOTES, MoveUnit::LineEdge, 11).await;
    assert_eq!(h.last(), "blank", "the end of a line");
    h.provider.set_text(&node(NOTES), NOTES_TEXT, 0);
    let before = h.said().len();
    h.command("read.say-all", 1).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(h.said()[before..], ["First line.".to_string(), "Second line here.".to_string(), "Last one.".to_string()]);
}

#[tokio::test(start_paused = true)]
async fn a_spin_button_says_its_value_once_when_it_gains_focus() {
    let h = default();
    h.focus(COPIES).await;
    // Its value and its text are the same thing.
    assert_eq!(h.last(), "Form, window. Copies, spin button, 2");
}

#[tokio::test(start_paused = true)]
async fn stepping_a_spin_button_says_the_new_value_once() {
    let h = default();
    h.focus(COPIES).await;
    let before = h.said().len();
    // Up: the application replaces the text, moves the caret, and reports the new value.
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false });
    h.provider.set_text(&node(COPIES), "3", 1);
    h.provider.update(&node(COPIES), |s| s.value = Some(Value { current: 3.0, minimum: 1.0, maximum: 10.0, text: None }));
    h.queue.push(AxEvent::now(EventKind::TextDeleted { node: node(COPIES), start: 0, length: 1, removed: None }));
    h.queue.push(AxEvent::now(EventKind::TextInserted { node: node(COPIES), start: 0, length: 1, inserted: None }));
    h.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(COPIES), offset: 1 }));
    h.event(EventKind::Changed(node(COPIES))).await;
    assert_eq!(h.one_new(before), "3");
}

#[tokio::test(start_paused = true)]
async fn moving_within_the_text_of_a_spin_button_still_reads_characters() {
    let h = default();
    h.focus(COPIES).await;
    let before = h.said().len();
    h.arrow(COPIES, MoveUnit::Character, 0).await;
    assert_eq!(h.one_new(before), "2");
}

#[tokio::test(start_paused = true)]
async fn a_field_that_was_hidden_while_it_had_focus_does_not_say_what_was_removed() {
    let h = default();
    // "Show password" is on: the field shows its content when it gains focus.
    h.provider.set_text(&node(UNMARKED), "hunter2", 7);
    h.focus(UNMARKED).await;
    assert!(h.last().contains("hunter2"));
    let before = h.said().len();
    // The content is hidden again without focus moving, and the user presses Backspace.
    h.key(KeyCause::Backspace);
    h.provider.set_text(&node(UNMARKED), "●●●●●●", 6);
    h.queue.push(AxEvent::now(EventKind::TextDeleted { node: node(UNMARKED), start: 6, length: 1, removed: None }));
    h.event(EventKind::CaretMoved { node: node(UNMARKED), offset: 6 }).await;
    assert_eq!(h.one_new(before), "star");
    assert!(!h.everything().contains("\"2\""), "{}", h.everything());
}

#[tokio::test(start_paused = true)]
async fn what_was_removed_is_said_before_the_line_is_read_again() {
    // An application that takes its time to say what the line is now.
    let h = default();
    h.focus(NAME).await;
    h.provider.set_text(&node(NAME), "abcdef", 3);
    h.command("read.line", 1).await;
    h.provider.set_line_delay(Duration::from_millis(400));
    let soon = |h: &Harness, start: i32, length: i32, removed: Option<&str>| {
        let removed = removed.and_then(|text| auri_ax::ChangedText::new(text, length));
        h.queue.push(AxEvent::now(EventKind::TextDeleted { node: node(NAME), start, length, removed }));
        tokio::time::sleep(Duration::from_millis(50))
    };
    // It tells itself what it removed, which is what stood there: the field is not hidden.
    h.key(KeyCause::Backspace);
    h.provider.set_text(&node(NAME), "abdef", 2);
    soon(&h, 2, 1, Some("c")).await;
    assert_eq!(h.last(), "c");
    tokio::time::sleep(Duration::from_millis(600)).await;
    // Delete: the character that came to the caret, from the line as it was with the other taken out.
    h.key(KeyCause::Delete);
    h.provider.set_text(&node(NAME), "abef", 2);
    soon(&h, 2, 1, Some("d")).await;
    assert_eq!(h.last(), "e");
    tokio::time::sleep(Duration::from_millis(600)).await;
    // Several at once.
    h.key(KeyCause::Backspace);
    h.provider.set_text(&node(NAME), "ef", 0);
    soon(&h, 0, 2, Some("ab")).await;
    assert_eq!(h.last(), "ab");
    tokio::time::sleep(Duration::from_millis(600)).await;
    // The line was read again meanwhile: what the application changed beside is known.
    h.provider.set_text(&node(NAME), "xy", 1);
    h.key(KeyCause::Backspace);
    let before = h.said().len();
    // One it tells otherwise than it was: the field may be hidden now, and is read first.
    soon(&h, 1, 1, Some("●")).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn what_was_removed_of_a_text_of_several_lines_is_said_at_once_whatever_the_application_tells() {
    // Only a field of one line can come to be hidden.
    let h = default();
    h.focus(NOTES).await;
    h.provider.set_line_delay(Duration::from_millis(400));
    let before = h.said().len();
    h.key(KeyCause::Backspace);
    h.provider.set_text(&node(NOTES), "First lne.\nSecond line here.\nLast one.", 7);
    h.queue.push(AxEvent::now(EventKind::TextDeleted { node: node(NOTES), start: 7, length: 1, removed: None }));
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(h.said()[before..], ["i"]);
}

#[tokio::test(start_paused = true)]
async fn a_field_hidden_while_it_had_focus_says_nothing_of_it_though_the_application_tells_it() {
    let h = default();
    h.provider.set_text(&node(UNMARKED), "hunter2", 7);
    h.focus(UNMARKED).await;
    let before = h.said().len();
    h.key(KeyCause::Backspace);
    h.provider.set_text(&node(UNMARKED), "●●●●●●", 6);
    h.event(EventKind::TextDeleted { node: node(UNMARKED), start: 6, length: 1, removed: auri_ax::ChangedText::new("●", 1) }).await;
    assert_eq!(h.one_new(before), "star");
}

#[tokio::test(start_paused = true)]
async fn the_report_of_a_spin_button_says_its_value_once_and_as_it_is_shown() {
    let h = default();
    // The field shows two decimals; the number alone would be "5".
    h.provider.update(&node(COPIES), |s| s.value = Some(Value { current: 5.0, minimum: 1.0, maximum: 10.0, text: None }));
    h.provider.set_text(&node(COPIES), "5.00", 4);
    h.focus(COPIES).await;
    assert_eq!(h.last(), "Form, window. Copies, spin button, 5.00");
    h.command("read.focus", 1).await;
    assert_eq!(h.last(), "Copies, spin button, 5.00");
}

#[tokio::test(start_paused = true)]
async fn what_the_user_must_hear_at_start_is_not_silenced_by_a_key() {
    let h = start(CoreConfig {
        startup_notices: vec!["Some window is not accessible".into()],
        must_hear_notices: vec!["Automation is on: programs may control Auri".into()],
        ..Default::default()
    });
    // A key is pressed while the first words are being spoken.
    tokio::time::sleep(Duration::from_millis(10)).await;
    h.speech.cancel_all();
    tokio::time::sleep(Duration::from_secs(2)).await;
    let log = h.log.lock().unwrap();
    let fate = |text: &str| log.entries().find(|e| matches!(&e.kind, auri_core::EntryKind::Say(t) if t == text)).and_then(|e| e.fate);
    assert_eq!(fate("Automation is on: programs may control Auri"), Some(auri_speech::Fate::Spoken));
    assert_eq!(fate("Some window is not accessible"), Some(auri_speech::Fate::Cancelled));
}

#[tokio::test(start_paused = true)]
async fn held_backspace_names_every_character_with_the_caret_reports_in_between() {
    let h = default();
    h.focus(NAME).await;
    h.provider.set_text(&node(NAME), "abcdef", 6);
    h.command("read.line", 1).await;
    let before = h.said().len();
    // Three Backspaces wait, each with its caret report; the application's text is already "abc".
    h.key(KeyCause::Backspace);
    h.provider.set_text(&node(NAME), "abc", 3);
    for at in [5, 4, 3] {
        h.queue.push(AxEvent::now(EventKind::TextDeleted { node: node(NAME), start: at, length: 1, removed: None }));
        h.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(NAME), offset: at }));
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(h.said()[before..], ["f", "e", "d"]);
}

#[tokio::test(start_paused = true)]
async fn a_line_that_could_not_be_read_is_not_called_blank() {
    let h = default();
    h.focus(NOTES).await;
    let before = h.said().len();
    // The application stops answering, and the user presses Down.
    h.provider.set_unresponsive(auri_testkit::APP, true);
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false });
    // The second line: not the one remembered from when the field gained focus.
    h.event(EventKind::CaretMoved { node: node(NOTES), offset: 14 }).await;
    let said = h.said()[before..].to_vec();
    assert!(!said.contains(&"blank".to_string()), "{said:?}");
    assert!(said.iter().any(|s| s.contains("not responding")), "{said:?}");
}

#[tokio::test(start_paused = true)]
async fn a_hidden_field_that_could_not_be_asked_is_still_called_hidden() {
    let h = default();
    h.provider.set_text(&node(PASSWORD), "secret", 0);
    h.focus(PASSWORD).await;
    let before = h.said().len();
    h.provider.set_unresponsive(auri_testkit::APP, true);
    h.key(KeyCause::Move { unit: MoveUnit::Line, select: false });
    h.event(EventKind::CaretMoved { node: node(PASSWORD), offset: 0 }).await;
    assert_eq!(h.said()[before..], ["hidden"]);
}

#[tokio::test(start_paused = true)]
async fn a_removed_character_the_remembered_line_does_not_hold_is_still_named() {
    let h = default();
    h.focus(NAME).await;
    h.provider.set_text(&node(NAME), "abcdef", 3);
    h.command("read.line", 1).await;
    // The application removes a character outside the line that was read
    // (a Backspace at the start of a line takes one of the line before),
    // and tells which: it is named, never counted.
    h.key(KeyCause::Backspace);
    h.event(EventKind::TextDeleted { node: node(NAME), start: 40, length: 1, removed: auri_ax::ChangedText::new("ç", 1) }).await;
    assert_eq!(h.last(), "ç");
    // Where the remembered line holds it, the line says which: one toolkit tells spaces for characters.
    h.provider.set_text(&node(NAME), "abcdef", 3);
    h.command("read.line", 1).await;
    h.key(KeyCause::Backspace);
    h.provider.set_text(&node(NAME), "acdef", 1);
    h.event(EventKind::TextDeleted { node: node(NAME), start: 1, length: 1, removed: auri_ax::ChangedText::new(" ", 1) }).await;
    assert_eq!(h.last(), "b");
    // One it did not tell, and no line holds: nothing is said, and no count.
    let before = h.said().len();
    h.key(KeyCause::Backspace);
    h.event(EventKind::TextDeleted { node: node(NAME), start: 40, length: 1, removed: None }).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    assert!(h.said().iter().all(|s| !s.contains("deleted")), "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn what_was_removed_from_a_hidden_field_is_never_said_though_the_application_told_it() {
    let h = default();
    h.provider.set_text(&node(PASSWORD), "secret", 6);
    h.focus(PASSWORD).await;
    let before = h.said().len();
    h.key(KeyCause::Backspace);
    h.provider.set_text(&node(PASSWORD), "secre", 5);
    h.event(EventKind::TextDeleted { node: node(PASSWORD), start: 5, length: 1, removed: auri_ax::ChangedText::new("t", 1) }).await;
    assert!(h.said()[before..].iter().all(|said| said != "t"), "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn a_character_typed_into_a_box_that_is_emptied_at_once_is_still_said() {
    // An online editor takes its keys in an empty box, and empties it again as soon as a character
    // comes into it: when the box is read, the character is no longer there.
    let h = default();
    h.provider.set_text(&node(NAME), "", 0);
    h.focus(NAME).await;
    h.key(KeyCause::Typing);
    h.event(EventKind::TextInserted { node: node(NAME), start: 0, length: 1, inserted: auri_ax::ChangedText::new("x", 1) }).await;
    assert_eq!(h.last(), "x");
    // The box being emptied is no deletion the user made: nothing is said of it.
    let before = h.said().len();
    h.event(EventKind::TextDeleted { node: node(NAME), start: 0, length: 1, removed: auri_ax::ChangedText::new("x", 1) }).await;
    assert_eq!(h.said().len(), before, "{:?}", h.said());
    // Never of a hidden field.
    h.provider.set_text(&node(PASSWORD), "", 0);
    h.focus(PASSWORD).await;
    h.key(KeyCause::Typing);
    h.event(EventKind::TextInserted { node: node(PASSWORD), start: 0, length: 1, inserted: auri_ax::ChangedText::new("s", 1) }).await;
    assert_ne!(h.last(), "s");
}

#[tokio::test(start_paused = true)]
async fn a_title_that_follows_what_is_typed_is_not_said_and_one_given_by_a_command_is() {
    let h = default();
    h.focus(NOTES).await;
    let n = h.said().len();
    let titled = async |title: &str| {
        h.provider.update(&node(2), |s| s.name = title.into());
        h.event(EventKind::Changed(node(2))).await;
    };
    h.type_char(NOTES, 0, 'a').await;
    titled("a (Draft) - Text Editor").await;
    h.remove(NOTES, KeyCause::Backspace, 0, 1, 0).await;
    titled("New Document (Draft) - Text Editor").await;
    assert!(!h.said()[n..].iter().any(|s| s.contains("Draft")), "{:?}", h.said());
    // Saved: Control+S.
    h.key(KeyCause::Shortcut);
    titled("notes.txt - Text Editor").await;
    assert_eq!(h.last(), "notes.txt - Text Editor");
}

#[tokio::test(start_paused = true)]
async fn a_caret_that_moves_while_the_text_is_being_read_with_the_focus_is_not_lost() {
    // A window that opens as the user presses Down: its text is read before the caret moves, or just after.
    let text = "First line.\nSecond line here.\nLast one.";
    for moved_before_it_was_read in [false, true] {
        let h = default();
        h.provider.set_line_delay(Duration::from_millis(100));
        if moved_before_it_was_read {
            h.provider.set_text(&node(NOTES), text, 12);
        }
        h.provider.set_focus(&node(NOTES));
        h.queue.push(AxEvent::now(EventKind::FocusGained(node(NOTES))));
        tokio::time::sleep(Duration::from_millis(30)).await;
        assert_eq!(h.provider.text_expected(), Some(node(NOTES)), "its caret is asked for before it is read");
        h.key(KeyCause::Move { unit: MoveUnit::Line, select: false });
        h.provider.set_text(&node(NOTES), text, 12);
        h.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(NOTES), offset: 12 }));
        tokio::time::sleep(Duration::from_secs(1)).await;
        let said = h.said();
        assert_eq!(said.iter().filter(|s| s.contains("Second line here.")).count(), 1, "{said:?}");
        assert_eq!(h.provider.text_expected(), None, "it is watched now");
    }
}
