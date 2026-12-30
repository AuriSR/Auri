//! The reading position inside a document: moving by character, word and
//! line, selecting and copying, the list of elements, looking for text, and
//! where focus goes. Against the in-memory provider.
use crate::support::page;
use page::*;

#[tokio::test(start_paused = true)]
async fn a_line_says_the_links_in_it_where_they_stand() {
    let h = start();
    h.on_intro().await;
    assert_eq!(h.last(), "Auri reads the screen. See, link, the manual, for more.");
    // Up and Down go on into the neighbouring pieces, which say what they are.
    h.command("browse.previous").await;
    assert_eq!(h.last(), "heading level 1, Welcome");
    h.commands("browse.next", 2).await;
    assert_eq!(h.last(), "link, Docs");
    // A paragraph longer than a line is read a line at a time.
    h.commands("browse.next", 6).await;
    assert_eq!(h.last(), "three");
    // Out of the list, which is said first.
    h.command("browse.next").await;
    let first = h.last().strip_prefix("out of list, ").map(str::to_string).unwrap_or_default();
    assert!(first.starts_with("The quick brown fox") && first.chars().count() <= 100, "{first}");
    h.command("browse.next").await;
    let second = h.last();
    assert!(second != first && second.chars().count() <= 100 && !second.contains("heading"), "{second}");
    h.command("browse.previous").await;
    assert_eq!(h.last(), first, "back in the paragraph, nothing was left or entered");
}

#[tokio::test(start_paused = true)]
async fn left_and_right_move_by_character_and_with_control_by_word() {
    let h = start();
    h.on_intro().await;
    h.command("browse.line-start").await;
    assert_eq!(h.last(), "A");
    h.command("browse.next-character").await;
    assert_eq!(h.last(), "u");
    h.command("browse.next-word").await;
    assert_eq!(h.last(), "reads");
    h.command("browse.previous-word").await;
    assert_eq!(h.last(), "Auri");
    // Coming into a link, what it is follows; inside it, only the words.
    h.commands("browse.next-word", 6).await;
    assert_eq!(h.last(), "link, the");
    h.command("browse.next-word").await;
    assert_eq!(h.last(), "manual");
    // Out of it by word, that is said first (NVDA's extra detail).
    h.command("browse.next-word").await;
    assert_eq!(h.last(), "out of link, for");
    // A lone punctuation mark is a word of its own, said by its name.
    h.commands("browse.next-word", 2).await;
    assert_eq!(h.last(), "dot");
    h.command("browse.line-end").await;
    assert_eq!(h.last(), "dot");
    // At the end of a piece the next one begins: it says what it is.
    h.command("browse.next-character").await;
    assert_eq!(h.last(), "link, D");
    // Back out of the link that piece is: that is said first.
    h.command("browse.previous-character").await;
    assert_eq!(h.last(), "out of link, dot");
    h.command("browse.next-word").await;
    assert_eq!(h.last(), "link, Docs");
    // Nothing of this moved the focus.
    assert_eq!(h.provider.focus_grabs(), Vec::<NodeId>::new());
}

#[tokio::test(start_paused = true)]
async fn the_ends_of_the_document_and_pages_of_lines() {
    let h = start();
    h.on_intro().await;
    h.command("browse.bottom").await;
    assert_eq!(h.last(), "The end.");
    // At the end, what is there is said again.
    h.command("browse.next").await;
    assert_eq!(h.last(), "The end.");
    h.command("browse.line-end").await;
    h.command("browse.next-character").await;
    assert_eq!(h.last(), "dot");
    h.command("browse.top").await;
    assert_eq!(h.last(), "heading level 1, Welcome");
    h.command("browse.previous").await;
    assert_eq!(h.last(), "heading level 1, Welcome");
    // A page is twenty-five lines: here that is the end of the document.
    h.command("browse.next-page").await;
    assert_eq!(h.last(), "The end.");
    h.command("browse.previous-page").await;
    assert_eq!(h.last(), "heading level 1, Welcome");
    // By paragraph: the whole of the next piece.
    h.command("browse.next-paragraph").await;
    assert_eq!(h.last(), "Auri reads the screen. See, link, the manual, for more.");
}

