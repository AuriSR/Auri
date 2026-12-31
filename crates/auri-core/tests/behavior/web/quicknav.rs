//! NVDA's quick navigation that has no key of its own: clickable elements,
//! references, vertically aligned paragraphs, text in the same style or in
//! another; paragraphs of text by NVDA's rule; the long description; native
//! selection mode; layout tables. Against the in-memory provider.
use crate::support::page;
use auri_ax::{Provider, TextStyle};
use page::*;

/// A page of the paragraphs `texts` (objects 101, 102, …), each with
/// the styles given for it, and a running Auri.
fn page_of(texts: &[&str]) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Browser", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Page - Browser", &[]);
    let doc = p.add(node(DOCUMENT), Some(&w), Role::Document, "Page", &[State::Focusable]);
    for (i, text) in texts.iter().enumerate() {
        p.add(node(101 + i as u32), Some(&doc), Role::Paragraph, text, &[]);
    }
    let queue = Arc::new(EventQueue::new(64));
    let (backend, recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let layer = Arc::new(Mutex::new(Vec::new()));
    let clipboard = Arc::new(Mutex::new(None));
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() })
        .with_input(input_rx);
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness {
        provider: p,
        queue,
        input,
        log,
        layer,
        clipboard,
        link: None,
        opened: Arc::new(Mutex::new(Vec::new())),
        saved: Arc::new(Mutex::new(Vec::new())),
        recording,
        reading_on: Arc::new(Mutex::new(Vec::new())),
        typed_asked: Arc::new(Mutex::new(Vec::new())),
        display: None,
    }
}

#[tokio::test(start_paused = true)]
async fn clickable_elements_are_those_whose_first_action_is_a_click() {
    let h = start();
    // A paragraph the page does something with when it is clicked, and a link, whose action is to jump.
    h.provider.set_actions(&node(LONG), &["click"]);
    h.provider.set_actions(&node(DOCS), &["jump"]);
    h.provider.set_actions(&node(END), &["press", "click"]);
    h.focus(DOCS).await;
    // As NVDA says it: the element it enters that does something when clicked says so first.
    h.command("nav.clickable.next").await;
    assert!(h.last().starts_with("clickable, The quick brown fox"), "{}", h.last());
    h.command("nav.clickable.next").await;
    assert_eq!(h.last(), "No next clickable element");
    h.command("browse.top").await;
    h.command("nav.clickable.previous").await;
    assert_eq!(h.last(), "No previous clickable element");
}

#[tokio::test(start_paused = true)]
async fn what_is_plainly_clickable_is_no_clickable_element_and_a_silent_page_says_so() {
    let h = start();
    // A link and a field whose first action a page calls a click, and text
    // with a click handler (Firefox gives a span of it the role of text).
    h.provider.set_actions(&node(DOCS), &["click"]);
    h.provider.set_actions(&node(SEARCH), &["click"]);
    let span = h.provider.add(node(60), Some(&node(DOCUMENT)), Role::Text, "click this span", &[]);
    h.provider.set_actions(&span, &["click"]);
    h.focus(DOCS).await;
    h.command("browse.top").await;
    h.command("nav.clickable.next").await;
    assert!(h.last().ends_with("click this span"), "{}", h.last());
    h.command("nav.clickable.previous").await;
    assert_eq!(h.last(), "No previous clickable element");
    // An application that does not answer is said not to, never "none".
    h.provider.set_unresponsive(auri_testkit::APP, true);
    h.command("nav.clickable.next").await;
    assert_eq!(h.last(), "The application is not responding");
}

#[tokio::test(start_paused = true)]
async fn references_are_not_supported_in_a_document() {
    let h = start();
    h.focus(DOCS).await;
    h.command("nav.reference.next").await;
    assert_eq!(h.last(), "Not supported in this document");
    h.command("nav.reference.previous").await;
    assert_eq!(h.last(), "Not supported in this document");
}

