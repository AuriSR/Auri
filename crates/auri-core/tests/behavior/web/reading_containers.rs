//! The containers the reading leaves and enters as it moves through a
//! document — landmarks, lists, block quotes, tables, frames — said as NVDA
//! says them. Against the in-memory provider.
use crate::support::page;
use auri_ax::PagePart;
use page::*;

const MAIN: u32 = 70;
const NOTES: u32 = 71;
const QUOTE: u32 = 73;
const COLOURS: u32 = 75;
const BLUE: u32 = 77;
const AFTER: u32 = 78;

/// After the end of the page: a main landmark with a heading, a paragraph,
/// a block quote and a list of two, and a paragraph after it.
fn with_main(h: &Harness) {
    let p = &h.provider;
    let main = p.add(node(MAIN), Some(&node(DOCUMENT)), Role::Landmark, "", &[]);
    p.update(&main, |s| s.page_part = Some(PagePart::Main));
    p.add(node(NOTES), Some(&main), Role::Heading, "Notes", &[]);
    p.update(&node(NOTES), |s| s.level = Some(2));
    p.add(node(72), Some(&main), Role::Paragraph, "Read this.", &[]);
    let quote = p.add(node(QUOTE), Some(&main), Role::Section, "", &[]);
    p.update(&quote, |s| s.page_part = Some(PagePart::BlockQuote));
    p.add(node(74), Some(&quote), Role::Paragraph, "Nothing about us without us.", &[]);
    let colours = p.add(node(COLOURS), Some(&main), Role::List, "", &[]);
    p.update(&colours, |s| s.child_count = 2);
    p.add(node(76), Some(&colours), Role::ListItem, "red", &[]);
    p.add(node(BLUE), Some(&colours), Role::ListItem, "blue", &[]);
    p.add(node(AFTER), Some(&node(DOCUMENT)), Role::Paragraph, "After.", &[]);
}

#[tokio::test(start_paused = true)]
async fn the_containers_left_and_entered_are_said_before_the_line() {
    let h = start();
    with_main(&h);
    h.focus(END).await;
    let mut said = Vec::new();
    for _ in 0..6 {
        h.command("browse.next").await;
        said.push(h.last());
    }
    assert_eq!(
        said,
        [
            "main landmark, heading level 2, Notes",
            "Read this.",
            "block quote, Nothing about us without us.",
            "out of block quote, list with 2 items, red",
            "blue",
            // A landmark is not said when it is left by line.
            "out of list, After.",
        ]
    );
    // Back up into it: outermost first.
    h.command("browse.previous").await;
    assert_eq!(h.last(), "main landmark, list with 2 items, blue");
    // By character a landmark that is left is said too, and an item of a list that is entered.
    h.command("browse.line-end").await;
    h.command("browse.next-character").await;
    assert_eq!(h.last(), "out of list, out of main landmark, A");
    h.command("browse.previous-character").await;
    assert_eq!(h.last(), "main landmark, list with 2 items, list item, e");
    // Moving inside a piece leaves and enters nothing.
    h.command("browse.previous-character").await;
    assert_eq!(h.last(), "u");
}

#[tokio::test(start_paused = true)]
async fn the_reading_sent_to_an_element_says_the_containers_entered_and_the_next_move_starts_from_there() {
    let h = start();
    with_main(&h);
    h.focus(END).await;
    // Quick navigation says the containers entered on the way, then the
    // element, its text first (NVDA's QUICKNAV reason).
    h.command("nav.heading.next").await;
    assert_eq!(h.last(), "main landmark, Notes, heading level 2");
    // The next move knows the reading is in the landmark already.
    h.command("browse.next").await;
    assert_eq!(h.last(), "Read this.");
    // Control+Home leaves it for the top of the page.
    h.command("browse.top").await;
    assert_eq!(h.last(), "heading level 1, Welcome");
    h.command("browse.bottom").await;
    assert_eq!(h.last(), "After.");
}

#[tokio::test(start_paused = true)]
async fn turkish_says_the_containers_in_nvda_s_turkish_words() {
    let h = start_as(CoreConfig { announce_lifecycle: false, read_on_load: false, language: auri_i18n::Language::Turkish, ..Default::default() });
    with_main(&h);
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "ana sınır imi, başlık seviyesi 2, Notes");
    h.commands("browse.next", 3).await;
    assert_eq!(h.last(), "alıntı dışı, liste 2 öge, red");
    h.commands("browse.next", 2).await;
    assert_eq!(h.last(), "liste dışı, After.");
}

#[tokio::test(start_paused = true)]
async fn reading_on_says_the_containers_as_it_comes_to_them() {
    let h = start();
    with_main(&h);
    h.focus(END).await;
    let before = h.said().len();
    h.command("read.say-all").await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let read = h.said()[before..].to_vec();
    assert_eq!(
        read,
        [
            "The end.",
            "main landmark, heading level 2, Notes",
            "Read this.",
            "block quote, Nothing about us without us.",
            "out of block quote, list with 2 items, red",
            "blue",
            "out of list, After."
        ]
    );
    // The reading stopped at the end, in no container: going back enters them again.
    h.command("browse.previous").await;
    assert_eq!(h.last(), "main landmark, list with 2 items, blue");
}

