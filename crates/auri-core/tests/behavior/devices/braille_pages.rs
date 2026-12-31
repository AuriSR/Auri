//! A web page on a braille display: the line of the reading with what is in
//! it and around it, as NVDA shows it. Against the in-memory provider.
use crate::support::page;
use auri_ax::PagePart;
use auri_braille::Key;
use auri_control::BrailleSettings;
use page::*;

const MAIN: u32 = 70;
const TABLE: u32 = 80;

fn wide(braille: BrailleSettings) -> CoreConfig {
    CoreConfig { announce_lifecycle: false, read_on_load: false, braille, ..Default::default() }
}

/// The page with a display of 80 cells, and the reading at the end.
async fn at_the_end(braille: BrailleSettings, build: impl FnOnce(&Harness)) -> Harness {
    let h = start_as(wide(braille));
    build(&h);
    h.connect_display(80).await;
    h.focus(END).await;
    h
}

/// The lines the display shows as the reading goes on by line, `count` of them.
async fn next_lines(h: &Harness, count: usize) -> Vec<String> {
    let mut shown = Vec::new();
    for _ in 0..count {
        h.command("browse.next").await;
        shown.push(h.braille());
    }
    shown
}

#[tokio::test(start_paused = true)]
async fn a_line_shows_what_each_object_in_it_is_before_its_text() {
    let h = at_the_end(BrailleSettings::default(), |_| {}).await;
    h.command("browse.top").await;
    assert_eq!(h.braille(), "h1 Welcome");
    assert_eq!(
        next_lines(&h, 5).await,
        ["Auri reads the screen. See lnk the manual for more.", "lnk Docs", "h2 Install", "edt Search", "⣏⣀⣹ chk Agree"]
    );
}

#[tokio::test(start_paused = true)]
async fn a_container_is_shown_where_it_starts_and_where_it_ends_however_the_line_is_come_to() {
    let h = at_the_end(BrailleSettings::default(), |h| {
        let p = &h.provider;
        let main = p.add(node(MAIN), Some(&node(DOCUMENT)), Role::Landmark, "", &[]);
        p.update(&main, |s| {
            s.page_part = Some(PagePart::Main);
            s.child_count = 2;
        });
        p.add(node(71), Some(&main), Role::Heading, "Notes", &[]);
        p.update(&node(71), |s| s.level = Some(2));
        let quote = p.add(node(72), Some(&main), Role::Section, "", &[]);
        p.update(&quote, |s| {
            s.page_part = Some(PagePart::BlockQuote);
            s.child_count = 1;
        });
        p.add(node(73), Some(&quote), Role::Paragraph, "Nothing about us.", &[]);
    })
    .await;
    // A landmark's end is not shown, as it is not said.
    let down = next_lines(&h, 2).await;
    assert_eq!(down, ["lmk main h2 Notes", "bqt Nothing about us. bqt end"]);
    h.command("browse.previous").await;
    assert_eq!(h.braille(), down[0]);
    // The list of the page: its start with the number of its items, its end after the last.
    h.command("browse.top").await;
    h.commands("browse.next", 5).await;
    assert_eq!(next_lines(&h, 3).await, ["lst3 one", "two", "three lst end"]);
}

#[tokio::test(start_paused = true)]
async fn a_cell_shows_its_row_the_header_of_its_column_and_its_column() {
    let cell = |row: i32, column: i32| node(100 + (row * 10 + column) as u32);
    let h = at_the_end(BrailleSettings::default(), |h| {
        let p = &h.provider;
        let table = p.add(node(TABLE), Some(&node(DOCUMENT)), Role::Table, "", &[]);
        p.update(&table, |s| s.child_count = 4);
        for (at, (text, header)) in [("City", ""), ("Rent", ""), ("Ankara", "City"), ("900", "Rent")].into_iter().enumerate() {
            let (row, column) = (at as i32 / 2, at as i32 % 2);
            let id = p.add(cell(row, column), Some(&table), if row == 0 { Role::ColumnHeader } else { Role::Cell }, text, &[]);
            let headers: &[&str] = if header.is_empty() { &[] } else { &[header] };
            p.set_cell(&id, &table, row, column, 1, 1, &[], headers);
        }
    })
    .await;
    assert_eq!(next_lines(&h, 4).await, ["tbl r1 c1 City", "r1 c2 Rent", "r2 City c1 Ankara", "r2 Rent c2 900 tbl end"]);
}

