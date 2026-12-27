//! Browse mode in a text document of an office program: the mode of each
//! document, the keys it takes, moving by what the document holds, links,
//! the list of elements and looking for text.

use auri_ax::{AxEvent, Comment, EventKind, ListItem, MarkKind, NodeId, OfficeKind, Provider, Role, State};
use auri_core::layers;
use auri_core::{Core, CoreConfig, EventQueue, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DOCUMENT: u32 = 20;
const TITLE: u32 = 21;
const INTRO: u32 = 22;
const FIRST_ITEM: u32 = 23;
const SECOND_ITEM: u32 = 24;
const CELL: u32 = 25;
const NEXT_CELL: u32 = 26;
const INNER: u32 = 27;
const QUOTE: u32 = 28;
const CHAPTER: u32 = 29;
const PICTURED: u32 = 30;
const LAST: u32 = 31;
const TABLE: u32 = 40;
const INNER_TABLE: u32 = 41;
const OTHER_DOCUMENT: u32 = 50;
const OTHER_TEXT: u32 = 51;

const FLOW: [(u32, &str); 11] = [
    (TITLE, "Notes on birds"),
    (INTRO, "See the site or the chapter, wich was put in taken out."),
    (FIRST_ITEM, "Robins"),
    (SECOND_ITEM, "Wrens"),
    (CELL, "Name"),
    (INNER, "Inner"),
    (NEXT_CELL, "Count"),
    (QUOTE, "A bird in the hand."),
    (CHAPTER, "2 Wings"),
    (PICTURED, "Look: \u{fffc} and more."),
    (LAST, "The end."),
];

struct Writer {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: tokio::sync::mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
    layers: Arc<Mutex<Vec<u32>>>,
    opened: Arc<Mutex<Vec<String>>>,
    focused: Mutex<Option<u32>>,
}

fn start() -> Writer {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "soffice", &[]);
    let window = p.add(node(2), Some(&app), Role::Window, "birds.odt — LibreOffice Writer", &[]);
    let document = p.add(node(DOCUMENT), Some(&window), Role::Document, "birds - LibreOffice Document", &[]);
    let table = p.add(node(TABLE), Some(&document), Role::Table, "Table1", &[]);
    let inner = p.add(node(INNER_TABLE), Some(&table), Role::Table, "Table2", &[]);
    let paragraph = |id: u32, within: &NodeId, text: &str| {
        let role = if matches!(id, TITLE | CHAPTER) { Role::Heading } else { Role::Paragraph };
        let n = p.add(node(id), Some(within), role, "", &[State::Focusable, State::Editable, State::MultiLine]);
        p.set_text(&n, text, 0);
        p.update(&n, |s| s.libreoffice = true);
        n
    };
    for (id, text) in FLOW {
        let within = match id {
            CELL | NEXT_CELL => &table,
            INNER => &inner,
            _ => &document,
        };
        paragraph(id, within, text);
    }
    let other = p.add(node(OTHER_DOCUMENT), Some(&window), Role::Document, "other - LibreOffice Document", &[]);
    paragraph(OTHER_TEXT, &other, "Another text.");
    for n in [&document, &other] {
        p.update(n, |s| {
            s.libreoffice = true;
            s.office_kind = Some(OfficeKind::Text);
            s.office_document = true;
        });
    }
    p.set_flow(FLOW.iter().map(|(id, _)| node(*id)).collect());
    p.add_mark(&node(TITLE), 0, 14, MarkKind::Heading(1));
    p.add_mark(&node(CHAPTER), 0, 7, MarkKind::Heading(2));
    p.add_mark(&node(INTRO), 8, 12, MarkKind::Link("https://example.org/birds".into()));
    p.add_mark(&node(INTRO), 20, 27, MarkKind::Link("#Wings|outline".into()));
    p.add_mark(&node(INTRO), 29, 33, MarkKind::Misspelled);
    p.add_mark(&node(INTRO), 38, 44, MarkKind::Inserted);
    p.add_mark(&node(INTRO), 45, 54, MarkKind::Deleted);
    p.add_mark(&node(LAST), 4, 7, MarkKind::Link("file:///etc/passwd".into()));
    for item in [FIRST_ITEM, SECOND_ITEM] {
        p.add_mark(&node(item), 0, 6, MarkKind::Item(ListItem { within: None, indent: 200, label: "•".into() }));
    }
    for cell in [CELL, NEXT_CELL] {
        p.add_mark(&node(cell), 0, 5, MarkKind::Table(vec![node(TABLE)]));
    }
    p.add_mark(&node(INNER), 0, 5, MarkKind::Table(vec![node(INNER_TABLE), node(TABLE)]));
    p.add_mark(&node(QUOTE), 0, 19, MarkKind::Quote);
    p.add_mark(&node(PICTURED), 6, 7, MarkKind::Object);
    p.add_floating(&node(CHAPTER), "A wing");
    p.add_floating(&node(CHAPTER), "A feather");
    p.add_mark(&node(LAST), 0, 1, MarkKind::Comment);
    p.set_comment(&node(LAST), Comment { text: "Is it?".into(), author: Some("Ann".into()), date: None });
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = tokio::sync::mpsc::unbounded_channel();
    let (switched, opened) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let (switches, opens) = (switched.clone(), opened.clone());
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() })
        .with_input(input_rx)
        .with_layers(move |on| switches.lock().unwrap().push(on))
        .with_addresses(move |address| {
            opens.lock().unwrap().push(address.to_string());
            true
        });
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Writer { provider: p, queue, input, log, layers: switched, opened, focused: Mutex::new(None) }
}