#[tokio::test(start_paused = true)]
async fn reading_on_into_a_piece_whose_first_line_is_blank_says_its_containers_with_the_line_after() {
    let h = start();
    let p = &h.provider;
    let colours = p.add(node(COLOURS), Some(&node(DOCUMENT)), Role::List, "", &[]);
    p.update(&colours, |s| s.child_count = 2);
    let red = p.add(node(76), Some(&colours), Role::ListItem, "", &[]);
    p.set_content(&red, "\nred");
    p.add(node(BLUE), Some(&colours), Role::ListItem, "blue", &[]);
    p.add(node(AFTER), Some(&node(DOCUMENT)), Role::Paragraph, "After.", &[]);
    h.focus(END).await;
    let before = h.said().len();
    h.command("read.say-all").await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    // The blank line is not read; the list is entered with the line after it.
    assert_eq!(h.said()[before..], ["The end.", "list with 2 items, red", "blue", "out of list, After."]);
}

#[tokio::test(start_paused = true)]
async fn a_landmark_the_reading_was_sent_to_says_the_list_its_first_line_is_in() {
    let h = start();
    let p = &h.provider;
    // After the end of the page: a navigation landmark that begins with a list of two.
    let site = p.add(node(80), Some(&node(DOCUMENT)), Role::Landmark, "Site", &[]);
    p.update(&site, |s| s.page_part = Some(PagePart::Navigation));
    let menu = p.add(node(81), Some(&site), Role::List, "", &[]);
    p.update(&menu, |s| s.child_count = 2);
    p.add(node(82), Some(&menu), Role::ListItem, "Home", &[]);
    p.add(node(83), Some(&menu), Role::ListItem, "Blog", &[]);
    p.add(node(AFTER), Some(&node(DOCUMENT)), Role::Paragraph, "After.", &[]);
    h.focus(END).await;
    h.command("nav.landmark.next").await;
    // Its first line, as NVDA reads it, with the list that line is in.
    assert_eq!(h.last(), "Site, navigation landmark, list with 2 items, Home");
    h.command("browse.next").await;
    assert_eq!(h.last(), "Blog");
    h.command("browse.next").await;
    assert_eq!(h.last(), "out of list, After.");
}

#[tokio::test(start_paused = true)]
async fn a_page_read_from_its_top_says_the_containers_of_its_first_line() {
    let h = start_with(true);
    let p = &h.provider;
    // A navigation landmark before everything else.
    let site = p.add(node(80), Some(&node(DOCUMENT)), Role::Landmark, "Site", &[]);
    p.update(&site, |s| s.page_part = Some(PagePart::Navigation));
    p.add(node(81), Some(&site), Role::Link, "Home", &[State::Focusable]);
    p.place_after(&[node(80), node(81)], &node(DOCUMENT));
    h.queue.push(AxEvent::now(EventKind::DocumentLoaded(node(DOCUMENT))));
    h.focus(DOCUMENT).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let said = h.said();
    assert_eq!(said[1..3], ["navigation landmark, link, Home", "heading level 1, Welcome"]);
}

#[tokio::test(start_paused = true)]
async fn tables_frames_and_lists_to_choose_from() {
    let h = start();
    let p = &h.provider;
    let document = node(DOCUMENT);
    let table = p.add(node(80), Some(&document), Role::Table, "", &[]);
    let caption = p.add(node(79), Some(&table), Role::Label, "Prices", &[]);
    p.update(&caption, |s| s.page_part = Some(PagePart::Caption));
    for (i, text) in ["1.0", "2026"].iter().enumerate() {
        let cell = p.add(node(81 + i as u32), Some(&table), Role::Cell, text, &[]);
        p.set_cell(&cell, &table, 0, i as i32, 1, 1, &[], &[]);
    }
    let layout = p.add(node(83), Some(&document), Role::Table, "", &[]);
    p.update(&layout, |s| s.page_part = Some(PagePart::LayoutTable));
    let cell = p.add(node(84), Some(&layout), Role::Cell, "Laid out", &[]);
    p.set_cell(&cell, &layout, 0, 0, 1, 1, &[], &[]);
    let frame = p.add(node(85), Some(&document), Role::Window, "", &[]);
    let inner = p.add(node(86), Some(&frame), Role::Document, "Inner", &[]);
    p.add(node(87), Some(&inner), Role::Paragraph, "Framed.", &[]);
    let choices = p.add(node(88), Some(&document), Role::List, "Fruit", &[State::Focusable]);
    p.add(node(89), Some(&choices), Role::ListItem, "Apple", &[State::Focusable, State::Selectable]);
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "table with 1 row and 2 columns, caption, Prices");
    // The cells say their place, as the table keys say it: what changed.
    h.command("browse.next").await;
    assert_eq!(h.last(), "out of caption, row 1, column 1, 1.0");
    h.command("browse.next").await;
    assert_eq!(h.last(), "column 2, 2026");
    // A table that only lays the page out is none to the reader.
    h.command("browse.next").await;
    assert_eq!(h.last(), "out of table, Laid out");
    h.command("browse.next").await;
    assert_eq!(h.last(), "frame, Framed.");
    // A list to choose from is said where it stands, not around its items.
    h.command("browse.next").await;
    assert_eq!(h.last(), "out of frame, Apple");
    // With the setting, the layout table is a table.
    let h = start_as(CoreConfig {
        announce_lifecycle: false,
        read_on_load: false,
        browse: auri_control::BrowseSettings { layout_tables: true, ..Default::default() },
        ..Default::default()
    });
    let layout = h.provider.add(node(83), Some(&node(DOCUMENT)), Role::Table, "", &[]);
    h.provider.update(&layout, |s| s.page_part = Some(PagePart::LayoutTable));
    let cell = h.provider.add(node(84), Some(&layout), Role::Cell, "Laid out", &[]);
    h.provider.set_cell(&cell, &layout, 0, 0, 1, 1, &[], &[]);
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "table with 1 row and 1 column, row 1, column 1, Laid out");
}