#[tokio::test(start_paused = true)]
async fn a_routing_key_goes_to_the_character_or_the_object_under_it_and_from_there_activates_it() {
    let h = at_the_end(BrailleSettings::default(), |_| {}).await;
    h.command("browse.top").await;
    h.command("browse.next").await;
    let line = h.braille();
    // The capitals before it have a sign, except in the word the cursor is on: two of its three letters are under the key.
    let cell = line[..line.find("lnk").unwrap()].chars().count() as u16 + 2;
    h.display_key(Key::Route(cell)).await;
    assert!(h.provider.activated().is_empty(), "the first press goes there");
    h.display_key(Key::Route(cell)).await;
    assert_eq!(h.provider.activated(), vec![node(MANUAL)]);
}

#[tokio::test(start_paused = true)]
async fn what_is_selected_is_shown_with_its_cells_and_without_a_cursor() {
    let mut h = at_the_end(BrailleSettings::default(), |_| {}).await;
    h.command("browse.top").await;
    h.command("browse.next").await;
    for _ in 0..4 {
        h.command("select.next-character").await;
    }
    let frame = h.written();
    assert_eq!(frame.cursor, None);
    // "Auri", its capital with a sign now that the cursor is not in it.
    let selected = |c: &u8| c & 0xC0 == 0xC0;
    assert_eq!(frame.cells.iter().take_while(|c| selected(c)).count(), 5, "{:?}", frame.cells);
    assert!(!frame.cells[5..].iter().any(selected));
    // The next line selected as well: the display shows the end that moves.
    h.command("select.next-line").await;
    h.command("select.next-line").await;
    assert!(!h.braille().contains("Auri reads"), "{}", h.braille());
}

#[tokio::test(start_paused = true)]
async fn read_by_paragraph_the_whole_paragraph_is_shown_after_its_mark() {
    let by_paragraph = BrailleSettings { by_paragraph: true, paragraph_marker: "¶", ..Default::default() };
    let h = at_the_end(by_paragraph, |_| {}).await;
    // The display shows where the reading is in it: at its last line, and come to from above at its start.
    h.command("browse.previous").await;
    assert!(h.braille().ends_with("the lazy dog."), "{}", h.braille());
    h.command("browse.top").await;
    h.commands("browse.next", 9).await;
    assert!(h.braille().starts_with("¶ The quick brown fox"), "{}", h.braille());
    // To its end by the keys that pan, and then to the next paragraph.
    let mut last = String::new();
    for _ in 0..8 {
        h.display_key(Key::PanForward).await;
        last = h.braille();
        if last.contains("The end.") {
            break;
        }
    }
    assert_eq!(last, "¶ The end.");
}

#[tokio::test(start_paused = true)]
async fn a_line_the_display_moves_to_is_said_only_where_it_is_wanted() {
    let h = at_the_end(BrailleSettings::default(), |_| {}).await;
    h.command("browse.top").await;
    let before = h.said().len();
    h.display_key(Key::LineDown).await;
    assert_eq!(h.said().len(), before);
    let h = at_the_end(BrailleSettings { speak_on_navigating: true, ..Default::default() }, |_| {}).await;
    h.command("browse.top").await;
    let before = h.said().len();
    h.display_key(Key::LineDown).await;
    assert_eq!(h.said()[before..], ["Auri reads the screen. See, link, the manual, for more."]);
}