impl Writer {
    async fn focus(&self, id: u32) {
        self.provider.set_focus(&node(id));
        *self.focused.lock().unwrap() = Some(id);
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(id))));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }

    /// Run a command; what is said of it. As in the application, the focus
    /// follows the caret into another paragraph.
    async fn command(&self, id: &str) -> Vec<String> {
        let before = self.said().len();
        let carets = |w: &Writer| FLOW.map(|(n, _)| w.provider.caret(&node(n)));
        let focused = *self.focused.lock().unwrap();
        for (n, _) in FLOW.iter().filter(|(n, _)| Some(*n) != focused) {
            let _ = self.provider.set_caret(&node(*n), -1).await;
        }
        let were = carets(self);
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        let moved = carets(self).iter().zip(&were).position(|(now, before)| now != before).map(|i| FLOW[i].0);
        if let Some(to) = moved.filter(|to| Some(*to) != focused) {
            self.focus(to).await;
        }
        self.said().split_off(before)
    }

    async fn type_text(&self, text: &str) {
        for c in text.chars() {
            self.input.send(UserInput::Typed { character: c, at: Instant::now() }).unwrap();
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }

    fn layers(&self) -> u32 {
        self.layers.lock().unwrap().last().copied().unwrap_or_default()
    }

    /// The paragraph with the focus, and the caret in it.
    fn at(&self) -> (u32, i32) {
        let on = self.focused.lock().unwrap().unwrap();
        (on, self.provider.caret(&node(on)).unwrap())
    }
}

