//! Selecting and copying, the list of elements, looking for text, and the
//! keys that jump through a document. Against the in-memory provider.
use crate::support::page;
use page::*;

#[tokio::test(start_paused = true)]
async fn shift_selects_and_says_what_was_selected_or_unselected() {
    let h = start();
    h.on_intro().await;
    h.command("browse.line-start").await;
    h.command("select.next-character").await;
    assert_eq!(h.last(), "A selected");
    h.command("select.next-word").await;
    assert_eq!(h.last(), "uri selected");
    h.command("select.next-word").await;
    assert_eq!(h.last(), "reads selected");
    h.command("select.previous-word").await;
    assert_eq!(h.last(), "reads unselected");
    h.command("select.copy").await;
    assert_eq!(h.last(), "Copied to clipboard");
    assert_eq!(h.copied().as_deref(), Some("Auri "));
    // Back across where selecting began: one part goes, another comes.
    h.commands("select.previous-word", 2).await;
    assert_eq!(h.last(), "Welcome selected");
    h.command("read.selection").await;
    assert_eq!(h.last(), "selected Welcome");
    // Moving without Shift lets go of the selection.
    h.command("browse.next").await;
    assert_eq!(h.last(), "Auri reads the screen. See, link, the manual, for more., selection removed");
    h.command("select.copy").await;
    assert_eq!(h.last(), "No selection");
}

#[tokio::test(start_paused = true)]
async fn a_selection_reaches_across_pieces_and_is_copied_with_line_breaks() {
    let h = start();
    h.on_intro().await;
    h.command("browse.line-start").await;
    h.command("select.next-line").await;
    assert_eq!(h.last(), "Auri reads the screen. See the manual for more. selected");
    h.command("select.next-line").await;
    assert_eq!(h.last(), "Docs selected");
    h.command("select.copy").await;
    assert_eq!(h.copied().as_deref(), Some("Auri reads the screen. See the manual for more.\nDocs\n"));
    h.command("select.previous-line").await;
    assert_eq!(h.last(), "Docs unselected");
    // To the end of the line, and to the start of it.
    h.command("browse.top").await;
    h.command("browse.next-character").await;
    h.command("select.line-end").await;
    assert_eq!(h.last(), "elcome selected");
    h.command("select.line-start").await;
    assert_eq!(h.last(), "elcome unselected. W selected");
    // Everything. A short document is read out; of a long one the length is said.
    h.command("select.all").await;
    assert!(h.last().starts_with("Welcome Auri reads") && h.last().ends_with("The end. selected"), "{}", h.last());
    h.provider.set_content(&node(LONG), &"The quick brown fox jumps over the lazy dog. ".repeat(20));
    h.command("browse.top").await;
    h.command("select.all").await;
    assert!(h.last().ends_with("characters selected"), "{}", h.last());
    h.command("select.copy").await;
    let all = h.copied().unwrap_or_default();
    assert!(all.starts_with("Welcome\nAuri reads") && all.trim_end().ends_with("The end."), "{all}");
    assert!(all.contains("\none\ntwo\nthree\n"), "{all}");
}

#[tokio::test(start_paused = true)]
async fn single_letter_navigation_can_be_switched_off() {
    let h = start();
    h.focus(DOCS).await;
    assert_ne!(h.layers() & layers::LETTERS, 0);
    h.command("browse.single-letter-navigation").await;
    assert_eq!(h.last(), "Single letter navigation off");
    assert_eq!(h.layers() & layers::LETTERS, 0, "letters reach the page");
    assert_ne!(h.layers() & layers::MOVE, 0, "the arrows still read");
    h.command("browse.single-letter-navigation").await;
    assert_eq!(h.last(), "Single letter navigation on");
    assert_ne!(h.layers() & layers::LETTERS, 0);
}

