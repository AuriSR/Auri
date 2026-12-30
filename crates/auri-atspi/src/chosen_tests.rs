//! What a combo box and a list box are read as, wherever their text is
//! asked for: what is chosen in them, never all they offer. And what stands
//! for a picture nobody described: the words of what holds it.

use super::read_bounds_tests::{doc, facts, object, PrivateBus};
use super::*;
use crate::provider::page::{Facts, Page, Text, MAX_OBJECTS};

/// The platform's states "selected" and "focusable", as the bits of the first word.
pub(super) const SELECTED: u32 = 1 << 23;
const FOCUSABLE: u32 = 1 << 11;

/// An object of a page: its path, role, name, description and text. What is
/// behind the placeholders of its text are the objects whose paths go on from
/// its own, in order.
pub(super) struct Made {
    path: &'static str,
    role: u32,
    name: &'static str,
    description: &'static str,
    text: Option<String>,
    states: u32,
    explicit: bool,
    attributes: &'static [(&'static str, &'static str)],
}

pub(super) fn made(path: &'static str, role: u32, text: &str) -> Made {
    Made { path, role, name: "", description: "", text: Some(text.replace('*', "\u{fffc}")), states: 0, explicit: false, attributes: &[] }
}

impl Made {
    /// The page names it itself.
    fn named(self, name: &'static str) -> Made {
        Made { name, explicit: true, ..self }
    }
    fn described(self, description: &'static str) -> Made {
        Made { description, ..self }
    }
    pub(super) fn in_state(self, states: u32) -> Made {
        Made { states, ..self }
    }
    fn textless(self) -> Made {
        Made { text: None, ..self }
    }
    /// With these attributes. (Text of its own, as Chromium gives it an
    /// object, is one of the static role without a `tag`: it has no placeholder.)
    pub(super) fn with(self, attributes: &'static [(&'static str, &'static str)]) -> Made {
        Made { attributes, ..self }
    }
}

/// A complete copy of a page made of these objects, the first right inside the document.
pub(super) fn page_of(objects: &[Made]) -> Page {
    let mut p = Page::new(doc(), 1, MAX_OBJECTS);
    let inside = |path: &str| -> Vec<NodeId> {
        objects.iter().filter(|o| o.path.rsplit_once('/').is_some_and(|(above, _)| above == path)).map(|o| object(o.path)).collect()
    };
    let own_text = |path: &NodeId| objects.iter().any(|o| object(o.path) == *path && o.role == raw::STATIC && o.attributes.is_empty());
    let since = p.begin(&doc());
    p.store(&doc(), facts(raw::DOCUMENT_WEB, None, inside(""), Text::Nothing), since);
    for o in objects {
        let (above, _) = o.path.rsplit_once('/').unwrap();
        let children = inside(o.path);
        let text = match &o.text {
            Some(text) => Text::Held { text: text.clone(), inside: children.iter().filter(|c| !own_text(c)).cloned().map(Some).collect() },
            None => Text::Nothing,
        };
        let parent = if above.is_empty() { doc() } else { object(above) };
        let since = p.begin(&object(o.path));
        let explicit = o.explicit.then_some(&("explicit-name", "true"));
        let attributes = o.attributes.iter().chain(explicit).map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let made = Facts {
            name: o.name.into(),
            description: o.description.into(),
            states: vec![o.states, 0],
            attributes,
            ..facts(o.role, Some(parent), children, text)
        };
        p.store(&object(o.path), made, since);
    }
    p.complete();
    p
}

/// A provider that answers from a page made of these objects.
pub(super) async fn reading(bus: &PrivateBus, objects: &[Made]) -> Arc<AtspiProvider> {
    let p = bus.provider().await;
    *p.page() = Some(page_of(objects));
    p
}

macro_rules! bus {
    () => {
        match PrivateBus::start() {
            Some(bus) => bus,
            None => {
                eprintln!("no dbus-daemon: not tested");
                return;
            }
        }
    };
}

