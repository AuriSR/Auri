//! The picture the Auri Cursor reviews (flat review's): what counts as
//! being on screen, how well text is placed, the bounds of a look at a
//! window, and terminals. Against the in-memory provider, with paused time.
use auri_ax::{AxEvent, EventKind, PointerAction, Role, State};
use auri_core::{CoreConfig, KeyCause};
use auri_testkit::{node, MockProvider};
use std::time::Duration;

use crate::support::review as support;
use support::{start_with, Harness};

const WINDOW: u32 = 2;
const TEXT: u32 = 10;

/// A window of 400 by 300 with nothing in it; `fill` puts things into it.
async fn window(fill: impl FnOnce(&MockProvider, &auri_ax::NodeId), focus: u32) -> Harness {
    let build = |p: &MockProvider| {
        let app = p.add(node(1), None, Role::Application, "App", &[]);
        let w = p.add(node(WINDOW), Some(&app), Role::Window, "", &[State::Focusable]);
        p.set_rect(&w, 0, 0, 400, 300);
        fill(p, &w);
    };
    start_with(build, focus, CoreConfig::default()).await
}

fn put(p: &MockProvider, n: u32, parent: &auri_ax::NodeId, role: Role, name: &str, rect: (i32, i32, i32, i32)) -> auri_ax::NodeId {
    let id = p.add(node(n), Some(parent), role, name, &[]);
    p.set_rect(&id, rect.0, rect.1, rect.2, rect.3);
    id
}

#[tokio::test(start_paused = true)]
async fn text_that_does_not_say_where_its_lines_are_is_read_line_after_line() {
    let h = window(
        |p, w| {
            put(p, 3, w, Role::Label, "Above", (10, 0, 100, 20));
            let text = put(p, TEXT, w, Role::Text, "", (10, 30, 200, 60));
            p.update(&text, |s| s.states = s.states.with(State::MultiLine));
            p.set_text(&text, "one\ntwo words\nthree\n", 0);
            put(p, 4, w, Role::Label, "Below", (10, 100, 100, 20));
        },
        WINDOW,
    )
    .await;
    assert_eq!(h.lines().await, ["Above", "one", "two words", "three", "Below"]);
    // Words and characters are there all the same, by their place in the text.
    h.run("home").await;
    h.run("next-line").await;
    h.run("next-line").await;
    assert_eq!(h.run("next-word").await, "words");
    assert_eq!(h.run("next-character").await, "o");
    // The pointer has no character to go to: it goes to the middle of the line's share of the object.
    assert_eq!(h.run("route-pointer").await, "");
    assert_eq!(h.provider.pointer_events(), [(node(TEXT), 110, 60, PointerAction::Move)]);
}

#[tokio::test(start_paused = true)]
async fn text_whose_lines_cannot_be_asked_for_one_by_one_is_cut_at_its_line_breaks() {
    let h = window(
        |p, w| {
            let text = put(p, TEXT, w, Role::Text, "", (10, 30, 200, 60));
            p.set_text(&text, "one\ntwo\nthree", 0);
            // It says where its first line is, and never gets past it.
            p.lay_out_text(&text, 20, 8);
            p.set_lines_stuck(&text);
        },
        WINDOW,
    )
    .await;
    assert_eq!(h.lines().await, ["one", "two", "three"]);
}

#[tokio::test(start_paused = true)]
async fn lines_that_are_scrolled_out_of_view_are_not_read() {
    let h = window(
        |p, w| {
            let pane = put(p, 3, w, Role::Panel, "", (0, 100, 400, 60));
            p.set_clips(&pane);
            // A long text, taller than its scroll pane and scrolled by 50 lines: three lines show.
            let text = put(p, TEXT, &pane, Role::Text, "", (0, 100, 400, 4000));
            p.set_text(&text, &(0..200).map(|i| format!("line {i}\n")).collect::<String>(), 0);
            p.lay_out_text(&text, 20, 8);
            p.scroll_text(&text, 50);
            put(p, 4, w, Role::Label, "Status", (0, 200, 100, 20));
        },
        WINDOW,
    )
    .await;
    let asked = h.provider.text_reads();
    assert_eq!(h.lines().await, ["line 50", "line 51", "line 52", "Status"]);
    assert!(h.provider.text_reads() - asked < 12, "the lines above were not read one by one: {}", h.provider.text_reads() - asked);
}

