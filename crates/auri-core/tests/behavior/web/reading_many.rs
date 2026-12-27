//! The keys that jump through a document, the list of elements and
//! selecting, on a page with many elements, some of which went away or
//! belong to a program that does not answer. Against the in-memory provider.
use crate::support::page;
use auri_ax::{AxError, AxResult};
use page::*;

/// The objects directly inside the document before the parts that `many` adds.
const BEFORE: i32 = 9;
/// A program inside the page that is not the browser.
const OTHER: &str = ":1.9";
const NOT_RESPONDING: &str = "The application is not responding";
const UNREADABLE: &str = "The focused object could not be read";

/// What is wrong with one of the headings of the page, by its place among them.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Fault {
    None,
    /// It went away after the document was searched.
    Gone(usize),
    /// It belongs to a program that does not answer.
    Silent(usize),
}

fn button(part: usize) -> u32 {
    2000 + part as u32
}

fn link(number: usize) -> NodeId {
    node(4000 + number as u32)
}

/// The page with parts added after its end: a heading, a button and a
/// paragraph each. With the headings of the whole page, in order.
fn many(parts: usize, fault: Fault) -> (Harness, Vec<NodeId>) {
    let h = start();
    let document = node(DOCUMENT);
    let mut headings = vec![node(WELCOME), node(INSTALL)];
    for part in 0..parts {
        let id = if fault == Fault::Silent(part + 2) { NodeId::new(OTHER, format!("/part/{part}"), 0) } else { node(1000 + part as u32) };
        h.provider.add(id.clone(), Some(&document), Role::Heading, &format!("Part {part}"), &[]);
        h.provider.update(&id, |s| s.level = Some(2));
        h.provider.add(node(button(part)), Some(&document), Role::Button, &format!("Stop {part}"), &[State::Focusable]);
        h.provider.add(node(3000 + part as u32), Some(&document), Role::Paragraph, &format!("Text {part}."), &[]);
        headings.push(id);
    }
    match fault {
        Fault::Gone(index) => h.provider.set_gone_after_search(&headings[index]),
        Fault::Silent(_) => h.provider.set_unresponsive(OTHER, true),
        Fault::None => {}
    }
    (h, headings)
}

/// A command whose answer may wait for a program that does not answer.
async fn slowly(h: &Harness, id: &str) {
    h.command(id).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
}

/// The heading that the key for the next (or the previous) one comes to,
/// found by looking at one heading after the other: the one in the middle
/// of those that are left, until none is left, and then the ones beside the
/// place that was found. `found` is what each heading answers when asked
/// where it is, `here` where the reading is, and `in_text` whether the
/// reading is in the text of a piece.
fn one_by_one(found: &[AxResult<Vec<i32>>], here: &[i32], forward: bool, in_text: bool) -> AxResult<Option<usize>> {
    let (mut low, mut high) = (0, found.len());
    while low < high {
        let middle = (low + high) / 2;
        match &found[middle] {
            Ok(there) if there.as_slice() > here => high = middle,
            Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            _ => low = middle + 1,
        }
    }
    if forward {
        let mut index = low;
        while in_text && matches!(found.get(index), Some(Ok(there)) if there.starts_with(here)) {
            index += 1;
        }
        return Ok((index < found.len()).then_some(index));
    }
    let mut index = low;
    while index > 0 {
        index -= 1;
        match &found[index] {
            Ok(there) if here.starts_with(there) => continue,
            Ok(_) => return Ok(Some(index)),
            Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            Err(_) => continue,
        }
    }
    Ok(None)
}

/// What is said when the key came to `outcome`.
fn said_of(outcome: AxResult<Option<usize>>, found: &[AxResult<Vec<i32>>], forward: bool) -> String {
    match outcome {
        Err(_) => NOT_RESPONDING.into(),
        Ok(None) if forward => "No next heading".into(),
        Ok(None) => "No previous heading".into(),
        Ok(Some(index)) => match (&found[index], index) {
            (Err(AxError::Unresponsive), _) => NOT_RESPONDING.into(),
            (Err(_), _) => UNREADABLE.into(),
            (Ok(_), 0) => "Welcome, heading level 1".into(),
            (Ok(_), 1) => "Install, heading level 2".into(),
            (Ok(_), index) => format!("Part {}, heading level 2", index - 2),
        },
    }
}

