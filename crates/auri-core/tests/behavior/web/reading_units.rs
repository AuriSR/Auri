//! What a link, a heading or a control is, said before its text while the
//! reading moves and after it when the reading is sent to it; moving by
//! sentence; the screen layout on and off. As NVDA does these. Against the
//! in-memory provider.
use crate::support::page;
use page::*;

#[tokio::test(start_paused = true)]
async fn moving_says_what_a_thing_is_before_its_text_and_quick_navigation_after() {
    let h = start();
    h.provider.update(&node(DOCS), |s| s.states = s.states.with(State::Visited));
    h.on_intro().await;
    // A link says its states before its role.
    h.command("browse.next").await;
    assert_eq!(h.last(), "visited, link, Docs");
    h.command("browse.next").await;
    assert_eq!(h.last(), "heading level 2, Install");
    // Sent there by its key, the text comes first.
    h.command("nav.heading.previous").await;
    h.command("nav.link.next").await;
    assert_eq!(h.last(), "the manual, link");
    h.command("nav.link.next").await;
    assert_eq!(h.last(), "Docs, link, visited");
    // A field says what it is called before what it is, either way.
    h.command("browse.next").await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "Search, edit");
    h.command("browse.next").await;
    assert_eq!(h.last(), "check box, not checked, Agree");
}

#[tokio::test(start_paused = true)]
async fn leaving_a_link_or_a_heading_by_character_or_word_says_so_first() {
    let h = start();
    // After the end of the page, a list of one item that ends with a link.
    let p = &h.provider;
    let list = p.add(node(60), Some(&node(DOCUMENT)), Role::List, "", &[]);
    p.update(&list, |s| s.child_count = 1);
    let item = p.add(node(61), Some(&list), Role::ListItem, "", &[]);
    p.set_content(&item, "Read the docs");
    let docs = p.add(node(62), Some(&item), Role::Link, "docs", &[State::Focusable]);
    p.set_inline(&item, 9, 13, &docs);
    p.add(node(63), Some(&node(DOCUMENT)), Role::Paragraph, "Next.", &[]);
    h.on_intro().await;
    // Back by character into the heading before the paragraph, and out of it again.
    h.command("browse.previous-character").await;
    assert_eq!(h.last(), "heading level 1, e");
    h.command("browse.next-character").await;
    assert_eq!(h.last(), "out of heading, A");
    // By line, what is left is not said.
    h.command("browse.previous").await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "Auri reads the screen. See, link, the manual, for more.");
    // Out of a link inside the list, and out of the list: innermost first.
    h.command("browse.bottom").await;
    h.command("browse.previous").await;
    h.command("browse.line-end").await;
    assert_eq!(h.last(), "link, s");
    h.command("browse.next-character").await;
    assert_eq!(h.last(), "out of link, out of list, N");
    // In Turkish, NVDA's words.
    let h = start_as(CoreConfig { announce_lifecycle: false, read_on_load: false, language: auri_i18n::Language::Turkish, ..Default::default() });
    h.on_intro().await;
    h.commands("browse.next-word", 8).await;
    assert_eq!(h.last(), "link dışı, for");
}

#[tokio::test(start_paused = true)]
async fn a_header_of_a_table_the_reading_is_sent_to_is_said_as_a_cell() {
    let h = start();
    let p = &h.provider;
    let table = p.add(node(70), Some(&node(DOCUMENT)), Role::Table, "", &[]);
    // A header that sorts the table when it is clicked, and a cell below it.
    let city = p.add(node(71), Some(&table), Role::ColumnHeader, "City", &[]);
    p.set_cell(&city, &table, 0, 0, 1, 1, &[], &[]);
    p.set_actions(&city, &["click"]);
    let ankara = p.add(node(72), Some(&table), Role::Cell, "Ankara", &[]);
    p.set_cell(&ankara, &table, 1, 0, 1, 1, &[], &["City"]);
    h.focus(END).await;
    // Its place and that it is clickable, then its text: never "column header".
    h.command("nav.clickable.next").await;
    assert_eq!(h.last(), "table with 2 rows and 1 column, row 1, column 1, clickable, City");
}

#[tokio::test(start_paused = true)]
async fn a_field_that_holds_a_value_says_what_it_is_called_first() {
    let h = start();
    let size = h.provider.add(node(60), Some(&node(DOCUMENT)), Role::ComboBox, "Size", &[State::Focusable]);
    h.provider.update(&size, |s| s.value = Some(auri_ax::Value { text: Some("Small".into()), ..Default::default() }));
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "Size, combo box, Small");
    // In Turkish its name and role are one phrase, as focus says them.
    let h = start_as(CoreConfig { announce_lifecycle: false, read_on_load: false, language: auri_i18n::Language::Turkish, ..Default::default() });
    let size = h.provider.add(node(60), Some(&node(DOCUMENT)), Role::ComboBox, "Boyut", &[State::Focusable]);
    h.provider.update(&size, |s| s.value = Some(auri_ax::Value { text: Some("Küçük".into()), ..Default::default() }));
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "Boyut seçim kutusu, Küçük");
}