#[tokio::test(start_paused = true)]
async fn a_control_stands_for_what_is_inside_it_and_nothing_is_said_twice() {
    let h = window(
        |p, w| {
            // A button with an image and a label inside it.
            let button = put(p, 3, w, Role::Button, "Open", (10, 0, 80, 20));
            put(p, 4, &button, Role::Image, "", (12, 2, 16, 16));
            put(p, 5, &button, Role::Label, "Open", (30, 2, 50, 16));
            // A menu item named after the label inside it: the label says it.
            let item = put(p, 6, w, Role::MenuItem, "Quit", (10, 30, 80, 20));
            put(p, 7, &item, Role::Label, "Quit", (12, 32, 50, 16));
            // A label for a check box that carries the same words as its name.
            let label = put(p, 8, w, Role::Label, "Wrap lines", (10, 60, 80, 20));
            let check = put(p, 9, w, Role::CheckBox, "Wrap lines", (100, 60, 100, 20));
            p.set_label_for(&label, &check);
            // A paragraph whose text is also shown by the two texts inside it.
            let paragraph = put(p, 20, w, Role::Paragraph, "", (10, 90, 200, 20));
            p.set_text(&paragraph, "Hello world", 0);
            p.lay_out_text(&paragraph, 20, 8);
            for (n, text, x) in [(21, "Hello ", 10), (22, "world", 58)] {
                let part = put(p, n, &paragraph, Role::Text, "", (x, 90, 48, 20));
                p.set_text(&part, text, 0);
                p.lay_out_text(&part, 20, 8);
            }
            // A closed combo box shows one thing; an unnamed panel nothing of its own.
            let combo = put(p, 30, w, Role::ComboBox, "English", (10, 120, 100, 20));
            put(p, 31, &combo, Role::Menu, "Languages", (10, 140, 100, 80));
            let panel = put(p, 40, w, Role::Panel, "", (10, 150, 300, 20));
            put(p, 41, &panel, Role::Separator, "", (10, 150, 300, 2));
            put(p, 42, &panel, Role::Label, "End", (10, 154, 30, 16));
        },
        WINDOW,
    )
    .await;
    assert_eq!(h.lines().await, ["Open", "Quit", "not checked Wrap lines", "Hello world", "English", "separator", "End"]);
    // The words under review belong to the deepest objects: the second of the two texts.
    h.run("home").await;
    for _ in 0..3 {
        h.run("next-line").await;
    }
    assert_eq!(h.run("next-word").await, "world");
    assert_eq!(h.run("route-pointer").await, "");
    assert_eq!(h.provider.pointer_events().last().map(|e| e.0.clone()), Some(node(22)));
}

#[tokio::test(start_paused = true)]
async fn a_window_with_more_objects_than_are_looked_at_is_said_not_to_be_whole_once() {
    let h = window(
        |p, w| {
            for n in 0..1700u32 {
                put(p, 100 + n, w, Role::Label, &format!("item {n}"), (0, (n as i32 % 15) * 20, 50, 18));
            }
        },
        WINDOW,
    )
    .await;
    assert!(h.run("home").await.starts_with("Not all of the window could be read. item 0 item 15"));
    assert!(h.provider.outline_calls() < 1600, "{} objects were asked", h.provider.outline_calls());
    assert!(h.run("current-line").await.starts_with("item 0 item 15"), "said once");
}