/// From every button and every paragraph of the parts, the next and the
/// previous heading are the ones that looking at one heading after the
/// other comes to. Returns everything that was said for those keys.
async fn headings_are_found_as_one_by_one(parts: usize, fault: Fault) -> Vec<String> {
    let (h, headings) = many(parts, fault);
    let mut said = Vec::new();
    let mut found: Vec<AxResult<Vec<i32>>> = vec![Ok(vec![0]), Ok(vec![3])];
    found.extend((0..parts as i32).map(|part| Ok(vec![BEFORE + 3 * part])));
    match fault {
        Fault::Gone(index) => found[index] = Err(AxError::Gone),
        Fault::Silent(index) => found[index] = Err(AxError::Unresponsive),
        Fault::None => {}
    }
    assert_eq!(found.len(), headings.len());
    for part in 0..parts {
        for forward in [true, false] {
            let key = if forward { "nav.heading.next" } else { "nav.heading.previous" };
            // The reading on an object: the button of the part.
            h.focus(DOCS).await;
            h.focus(button(part)).await;
            slowly(&h, key).await;
            let here = [BEFORE + 3 * part as i32 + 1];
            assert_eq!(h.last(), said_of(one_by_one(&found, &here, forward, false), &found, forward), "{fault:?}, button {part}, {key}");
            said.push(h.last());
            // The reading in a text: the paragraph after the button.
            h.focus(DOCS).await;
            h.focus(button(part)).await;
            h.command("browse.next").await;
            assert_eq!(h.last(), format!("Text {part}."));
            slowly(&h, key).await;
            let here = [BEFORE + 3 * part as i32 + 2];
            assert_eq!(h.last(), said_of(one_by_one(&found, &here, forward, true), &found, forward), "{fault:?}, paragraph {part}, {key}");
            said.push(h.last());
        }
    }
    said
}

#[tokio::test(start_paused = true)]
async fn the_next_and_the_previous_heading_from_everywhere_on_a_page_of_many() {
    for parts in [13, 30] {
        let said = headings_are_found_as_one_by_one(parts, Fault::None).await;
        // From the button and from the paragraph of each part: the heading of the next part, and its own.
        let expected: Vec<String> = (0..parts)
            .flat_map(|part| {
                let next = if part + 1 < parts { format!("Part {}, heading level 2", part + 1) } else { "No next heading".to_string() };
                let previous = format!("Part {part}, heading level 2");
                [next.clone(), next, previous.clone(), previous]
            })
            .collect();
        assert_eq!(said, expected);
    }
}