#[tokio::test(start_paused = true)]
async fn the_field_inside_a_combo_box_is_said_with_what_was_typed_into_it() {
    let h = start();
    let p = &h.provider;
    // A combo box around a field; what it is found to hold is the text of all in it.
    let place = p.add(node(60), Some(&node(DOCUMENT)), Role::ComboBox, "Place", &[State::Expandable, State::Expanded]);
    p.update(&place, |s| s.value = Some(auri_ax::Value { text: Some("Town May June".into()), ..Default::default() }));
    p.set_content(&place, "Ma");
    let town = p.add(node(61), Some(&place), Role::Entry, "Town", &[State::Focusable, State::Editable]);
    p.set_inline(&place, 0, 2, &town);
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "Place, combo box, expanded, Town, edit, Ma");
}

#[tokio::test(start_paused = true)]
async fn a_list_to_choose_from_in_a_line_says_what_it_is_and_what_is_chosen() {
    let h = start();
    let p = &h.provider;
    // The text of the list in the line is the item chosen in it, whatever else it offers.
    let line = p.add(node(60), Some(&node(DOCUMENT)), Role::Paragraph, "", &[]);
    p.set_content(&line, "Pick Apple now");
    let fruits = p.add(node(61), Some(&line), Role::List, "Fruits", &[State::Focusable]);
    p.update(&fruits, |s| s.child_count = 3);
    p.set_inline(&line, 5, 10, &fruits);
    // One the page gives no name.
    let other = p.add(node(62), Some(&node(DOCUMENT)), Role::Paragraph, "", &[]);
    p.set_content(&other, "Green");
    let colours = p.add(node(63), Some(&other), Role::List, "", &[State::Focusable]);
    p.set_inline(&other, 0, 5, &colours);
    // One that takes no focus is not chosen from here: it holds the words of the line.
    let third = p.add(node(64), Some(&node(DOCUMENT)), Role::Paragraph, "", &[]);
    p.set_content(&third, "One");
    let plain = p.add(node(65), Some(&third), Role::List, "", &[]);
    p.update(&plain, |s| s.child_count = 2);
    p.set_inline(&third, 0, 3, &plain);
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "Pick, Fruits, list, Apple, now");
    h.command("browse.next").await;
    assert_eq!(h.last(), "list, Green");
    h.command("browse.next").await;
    assert_eq!(h.last(), "list with 2 items, One, out of list");
}

#[tokio::test(start_paused = true)]
async fn a_list_to_choose_from_on_a_line_of_its_own_says_what_is_chosen() {
    let h = start();
    let p = &h.provider;
    // The page lays it out as a block: it is the piece, and its text the item chosen in it.
    let fruits = p.add(node(60), Some(&node(DOCUMENT)), Role::List, "Fruits", &[State::Focusable]);
    p.update(&fruits, |s| s.child_count = 3);
    p.set_content(&fruits, "Apple");
    // One with nothing in it, and a list one reads.
    let empty = p.add(node(61), Some(&node(DOCUMENT)), Role::List, "Colours", &[State::Focusable]);
    // The text of an empty one is what it is called.
    p.set_content(&empty, "Colours");
    let plain = p.add(node(62), Some(&node(DOCUMENT)), Role::List, "Notes", &[]);
    p.update(&plain, |s| s.child_count = 2);
    p.set_content(&plain, "One Two");
    h.focus(END).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "Fruits, list, Apple");
    h.command("browse.next").await;
    assert_eq!(h.last(), "Colours, list");
    h.command("browse.next").await;
    assert_eq!(h.last(), "Notes, list, with 2 items");
    // By its key too.
    h.command("nav.list.previous").await;
    assert_eq!(h.last(), "Colours, list");
    h.command("nav.list.previous").await;
    assert_eq!(h.last(), "Fruits, list, Apple");
}

#[tokio::test(start_paused = true)]
async fn a_combo_box_without_a_name_is_not_called_by_what_is_chosen_in_it() {
    let h = start();
    let city = h.provider.add(node(60), Some(&node(DOCUMENT)), Role::ComboBox, "", &[State::Focusable]);
    h.provider.update(&city, |s| s.value = Some(auri_ax::Value { text: Some("Bursa".into()), ..Default::default() }));
    h.provider.set_content(&city, "Bursa");
    h.on_intro().await;
    h.command("nav.combo-box.next").await;
    // As focus says it.
    assert_eq!(h.last(), "unlabeled, combo box, Bursa");
}