#[tokio::test(start_paused = true)]
async fn reading_the_line_and_reading_on_from_where_the_reading_is() {
    let h = start();
    h.on_intro().await;
    h.command("browse.next-word").await;
    h.command("read.line").await;
    assert_eq!(h.last(), "Auri reads the screen. See, link, the manual, for more.");
    // Say all reads from the reading position to the end, and takes it along.
    let before = h.said().len();
    h.command("read.say-all").await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let read = h.said()[before..].to_vec();
    assert_eq!(read[0], "reads the screen. See, link, the manual, for more.");
    assert_eq!(read[1..5], ["link, Docs", "heading level 2, Install", "Search, edit", "check box, not checked, Agree"]);
    assert_eq!(read.last().map(String::as_str), Some("The end."));
    h.command("read.line").await;
    assert_eq!(h.last(), "The end.");
}

#[tokio::test(start_paused = true)]
async fn any_command_stops_a_reading_where_it_is() {
    let h = start();
    h.on_intro().await;
    let before = h.said().len();
    h.input.send(UserInput::Command { id: "read.say-all".into(), repeat: 1, at: Instant::now() }).unwrap();
    h.command("browse.top").await;
    let after = h.said().len();
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(h.said().len(), after, "nothing more is read: {:?}", &h.said()[before..]);
    assert_eq!(h.last(), "heading level 1, Welcome");
}

#[tokio::test(start_paused = true)]
async fn tab_goes_on_from_where_the_reading_is() {
    let h = start();
    h.focus(DOCS).await;
    assert_eq!(h.layers() & layers::TAB, 0);
    h.command("nav.heading.next").await;
    assert_ne!(h.layers() & layers::TAB, 0);
    // The next thing that takes focus after the heading, not after the link focus was on.
    h.command("browse.tab-next").await;
    assert_eq!(h.provider.focus_grabs(), [node(SEARCH)]);
    h.focus(SEARCH).await;
    assert_eq!(h.said()[h.said().len() - 2..], ["Search, edit", "Focus mode"]);
    // Backwards from a place in the text: the link before it, which is inside the paragraph.
    h.command("mode.browse").await;
    h.command("browse.top").await;
    h.commands("browse.next", 2).await;
    h.command("browse.tab-previous").await;
    assert_eq!(h.provider.focus_grabs().last(), Some(&node(MANUAL)));
    // At the end of the document Tab is the browser's (it is passed on to
    // it, see `passing.rs`): no element of the page gets the focus from Auri.
    let grabs = h.provider.focus_grabs().len();
    h.command("browse.bottom").await;
    h.command("browse.tab-next").await;
    assert_eq!(h.provider.focus_grabs().len(), grabs);
}

#[tokio::test(start_paused = true)]
async fn escape_leaves_a_focus_mode_that_the_focus_chose() {
    let h = start();
    h.focus(SEARCH).await;
    assert_eq!(h.last(), "Focus mode");
    assert_eq!(h.layers(), layers::ESCAPE);
    h.command("mode.browse").await;
    assert_eq!(h.last(), "Browse mode");
    assert_ne!(h.layers() & layers::MOVE, 0);
    // A focus mode chosen by hand is left by the mode key only: Escape is the page's.
    h.command("mode.toggle").await;
    assert_eq!(h.last(), "Focus mode");
    assert_eq!(h.layers(), 0);
}

#[tokio::test(start_paused = true)]
async fn activating_gives_focus_first_and_says_what_changed() {
    let h = start();
    h.focus(DOCS).await;
    h.command("nav.check-box.next").await;
    assert_eq!(h.last(), "Agree, check box, not checked");
    assert!(h.provider.focus_grabs().is_empty());
    h.command("browse.activate").await;
    assert_eq!(h.provider.focus_grabs(), [node(AGREE)]);
    assert_eq!(h.provider.activated(), [node(AGREE)]);
    // The page ticks the box and reports the focus Auri asked for: the box
    // is not said again, what changed on it is.
    let before = h.said().len();
    h.provider.update(&node(AGREE), |s| s.states = s.states.with(State::Checked));
    h.focus(AGREE).await;
    assert_eq!(h.said()[before..], ["checked"]);
    assert_ne!(h.layers() & layers::MOVE, 0, "still browse mode");
    // In the text of a paragraph, Enter is for the link the reading is in.
    h.command("browse.top").await;
    h.command("browse.next").await;
    h.commands("browse.next-word", 6).await;
    assert_eq!(h.last(), "link, the");
    h.command("browse.activate").await;
    assert_eq!(h.provider.activated().last(), Some(&node(MANUAL)));
}

