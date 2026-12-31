//! What a display does by itself and at its keys, as NVDA has it: it scrolls
//! on, shows what is said in place of the focus, says what its keys go to,
//! and changes its settings by command. Against the in-memory provider.
use crate::support::page;
use auri_braille::Key;
use auri_control::{BrailleMessages, BrailleSettings, BrailleTether, RoutingMovesCaret, SettingValue};
use page::*;

const FIELD: u32 = 60;
const DIALOG: u32 = 61;
const YES: u32 = 63;

/// A window beside the page with a field of two lines, and a dialog that
/// asks something, on a display of 40 cells.
async fn window(braille: BrailleSettings) -> Harness {
    let h = start_as(CoreConfig { announce_lifecycle: false, read_on_load: false, braille, ..Default::default() });
    let p = &h.provider;
    let field = p.add(node(FIELD), Some(&node(2)), Role::Entry, "Notes", &[State::Focusable, State::Editable, State::MultiLine]);
    p.set_text(&field, "One line.\nAnother line.\nThe last.", 0);
    let dialog = p.add(node(DIALOG), Some(&node(1)), Role::Dialog, "Leave", &[State::Modal]);
    p.add(node(62), Some(&dialog), Role::Label, "Save the changes?", &[]);
    p.add(node(YES), Some(&dialog), Role::Button, "Yes", &[State::Focusable]);
    h.connect_display(40).await;
    h
}

async fn seconds(n: u64) {
    tokio::time::sleep(Duration::from_secs(n)).await;
}

/// The application puts the caret where Auri asked.
async fn caret_is_told(h: &Harness) {
    let offset = h.provider.caret(&node(FIELD)).unwrap();
    h.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(FIELD), offset }));
    tokio::time::sleep(Duration::from_millis(300)).await;
}

#[tokio::test(start_paused = true)]
async fn the_display_scrolls_by_itself_until_the_text_ends_or_a_line_key_is_pressed() {
    let h = window(BrailleSettings { auto_scroll_rate: 20, ..Default::default() }).await;
    h.focus(FIELD).await;
    assert_eq!(h.braille(), "One line.");
    h.command("braille.auto-scroll").await;
    assert_eq!(h.last(), "Automatic scrolling enabled");
    // The message has its time, and then the window has its own: 40 cells at 20 a second.
    seconds(5).await;
    caret_is_told(&h).await;
    assert_eq!(h.provider.caret(&node(FIELD)), Some(0), "the message was shown meanwhile");
    seconds(2).await;
    caret_is_told(&h).await;
    assert_eq!(h.braille(), "Another line.");
    h.display_key(Key::LineUp).await;
    caret_is_told(&h).await;
    seconds(10).await;
    assert_eq!(h.braille(), "One line.");
}

#[tokio::test(start_paused = true)]
async fn the_desktop_is_kept_awake_while_the_display_scrolls_and_for_a_while_after_its_keys() {
    let h = window(BrailleSettings { auto_scroll_rate: 1, ..Default::default() }).await;
    h.focus(FIELD).await;
    h.command("braille.auto-scroll").await;
    assert_eq!(*h.reading_on.lock().unwrap(), [true]);
    h.command("braille.auto-scroll").await;
    assert_eq!(*h.reading_on.lock().unwrap(), [true, false]);
    h.display_key(Key::PanForward).await;
    assert_eq!(*h.reading_on.lock().unwrap(), [true, false, true]);
    // Nobody reads any more: the desktop may go to sleep, without anything else happening.
    seconds(70).await;
    assert_eq!(*h.reading_on.lock().unwrap(), [true, false, true, false]);
}

#[tokio::test(start_paused = true)]
async fn the_keys_go_on_through_lines_that_look_the_same() {
    let h = window(BrailleSettings::default()).await;
    h.provider.set_text(&node(FIELD), "One.\n\n\n\nFive.", 5);
    h.focus(FIELD).await;
    for caret in [6, 7, 8] {
        h.display_key(Key::PanForward).await;
        caret_is_told(&h).await;
        assert_eq!(h.provider.caret(&node(FIELD)), Some(caret));
    }
    assert_eq!(h.braille(), "Five.");
}

#[tokio::test(start_paused = true)]
async fn a_routing_key_that_sends_the_message_away_lets_the_display_scroll_on() {
    let h = window(BrailleSettings { auto_scroll_rate: 20, messages: BrailleMessages::Indefinitely, ..Default::default() }).await;
    h.focus(FIELD).await;
    h.command("braille.auto-scroll").await;
    seconds(10).await;
    assert_eq!(h.provider.caret(&node(FIELD)), Some(0), "it waits while the message is shown");
    h.display_key(Key::Route(0)).await;
    seconds(3).await;
    assert_eq!(h.provider.caret(&node(FIELD)), Some(10));
}