#[tokio::test(start_paused = true)]
async fn a_vertically_aligned_paragraph_starts_where_this_one_starts() {
    let h = page_of(&["Left one.", "Indented.", "Left two.", "Unplaced.", "Left three."]);
    for (n, x) in [(101, 10), (102, 40), (103, 10), (105, 10)] {
        h.provider.set_rect(&node(n), x, n as i32 * 20, 300, 20);
    }
    h.focus(DOCUMENT).await;
    h.command("browse.top").await;
    h.command("nav.vertical-paragraph.next").await;
    assert_eq!(h.last(), "Left two.");
    // A paragraph whose place is not told is passed over.
    h.command("nav.vertical-paragraph.next").await;
    assert_eq!(h.last(), "Left three.");
    h.command("nav.vertical-paragraph.next").await;
    assert_eq!(h.last(), "No next vertically aligned paragraph");
    h.command("nav.vertical-paragraph.previous").await;
    assert_eq!(h.last(), "Left two.");
    h.command("browse.previous").await;
    assert_eq!(h.last(), "Indented.");
    h.command("nav.vertical-paragraph.next").await;
    assert_eq!(h.last(), "No next vertically aligned paragraph");
}

/// NVDA's own test page for moving by style (its Chrome system tests).
fn styled_page() -> Harness {
    let h = page_of(&[
        "Hello world!",
        "This text is bold",
        "Second line is large",
        "Third line is highlighted",
        "Fourth line is bold again",
        "End of document.",
    ]);
    let plain = TextStyle::default();
    let bold = TextStyle { bold: true, ..TextStyle::default() };
    let large = TextStyle { size: "15pt".into(), ..TextStyle::default() };
    let marked = TextStyle { marked: true, ..TextStyle::default() };
    h.provider.set_styles(&node(102), &[(0, 13, plain.clone()), (13, 17, bold.clone())]);
    h.provider.set_styles(&node(103), &[(0, 15, plain.clone()), (15, 20, large)]);
    h.provider.set_styles(&node(104), &[(0, 14, plain.clone()), (14, 25, marked)]);
    h.provider.set_styles(&node(105), &[(0, 15, plain), (15, 25, bold)]);
    h
}

#[tokio::test(start_paused = true)]
async fn text_in_the_same_style_and_in_another_is_found_as_nvda_finds_it() {
    let h = styled_page();
    h.focus(DOCUMENT).await;
    h.command("browse.top").await;
    // The steps and what NVDA says at each, from its test of style navigation.
    let steps = [
        ("nav.different-style.previous", "No previous different style text"),
        ("nav.same-style.next", "Second line is"),
        ("nav.different-style.previous", "bold"),
        ("nav.same-style.next", "bold again"),
        ("nav.same-style.next", "No next same style text"),
        ("nav.different-style.next", "End of document."),
        ("nav.different-style.next", "No next different style text"),
        ("nav.same-style.previous", "Fourth line is"),
        ("nav.same-style.previous", "Third line is"),
        ("nav.same-style.previous", "Second line is"),
        ("nav.different-style.next", "large"),
        ("nav.same-style.previous", "No previous same style text"),
        ("nav.same-style.next", "No next same style text"),
        ("nav.different-style.next", "Third line is"),
        ("nav.different-style.next", "highlighted"),
        ("nav.same-style.previous", "No previous same style text"),
    ];
    for (command, said) in steps {
        h.command(command).await;
        assert_eq!(h.last(), said, "after {command}");
    }
}

#[tokio::test(start_paused = true)]
async fn text_in_one_style_is_said_whole_also_where_it_goes_on_into_the_next_paragraph() {
    let h = page_of(&["Start in bold", "all bold", "then plain."]);
    let bold = TextStyle { bold: true, ..TextStyle::default() };
    h.provider.set_styles(&node(101), &[(0, 6, TextStyle::default()), (6, 13, bold.clone())]);
    h.provider.set_styles(&node(102), &[(0, 8, bold)]);
    h.focus(DOCUMENT).await;
    h.command("browse.top").await;
    h.command("nav.different-style.next").await;
    assert_eq!(h.last(), "in bold, all bold");
    // The reading is where it starts: the word after it is the next one in it.
    h.command("browse.next-word").await;
    assert_eq!(h.last(), "bold");
    h.command("nav.different-style.next").await;
    assert_eq!(h.last(), "then plain.");
    h.command("nav.different-style.previous").await;
    assert_eq!(h.last(), "in bold, all bold");
}