#[tokio::test(start_paused = true)]
async fn a_page_that_has_just_loaded_is_read_from_its_top() {
    let h = start_with(true);
    h.queue.push(AxEvent::now(EventKind::DocumentLoaded(node(DOCUMENT))));
    h.focus(DOCUMENT).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let said = h.said();
    assert_eq!(
        said[..4],
        [
            "Example - Browser, window. Example, document",
            "heading level 1, Welcome",
            "Auri reads the screen. See, link, the manual, for more.",
            "link, Docs"
        ]
    );
    assert_eq!(said.last().map(String::as_str), Some("The end."));
    // Without the setting nothing is read by itself.
    let h = start();
    h.queue.push(AxEvent::now(EventKind::DocumentLoaded(node(DOCUMENT))));
    h.focus(DOCUMENT).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(h.said().len(), 1, "{:?}", h.said());
}

#[tokio::test(start_paused = true)]
async fn a_key_that_types_in_browse_mode_is_kept_and_nothing_is_said_of_it() {
    let h = start();
    h.focus(DOCS).await;
    let before = h.said().len();
    h.type_text("jz").await;
    // Kept from the page with a beep (see tests/sounds.rs); here there is
    // no audio output, and nothing is said in its place.
    assert_eq!(h.said()[before..], [""; 0]);
}

#[tokio::test(start_paused = true)]
async fn auri_s_own_words_are_turkish_when_asked_for() {
    let h = start_as(CoreConfig { announce_lifecycle: false, read_on_load: false, language: auri_i18n::Language::Turkish, ..Default::default() });
    h.on_intro().await;
    // Moving through the text, what a link is comes before its text, in Turkish as in English (NVDA's order).
    assert_eq!(h.last(), "Auri reads the screen. See, link, the manual, for more.");
    h.command("browse.line-start").await;
    h.command("select.next-word").await;
    assert_eq!(h.last(), "Auri seçildi");
    h.command("select.copy").await;
    assert_eq!(h.last(), "Panoya kopyalandı");
    h.command("elements.list").await;
    assert_eq!(h.last(), "Öge listesi. Linkler, 2 öge. the manual, 1 bölü 2");
    h.command("modal.cancel").await;
    h.command("browse.single-letter-navigation").await;
    assert_eq!(h.last(), "Tek tuşla dolaşım kapalı");
    h.command("nav.frame.next").await;
    assert_eq!(h.last(), "ileride çerçeve yok");
}

#[tokio::test(start_paused = true)]
async fn the_reading_stays_where_it_was_when_focus_leaves_the_page_and_comes_back() {
    let h = start();
    let back = h.provider.add(node(10), Some(&node(2)), Role::Button, "Back", &[State::Focusable]);
    h.focus(DOCS).await;
    // The list it enters on the way is said first, as NVDA says it.
    h.command("nav.list-item.next").await;
    assert_eq!(h.last(), "list with 3 items, one");
    // Out to the browser's own controls: the keys are given back.
    h.provider.set_focus(&back);
    h.focus(10).await;
    assert_eq!(h.layers(), 0);
    // Back, with focus on the link it was on: the reading goes on from the
    // list. The mode is not said again: it is the one told last.
    h.focus(DOCS).await;
    assert_eq!(h.last(), "Example, document. Docs, link");
    assert_ne!(h.layers() & layers::TAB, 0, "the reading is elsewhere than the focus");
    h.command("browse.next").await;
    assert_eq!(h.last(), "two");
    // Focus arriving somewhere else in the page takes the reading along, as always.
    h.focus(10).await;
    h.focus(AGREE).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "list with 3 items, one");
}

#[tokio::test(start_paused = true)]
async fn the_location_reported_in_browse_mode_is_that_of_what_is_read() {
    let h = start();
    h.provider.set_desktop_size(1000, 500);
    h.provider.set_screen_offset(100, 50);
    h.provider.set_rect(&node(INSTALL), 0, 100, 300, 50);
    h.focus(DOCUMENT).await;
    h.command("nav.heading.next").await;
    h.command("nav.heading.next").await;
    assert_eq!(h.last(), "Install, heading level 2");
    h.command("read.location").await;
    // The caret of the page itself, which a page without a field has none of, says nothing here.
    let edges = "Object edges positioned 10.0 percent from left edge of screen, 30.0 percent from top edge of screen, width is 30.0 percent of screen, height is 10.0 percent of screen";
    assert_eq!(h.last(), edges);
}