#[tokio::test(start_paused = true)]
async fn each_line_of_a_long_heading_says_that_it_is_one() {
    let h = start();
    let long = "A heading that goes on and on about everything Auri reads, ".repeat(2);
    h.provider.add(node(60), Some(&node(DOCUMENT)), Role::Heading, long.trim(), &[]);
    h.provider.update(&node(60), |s| s.level = Some(3));
    h.focus(END).await;
    h.command("browse.next").await;
    let first = h.last();
    assert!(first.starts_with("heading level 3, A heading that goes on"), "{first}");
    h.command("browse.next").await;
    let second = h.last();
    assert!(second.starts_with("heading level 3, ") && second != first, "{second}");
}

#[tokio::test(start_paused = true)]
async fn alt_down_and_alt_up_move_by_sentence_and_go_on_into_the_next_piece() {
    let h = start();
    // Five sentences that tell which they are, as long as those of the page.
    let five: Vec<String> = (1..=5).map(|n| format!("The brown fox {n} jumps over the lazy old dog.")).collect();
    h.provider.set_content(&node(LONG), &five.iter().map(|s| format!("{s} ")).collect::<String>());
    h.on_intro().await;
    h.command("browse.next-sentence").await;
    assert_eq!(h.last(), "See, link, the manual, for more.");
    // The last sentence of a piece: on into the next one.
    h.command("browse.next-sentence").await;
    assert_eq!(h.last(), "link, Docs");
    h.command("browse.previous-sentence").await;
    assert_eq!(h.last(), "See, link, the manual, for more.");
    h.command("browse.previous-sentence").await;
    assert_eq!(h.last(), "Auri reads the screen.");
    // From inside a sentence back: the one before it, not its own start.
    h.command("browse.next-word").await;
    h.command("browse.previous-sentence").await;
    assert_eq!(h.last(), "heading level 1, Welcome");
    // A paragraph of several sentences is read one at a time. The last line
    // of it is in the fifth of five: back to the fourth and the third, and
    // on through the fourth and the fifth.
    h.command("browse.bottom").await;
    h.command("browse.previous").await;
    let mut said = Vec::new();
    for command in ["previous", "previous", "next", "next", "next"] {
        h.command(&format!("browse.{command}-sentence")).await;
        said.push(h.last());
    }
    assert_eq!(said, [&five[3], &five[2], &five[3], &five[4], "The end."]);
    // At the end of the document what is there is said again.
    h.command("browse.next-sentence").await;
    assert_eq!(h.last(), "The end.");
    // Nothing of this moved the focus.
    assert_eq!(h.provider.focus_grabs(), Vec::<NodeId>::new());
}

#[tokio::test(start_paused = true)]
async fn with_the_screen_layout_off_each_link_starts_a_line_and_the_words_after_it_stay_on_it() {
    let h = start();
    h.on_intro().await;
    assert_eq!(h.last(), "Auri reads the screen. See, link, the manual, for more.");
    h.command("browse.screen-layout").await;
    assert_eq!(h.last(), "Use screen layout off");
    // In force at once, where the reading is.
    h.command("read.line").await;
    assert_eq!(h.last(), "Auri reads the screen. See");
    h.command("browse.next").await;
    assert_eq!(h.last(), "link, the manual, for more.");
    h.command("browse.next").await;
    assert_eq!(h.last(), "link, Docs", "the next piece");
    h.command("browse.previous").await;
    assert_eq!(h.last(), "link, the manual, for more.");
    h.command("browse.screen-layout").await;
    assert_eq!(h.last(), "Use screen layout on");
    h.command("read.line").await;
    assert_eq!(h.last(), "Auri reads the screen. See, link, the manual, for more.");
    // Each change is kept in the configuration, as NVDA keeps useScreenLayout.
    use auri_control::SettingValue::Bool;
    assert_eq!(*h.saved.lock().unwrap(), vec![("browse.screen_layout", Bool(false)), ("browse.screen_layout", Bool(true))]);
}