#[tokio::test(start_paused = true)]
async fn a_slow_application_costs_review_its_time_budget_and_no_more() {
    let h = window(
        |p, w| {
            for n in 0..400u32 {
                let id = put(p, 100 + n, w, Role::Label, &format!("item {n}"), (0, (n as i32 % 15) * 20, 50, 18));
                p.set_delay(&id, Duration::from_millis(20));
            }
        },
        WINDOW,
    )
    .await;
    let started = tokio::time::Instant::now();
    h.run("home").await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(h.said().last().unwrap().starts_with("Not all of the window could be read. item 0 item 15"));
    let asked = h.provider.outline_calls();
    assert!((190..210).contains(&asked), "a second of twenty milliseconds for four objects asked together: {asked}");
    assert!(started.elapsed() < Duration::from_secs(4));
}

#[tokio::test(start_paused = true)]
async fn the_window_to_review_is_known_from_the_focus_without_asking_what_is_above_it() {
    // A button thirty panels deep.
    let h = window(
        |p, w| {
            let mut inside = w.clone();
            for n in 0..30 {
                inside = put(p, 100 + n, &inside, Role::Panel, "", (0, 0, 400, 300));
            }
            let button = put(p, 3, &inside, Role::Button, "Deep", (10, 10, 80, 20));
            p.update(&button, |s| s.states = s.states.with(State::Focusable));
        },
        3,
    )
    .await;
    // Object review: the button alone.
    let asked = h.provider.outline_calls();
    assert_eq!(h.run("current-line").await, "Deep");
    assert_eq!(h.provider.outline_calls() - asked, 1);
    // Screen review: each object of the window once.
    let asked = h.provider.outline_calls();
    assert_eq!(h.run("next-mode").await, "Screen review. Deep");
    assert_eq!(h.provider.outline_calls() - asked, 32);
}

const TERMINAL: u32 = 10;
const SCREEN: &str = "$ ls\nalpha.txt\nbeta.txt\n$ ";

async fn terminal(laid_out: bool) -> Harness {
    window(
        |p, w| {
            let t = p.add(node(TERMINAL), Some(w), Role::Terminal, "", &[State::Focusable, State::MultiLine]);
            p.set_rect(&t, 0, 0, 400, 300);
            p.set_text(&t, SCREEN, SCREEN.len() as i32);
            if laid_out {
                p.lay_out_text(&t, 15, 8);
            }
        },
        TERMINAL,
    )
    .await
}

impl Harness {
    /// The terminal changes what it shows, and reports it.
    async fn shows(&self, text: &str, caret: i32) {
        self.provider.set_text(&node(TERMINAL), text, caret);
        self.queue.push(AxEvent::now(EventKind::TextInserted { node: node(TERMINAL), start: 0, length: 1, inserted: None }));
        self.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(TERMINAL), offset: caret }));
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
}

#[tokio::test(start_paused = true)]
async fn the_screen_of_a_terminal_is_reviewed_from_the_line_of_its_caret() {
    for laid_out in [true, false] {
        let h = terminal(laid_out).await;
        assert_eq!(h.run("current-line").await, "$", "laid out: {laid_out}");
        assert_eq!(h.run("previous-line").await, "beta.txt");
        assert_eq!(h.run("previous-line").await, "alpha.txt");
        assert_eq!(h.run("current-word").await, "alpha.txt");
        assert_eq!(h.run("next-character").await, "l");
        assert_eq!(h.run("previous-line").await, "$ ls");
        assert_eq!(h.run("next-word").await, "ls");
        assert_eq!(h.run("previous-word").await, "dollar");
        assert_eq!(h.run("previous-line").await, "Top. $ ls");
        assert_eq!(h.provider.caret(&node(TERMINAL)), Some(SCREEN.len() as i32), "the caret stays at the prompt");
    }
}

