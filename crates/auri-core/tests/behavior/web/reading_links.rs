//! A link in a heading, in the item of a list or in the cell of a table is
//! said to be one where a single key or the table keys go to what holds it,
//! and Enter follows it from there, as NVDA has it: its keys put the caret
//! at the start of what they go to. Against the in-memory provider.
use crate::support::page;
use page::*;

const TITLE: u32 = 200;
const TITLE_LINK: u32 = 201;
const TOPIC: u32 = 210;
const TOPIC_LINK: u32 = 211;
const TWO: u32 = 220;
const FIRST: u32 = 221;
const SECOND: u32 = 222;
const AROUND: u32 = 230;
const AROUND_HEADING: u32 = 231;
const TABLE: u32 = 70;

fn heading(h: &Harness, id: u32, level: i32, text: &str, links: &[(u32, &str)]) {
    let p = &h.provider;
    let heading = p.add(node(id), Some(&node(DOCUMENT)), Role::Heading, text, &[]);
    p.update(&heading, |s| s.level = Some(level as u32));
    p.set_content(&heading, text);
    p.set_inert(&heading);
    links_in(h, &heading, text, links);
}

/// Links in the text of `holder`, each where its words are.
fn links_in(h: &Harness, holder: &NodeId, text: &str, links: &[(u32, &str)]) {
    for (id, name) in links {
        let link = h.provider.add(node(*id), Some(holder), Role::Link, name, &[State::Focusable]);
        let start = text[..text.find(name).unwrap()].chars().count();
        h.provider.set_inline(holder, start, start + name.chars().count(), &link);
    }
}

/// After the page: headings with links in them, and a link around a heading.
fn with_headings(h: &Harness) {
    heading(h, TITLE, 3, "News", &[(TITLE_LINK, "News")]);
    heading(h, TOPIC, 4, "1 A topic", &[(TOPIC_LINK, "A topic")]);
    heading(h, TWO, 5, "See this and that", &[(FIRST, "this"), (SECOND, "that")]);
    let p = &h.provider;
    let link = p.add(node(AROUND), Some(&node(DOCUMENT)), Role::Link, "A story", &[State::Focusable]);
    let inside = p.add(node(AROUND_HEADING), Some(&link), Role::Heading, "A story", &[]);
    p.update(&inside, |s| s.level = Some(6));
    p.set_inert(&inside);
    p.set_inline(&link, 0, 7, &inside);
}

fn cell(row: i32, column: i32) -> NodeId {
    node(100 + (row * 10 + column) as u32)
}

fn in_cell(row: i32, column: i32, link: u32) -> NodeId {
    node(300 + (row as u32 * 10 + column as u32) * 10 + link)
}

/// The files of a repository, as GitHub shows them:
///   Name         Message           Date
///   src (link)   Fix (#17) (link)  yesterday
///   (link)       By someone (link), Details (button)   (empty)
fn with_files(h: &Harness) {
    let p = &h.provider;
    let table = p.add(node(TABLE), Some(&node(DOCUMENT)), Role::Table, "", &[]);
    p.set_inert(&table);
    let rows = [["Name", "Message", "Date"], ["src", "Fix (#17)", "yesterday"], ["notes", "By someone Details", ""]];
    for (r, row) in rows.iter().enumerate() {
        for (c, text) in row.iter().enumerate() {
            let role = if r == 0 { Role::ColumnHeader } else { Role::Cell };
            let id = p.add(cell(r as i32, c as i32), Some(&table), role, text, &[]);
            p.set_inert(&id);
            let headers: Vec<&str> = if r > 0 { vec![rows[0][c]] } else { vec![] };
            p.set_cell(&id, &table, r as i32, c as i32, 1, 1, &[], &headers);
        }
    }
    links_in(h, &cell(1, 0), "src", &[(300 + 100, "src")]);
    links_in(h, &cell(1, 1), "Fix (#17)", &[(300 + 111, "#17")]);
    // Blocks in the cell: each a piece of its own.
    let link = p.add(in_cell(2, 0, 0), Some(&cell(2, 0)), Role::Link, "notes", &[State::Focusable]);
    p.set_address(&link, "https://example.org/notes");
    let by = p.add(in_cell(2, 1, 0), Some(&cell(2, 1)), Role::Paragraph, "By someone", &[]);
    p.set_inert(&by);
    links_in(h, &by, "By someone", &[(300 + 211, "someone")]);
    p.add(in_cell(2, 1, 2), Some(&cell(2, 1)), Role::Button, "Details", &[State::Focusable]);
}