#[tokio::test(start_paused = true)]
async fn a_control_in_a_line_is_said_as_it_is_said_alone() {
    let h = start();
    // A row of a form, as a page has it in one line: a label and its slider, a label and its field.
    let row = h.provider.add(node(60), Some(&node(DOCUMENT)), Role::Paragraph, "", &[]);
    h.provider.set_content(&row, "Volume Volume Name Ada Lovelace");
    let volume = h.provider.add(node(61), Some(&row), Role::Slider, "Volume", &[State::Focusable]);
    h.provider.update(&volume, |s| s.value = Some(auri_ax::Value { current: 42.0, minimum: 0.0, maximum: 100.0, text: None }));
    h.provider.set_inline(&row, 7, 13, &volume);
    let name = h.provider.add(node(62), Some(&row), Role::Entry, "Name", &[State::Focusable, State::Editable]);
    h.provider.set_inline(&row, 19, 31, &name);
    h.focus(DOCS).await;
    h.command("browse.bottom").await;
    // The slider by what it is called and what it holds, the field by what it is called and what was typed
    // into it; the label before each is said once, with it.
    assert_eq!(h.last(), "Volume, slider, 42, Name, edit, Ada Lovelace");
    // With the screen layout off each control starts a line, and the label of the next one is on it.
    h.command("browse.screen-layout").await;
    h.command("read.line").await;
    assert_eq!(h.last(), "Volume");
    h.command("browse.next").await;
    assert_eq!(h.last(), "Volume, slider, 42, Name");
    h.command("browse.next").await;
    assert_eq!(h.last(), "Name, edit, Ada Lovelace");
}

#[tokio::test(start_paused = true)]
async fn what_was_pressed_is_read_anew_at_the_next_key() {
    let h = start();
    h.focus(DOCS).await;
    h.command("browse.bottom").await;
    h.command("browse.previous").await;
    h.command("browse.previous").await;
    assert!(h.last().contains("quick brown fox"), "{}", h.last());
    // The page writes the paragraph anew when it is pressed.
    h.command("browse.activate").await;
    h.provider.set_content(&node(LONG), &"Alpha beta gamma delta epsilon zeta eta theta. ".repeat(5));
    // The next line of the same paragraph is a line of what the page has now.
    h.command("browse.next").await;
    assert!(h.last().contains("theta") && !h.last().contains("fox") && !h.last().contains("dog"), "{}", h.last());
}

#[tokio::test(start_paused = true)]
async fn the_screen_layout_is_a_command_of_documents() {
    let h = start();
    let back = h.provider.add(node(10), Some(&node(2)), Role::Button, "Back", &[State::Focusable]);
    h.provider.set_focus(&back);
    h.focus(10).await;
    h.command("browse.screen-layout").await;
    assert_eq!(h.last(), "Not in a document");
    // Nothing changed: nothing is kept.
    assert!(h.saved.lock().unwrap().is_empty());
    // In Turkish, NVDA's words.
    let h = start_as(CoreConfig { announce_lifecycle: false, read_on_load: false, language: auri_i18n::Language::Turkish, ..Default::default() });
    h.focus(DOCS).await;
    h.command("browse.screen-layout").await;
    assert_eq!(h.last(), "Ekran düzenini kullan, kapalı");
    h.command("browse.screen-layout").await;
    assert_eq!(h.last(), "Ekran düzenini kullan, açık");
}

#[tokio::test(start_paused = true)]
async fn a_heading_and_a_list_beside_other_words_are_said_where_they_stand() {
    let h = start();
    // "Topic: <h3 style="display: inline">Games <a>new</a></h3> by Dark. Pages <ul style="display: inline">1 2</ul> end"
    let row = h.provider.add(node(60), Some(&node(DOCUMENT)), Role::Paragraph, "", &[]);
    h.provider.set_content(&row, "Topic: Games new by Dark. Pages 1 2 end");
    let heading = h.provider.add(node(61), Some(&row), Role::Heading, "Games new", &[]);
    h.provider.update(&heading, |s| s.level = Some(3));
    h.provider.set_inline(&row, 7, 16, &heading);
    let new = h.provider.add(node(62), Some(&row), Role::Link, "new", &[]);
    h.provider.set_inline(&row, 13, 16, &new);
    let pages = h.provider.add(node(63), Some(&row), Role::List, "", &[]);
    h.provider.update(&pages, |s| s.child_count = 2);
    h.provider.set_inline(&row, 32, 35, &pages);
    for (id, start) in [(64, 32), (65, 34)] {
        let page = h.provider.add(node(id), Some(&row), Role::Link, "", &[]);
        h.provider.set_inline(&row, start, start + 1, &page);
    }
    h.focus(DOCS).await;
    h.command("browse.bottom").await;
    assert_eq!(h.last(), "Topic:, heading level 3, Games, link, new, by Dark. Pages, list with 2 items, link, 1, link, 2, out of list, end");
    // Each of them starts a line with the screen layout off. A heading is said on each of its lines, a list where it starts and ends.
    h.command("browse.screen-layout").await;
    h.command("read.line").await;
    let mut said = vec![h.last()];
    for _ in 0..4 {
        h.command("browse.next").await;
        said.push(h.last());
    }
    let expected = ["Topic:", "heading level 3, Games", "heading level 3, link, new, by Dark. Pages", "list with 2 items, link, 1", "link, 2, out of list, end"];
    assert_eq!(said, expected);
}