#[tokio::test(start_paused = true)]
async fn text_found_by_its_style_says_the_containers_and_what_its_piece_is_as_moving_does() {
    let h = page_of(&["Plain start."]);
    let p = &h.provider;
    let quote = p.add(node(110), Some(&node(DOCUMENT)), Role::Section, "", &[]);
    p.update(&quote, |s| s.page_part = Some(auri_ax::PagePart::BlockQuote));
    let title = p.add(node(111), Some(&quote), Role::Heading, "Bold title", &[]);
    p.update(&title, |s| s.level = Some(2));
    p.set_styles(&title, &[(0, 10, TextStyle { bold: true, ..TextStyle::default() })]);
    p.add(node(121), Some(&node(DOCUMENT)), Role::Paragraph, "Plain end.", &[]);
    h.focus(DOCUMENT).await;
    h.command("browse.top").await;
    // As NVDA reports it (OutputReason.CARET): the containers left and
    // entered, then what the heading is, then the text in the style.
    h.command("nav.different-style.next").await;
    assert_eq!(h.last(), "block quote, heading level 2, Bold title");
    h.command("nav.different-style.next").await;
    assert_eq!(h.last(), "out of block quote, Plain end.");
    h.command("nav.different-style.previous").await;
    assert_eq!(h.last(), "block quote, heading level 2, Bold title");
    // The next move goes on from there, knowing what the reading is in.
    h.command("browse.next").await;
    assert_eq!(h.last(), "out of block quote, Plain end.");
}

#[tokio::test(start_paused = true)]
async fn text_paragraphs_are_found_by_nvdas_rule() {
    // NVDA's own test page for P: first paragraphs that are no text, then those that are.
    let h = page_of(&[
        "Header",
        "Liberal MP: 1904–1908",
        ".",
        "…",
        "5.",
        "test....",
        "a.b",
        "Hello, world!",
        "He replied, \"That's wonderful.\"",
        "He replied, \"That's wonderful\".",
        "He replied, \"That's wonderful.\"[4]",
        "Предложение по-русски.",
        "我不会说中文！",
        "Bye-bye, world!",
    ]);
    let expected = [
        "Hello, world!",
        "He replied, \"That's wonderful.\"",
        "He replied, \"That's wonderful\".",
        "He replied, \"That's wonderful.\"[4]",
        "Предложение по-русски.",
        "我不会说中文！",
        "Bye-bye, world!",
    ];
    h.focus(DOCUMENT).await;
    h.command("browse.top").await;
    for paragraph in expected {
        h.command("nav.text-paragraph.next").await;
        assert_eq!(h.last(), paragraph.trim_matches('"'));
    }
    h.command("nav.text-paragraph.next").await;
    assert_eq!(h.last(), "No next text paragraph");
    for paragraph in expected.iter().rev().skip(1) {
        h.command("nav.text-paragraph.previous").await;
        assert_eq!(h.last(), paragraph.trim_matches('"'));
    }
    h.command("nav.text-paragraph.previous").await;
    assert_eq!(h.last(), "No previous text paragraph");
}

#[tokio::test(start_paused = true)]
async fn the_long_description_of_what_the_reading_is_on_or_is_inside_of_is_shown() {
    let h = start();
    // An image that has a long description of its own; and an image without
    // one inside a link that has one.
    let picture = h.provider.add(node(60), Some(&node(DOCUMENT)), Role::Image, "Chart", &[]);
    h.provider.set_actions(&picture, &["click", "showlongdesc"]);
    let link = h.provider.add(node(61), Some(&node(DOCUMENT)), Role::Link, "Map", &[State::Focusable]);
    h.provider.set_actions(&link, &["jump", "showlongdesc"]);
    h.provider.add(node(62), Some(&link), Role::Image, "Map image", &[]);
    h.focus(DOCS).await;
    h.command("browse.long-description").await;
    assert_eq!(h.last(), "No long description");
    h.command("nav.graphic.next").await;
    assert_eq!(h.last(), "Chart, image");
    let before = h.said().len();
    h.command("browse.long-description").await;
    // The browser shows it: nothing is said.
    assert_eq!(h.said().len(), before);
    // The reading is on the image inside the link now.
    h.command("nav.graphic.next").await;
    assert!(h.last().starts_with("Map image"), "{}", h.last());
    let before = h.said().len();
    h.command("browse.long-description").await;
    assert_eq!(h.said().len(), before);
    // The image inside the link has none: the link's is shown.
    assert_eq!(h.provider.long_descriptions_shown(), [picture, link]);
}