impl Harness {
    fn activated(&self) -> Option<NodeId> {
        self.provider.activated().last().cloned()
    }
}

#[tokio::test(start_paused = true)]
async fn a_heading_says_the_links_in_it_and_enter_follows_the_one_it_starts_with() {
    let h = start();
    with_headings(&h);
    h.focus(END).await;
    h.command("nav.heading-3.next").await;
    assert_eq!(h.last(), "News, link, heading level 3");
    h.command("browse.activate").await;
    assert_eq!(h.activated(), Some(node(TITLE_LINK)));
    assert!(h.provider.focus_grabs().contains(&node(TITLE_LINK)), "the link has the focus as it is followed");
}

#[tokio::test(start_paused = true)]
async fn words_before_the_link_of_a_heading_do_not_keep_enter_from_it() {
    let h = start();
    with_headings(&h);
    h.focus(END).await;
    h.command("nav.heading-4.next").await;
    assert_eq!(h.last(), "1, A topic, link, heading level 4");
    h.command("browse.activate").await;
    assert_eq!(h.activated(), Some(node(TOPIC_LINK)));
    // Of several, the first.
    h.command("nav.heading-5.next").await;
    assert_eq!(h.last(), "See, this, link, and, that, link, heading level 5");
    h.command("browse.activate").await;
    assert_eq!(h.activated(), Some(node(FIRST)));
}

#[tokio::test(start_paused = true)]
async fn a_heading_come_to_by_line_is_followed_from_the_words_before_its_link() {
    let h = start();
    with_headings(&h);
    h.focus(END).await;
    h.commands("browse.next", 2).await;
    assert_eq!(h.last(), "heading level 4, 1, link, A topic");
    h.command("browse.activate").await;
    assert_eq!(h.activated(), Some(node(TOPIC_LINK)));
}

#[tokio::test(start_paused = true)]
async fn a_heading_inside_a_link_says_the_link_and_enter_follows_it() {
    let h = start();
    with_headings(&h);
    h.focus(END).await;
    h.command("nav.heading-6.next").await;
    assert_eq!(h.last(), "A story, heading level 6, link");
    h.command("browse.activate").await;
    assert_eq!(h.activated(), Some(node(AROUND)));
}

#[tokio::test(start_paused = true)]
async fn going_back_from_a_heading_that_is_a_link_goes_to_the_one_before() {
    let h = start();
    with_headings(&h);
    h.focus(END).await;
    h.commands("nav.heading.next", 2).await;
    assert!(h.last().starts_with("1, A topic"), "{}", h.last());
    h.command("nav.heading.previous").await;
    assert_eq!(h.last(), "News, link, heading level 3");
}

#[tokio::test(start_paused = true)]
async fn a_cell_says_its_link_and_enter_follows_it() {
    let h = start();
    with_files(&h);
    h.focus(END).await;
    h.command("nav.table.next").await;
    h.command("table.next-row").await;
    assert_eq!(h.last(), "row 2, link, src");
    h.command("browse.activate").await;
    assert_eq!(h.activated(), Some(node(400)));
    // Words before it: the first link of the cell.
    h.command("table.next-column").await;
    assert_eq!(h.last(), "Message, column 2, Fix (, link, #17");
    h.command("browse.activate").await;
    assert_eq!(h.activated(), Some(node(411)));
}

#[tokio::test(start_paused = true)]
async fn a_cell_of_blocks_says_what_is_in_all_of_them() {
    let h = start();
    with_files(&h);
    h.focus(END).await;
    h.command("nav.table.next").await;
    h.commands("table.next-row", 2).await;
    assert_eq!(h.last(), "row 3, link, notes");
    h.command("browse.activate").await;
    assert_eq!(h.activated(), Some(in_cell(2, 0, 0)));
    h.command("table.next-column").await;
    assert_eq!(h.last(), "Message, column 2, By, link, someone, button, Details");
    h.command("browse.activate").await;
    assert_eq!(h.activated(), Some(node(511)));
    h.command("table.next-column").await;
    assert_eq!(h.last(), "Date, column 3");
    let before = h.provider.activated().len();
    h.command("browse.activate").await;
    assert_eq!(h.provider.activated().len(), before, "nothing in an empty cell to press");
}

