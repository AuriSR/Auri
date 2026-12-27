//! The tests of the list of elements: what it shows, what is acted on, a
//! window asked for again, and the keys of the list.

use super::*;
use auri_protocol::ElementItem;
use gtk::gdk;

fn listing(kind: &str, labels: &[(&str, Option<u32>)], selected: Option<usize>) -> ElementsListing {
    let items = labels.iter().map(|(label, level)| ElementItem { label: label.to_string(), level: *level }).collect();
    ElementsListing { listing: 7, kind: kind.into(), items, selected, more: false, kinds: Vec::new() }
}

/// Auri's answer with `listing`, named `number`.
fn answer(listing: ElementsListing, number: u64) -> Result<Value, Failure> {
    Ok(serde_json::to_value(ElementsListing { listing: number, ..listing }).unwrap())
}

fn names(list: &gtk::ListBox) -> Vec<String> {
    let mut names = Vec::new();
    while let Some(row) = list.row_at_index(names.len() as i32) {
        let label = row.child().and_downcast::<gtk::Label>().map(|l| l.label().to_string()).unwrap_or_default();
        names.push(label);
    }
    names
}

#[test]
fn the_list_shows_the_elements_with_the_reading_chosen_and_the_default_button_of_the_kind() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        let win = make(&ctx);
        win.show(listing("heading", &[("Reading the web", Some(1)), ("Modes", Some(2)), ("Search", Some(2))], Some(1)), true);
        assert_eq!(names(&win.list), ["Reading the web", "Modes", "Search"]);
        assert_eq!(win.chosen(), Some(1), "the element the reading is on");
        assert!(win.kinds[1].is_active(), "the kind listed is the one chosen");
        assert!(!win.activate.is_sensitive() && win.move_to.is_sensitive(), "a heading is moved to, not activated");
        // A link can be activated, and that is what Enter does there.
        win.show(listing("link", &[("Home", None), ("Docs", None)], None), true);
        assert_eq!(win.chosen(), Some(0), "no element before the reading: the first");
        assert!(win.activate.is_sensitive());
        // The filter keeps what contains the text, whatever its capitals; the chosen one stays chosen.
        win.list.select_row(win.list.row_at_index(1).as_ref());
        win.filter.set_text("DOC");
        win.fill(win.chosen());
        assert_eq!((names(&win.list), win.chosen()), (vec!["Docs".to_string()], Some(1)));
        win.filter.set_text("nothing");
        win.fill(win.chosen());
        assert!(names(&win.list).is_empty());
        assert!(!win.activate.is_sensitive() && !win.move_to.is_sensitive(), "nothing to act on");
        win.window.destroy();
    });
}

#[test]
fn the_kinds_shown_are_those_the_document_has() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        let win = make(&ctx);
        let shown = |win: &Win| ELEMENT_KINDS.iter().zip(&win.kinds).filter(|(_, b)| b.get_visible()).map(|(kind, _)| *kind).collect::<Vec<_>>();
        assert_eq!(shown(&win), PAGE_KINDS);
        let of_a_text = ["link", "heading", "annotation", "error"];
        let kinds = of_a_text.iter().map(|k| k.to_string()).collect();
        win.show(ElementsListing { kinds, ..listing("annotation", &[("Look here", None)], Some(0)) }, true);
        assert_eq!(shown(&win), of_a_text);
        assert!(win.kinds[5].is_active() && win.move_to.is_sensitive());
        // A page listed after it has its own again.
        win.show(listing("link", &[("Home", None)], None), true);
        assert_eq!(shown(&win), PAGE_KINDS);
        win.window.destroy();
    });
}

#[test]
fn activate_closes_the_window_and_asks_auri_to_act_on_the_element() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = make(&ctx);
        *ctx.elements.borrow_mut() = Some(win.clone());
        win.show(listing("link", &[("Home", None), ("Docs", None)], Some(1)), true);
        win.act(true);
        assert!(ctx.elements.borrow().is_none(), "the window goes first");
        let job = asked.try_recv().expect("Auri is asked");
        assert_eq!(job.method(), "elements.act");
        assert_eq!(job.params(), &json!({ "listing": 7, "item": 1, "activate": true }));
    });
}