#[tokio::test(start_paused = true)]
async fn native_selection_mode_shows_the_selection_in_the_page_as_it_changes() {
    use auri_ax::TextPlace;
    let h = start();
    h.command("browse.native-selection").await;
    assert_eq!(h.last(), "Not in a document");
    h.on_intro().await;
    h.command("browse.line-start").await;
    h.command("browse.native-selection").await;
    assert_eq!(h.last(), "Native app selection mode enabled");
    // Nothing selected yet: the page's selection is taken away.
    assert_eq!(h.provider.selections_shown(), [None]);
    // Each change is shown, from where it begins to where it ends.
    h.command("select.next-word").await;
    let place = |offset: usize| TextPlace { piece: node(INTRO), offset };
    assert_eq!(h.provider.selections_shown()[1..], [Some((place(0), place(5)))]);
    h.command("select.next-word").await;
    assert_eq!(h.provider.selections_shown()[2..], [Some((place(0), place(11)))]);
    // A command that changes nothing of it shows nothing anew.
    h.command("read.line").await;
    assert_eq!(h.provider.selections_shown().len(), 3);
    // Moving lets go of it: so does the page.
    h.command("browse.next-word").await;
    assert_eq!(h.provider.selections_shown()[3..], [None]);
    // Off: the page's selection is taken away, and later selecting is Auri's alone.
    h.command("browse.native-selection").await;
    assert_eq!(h.last(), "Native app selection mode disabled");
    h.command("select.next-word").await;
    assert_eq!(h.provider.selections_shown().len(), 5);
    // Kept in the configuration, as NVDA keeps nativeSelectionMode.
    use auri_control::SettingValue::Bool;
    assert_eq!(*h.saved.lock().unwrap(), vec![("browse.native_selection", Bool(true)), ("browse.native_selection", Bool(false))]);
    // A page that takes no selection from a screen reader says so in NVDA's words, and the mode stays off.
    h.provider.set_no_selection(true);
    h.command("browse.native-selection").await;
    assert_eq!(h.last(), "Native selection mode unsupported in this browse mode document");
    h.command("browse.native-selection").await;
    assert_eq!(h.last(), "Native selection mode unsupported in this browse mode document");
}

/// A table the browser judges to be there for layout (object 70) with two
/// cells, the second holding a table of data (object 80) of one cell.
fn add_layout_table(h: &Harness) {
    let layout = h.provider.add(node(70), Some(&node(DOCUMENT)), Role::Table, "", &[]);
    h.provider.set_layout_table(&layout);
    let menu = h.provider.add(node(71), Some(&layout), Role::Cell, "Menu", &[]);
    h.provider.set_cell(&menu, &layout, 0, 0, 1, 1, &[], &[]);
    let body = h.provider.add(node(72), Some(&layout), Role::Cell, "", &[]);
    h.provider.set_cell(&body, &layout, 0, 1, 1, 1, &[], &[]);
    let data = h.provider.add(node(80), Some(&body), Role::Table, "Scores", &[]);
    let score = h.provider.add(node(81), Some(&data), Role::Cell, "42", &[]);
    h.provider.set_cell(&score, &data, 0, 0, 1, 1, &[], &["Points"]);
}

#[tokio::test(start_paused = true)]
async fn layout_tables_are_tables_only_while_they_are_included() {
    let h = start();
    add_layout_table(&h);
    h.focus(DOCS).await;
    // Off by default, as in NVDA: T finds the table of data only.
    h.command("nav.table.next").await;
    assert_eq!(h.last(), "Scores, table with 1 row and 1 column, row 1, Points, column 1, 42");
    h.command("nav.table.previous").await;
    assert_eq!(h.last(), "No previous table");
    h.command("table.layout-tables").await;
    assert_eq!(h.last(), "layout tables on");
    // The table around the one the reading is in: its first line. Being in
    // it already, it is not entered (NVDA's speech finds it among the fields
    // it spoke last).
    h.command("nav.table.previous").await;
    assert_eq!(h.last(), "row 1, column 1, Menu");
    h.command("table.layout-tables").await;
    assert_eq!(h.last(), "layout tables off");
    // Its cells are no cells now.
    h.command("table.next-column").await;
    assert_eq!(h.last(), "Not in a table cell");
    // Both changes are kept in the configuration, as NVDA keeps includeLayoutTables.
    use auri_control::SettingValue::Bool;
    assert_eq!(*h.saved.lock().unwrap(), vec![("browse.layout_tables", Bool(true)), ("browse.layout_tables", Bool(false))]);
}