#[tokio::test(start_paused = true)]
async fn the_mode_is_off_until_it_is_switched_on_and_each_document_keeps_its_own() {
    let w = start();
    w.focus(TITLE).await;
    assert_eq!(w.layers() & (layers::OFFICE_BROWSE | layers::LETTERS), 0, "typing is the document's");
    assert_eq!(w.command("mode.toggle").await, ["Browse mode"]);
    assert_eq!(w.layers() & (layers::OFFICE_BROWSE | layers::LETTERS), layers::OFFICE_BROWSE | layers::LETTERS);
    assert_eq!(w.layers() & layers::MOVE, 0, "the arrows stay the application's");
    // Another document starts in focus mode; back in this one, browse mode is on and is told.
    w.focus(OTHER_TEXT).await;
    assert_eq!(w.layers() & layers::OFFICE_BROWSE, 0);
    let before = w.said().len();
    w.focus(TITLE).await;
    assert_eq!(w.layers() & layers::OFFICE_BROWSE, layers::OFFICE_BROWSE);
    assert!(w.said()[before..].iter().all(|s| s != "Focus mode"), "{:?}", &w.said()[before..]);
    // The letters can be the document's while the mode is on.
    w.command("browse.single-letter-navigation").await;
    assert_eq!(w.layers() & (layers::OFFICE_BROWSE | layers::LETTERS), layers::OFFICE_BROWSE);
    assert_eq!(w.command("mode.toggle").await, ["Focus mode"]);
    assert_eq!(w.layers() & layers::OFFICE_BROWSE, 0);
}

#[tokio::test(start_paused = true)]
async fn headings_links_and_the_rest_are_said_by_their_text_and_what_they_are() {
    let w = start();
    w.focus(TITLE).await;
    w.command("mode.toggle").await;
    assert_eq!(w.command("nav.heading.next").await, ["2 Wings, heading level 2"]);
    assert_eq!(w.at().0, CHAPTER);
    assert_eq!(w.command("nav.heading.next").await, ["No next heading"]);
    assert_eq!(w.command("nav.heading.previous").await, ["Notes on birds, heading level 1"]);
    assert_eq!(w.command("nav.heading-1.next").await, ["No next heading at level 1"]);
    assert_eq!(w.command("nav.link.next").await, ["site, link"]);
    // The next is in the same paragraph: no focus moves, and it is said at once.
    assert_eq!(w.command("nav.link.next").await, ["chapter, link"]);
    assert_eq!(w.at(), (INTRO, 20));
    assert_eq!(w.command("nav.link.previous").await, ["site, link"]);
    assert_eq!(w.command("nav.error.next").await, ["wich, spelling error"]);
    assert_eq!(w.command("nav.annotation.next").await, ["put in, inserted"]);
    assert_eq!(w.command("nav.annotation.next").await, ["taken out, deleted"]);
    assert_eq!(w.command("nav.annotation.next").await, ["Comment: Is it? by Ann"]);
    assert_eq!(w.command("nav.block-quote.previous").await, ["block quote, A bird in the hand."]);
    assert_eq!(w.command("nav.embedded-object.next").await, ["embedded object"]);
    assert_eq!(w.command("nav.button.next").await, ["Not supported in this document"]);
}

#[tokio::test(start_paused = true)]
async fn a_list_a_table_and_a_quotation_are_one_thing_each_and_gone_to_at_their_start() {
    let w = start();
    w.focus(TITLE).await;
    w.command("mode.toggle").await;
    assert_eq!(w.command("nav.list.next").await, ["list, with 2 items, Robins"]);
    assert_eq!(w.command("nav.list.next").await, ["No next list"]);
    assert_eq!(w.command("nav.list-item.next").await, ["Wrens"]);
    assert_eq!(w.command("nav.list-item.next").await, ["No next list item"]);
    // Past its end: the line after it.
    assert_eq!(w.command("browse.container-end").await.len(), 1);
    assert_eq!(w.at().0, CELL);
    w.command("nav.heading.next").await;
    // Back over the table that holds the other one: at its first cell.
    w.command("nav.table.previous").await;
    assert_eq!(w.at().0, CELL);
    w.command("nav.table.next").await;
    assert_eq!(w.at().0, INNER, "a table in the table is one of its own");
    assert_eq!(w.command("nav.table.next").await, ["No next table"], "the rest of the one around it is not another");
    w.command("nav.list.previous").await;
    assert_eq!(w.at().0, FIRST_ITEM);
    assert_eq!(w.command("nav.list.previous").await, ["No previous list"]);
}