#[tokio::test(start_paused = true)]
async fn the_list_of_elements_is_moved_through_narrowed_and_acted_on() {
    let h = start();
    h.focus(DOCS).await;
    h.command("elements.list").await;
    assert_eq!(h.last(), "Elements list. Links, 2 items. Docs, 2 of 2");
    assert_eq!(h.layers(), layers::MODAL, "every key is the list's while it is open");
    h.command("modal.previous").await;
    assert_eq!(h.last(), "the manual, 1 of 2");
    h.command("modal.next-kind").await;
    assert_eq!(h.last(), "Headings, 2 items. Welcome, level 1, 1 of 2");
    h.command("modal.next").await;
    assert_eq!(h.last(), "Install, level 2, 2 of 2");
    h.command("modal.next-kind").await;
    assert_eq!(h.last(), "Form fields, 2 items. Search, edit, 1 of 2");
    // Typing narrows the list to what contains the text; Backspace widens it again.
    h.type_text("ag").await;
    assert_eq!(h.last(), "Agree, check box, not checked, 1 of 1");
    h.type_text("x").await;
    assert_eq!(h.last(), "No items");
    h.command("modal.erase").await;
    assert_eq!(h.last(), "Agree, check box, not checked, 1 of 1");
    // Enter on anything but a link or a button moves the reading there.
    h.command("modal.accept").await;
    assert_eq!(h.last(), "Agree, check box, not checked");
    assert_ne!(h.layers() & layers::MOVE, 0);
    assert!(h.provider.activated().is_empty());
    // On a link, Enter activates it; Shift+Enter only moves to it.
    h.command("elements.list").await;
    assert_eq!(h.last(), "Elements list. Form fields, 2 items. Agree, check box, not checked, 2 of 2");
    h.commands("modal.previous-kind", 2).await;
    assert_eq!(h.last(), "Links, 2 items. Docs, 2 of 2");
    h.command("modal.move").await;
    assert_eq!(h.last(), "Docs, link");
    h.command("elements.list").await;
    h.command("modal.first").await;
    h.command("modal.accept").await;
    assert_eq!(h.provider.activated(), [node(MANUAL)]);
    // Escape closes without doing anything.
    h.command("elements.list").await;
    h.command("modal.cancel").await;
    assert_ne!(h.layers() & layers::MOVE, 0);
}

#[tokio::test(start_paused = true)]
async fn looking_for_text_moves_to_where_it_occurs() {
    let h = start();
    h.focus(DOCS).await;
    h.command("browse.top").await;
    // Nothing looked for yet: "find next" asks for the text too.
    h.command("find.next").await;
    assert_eq!(h.last(), "Type the text you wish to find");
    assert_eq!(h.layers(), layers::MODAL);
    h.type_text("SCREEN").await;
    assert_eq!(h.last(), "N");
    // The line found is said as moving there says it, what a link is first (NVDA's doFindText).
    h.command("modal.accept").await;
    assert_eq!(h.last(), "screen. See, link, the manual, for more.");
    assert_ne!(h.layers() & layers::MOVE, 0);
    h.command("find.next").await;
    assert_eq!(h.last(), "text \"SCREEN\" not found");
    h.command("find.start").await;
    h.type_text("lazyx").await;
    h.command("modal.erase").await;
    assert_eq!(h.last(), "x");
    h.command("modal.accept").await;
    assert!(h.last().starts_with("lazy dog."), "{}", h.last());
    h.command("find.next").await;
    assert!(h.last().starts_with("lazy dog."), "{}", h.last());
    h.commands("find.previous", 2).await;
    assert_eq!(h.last(), "text \"lazy\" not found");
}

#[tokio::test(start_paused = true)]
async fn the_start_and_the_end_of_a_list_are_one_key_away() {
    let h = start();
    h.focus(DOCS).await;
    h.command("browse.container-end").await;
    assert_eq!(h.last(), "Not in a container");
    h.commands("nav.list-item.next", 2).await;
    assert_eq!(h.last(), "two");
    h.command("browse.container-start").await;
    assert_eq!(h.last(), "one");
    h.command("browse.next").await;
    assert_eq!(h.last(), "two");
    h.command("browse.container-end").await;
    assert!(h.last().starts_with("The quick brown fox"), "{}", h.last());
}

#[tokio::test(start_paused = true)]
async fn text_past_a_block_of_links_and_paragraphs_of_prose() {
    let h = start();
    h.focus(DOCS).await;
    h.command("browse.top").await;
    // From the top: the long paragraph after the last link, not the short texts between.
    h.command("nav.text-after-links.next").await;
    assert_eq!(h.last(), "Install, heading level 2");
    h.command("nav.text-after-links.next").await;
    assert_eq!(h.last(), "No more text after a block of links");
    // P moves by paragraphs that read like prose: a sentence, not a label.
    // NVDA reports what P finds as it reports moving the caret: the link's role first.
    h.command("browse.top").await;
    h.command("nav.text-paragraph.next").await;
    assert_eq!(h.last(), "Auri reads the screen. See, link, the manual, for more.");
    h.command("nav.text-paragraph.next").await;
    assert!(h.last().starts_with("The quick brown fox"), "{}", h.last());
    h.command("nav.text-paragraph.previous").await;
    assert_eq!(h.last(), "Auri reads the screen. See, link, the manual, for more.");
    h.command("nav.text-paragraph.previous").await;
    assert_eq!(h.last(), "No previous text paragraph");
}

#[tokio::test(start_paused = true)]
async fn reading_on_lets_go_of_the_selection() {
    let h = start();
    h.on_intro().await;
    h.command("browse.line-start").await;
    h.command("select.next-word").await;
    assert_eq!(h.last(), "Auri selected");
    // The reading moves on by itself: what was selected is not carried along.
    h.command("read.say-all").await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    h.command("select.copy").await;
    assert_eq!(h.last(), "No selection");
    // Selecting starts anew from where the reading stopped: the start of the last line.
    h.command("select.next-word").await;
    assert_eq!(h.last(), "The selected");
}