#[tokio::test(start_paused = true)]
async fn what_a_terminal_writes_during_review_is_not_said_and_does_not_move_the_review() {
    let h = terminal(true).await;
    assert_eq!(h.run("previous-line").await, "beta.txt");
    let said = h.said().len();
    // A command that is still running writes two more lines under the prompt.
    let more = format!("{SCREEN}\nbuilding\ndone\n$ ");
    h.shows(&more, more.len() as i32).await;
    assert_eq!(h.said().len(), said, "nothing was said over the review: {:?}", &h.said()[said..]);
    assert_eq!(h.run("current-line").await, "beta.txt", "the review is where it was");
    // What was written is on the screen that is reviewed now.
    assert_eq!(h.run("next-line").await, "$");
    assert_eq!(h.run("next-line").await, "building");
}

#[tokio::test(start_paused = true)]
async fn a_terminal_that_scrolls_during_review_leaves_the_review_on_the_line_it_was_on() {
    let rows = |count: usize| (0..count).map(|i| format!("row {i}\n")).collect::<String>() + "$ ";
    for laid_out in [true, false] {
        // Five hundred rows and a prompt. Laid out, the last twenty lines
        // show; otherwise the last four hundred are what is reviewed.
        let screen = rows(500);
        let h = window(
            |p, w| {
                let t = p.add(node(TERMINAL), Some(w), Role::Terminal, "", &[State::Focusable, State::MultiLine]);
                p.set_rect(&t, 0, 0, 400, 300);
                p.set_text(&t, &screen, screen.len() as i32);
                if laid_out {
                    p.lay_out_text(&t, 15, 8);
                    p.scroll_text(&t, 481);
                }
            },
            TERMINAL,
        )
        .await;
        assert_eq!(h.run("current-line").await, "$", "laid out: {laid_out}");
        for _ in 0..3 {
            h.run("previous-line").await;
        }
        assert_eq!(h.run("current-line").await, "row 497");
        // A command that is still running writes one more line: everything moves up by one.
        h.provider.scroll_text(&node(TERMINAL), 482);
        let more = rows(501);
        h.shows(&more, more.len() as i32).await;
        assert_eq!(h.run("current-line").await, "row 497", "laid out: {laid_out}");
        assert_eq!(h.run("next-line").await, "row 498");
    }
}

#[tokio::test(start_paused = true)]
async fn typing_in_a_reviewed_terminal_is_echoed_again_and_the_auri_cursor_returns_to_the_caret() {
    let h = terminal(true).await;
    assert_eq!(h.run("previous-line").await, "beta.txt");
    // The user types a character: the terminal is spoken as before review.
    h.key(KeyCause::Typing).await;
    let typed = format!("{SCREEN}x");
    h.shows(&typed, typed.len() as i32).await;
    assert_eq!(h.said().last().unwrap(), "x");
    // Enter: what the command writes is said.
    h.key(KeyCause::Enter).await;
    let ran = format!("{typed}\nno such command\n$ ");
    h.shows(&ran, ran.len() as i32).await;
    assert_eq!(h.said().last().unwrap(), "no such command $");
    // The next review key starts where the caret is now.
    assert_eq!(h.run("current-line").await, "$");
    assert_eq!(h.run("previous-line").await, "no such command");
    // A while after the last key of the Auri Cursor, output is said again without a key in between.
    tokio::time::sleep(Duration::from_secs(6)).await;
    let later = format!("{ran}late\n$ ");
    h.shows(&later, later.len() as i32).await;
    assert_eq!(h.said().last().unwrap(), "late $");
}

#[tokio::test(start_paused = true)]
async fn a_long_terminal_without_places_for_its_lines_gives_the_end_of_its_text() {
    let screen: String = (0..1000).map(|i| format!("row {i}\n")).collect::<String>() + "$ ";
    let h = window(
        |p, w| {
            let t = p.add(node(TERMINAL), Some(w), Role::Terminal, "", &[State::Focusable, State::MultiLine]);
            p.set_rect(&t, 0, 0, 400, 300);
            p.set_text(&t, &screen, screen.len() as i32);
        },
        TERMINAL,
    )
    .await;
    assert_eq!(h.run("current-line").await, "$");
    assert_eq!(h.run("previous-line").await, "row 999");
    assert_eq!(h.run("home").await, "row 601", "the last four hundred lines");
}