#[tokio::test(start_paused = true)]
async fn a_paragraph_found_by_quick_navigation_never_switches_focus_mode_on() {
    let mut cfg = CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() };
    cfg.browse.focus_mode_on_caret_move = true;
    let h = start_as(cfg);
    // After the end of the page: a paragraph of text that starts with a field.
    let form = h.provider.add(node(60), Some(&node(DOCUMENT)), Role::Paragraph, "", &[]);
    h.provider.set_content(&form, "Name is asked for here. Type it in.");
    let name = h.provider.add(node(61), Some(&form), Role::Entry, "Name", &[State::Focusable, State::Editable]);
    h.provider.set_inline(&form, 0, 4, &name);
    h.focus(END).await;
    // NVDA's quick navigation moves its caret for QUICKNAV, never for CARET.
    h.command("nav.text-paragraph.next").await;
    assert!(!h.provider.focus_grabs().contains(&node(61)), "{:?}", h.provider.focus_grabs());
    // Moving onto it by line does.
    h.command("browse.top").await;
    h.command("browse.bottom").await;
    h.command("browse.previous").await;
    h.command("browse.next").await;
    assert_eq!(h.provider.focus_grabs().last(), Some(&node(61)));
}

#[tokio::test(start_paused = true)]
async fn in_sleep_mode_the_page_gets_every_key_and_awake_browse_mode_has_them_again() {
    let h = start();
    h.focus(DOCS).await;
    assert_ne!(h.layers() & layers::LETTERS, 0, "browse mode takes the letters");
    h.command("app.sleep").await;
    assert_eq!(h.last(), "Sleep mode on");
    assert_eq!(h.layers(), 0);
    h.command("app.sleep").await;
    assert_eq!(h.last(), "Docs, link");
    assert_ne!(h.layers() & layers::LETTERS, 0);
}

#[tokio::test(start_paused = true)]
async fn the_same_single_key_again_within_a_moment_asks_the_page_once() {
    let h = start();
    h.focus(DOCS).await;
    h.command("browse.top").await;
    let before = h.provider.searches_asked();
    h.command("nav.heading.next").await;
    assert!(h.last().starts_with("Install, heading"), "{}", h.last());
    h.command("nav.heading.previous").await;
    assert!(h.last().starts_with("Welcome, heading"), "{}", h.last());
    assert_eq!(h.provider.searches_asked() - before, 1, "the second key picked from what the first was told");
    // That there is none is never taken from what the key before was told.
    h.command("nav.heading.previous").await;
    assert_eq!(h.last(), "No previous heading");
    assert_eq!(h.provider.searches_asked() - before, 2);
    // Another kind is asked for, and so is the same kind after a while.
    h.command("nav.link.next").await;
    assert_eq!(h.provider.searches_asked() - before, 3);
    tokio::time::sleep(Duration::from_secs(1)).await;
    h.command("nav.link.next").await;
    assert_eq!(h.provider.searches_asked() - before, 4);
}

#[tokio::test(start_paused = true)]
async fn an_element_that_went_away_since_the_key_before_is_not_gone_to() {
    let h = start();
    h.focus(DOCS).await;
    h.command("browse.top").await;
    h.command("nav.heading.next").await;
    assert!(h.last().starts_with("Install, heading"), "{}", h.last());
    // The page takes the heading before it out between the two keys.
    h.provider.set_gone(&node(WELCOME));
    let before = h.provider.searches_asked();
    h.command("nav.heading.previous").await;
    assert_eq!(h.last(), "No previous heading", "the page was asked anew, and says there is none");
    assert_eq!(h.provider.searches_asked() - before, 1);
}

#[tokio::test(start_paused = true)]
async fn what_only_has_the_role_of_a_link_is_passed_over() {
    // The first link after the top is none to follow; which one that is, the page itself says.
    let first = {
        let h = start();
        h.focus(DOCS).await;
        h.command("browse.top").await;
        h.command("nav.link.next").await;
        h.last()
    };
    let h = start();
    h.focus(DOCS).await;
    h.command("browse.top").await;
    let links = h.provider.find_all(&node(DOCUMENT), auri_ax::Target::Link).await.expect("found");
    h.provider.set_not_followed(&links[0]);
    let before = h.provider.searches_asked();
    h.command("nav.link.next").await;
    let second = h.last();
    assert_ne!(second, first);
    assert_eq!(h.provider.searches_asked() - before, 2, "every link was asked only once one was none");
    // Back again, from what the key before was told: there is none before it.
    h.command("nav.link.previous").await;
    assert_eq!(h.last(), "No previous link");
}