#[test]
fn asked_for_again_the_one_window_shows_what_auri_lists_now() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        // Twice before Auri answers: Auri lists twice, and there is one window, with the second listing.
        open(&ctx);
        open(&ctx);
        let (first, second) = (asked.try_recv().expect("Auri is asked"), asked.try_recv().expect("and asked again"));
        assert_eq!((first.method(), second.method()), ("elements.list", "elements.list"));
        first.answer(answer(listing("link", &[("Home", None)], Some(0)), 1));
        let win = ctx.elements.borrow().clone().expect("the window");
        second.answer(answer(listing("heading", &[("Modes", Some(2))], Some(0)), 2));
        assert!(ctx.elements.borrow().as_ref().is_some_and(|open| Rc::ptr_eq(open, &win)), "one window");
        assert_eq!((names(&win.list), win.kinds[1].is_active()), (vec!["Modes".to_string()], true));
        // While it is open, from elsewhere in the page: Auri lists anew, and the window shows it.
        win.filter.set_text("mo");
        open(&ctx);
        asked.try_recv().expect("Auri is asked once more").answer(answer(listing("link", &[("Docs", None), ("Home", None)], Some(1)), 3));
        assert_eq!((names(&win.list), win.chosen(), win.filter.text().as_str()), (vec!["Docs".into(), "Home".into()], Some(1), ""));
        // What is acted on is of the listing Auri gave last.
        win.act(false);
        assert!(ctx.elements.borrow().is_none(), "the window goes");
        assert_eq!(asked.try_recv().expect("Auri acts").params(), &json!({ "listing": 3, "item": 1, "activate": false }));
    });
}

#[test]
fn while_another_kind_is_listed_nothing_is_acted_on_and_a_page_that_cannot_be_listed_closes_the_window() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = make(&ctx);
        *ctx.elements.borrow_mut() = Some(win.clone());
        win.show(listing("link", &[("Home", None), ("Docs", None)], Some(1)), true);
        win.kinds[1].set_active(true);
        let headings = asked.try_recv().expect("the headings are asked for");
        assert_eq!(headings.params(), &json!({ "kind": "heading" }));
        assert!(!win.activate.is_sensitive() && !win.move_to.is_sensitive(), "nothing to act on until they come");
        win.act(true);
        assert!(asked.try_recv().is_err() && ctx.elements.borrow().is_some(), "nothing done; the window stays");
        headings.answer(answer(listing("heading", &[("Modes", Some(2))], Some(0)), 8));
        assert!(win.move_to.is_sensitive());
        // The page cannot be listed: Auri has said why, and the window goes without a word of its own.
        win.kinds[3].set_active(true);
        asked.try_recv().expect("the buttons are asked for").answer(Err(Failure::Unavailable("the page cannot be read".into())));
        assert!(ctx.elements.borrow().is_none(), "the window goes");
        assert!(ctx.app.windows().is_empty(), "no message is shown");
    });
}

#[test]
fn a_key_that_types_nothing_starts_the_typing_anew_and_one_that_changes_keys_does_not() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        let win = make(&ctx);
        win.show(listing("link", &[("Images", None), ("Links", None), ("Lists", None)], Some(0)), true);
        // A letter alone goes past the element chosen.
        win.typed_in_list(gdk::Key::l);
        assert_eq!(win.chosen(), Some(1), "Links");
        // Within a second, the next letter goes on with the name.
        win.typed_in_list(gdk::Key::Shift_L);
        win.typed_in_list(gdk::Key::I);
        assert_eq!(win.chosen(), Some(1), "Links still: Shift is no key of its own");
        // An arrow forgets what was typed: the next letter is a name of its own.
        win.typed_in_list(gdk::Key::Down);
        win.typed_in_list(gdk::Key::i);
        assert_eq!(win.chosen(), Some(0), "Images, after the end of the list");
        win.window.destroy();
    });
}

#[test]
fn names_are_compared_as_the_turkish_letters_i_are_one_letter() {
    assert_eq!(folded("İstanbul"), folded("istanbul"));
    assert_eq!(folded("ISPARTA"), folded("ısparta"));
    assert!(folded("Kitaplık").contains(&folded("KİTAP")));
}

#[test]
fn a_closed_list_of_elements_leaves_nothing_in_memory() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        let win = make(&ctx);
        *ctx.elements.borrow_mut() = Some(win.clone());
        win.show(listing("link", &[("Home", None), ("Docs", None)], Some(1)), true);
        win.window.present();
        // The filter typed into, waiting to narrow the list when the window closes.
        win.filter.set_text("do");
        let widgets = crate::testing::everything_in(&win.window);
        let weak = Rc::downgrade(&win);
        drop(win);
        close(&ctx);
        assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new(), "what a closed list of elements left");
        assert!(weak.upgrade().is_none());
    });
}