/// "Add [combo box] now" in a cell: the menu of all it offers inside it, as Chromium has it.
fn cell_with_a_combo_box() -> Vec<Made> {
    vec![
        made("/cell", raw::TABLE_CELL, "Add * now"),
        made("/cell/c", raw::COMBO_BOX, "*").named("Amount"),
        made("/cell/c/m", raw::MENU, "**"),
        made("/cell/c/m/1", raw::MENU_ITEM, "Few").named("Few"),
        made("/cell/c/m/2", raw::MENU_ITEM, "Many").named("Many").in_state(SELECTED),
    ]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_text_around_a_combo_box_holds_what_is_chosen_in_it() {
    let bus = bus!();
    let p = reading(&bus, &cell_with_a_combo_box()).await;
    assert_eq!(p.reading_text(&object("/cell")).await.unwrap(), "Add Many now");
    // The combo box itself: what it shows.
    assert_eq!(p.reading_text(&object("/cell/c")).await.unwrap(), "Many");
    // Firefox gives a combo box no text at all.
    let firefox = [
        made("/cell", raw::TABLE_CELL, "Add * now"),
        made("/cell/c", raw::COMBO_BOX, "").textless().named("Amount"),
        made("/cell/c/l", raw::LIST_BOX, "").textless(),
        made("/cell/c/l/1", raw::LIST_ITEM, "Few").named("Few"),
        made("/cell/c/l/2", raw::LIST_ITEM, "Many").named("Many").in_state(SELECTED),
    ];
    let p = reading(&bus, &firefox).await;
    assert_eq!(p.reading_text(&object("/cell")).await.unwrap(), "Add Many now");
    // Nor, since version 162, the list of one that is closed: it says itself what is chosen.
    let closed = [
        made("/cell", raw::TABLE_CELL, "Add * now"),
        made("/cell/c", raw::COMBO_BOX, "").textless().named("Amount").with(&[("tag", "select"), ("valuetext", "Many")]),
    ];
    let p = reading(&bus, &closed).await;
    assert_eq!(p.reading_text(&object("/cell")).await.unwrap(), "Add Many now");
    assert_eq!(p.reading_text(&object("/cell/c")).await.unwrap(), "Many");
    // One that is typed into shows what was typed, not its list.
    let typed = [
        made("/cell", raw::TABLE_CELL, "*"),
        made("/cell/c", raw::COMBO_BOX, "**").named("City"),
        made("/cell/c/e", raw::ENTRY, "Ank"),
        made("/cell/c/l", raw::LIST_BOX, "*"),
        made("/cell/c/l/1", raw::LIST_ITEM, "Ankara").named("Ankara"),
    ];
    let p = reading(&bus, &typed).await;
    assert_eq!(p.reading_text(&object("/cell")).await.unwrap(), "Ank");
    // With nothing chosen and nothing typed it is what it is called.
    let empty = [made("/cell", raw::TABLE_CELL, "*"), made("/cell/c", raw::COMBO_BOX, "").named("Number")];
    let p = reading(&bus, &empty).await;
    assert_eq!(p.reading_text(&object("/cell")).await.unwrap(), "Number");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_combo_box_with_nothing_chosen_shows_none_of_what_it_offers() {
    let bus = bus!();
    let mut objects = cell_with_a_combo_box();
    objects.iter_mut().for_each(|o| o.states = 0);
    let p = reading(&bus, &objects).await;
    assert_eq!(p.combo_value(&object("/cell/c"), "Amount").await, None);
    // What is chosen, and what a toolkit shows in it with the list beside that.
    let p = reading(&bus, &cell_with_a_combo_box()).await;
    assert_eq!(p.combo_value(&object("/cell/c"), "Amount").await.as_deref(), Some("Many"));
    objects.push(made("/cell/c/b", raw::PUSH_BUTTON, "").named("Some"));
    let p = reading(&bus, &objects).await;
    assert_eq!(p.combo_value(&object("/cell/c"), "Amount").await.as_deref(), Some("Some"));
    // The one item a toolkit shows as its value (GTK 4).
    let one = [made("/c", raw::COMBO_BOX, ""), made("/c/b", raw::PUSH_BUTTON, ""), made("/c/b/i", raw::LIST_ITEM, "").named("Few")];
    let p = reading(&bus, &one).await;
    assert_eq!(p.combo_value(&object("/c"), "Amount").await.as_deref(), Some("Few"));
}

/// A list box of three items in a paragraph, the second and third chosen or none.
fn line_with_a_list_box(chosen: bool) -> Vec<Made> {
    let states = if chosen { SELECTED } else { 0 };
    vec![
        made("/p", raw::PARAGRAPH, "Of * these"),
        made("/p/l", raw::LIST_BOX, "***").named("Fruits").in_state(FOCUSABLE),
        made("/p/l/1", raw::LIST_ITEM, "Apple").named("Apple"),
        made("/p/l/2", raw::LIST_ITEM, "Pear").named("Pear").in_state(states),
        made("/p/l/3", raw::LIST_ITEM, "Plum").named("Plum").in_state(states),
    ]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_list_box_is_read_as_the_item_chosen_in_it() {
    let bus = bus!();
    let p = reading(&bus, &line_with_a_list_box(true)).await;
    // The first of several, as NVDA reads it.
    let read = p.flat_piece(&object("/p")).await.unwrap();
    assert_eq!(read.text, "Of Pear these");
    assert_eq!(read.inline.iter().map(|i| (i.role, i.start, i.end)).collect::<Vec<_>>(), [(Role::List, 3, 7)]);
    assert_eq!(p.flat_piece(&object("/p/l")).await.unwrap().text, "Pear");
    assert_eq!(p.reading_text(&object("/p")).await.unwrap(), "Of Pear these");
    // With none chosen, the first item, as NVDA has it.
    let p = reading(&bus, &line_with_a_list_box(false)).await;
    assert_eq!(p.flat_piece(&object("/p")).await.unwrap().text, "Of Apple these");
    // An empty one is what it is called.
    let p = reading(&bus, &[made("/p", raw::PARAGRAPH, "Of * these"), made("/p/l", raw::LIST_BOX, "").named("Fruits")]).await;
    assert_eq!(p.flat_piece(&object("/p")).await.unwrap().text, "Of Fruits these");
}

/// What `flat_piece` says of the page's first object: its text, and the roles in it.
async fn read_as(bus: &PrivateBus, objects: &[Made]) -> (String, Vec<Role>) {
    let p = reading(bus, objects).await;
    let read = p.flat_piece(&object(objects[0].path)).await.unwrap();
    (read.text, read.inline.iter().map(|i| i.role).collect())
}

fn picture(path: &'static str) -> Made {
    made(path, raw::IMAGE, "").textless()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_holds_only_a_picture_nobody_described_is_read_by_its_own_words() {
    let bus = bus!();
    // A box the page names, around a picture: the box is the piece, and its name the text.
    for role in [raw::SECTION, raw::GROUPING, raw::PANEL, raw::LIST_ITEM, raw::TREE_ITEM, raw::PARAGRAPH] {
        let named = [made("/b", role, "*").named("Copy code"), picture("/b/i")];
        let p = reading(&bus, &named).await;
        assert_eq!(p.next_piece(&doc(), &doc(), true).await.unwrap(), Some(object("/b")), "role {role}");
        assert_eq!(p.piece_around(&doc(), &object("/b/i")).await.unwrap(), (object("/b"), true), "role {role}");
        assert_eq!(p.flat_piece(&object("/b")).await.unwrap().text, "Copy code", "role {role}");
        assert_eq!(p.reading_text(&object("/b")).await.unwrap(), "Copy code", "role {role}");
    }
    // Described and not named, the picture some boxes further in.
    let described = [made("/b", raw::SECTION, "*").described("Copy code"), made("/b/c", raw::SECTION, "*"), picture("/b/c/i")];
    let p = reading(&bus, &described).await;
    assert_eq!(p.next_piece(&doc(), &doc(), true).await.unwrap(), Some(object("/b")));
    assert_eq!(p.flat_piece(&object("/b")).await.unwrap().text, "Copy code");
    // In a line of words it is its name there.
    let in_line = &[("display", "inline-block")];
    let line = [made("/p", raw::PARAGRAPH, "Press * now"), made("/p/b", raw::SECTION, "*").named("Copy code").with(in_line), picture("/p/b/i")];
    assert_eq!(read_as(&bus, &line).await.0, "Press Copy code now");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_holds_anything_else_is_read_by_what_it_holds() {
    let bus = bus!();
    let first = |objects: Vec<Made>| {
        let bus = &bus;
        async move { reading(bus, &objects).await.next_piece(&doc(), &doc(), true).await.unwrap() }
    };
    let holder = |text: &str| made("/b", raw::SECTION, text).named("Tools");
    // Words, a control, or a picture with words of its own.
    assert_eq!(first(vec![holder("*"), made("/b/p", raw::PARAGRAPH, "Words")]).await, Some(object("/b/p")));
    let button = first(vec![holder("**"), picture("/b/i"), made("/b/k", raw::PUSH_BUTTON, "")]).await;
    assert_ne!(button, Some(object("/b")));
    let described = first(vec![holder("*"), picture("/b/i").named("A cat")]).await;
    assert_ne!(described, Some(object("/b")));
    // A box without a word of its own: the picture is all there is.
    let unnamed = first(vec![made("/b", raw::SECTION, "*"), picture("/b/i")]).await;
    assert_ne!(unnamed, Some(object("/b")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_control_without_a_name_is_called_by_its_description() {
    let bus = bus!();
    // As Orca names it: a button whose tooltip is only its description, a picture of the kind.
    let button = [made("/p", raw::PARAGRAPH, "*"), made("/p/k", raw::PUSH_BUTTON, "*").described("Copy code"), picture("/p/k/i")];
    assert_eq!(read_as(&bus, &button).await, ("Copy code".into(), vec![Role::Button]));
    let inside = [made("/p", raw::PARAGRAPH, "*"), made("/p/k", raw::PUSH_BUTTON, "*"), picture("/p/k/i").described("Copy code")];
    assert_eq!(read_as(&bus, &inside).await, ("Copy code".into(), vec![Role::Button, Role::Image]));
    let alone = [picture("/i").described("Copy code")];
    assert_eq!(read_as(&bus, &alone).await.0, "Copy code");
    // Its own name, or its own words, come before.
    let named = [made("/p", raw::PARAGRAPH, "*"), made("/p/k", raw::PUSH_BUTTON, "Copy").described("Copies the code")];
    assert_eq!(read_as(&bus, &named).await.0, "Copy");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tabs_switches_and_items_of_a_menu_are_read_by_the_name_the_page_gives_them() {
    let bus = bus!();
    for role in [raw::PAGE_TAB, raw::SWITCH, raw::MENU_ITEM, raw::CHECK_MENU_ITEM, raw::RADIO_MENU_ITEM] {
        let one = [made("/p", raw::PARAGRAPH, "*"), made("/p/t", role, "*").named("Preview"), picture("/p/t/i")];
        let (text, _) = read_as(&bus, &one).await;
        assert_eq!(text, "Preview", "role {role}");
        // By itself it is one piece, not the picture in it.
        let alone = [made("/t", role, "*").named("Preview"), picture("/t/i")];
        let p = reading(&bus, &alone).await;
        assert_eq!(p.next_piece(&doc(), &doc(), true).await.unwrap(), Some(object("/t")), "role {role}");
        assert_eq!(p.flat_piece(&object("/t")).await.unwrap().text, "Preview", "role {role}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_list_that_is_read_through_hands_on_no_text_of_its_own() {
    let bus = bus!();
    // Only one to choose from has a text, the item chosen in it: any other is its items.
    let list = [made("/l", raw::LIST, "**").in_state(FOCUSABLE), made("/l/1", raw::LIST_ITEM, "One"), made("/l/2", raw::LIST_ITEM, "Two")];
    assert_eq!(read_as(&bus, &list).await.0, "");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_long_cell_is_handed_on_whole() {
    let bus = bus!();
    let words = "word ".repeat(900).trim().to_string();
    let p = reading(&bus, &[made("/cell", raw::TABLE_CELL, &format!("{words}*")), made("/cell/l", raw::LINK, "the end")]).await;
    assert_eq!(p.reading_text(&object("/cell")).await.unwrap(), format!("{words}the end"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_long_header_or_label_is_no_longer_for_it() {
    let bus = bus!();
    // What names something else is said with it each time: not as long as what is read by itself.
    let p = reading(&bus, &[made("/h", raw::COLUMN_HEADER, &"word ".repeat(900))]).await;
    assert_eq!(p.text_of(&object("/h"), 1).await.unwrap().chars().count(), MAX_TEXT as usize);
}