#[tokio::test(start_paused = true)]
async fn a_row_and_a_column_are_read_with_their_links() {
    let h = start();
    with_files(&h);
    h.focus(END).await;
    h.command("nav.table.next").await;
    h.command("table.next-row").await;
    h.command("table.read-row").await;
    assert_eq!(h.last(), "link, src, Fix (, link, #17, yesterday");
    h.command("table.read-column").await;
    assert_eq!(h.last(), "Name, link, src, link, notes");
    h.command("table.previous-column").await;
    assert_eq!(h.last(), "link, src", "the edge of the table: the cell again");
    h.command("table.read-row-from-here").await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let said = h.said();
    assert_eq!(said[said.len() - 3..], ["link, src", "Message, column 2, Fix (, link, #17", "Date, column 3, yesterday"]);
}

#[tokio::test(start_paused = true)]
async fn what_a_click_does_something_with_is_pressed_itself_not_a_link_further_in_it() {
    let h = start();
    let p = &h.provider;
    with_headings(&h);
    with_files(&h);
    for clickable in [node(TOPIC), node(TITLE), cell(1, 1)] {
        p.set_actions(&clickable, &["click"]);
    }
    h.focus(END).await;
    h.command("nav.heading-4.next").await;
    h.command("browse.activate").await;
    assert_eq!(h.activated(), Some(node(TOPIC)));
    // The link it starts with is what the caret is on.
    h.command("nav.heading-3.previous").await;
    h.command("browse.activate").await;
    assert_eq!(h.activated(), Some(node(TITLE_LINK)));
    // Come to by line.
    h.command("browse.next").await;
    assert_eq!(h.last(), "heading level 4, 1, link, A topic");
    h.command("browse.activate").await;
    assert_eq!(h.activated(), Some(node(TOPIC)));
    // The row of a message that opens it, with a link among its words.
    h.command("nav.table.next").await;
    h.command("table.next-row").await;
    h.command("table.next-column").await;
    h.command("browse.activate").await;
    assert_eq!(h.activated(), Some(cell(1, 1)));
}

#[tokio::test(start_paused = true)]
async fn a_button_further_in_a_cell_is_not_pressed_from_the_cell() {
    let h = start();
    let p = &h.provider;
    with_files(&h);
    let row = cell(1, 2);
    p.add(node(600), Some(&row), Role::Button, "Delete", &[State::Focusable]);
    p.set_content(&row, "yesterday Delete");
    p.set_inline(&row, 10, 16, &node(600));
    h.focus(END).await;
    h.command("nav.table.next").await;
    h.command("table.next-row").await;
    h.commands("table.next-column", 2).await;
    assert_eq!(h.last(), "Date, column 3, yesterday, button, Delete");
    h.command("browse.activate").await;
    assert_eq!(h.activated(), None);
}

#[tokio::test(start_paused = true)]
async fn the_item_of_a_list_says_its_link() {
    let h = start();
    let p = &h.provider;
    let list = p.add(node(240), Some(&node(DOCUMENT)), Role::List, "", &[]);
    let item = p.add(node(241), Some(&list), Role::ListItem, "Home", &[]);
    p.set_inert(&item);
    links_in(&h, &item, "Home", &[(242, "Home")]);
    p.update(&list, |s| s.child_count = 1);
    h.focus(END).await;
    h.command("nav.list-item.next").await;
    assert_eq!(h.last(), "list with 1 item, Home, link");
    h.command("browse.activate").await;
    assert_eq!(h.activated(), Some(node(242)));
}

#[tokio::test(start_paused = true)]
async fn the_destination_of_the_link_of_a_cell_or_a_heading_is_told() {
    let h = start();
    with_files(&h);
    with_headings(&h);
    h.provider.set_address(&node(TOPIC_LINK), "https://example.org/topic");
    h.focus(END).await;
    h.command("nav.table.next").await;
    h.commands("table.next-row", 2).await;
    h.command("read.link-destination").await;
    assert_eq!(h.last(), "https://example.org/notes");
    h.command("nav.heading-4.next").await;
    h.command("read.link-destination").await;
    assert_eq!(h.last(), "https://example.org/topic");
}

#[tokio::test(start_paused = true)]
async fn a_key_passed_on_from_a_heading_goes_to_its_link() {
    let h = start();
    with_headings(&h);
    h.focus(END).await;
    h.command("nav.heading-3.next").await;
    h.command("browse.pass-through").await;
    assert_eq!(h.provider.focus_grabs().last(), Some(&node(TITLE_LINK)));
}