#[tokio::test(start_paused = true)]
async fn without_context_no_container_is_said_and_nothing_is_asked_for_them() {
    let quiet = || CoreConfig {
        announce_lifecycle: false,
        read_on_load: false,
        settings: auri_rules::Settings { context: false, ..Default::default() },
        ..Default::default()
    };
    let h = start_as(quiet());
    with_main(&h);
    h.focus(END).await;
    // The first move reads the piece the reading starts from too.
    h.command("browse.previous").await;
    h.command("browse.next").await;
    // Into the landmark, the block quote and the list, and out of them:
    // only the lines, and each move asks for no more than the piece it
    // comes to, whether it goes into a container or not.
    let mut said = Vec::new();
    let mut costs = Vec::new();
    for _ in 0..6 {
        let before = h.provider.snapshot_calls();
        h.command("browse.next").await;
        costs.push(h.provider.snapshot_calls() - before);
        said.push(h.last());
    }
    assert_eq!(said, ["heading level 2, Notes", "Read this.", "Nothing about us without us.", "red", "blue", "After."]);
    assert!(costs.iter().all(|c| *c == costs[0]), "{costs:?}");
    // Nothing is asked whether it does something when clicked either.
    assert!(h.provider.clicks_asked().is_empty(), "{:?}", h.provider.clicks_asked());
}

#[tokio::test(start_paused = true)]
async fn pieces_side_by_side_ask_for_no_container_and_a_list_for_itself_alone() {
    // What the moves cost with containers said, against the same moves without.
    async fn reads(cfg: CoreConfig) -> Vec<i64> {
        let h = start_as(cfg);
        with_main(&h);
        h.focus(NOTES).await;
        // The first move finds what is around the reading.
        h.command("browse.previous").await;
        h.command("browse.next").await;
        let mut costs = Vec::new();
        for _ in 0..4 {
            let before = h.provider.snapshot_calls();
            h.command("browse.next").await;
            costs.push((h.provider.snapshot_calls() - before) as i64);
        }
        costs
    }
    let plain = CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() };
    let without = CoreConfig { settings: auri_rules::Settings { context: false, ..Default::default() }, ..plain.clone() };
    let (with, without) = (reads(plain).await, reads(without).await);
    // Notes to the paragraph beside it: nothing more. Into the block quote and
    // into the list: the one object entered. From one item to the next: nothing.
    // Signed: a move that costs less with them says so instead of wrapping around.
    let extra: Vec<i64> = with.iter().zip(&without).map(|(a, b)| a - b).collect();
    assert_eq!(extra, [0, 1, 1, 0], "with {with:?}, without {without:?}");
}

#[tokio::test(start_paused = true)]
async fn reading_on_says_an_empty_field_that_is_a_line_of_its_own() {
    let h = start();
    let p = &h.provider;
    // A field with nothing typed in it, read by itself: its text is only its place holder.
    let town = p.add(node(77), Some(&node(DOCUMENT)), Role::Entry, "Town", &[State::Focusable, State::Editable]);
    p.set_content(&town, "\u{FFFC}");
    p.add(node(AFTER), Some(&node(DOCUMENT)), Role::Paragraph, "After.", &[]);
    h.focus(END).await;
    let before = h.said().len();
    h.command("read.say-all").await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(h.said()[before..], ["The end.", "Town, edit", "After."]);
}

#[tokio::test(start_paused = true)]
async fn reading_on_passes_over_a_blank_line_inside_a_field_with_text() {
    let h = start();
    let p = &h.provider;
    let notes = p.add(node(77), Some(&node(DOCUMENT)), Role::Entry, "Notes", &[State::Focusable, State::Editable, State::MultiLine]);
    p.set_content(&notes, "first\n\nlast");
    p.add(node(AFTER), Some(&node(DOCUMENT)), Role::Paragraph, "After.", &[]);
    h.focus(END).await;
    let before = h.said().len();
    h.command("read.say-all").await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let read = h.said()[before..].to_vec();
    assert!(!read.iter().any(|l| l.contains("blank")), "{read:?}");
    assert_eq!(read.last().map(String::as_str), Some("After."), "{read:?}");
}