#[tokio::test(start_paused = true)]
async fn pictures_beside_the_text_and_in_it_are_found_a_view_at_a_time() {
    let w = start();
    w.focus(TITLE).await;
    w.command("mode.toggle").await;
    assert_eq!(w.command("nav.graphic.next").await, ["A wing, image"]);
    assert_eq!(w.at().0, CHAPTER);
    assert_eq!(w.command("nav.graphic.next").await, ["A feather, image"]);
    assert_eq!(w.command("nav.graphic.next").await, ["embedded object"]);
    assert_eq!(w.at(), (PICTURED, 6));
    w.provider.set_caret_holder(&node(DOCUMENT), &node(PICTURED));
    assert_eq!(w.command("nav.graphic.next").await, ["No next graphic"]);
    assert_eq!(w.provider.paragraph_shown(), Some(node(PICTURED)), "the caret is on the screen again");
    assert_eq!(w.command("nav.graphic.previous").await, ["A feather, image"]);
    assert_eq!(w.command("nav.graphic.previous").await, ["A wing, image"]);
    assert_eq!(w.command("nav.graphic.previous").await, ["No previous graphic"]);
}

#[tokio::test(start_paused = true)]
async fn enter_follows_a_link_and_opens_only_pages_and_mail() {
    let w = start();
    w.focus(INTRO).await;
    w.command("mode.toggle").await;
    assert_eq!(w.command("browse.activate").await, ["Nothing to activate here"]);
    // Tab goes by link; the page is the desktop's to open.
    assert_eq!(w.command("browse.tab-next").await, ["site, link"]);
    assert_eq!(w.command("browse.activate").await, [""; 0]);
    assert_eq!(*w.opened.lock().unwrap(), ["https://example.org/birds"]);
    assert_eq!(w.command("read.link-destination").await, ["https://example.org/birds"]);
    // One that leads to a heading: there, whatever its number.
    w.command("browse.tab-next").await;
    assert_eq!(w.command("browse.activate").await, ["2 Wings, heading level 2"]);
    // A file is not opened from a document.
    assert_eq!(w.command("browse.tab-next").await, ["end, link"]);
    assert_eq!(w.command("browse.activate").await, ["This link cannot be followed"]);
    assert_eq!(w.opened.lock().unwrap().len(), 1);
    // What would change the text is told by a sound and goes nowhere.
    assert_eq!(w.command("browse.keep-key").await, [""; 0]);
}

#[tokio::test(start_paused = true)]
async fn the_list_of_elements_and_looking_for_text_work_without_browse_mode() {
    let w = start();
    w.focus(INTRO).await;
    assert_eq!(w.command("elements.list").await, ["Elements list. Links, 3 items. site, 1 of 3"]);
    assert_eq!(w.command("modal.next-kind").await, ["Headings, 2 items. Notes on birds, level 1, 1 of 2"]);
    assert_eq!(w.command("modal.next-kind").await, ["Annotations, 3 items. put in, inserted, 1 of 3"]);
    assert_eq!(w.command("modal.next-kind").await, ["Errors, 1 item. wich, 1 of 1"]);
    assert_eq!(w.command("modal.next-kind").await, ["Links, 3 items. site, 1 of 3"]);
    w.command("modal.next-kind").await;
    w.command("modal.last").await;
    assert_eq!(w.command("modal.accept").await, ["2 Wings, heading level 2"]);
    // Looking for text reads the line it is in, and goes round the document's paragraphs.
    w.command("find.start").await;
    w.type_text("count").await;
    w.command("modal.accept").await;
    assert_eq!(w.said().last().map(String::as_str), Some("text \"count\" not found"));
    assert_eq!(w.command("find.previous").await.len(), 1);
    assert_eq!(w.at().0, NEXT_CELL);
}