#[tokio::test(start_paused = true)]
async fn a_heading_that_went_away_while_it_was_looked_for_is_stepped_past() {
    for index in 0..15 {
        let said = headings_are_found_as_one_by_one(13, Fault::Gone(index)).await;
        assert!(!said.iter().any(|s| s == UNREADABLE || s == NOT_RESPONDING), "{index}: {said:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_heading_of_a_program_that_does_not_answer_is_said_so_only_where_it_is_looked_at() {
    for index in 2..15 {
        let said = headings_are_found_as_one_by_one(13, Fault::Silent(index)).await;
        // Every search looks at the heading in the middle of the fifteen; at
        // any other, some searches look and some do not.
        assert!(said.iter().any(|s| s == NOT_RESPONDING), "{index}: {said:?}");
        assert_eq!(said.iter().any(|s| s.starts_with("Part ")), index != 7, "{index}: {said:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn what_the_reading_was_on_going_away_starts_the_search_from_the_top() {
    let (h, _) = many(5, Fault::Silent(3));
    // The reading is on a button of a program inside the page, and that program exits.
    let foreign = NodeId::new(":1.8", "/button", 0);
    h.provider.add(foreign.clone(), Some(&node(DOCUMENT)), Role::Button, "Play", &[State::Focusable]);
    h.focus(DOCS).await;
    h.provider.set_focus(&foreign);
    h.queue.push(AxEvent::now(EventKind::FocusGained(foreign.clone())));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.last(), "Play, button");
    h.provider.remove_application(":1.8");
    // No heading is before the top; the first one is after it. The heading
    // that is not answered for is the one in the middle: it does not decide.
    let asked = h.provider.positions_asked().len();
    slowly(&h, "nav.heading.previous").await;
    assert_eq!(h.last(), "No previous heading");
    slowly(&h, "nav.heading.next").await;
    assert_eq!(h.last(), "Welcome, heading level 1");
    assert_eq!(h.provider.positions_asked().len() - asked, 2, "where the reading was, which is gone, and nothing else");
}

#[tokio::test(start_paused = true)]
async fn the_reading_on_something_that_does_not_answer_is_said_so() {
    let (h, _) = many(5, Fault::None);
    let foreign = NodeId::new(OTHER, "/button", 0);
    h.provider.add(foreign.clone(), Some(&node(DOCUMENT)), Role::Button, "Play", &[State::Focusable]);
    h.focus(DOCS).await;
    h.provider.set_focus(&foreign);
    h.queue.push(AxEvent::now(EventKind::FocusGained(foreign.clone())));
    tokio::time::sleep(Duration::from_millis(300)).await;
    h.provider.set_unresponsive(OTHER, true);
    for key in ["nav.heading.next", "nav.heading.previous", "nav.link.previous"] {
        slowly(&h, key).await;
        assert_eq!(h.last(), NOT_RESPONDING, "{key}");
    }
}

#[tokio::test(start_paused = true)]
async fn links_inside_the_text_the_reading_is_in_are_found_by_where_they_stand() {
    let h = start();
    let document = node(DOCUMENT);
    let text = h.provider.add(node(60), Some(&document), Role::Paragraph, "", &[]);
    h.provider.set_content(&text, "See one and two and three here.");
    for (number, (start, name)) in [(4, "one"), (12, "two"), (20, "three")].into_iter().enumerate() {
        let id = h.provider.add(link(number), Some(&text), Role::Link, name, &[State::Focusable]);
        h.provider.set_inline(&text, start, start + name.len(), &id);
    }
    h.provider.add(node(61), Some(&document), Role::Link, "After", &[State::Focusable]);
    h.focus(DOCS).await;
    h.command("browse.bottom").await;
    h.command("browse.previous").await;
    assert_eq!(h.last(), "See, link, one, and, link, two, and, link, three, here.");
    // From the start of the text: the first link in it; from behind it, the one before.
    h.command("nav.link.previous").await;
    assert_eq!(h.last(), "Docs, link");
    h.command("browse.bottom").await;
    h.command("browse.previous").await;
    h.commands("browse.next-word", 3).await;
    assert_eq!(h.last(), "link, two");
    h.command("browse.next-word").await;
    assert_eq!(h.last(), "out of link, and");
    h.command("nav.link.previous").await;
    assert_eq!(h.last(), "two, link");
    h.command("browse.bottom").await;
    h.command("browse.previous").await;
    h.commands("browse.next-word", 4).await;
    h.command("nav.link.next").await;
    assert_eq!(h.last(), "three, link");
    // Behind the last one in the text: on to the link after the paragraph.
    h.command("browse.bottom").await;
    h.command("browse.previous").await;
    h.commands("browse.next-word", 6).await;
    assert_eq!(h.last(), "out of link, here");
    h.command("nav.link.next").await;
    assert_eq!(h.last(), "After, link");
    // A heading is not in the text: it is found by where the paragraph is.
    h.command("browse.bottom").await;
    h.command("browse.previous").await;
    h.command("nav.heading.previous").await;
    assert_eq!(h.last(), "Install, heading level 2");
}

#[tokio::test(start_paused = true)]
async fn what_the_reading_is_inside_of_is_not_the_previous_one() {
    let h = start();
    let document = node(DOCUMENT);
    let second = h.provider.add(node(60), Some(&document), Role::List, "", &[]);
    for (i, name) in ["four", "five"].iter().enumerate() {
        h.provider.add(node(61 + i as u32), Some(&second), Role::ListItem, name, &[]);
    }
    h.provider.update(&second, |s| s.child_count = 2);
    h.focus(DOCS).await;
    h.command("browse.bottom").await;
    // Into a list from outside it: the list is said first.
    assert_eq!(h.last(), "list with 2 items, five");
    // The list the reading is in is not the one before it.
    h.command("nav.list.previous").await;
    assert_eq!(h.last(), "list with 3 items, one");
    h.command("browse.bottom").await;
    h.command("nav.list.next").await;
    assert_eq!(h.last(), "No next list");
}

/// Every item of the open list from its first on: what is said on each.
async fn items(h: &Harness, count: usize) -> Vec<String> {
    h.command("modal.first").await;
    let mut said = vec![h.last()];
    for _ in 1..count {
        h.command("modal.next").await;
        said.push(h.last());
    }
    said
}

/// What the list says on each of `labels`.
fn numbered(labels: &[String]) -> Vec<String> {
    labels.iter().enumerate().map(|(i, label)| format!("{label}, {} of {}", i + 1, labels.len())).collect()
}

#[tokio::test(start_paused = true)]
async fn the_list_of_elements_names_many_in_the_order_of_the_page() {
    let (h, _) = many(13, Fault::None);
    let document = node(DOCUMENT);
    // Links: some called the same, one without a name, one that went away
    // after the search, and one of a program that does not answer.
    let mut links = vec!["the manual".to_string(), "Docs".to_string()];
    for number in 0..21 {
        let name = match number {
            7 => String::new(),
            n if n % 5 == 0 => "Same".to_string(),
            n => format!("Link {n}"),
        };
        let id = if number == 11 { NodeId::new(OTHER, "/link", 0) } else { link(number) };
        h.provider.add(id.clone(), Some(&document), Role::Link, &name, &[State::Focusable]);
        if number == 9 {
            h.provider.set_gone_after_search(&id);
        }
        if ![7, 9, 11].contains(&number) {
            links.push(name);
        }
    }
    // Buttons: one named by its text, one that went away, one that does not answer.
    h.provider.update(&node(button(3)), |s| s.name = String::new());
    h.provider.set_content(&node(button(3)), "Texted");
    h.provider.set_gone_after_search(&node(button(5)));
    h.provider.add(NodeId::new(OTHER, "/button", 0), Some(&document), Role::Button, "Never named", &[State::Focusable]);
    h.provider.set_unresponsive(OTHER, true);
    let buttons: Vec<String> =
        (0..13).filter(|part| *part != 5).map(|part| if part == 3 { "Texted, button".to_string() } else { format!("Stop {part}, button") }).collect();
    let mut headings = vec!["Welcome, level 1".to_string(), "Install, level 2".to_string()];
    headings.extend((0..13).map(|part| format!("Part {part}, level 2")));

    h.focus(DOCS).await;
    slowly(&h, "elements.list").await;
    assert_eq!(h.last(), format!("Elements list. Links, {} items. Docs, 2 of {}", links.len(), links.len()));
    assert_eq!(items(&h, links.len()).await, numbered(&links));
    slowly(&h, "modal.next-kind").await;
    assert_eq!(h.last(), format!("Headings, {} items. Welcome, level 1, 1 of {}", headings.len(), headings.len()));
    assert_eq!(items(&h, headings.len()).await, numbered(&headings));
    slowly(&h, "modal.next-kind").await;
    slowly(&h, "modal.next-kind").await;
    assert_eq!(h.last(), format!("Buttons, {} items. Stop 0, button, 1 of {}", buttons.len(), buttons.len()));
    assert_eq!(items(&h, buttons.len()).await, numbered(&buttons));
    // The list opens on the element before the reading when the reading is on none of them.
    h.command("modal.cancel").await;
    h.focus(button(8)).await;
    h.command("browse.next").await;
    assert_eq!(h.last(), "Text 8.");
    slowly(&h, "elements.list").await;
    assert_eq!(h.last(), format!("Elements list. Buttons, {} items. Stop 8, button, 8 of {}", buttons.len(), buttons.len()));
}

#[tokio::test(start_paused = true)]
async fn a_list_that_takes_too_long_to_name_is_cut_and_says_that_there_are_more() {
    // A twentieth of a second for each: a few are named at once, so that
    // all of them are named within the time the list may take.
    let (h, _) = many(100, Fault::None);
    for part in 0..100 {
        h.provider.set_delay(&node(button(part)), Duration::from_millis(50));
    }
    h.focus(DOCS).await;
    h.command("elements.list").await;
    h.commands("modal.next-kind", 3).await;
    slowly(&h, "modal.cancel").await;
    slowly(&h, "elements.list").await;
    assert!(h.last().starts_with("Elements list. Buttons, 100 items."), "{}", h.last());
    // Half a second for each: it takes longer than the list may take.
    let (h, _) = many(100, Fault::None);
    for part in 0..100 {
        h.provider.set_delay(&node(button(part)), Duration::from_millis(500));
    }
    h.focus(DOCS).await;
    h.command("elements.list").await;
    h.commands("modal.next-kind", 3).await;
    slowly(&h, "modal.cancel").await;
    slowly(&h, "elements.list").await;
    let said = h.last();
    let listed: usize = said.split("Buttons, ").nth(1).and_then(|rest| rest.split(' ').next()).and_then(|count| count.parse().ok()).unwrap_or(0);
    assert!((1..100).contains(&listed), "{said}");
    assert!(said.contains("there are more that are not listed"), "{said}");
    // What is listed is the first of them, in order.
    let first: Vec<String> = (0..listed).map(|part| format!("Stop {part}, button")).collect();
    assert_eq!(items(&h, listed).await, numbered(&first));
}

#[tokio::test(start_paused = true)]
async fn the_list_of_a_document_that_does_not_answer_is_not_opened() {
    let (h, _) = many(3, Fault::None);
    h.focus(DOCS).await;
    h.provider.set_unresponsive(&node(DOCUMENT).app, true);
    slowly(&h, "elements.list").await;
    assert_eq!(h.last(), NOT_RESPONDING);
    assert_ne!(h.layers() & layers::MOVE, 0, "the keys are still those of the document");
    h.provider.set_unresponsive(&node(DOCUMENT).app, false);
    h.command("elements.list").await;
    assert_eq!(h.last(), "Elements list. Links, 2 items. Docs, 2 of 2");
}

#[tokio::test(start_paused = true)]
async fn selecting_while_the_application_does_not_answer_says_so_and_keeps_the_selection() {
    let h = start();
    h.on_intro().await;
    h.command("browse.line-start").await;
    h.command("select.next-word").await;
    assert_eq!(h.last(), "Auri selected");
    h.provider.set_unresponsive(&node(INTRO).app, true);
    for key in ["select.next-word", "select.next-line", "select.all", "select.bottom"] {
        slowly(&h, key).await;
        assert_eq!(h.last(), NOT_RESPONDING, "{key}");
    }
    h.provider.set_unresponsive(&node(INTRO).app, false);
    h.command("select.next-word").await;
    assert_eq!(h.last(), "reads selected");
    h.command("select.copy").await;
    assert_eq!(h.copied().as_deref(), Some("Auri reads "));
}

#[tokio::test(start_paused = true)]
async fn a_list_inside_the_first_item_of_a_list_is_the_next_list_and_the_outer_one_the_previous() {
    let h = start();
    let document = node(DOCUMENT);
    // After the end of the page: Fruits, holding a list of two, then Nuts.
    let outer = h.provider.add(node(60), Some(&document), Role::List, "", &[]);
    h.provider.update(&outer, |s| s.child_count = 2);
    let fruits = h.provider.add(node(61), Some(&outer), Role::ListItem, "", &[]);
    h.provider.add(node(66), Some(&fruits), Role::Paragraph, "Fruits", &[]);
    let inner = h.provider.add(node(62), Some(&fruits), Role::List, "", &[]);
    h.provider.update(&inner, |s| s.child_count = 2);
    h.provider.add(node(63), Some(&inner), Role::ListItem, "apple", &[]);
    h.provider.add(node(64), Some(&inner), Role::ListItem, "pear", &[]);
    h.provider.add(node(65), Some(&outer), Role::ListItem, "Nuts", &[]);
    h.focus(END).await;
    h.command("nav.list.next").await;
    assert_eq!(h.last(), "list with 2 items, Fruits");
    // From its first line, the list inside it comes next, as NVDA finds it.
    h.command("nav.list.next").await;
    assert_eq!(h.last(), "list with 2 items, apple");
    h.command("nav.list.next").await;
    assert_eq!(h.last(), "No next list");
    // Back: the list the reading is in does not count; the one around it
    // does. Being in it already, it is not entered, as NVDA's speech finds it
    // in the fields it spoke last: its first line alone.
    h.command("nav.list.previous").await;
    assert_eq!(h.last(), "Fruits");
}
