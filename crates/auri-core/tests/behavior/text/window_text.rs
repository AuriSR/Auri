//! The text of the window in front, shown in a window of its own. Against
//! the in-memory provider, with an interface that records what it is asked.
use crate::support::page;
use auri_ax::Protection;
use auri_control::CoreRequest;
use page::*;

fn quiet() -> CoreConfig {
    CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() }
}

impl Harness {
    /// The title and the lines of the window shown.
    async fn shown(&self) -> (String, Vec<String>) {
        let shown = self.ask(CoreRequest::MessageDescribe).await.expect("a message");
        (shown.title, shown.text.lines().map(str::to_string).collect())
    }
}

#[tokio::test(start_paused = true)]
async fn the_page_and_what_is_around_it_are_shown_and_no_password() {
    let h = start_windowed(quiet(), true);
    let p = &h.provider;
    p.add(node(90), Some(&node(2)), Role::Label, "Ready", &[State::Showing, State::Visible]);
    let secret = p.add(node(91), Some(&node(2)), Role::PasswordEntry, "Password", &[State::Showing, State::Visible, State::Editable]);
    p.set_text(&secret, "hunter2", 0);
    let hidden = p.add(node(92), Some(&node(2)), Role::Entry, "Pin", &[State::Showing, State::Visible, State::Editable]);
    p.update(&hidden, |s| s.protection = Protection::Protected);
    p.set_text(&hidden, "9876", 0);
    for n in [DOCUMENT, 90, 91, 92] {
        p.update(&node(n), |s| s.states = s.states.with(State::Showing).with(State::Visible));
    }
    h.focus(DOCS).await;
    let before = h.said().len();
    h.command("read.window-text").await;
    assert_eq!(h.opened(), ["message"]);
    assert_eq!(h.said().len(), before, "the window says itself what it is");
    let (title, lines) = h.shown().await;
    assert_eq!(title, "Text of the window: Example - Browser");
    assert_eq!(lines[..3], ["Welcome", "Auri reads the screen. See the manual for more.", "Docs"]);
    assert_eq!(lines[lines.len() - 2..], ["The end.", "Ready"]);
    assert!(!lines.iter().any(|l| l.contains("hunter2") || l.contains("9876")), "{lines:?}");
}

#[tokio::test(start_paused = true)]
async fn a_long_window_is_cut_and_one_without_text_said() {
    let h = start_windowed(quiet(), true);
    let long = h.provider.add(node(90), Some(&node(DOCUMENT)), Role::Paragraph, "", &[]);
    h.provider.set_content(&long, &"word ".repeat(10_000));
    h.provider.update(&node(DOCUMENT), |s| s.states = s.states.with(State::Showing).with(State::Visible));
    h.focus(DOCS).await;
    h.command("read.window-text").await;
    let (_, lines) = h.shown().await;
    assert!(lines.iter().map(|l| l.chars().count() + 1).sum::<usize>() <= auri_protocol::MAX_MESSAGE + 1);
    assert_eq!(lines.last().unwrap(), "the rest of this text is too long to be read here");
    // Nothing on the screen: nothing to show.
    let h = start_windowed(quiet(), true);
    h.provider.update(&node(DOCUMENT), |s| s.states = auri_ax::StateSet::default());
    h.focus(DOCS).await;
    h.command("read.window-text").await;
    assert!(h.opened().is_empty());
    assert_eq!(h.last(), "No text to show");
}

#[tokio::test(start_paused = true)]
async fn the_end_of_a_long_terminal_is_there_with_what_is_around_it() {
    let h = start_windowed(quiet(), true);
    let shown = &[State::Showing, State::Visible];
    h.provider.add(node(90), Some(&node(2)), Role::Label, "File Edit View", shown);
    let terminal = h.provider.add(node(91), Some(&node(2)), Role::Terminal, "Terminal", shown);
    h.provider.set_text(&terminal, &("a line of output\n".repeat(3000) + "$ the prompt"), 0);
    h.focus(DOCS).await;
    h.command("read.window-text").await;
    let (_, lines) = h.shown().await;
    assert_eq!(lines[lines.len() - 2..], ["$ the prompt", "the rest of this text is too long to be read here"]);
}