#[tokio::test(start_paused = true)]
async fn the_rate_of_scrolling_is_changed_by_command_said_and_kept() {
    let h = window(BrailleSettings::default()).await;
    h.command("braille.auto-scroll-faster").await;
    assert_eq!(h.last(), "Scroll rate 11");
    h.commands("braille.auto-scroll-slower", 2).await;
    assert_eq!(h.last(), "Scroll rate 9");
    assert_eq!(h.saved.lock().unwrap().last(), Some(&("braille.auto_scroll_rate", SettingValue::Integer(9))));
}

#[tokio::test(start_paused = true)]
async fn in_the_mode_that_shows_speech_the_display_shows_what_is_said_since_the_last_key() {
    let h = window(BrailleSettings { speech_output: true, ..Default::default() }).await;
    h.focus(FIELD).await;
    assert_eq!(h.braille(), "Example - Browser, window. Notes,");
    h.display_key(Key::PanForward).await;
    assert_eq!(h.braille(), "edit, multi-line, One line.");
    // A command that says something more is shown from its start.
    h.command("read.window-title").await;
    assert_eq!(h.braille(), "Example - Browser");
    // Back to following the cursors.
    h.command("braille.mode").await;
    assert_eq!(h.last(), "Braille mode: follow cursors");
    seconds(5).await;
    assert_ne!(h.braille(), "Example - Browser");
}

#[tokio::test(start_paused = true)]
async fn a_message_does_not_cover_what_is_said_once_the_display_shows_speech() {
    let h = window(BrailleSettings { messages: BrailleMessages::Indefinitely, ..Default::default() }).await;
    h.focus(FIELD).await;
    h.command("read.window-title").await;
    assert_eq!(h.braille(), "Example - Browser");
    h.command("braille.mode").await;
    assert_eq!(h.braille(), "Braille mode: display speech output");
}

#[tokio::test(start_paused = true)]
async fn at_the_end_of_a_text_its_paragraph_is_asked_for_once() {
    let h = window(BrailleSettings { by_paragraph: true, ..Default::default() }).await;
    h.provider.set_text(&node(FIELD), "One line.\nThe last.", 19);
    h.focus(FIELD).await;
    assert_eq!(h.braille(), "The last.");
    let reads = h.provider.text_reads();
    h.commands("braille.auto-scroll-faster", 3).await;
    assert_eq!(h.provider.text_reads(), reads);
}

#[tokio::test(start_paused = true)]
async fn what_a_dialog_asks_is_shown_after_the_dialog_for_as_long_as_the_focus_is_in_it() {
    let h = window(BrailleSettings { focus_context: auri_control::FocusContext::Fill, ..Default::default() }).await;
    h.focus(YES).await;
    assert_eq!(h.braille(), "Leave dlg Save the changes? Yes btn");
}

#[tokio::test(start_paused = true)]
async fn a_routing_key_says_the_character_it_goes_to_where_it_is_wanted() {
    let h = window(BrailleSettings { speak_on_routing: true, ..Default::default() }).await;
    h.focus(FIELD).await;
    let before = h.said().len();
    h.display_key(Key::Route(4)).await;
    assert_eq!(h.provider.caret(&node(FIELD)), Some(4));
    assert_eq!(h.said()[before..], ["l"]);
}