/// Scrolled away from the caret (with the mouse, say), LibreOffice does away
/// with the caret's paragraph, and the focus is nowhere for Auri.
#[tokio::test(start_paused = true)]
async fn the_keys_do_not_write_while_the_paragraph_of_the_caret_is_gone_from_the_screen() {
    let w = start();
    w.focus(INTRO).await;
    w.command("mode.toggle").await;
    w.provider.set_gone(&node(INTRO));
    w.queue.push(AxEvent::now(EventKind::Defunct(node(INTRO))));
    tokio::time::sleep(Duration::from_millis(300)).await;
    let held = layers::OFFICE_BROWSE | layers::LETTERS;
    assert_eq!(w.layers() & held, held, "a letter would be typed");
    // The next command goes on from where the caret is.
    w.provider.set_caret_holder(&node(DOCUMENT), &node(FIRST_ITEM));
    assert_eq!(w.command("nav.heading.next").await, ["2 Wings, heading level 2"]);
    // Focus on something that is not the text: its keys are its own.
    let button = w.provider.add(node(60), Some(&node(2)), Role::Button, "Bold", &[State::Focusable]);
    w.provider.set_focus(&button);
    w.queue.push(AxEvent::now(EventKind::FocusGained(button.clone())));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(w.layers() & held, 0);
    w.provider.set_gone(&button);
    w.queue.push(AxEvent::now(EventKind::Defunct(button)));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(w.layers() & held, 0, "the caret was not in the text");
}

/// LibreOffice makes the object of a paragraph anew when it comes to the
/// screen again: what was listed is found by where it was in the text.
#[tokio::test(start_paused = true)]
async fn what_was_listed_is_gone_to_when_its_paragraph_has_another_object_by_then() {
    let w = start();
    w.focus(TITLE).await;
    w.command("elements.list").await;
    w.command("modal.next-kind").await;
    w.command("modal.next-kind").await;
    let anew = w.provider.add(node(70), Some(&node(DOCUMENT)), Role::Paragraph, "", &[State::Focusable, State::Editable, State::MultiLine]);
    w.provider.set_text(&anew, FLOW[1].1, 0);
    w.provider.update(&anew, |s| s.libreoffice = true);
    w.provider.add_mark(&anew, 38, 44, MarkKind::Inserted);
    w.provider.set_gone(&node(INTRO));
    let ids = FLOW.iter().map(|(id, _)| if *id == INTRO { anew.clone() } else { node(*id) });
    w.provider.set_flow(ids.collect());
    let said = w.command("modal.accept").await;
    assert_eq!(w.provider.caret(&anew), Some(38), "{said:?}");
    w.focus(70).await;
    assert_eq!(w.said().last().map(String::as_str), Some("put in, inserted"));
}

/// The caret goes into a table of contents, which is protected: LibreOffice
/// does not call its lines editable.
#[tokio::test(start_paused = true)]
async fn a_protected_paragraph_is_read_and_moved_from_like_any_other() {
    let w = start();
    w.provider.update(&node(INTRO), |s| s.states = s.states.without(State::Editable));
    w.focus(TITLE).await;
    w.command("mode.toggle").await;
    assert_eq!(w.command("nav.link.next").await, ["site, link"]);
    let held = layers::OFFICE_BROWSE | layers::LETTERS;
    assert_eq!(w.layers() & held, held);
    assert_eq!(w.command("nav.link.next").await, ["chapter, link"]);
    assert_eq!(w.command("browse.activate").await, ["2 Wings, heading level 2"]);
}