#[tokio::test(start_paused = true)]
async fn a_key_of_the_display_stops_speech_except_one_that_pans_where_the_user_wants_it_read_on() {
    for (interrupt_speech, reads_on) in [(true, false), (false, true)] {
        let h = window(BrailleSettings { interrupt_speech, ..Default::default() }).await;
        h.focus(LONG).await;
        let cancels = || h.recording.cancels();
        // Said for ten milliseconds.
        h.input.send(UserInput::Command { id: "read.window-title".into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(2)).await;
        let before = cancels();
        h.display_key(Key::PanForward).await;
        assert_eq!(cancels() == before, reads_on);
    }
}

#[tokio::test(start_paused = true)]
async fn settings_of_braille_are_changed_by_command_said_and_kept() {
    let h = window(BrailleSettings::default()).await;
    let mut said = Vec::new();
    for id in [
        "braille.show-cursor",
        "braille.cursor-shape",
        "braille.show-messages",
        "braille.show-selection",
        "braille.focus-context",
        "braille.routing-moves-caret",
        "braille.speak-on-routing",
        "braille.speak-on-navigating",
    ] {
        h.command(id).await;
        said.push(h.last());
    }
    assert_eq!(
        said,
        [
            "Show cursor: off",
            "Cursor shape for focus: Dot 8",
            "Show messages: Show indefinitely",
            "Show selection: off",
            "Focus context presentation: Always fill display",
            "Move system caret when routing review cursor: Only when tethered automatically",
            "Speak character when routing cursor in text: on",
            "Speak when navigating by line or paragraph: on",
        ]
    );
    let saved = h.saved.lock().unwrap().clone();
    assert_eq!(saved.first(), Some(&("braille.show_cursor", SettingValue::Bool(false))));
    assert!(saved.contains(&("braille.show_messages", SettingValue::Text("indefinitely".into()))));
}

#[tokio::test(start_paused = true)]
async fn the_object_the_auri_cursor_reviews_is_shown_with_what_it_is() {
    let h = window(BrailleSettings { tether: BrailleTether::Review, ..Default::default() }).await;
    h.provider.set_rect(&node(DIALOG), 0, 0, 600, 300);
    h.provider.set_rect(&node(YES), 10, 10, 60, 20);
    h.focus(YES).await;
    h.command("review.current-line").await;
    seconds(5).await;
    assert_eq!(h.braille(), "btn Yes");
    // It changes while it is reviewed.
    h.provider.update(&node(YES), |s| {
        s.role = Some(Role::ToggleButton);
        s.states = s.states.with(State::Pressed);
    });
    h.queue.push(AxEvent::now(EventKind::Changed(node(YES))));
    seconds(5).await;
    assert_eq!(h.braille(), "⢎⣿⡱ tgbtn Yes");
}

#[tokio::test(start_paused = true)]
async fn what_a_page_announces_is_shown_unless_the_user_does_not_want_it() {
    for (live_regions, shown) in [(true, "Saved"), (false, "One line.")] {
        let h = window(BrailleSettings { live_regions, ..Default::default() }).await;
        h.focus(FIELD).await;
        h.queue.push(AxEvent::now(EventKind::Announcement { node: node(FIELD), text: "Saved".into(), assertive: false, live: false }));
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(h.last(), "Saved");
        assert_eq!(h.braille(), shown);
    }
}

#[tokio::test(start_paused = true)]
async fn an_empty_field_shows_what_it_asks_for() {
    let h = window(BrailleSettings::default()).await;
    let field = h.provider.add(node(64), Some(&node(2)), Role::Entry, "Address", &[State::Focusable, State::Editable]);
    h.provider.update(&field, |s| s.placeholder = Some("Street and number".into()));
    h.provider.set_text(&field, "", 0);
    h.focus(64).await;
    assert_eq!(h.braille(), "wnd Address edt Street and number");
    h.provider.set_text(&field, "Main", 4);
    h.queue.push(AxEvent::now(EventKind::TextInserted { node: field.clone(), start: 0, length: 4, inserted: None }));
    h.queue.push(AxEvent::now(EventKind::CaretMoved { node: field, offset: 4 }));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(h.braille().ends_with("Address edt Main"), "{}", h.braille());
}

#[tokio::test(start_paused = true)]
async fn a_routing_key_in_what_the_auri_cursor_reads_takes_the_caret_along_where_it_is_wanted() {
    for (moves, tether, caret) in [
        (RoutingMovesCaret::Never, BrailleTether::Auto, 0),
        (RoutingMovesCaret::Automatically, BrailleTether::Auto, 14),
        (RoutingMovesCaret::Automatically, BrailleTether::Review, 0),
        (RoutingMovesCaret::Always, BrailleTether::Review, 14),
    ] {
        let h = window(BrailleSettings { routing_moves_caret: moves, tether, ..Default::default() }).await;
        h.provider.set_rect(&node(2), 0, 0, 600, 300);
        h.provider.set_rect(&node(FIELD), 10, 140, 560, 80);
        h.provider.lay_out_text(&node(FIELD), 20, 8);
        h.focus(FIELD).await;
        h.command("review.next-line").await;
        assert!(h.braille().ends_with("Another line."), "{}", h.braille());
        let before = h.braille().trim_end_matches("Another line.").chars().count() as u16;
        h.display_key(Key::Route(before + 4)).await;
        assert_eq!(h.provider.caret(&node(FIELD)), Some(caret), "{moves:?} {tether:?}");
    }
}