#[tokio::test(start_paused = true)]
async fn lists_one_after_the_other_are_told_apart_by_how_their_items_are_marked() {
    let w = start();
    // Two numbered items, then two with a sign, the second with a list of its own in it.
    let item = |indent: i32, label: &str| MarkKind::Item(ListItem { within: None, indent, label: label.into() });
    for (n, kind) in [(CELL, item(200, "•")), (INNER, item(320, "1.")), (NEXT_CELL, item(200, "•"))] {
        w.provider.add_mark(&node(n), 0, 4, kind);
    }
    w.focus(TITLE).await;
    w.command("mode.toggle").await;
    let numbered = |label: &str| item(200, label);
    w.provider.clear_marks(&node(FIRST_ITEM));
    w.provider.clear_marks(&node(SECOND_ITEM));
    w.provider.add_mark(&node(FIRST_ITEM), 0, 6, numbered("1."));
    w.provider.add_mark(&node(SECOND_ITEM), 0, 6, numbered("2."));
    assert_eq!(w.command("nav.list.next").await, ["list, with 2 items, Robins"]);
    let second = w.command("nav.list.next").await;
    assert!(second.last().is_some_and(|s| s.contains("list, with 3 items, Name")), "{second:?}");
    assert_eq!(w.command("nav.list.next").await, ["No next list"]);
    // Past the end of the first, from inside it; and back to it from below.
    w.command("nav.list.previous").await;
    assert_eq!(w.at().0, FIRST_ITEM);
    w.command("browse.container-end").await;
    assert_eq!(w.at().0, CELL);
    w.command("nav.heading.next").await;
    w.command("nav.list.previous").await;
    assert_eq!(w.at().0, CELL);
}

/// Chapters often hold sections that are called the same.
#[tokio::test(start_paused = true)]
async fn a_link_leads_to_the_heading_with_its_number_where_two_are_called_the_same() {
    let w = start();
    w.provider.set_text(&node(PICTURED), "3 Wings", 0);
    w.provider.clear_marks(&node(PICTURED));
    w.provider.add_mark(&node(PICTURED), 0, 7, MarkKind::Heading(2));
    w.provider.clear_marks(&node(INTRO));
    w.provider.add_mark(&node(INTRO), 8, 12, MarkKind::Link("#3.Wings|outline".into()));
    w.provider.add_mark(&node(INTRO), 20, 27, MarkKind::Link("#7.Wings|outline".into()));
    w.focus(INTRO).await;
    w.command("mode.toggle").await;
    w.command("browse.tab-next").await;
    assert_eq!(w.command("browse.activate").await, ["3 Wings, heading level 2"]);
    // Numbered anew since the link was made: the first that is called so.
    w.command("nav.link.previous").await;
    assert_eq!(w.at(), (INTRO, 20));
    assert_eq!(w.command("browse.activate").await, ["2 Wings, heading level 2"]);
}

#[tokio::test(start_paused = true)]
async fn a_picture_is_looked_for_from_where_the_caret_is_when_it_moved_on_from_the_last_one() {
    let w = start();
    w.focus(TITLE).await;
    w.command("mode.toggle").await;
    w.command("nav.graphic.next").await;
    assert_eq!(w.command("nav.graphic.next").await, ["A feather, image"]);
    // Down through the lines of the paragraph, by the application's own keys.
    w.provider.set_caret(&node(CHAPTER), 5).await.unwrap();
    w.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(CHAPTER), offset: 5 }));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(w.command("nav.graphic.previous").await, ["A feather, image"]);
}

/// The way out of browse mode works where the caret is not found, and a
/// document that was closed keeps no keys.
#[tokio::test(start_paused = true)]
async fn the_mode_goes_off_while_the_caret_is_nowhere_and_with_its_document() {
    for closed in [false, true] {
        let w = start();
        w.focus(INTRO).await;
        w.command("mode.toggle").await;
        w.provider.set_gone(&node(INTRO));
        w.queue.push(AxEvent::now(EventKind::Defunct(node(INTRO))));
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_ne!(w.layers() & layers::OFFICE_BROWSE, 0);
        if closed {
            w.provider.set_gone(&node(DOCUMENT));
            assert_eq!(w.command("nav.heading.next").await, [""; 0]);
        } else {
            assert_eq!(w.command("mode.toggle").await, ["Focus mode"]);
        }
        assert_eq!(w.layers() & (layers::OFFICE_BROWSE | layers::LETTERS), 0, "closed: {closed}");
    }
}
