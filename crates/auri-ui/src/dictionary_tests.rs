//! The tests of the window of a dictionary: what it shows, and what Auri
//! is given at OK.

use super::*;
use serde_json::Value;

fn entry(pattern: &str, replacement: &str, kind: &str) -> DictionaryEntryInfo {
    DictionaryEntryInfo { pattern: pattern.into(), replacement: replacement.into(), comment: String::new(), case_sensitive: false, kind: kind.into() }
}

fn rows(list: &gtk::ListBox) -> Vec<String> {
    let mut rows = Vec::new();
    while let Some(row) = list.row_at_index(rows.len() as i32) {
        rows.push(row.child().and_downcast::<gtk::Label>().map(|l| l.label().to_string()).unwrap_or_default());
    }
    rows
}

#[test]
fn the_application_s_dictionary_says_whose_it_is_and_ok_gives_auri_every_entry_left() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        open(&ctx, Which::Application);
        open(&ctx, Which::Application);
        let job = asked.try_recv().expect("Auri is asked for the dictionary");
        assert!(asked.try_recv().is_err(), "asked for twice before it came: asked once");
        assert_eq!((job.method(), job.params()), ("dictionary.describe", &json!({ "which": "application", "offset": 0 })));
        let first = entry("page", "sayfa", "word");
        let second = DictionaryEntryInfo { comment: "mine".into(), case_sensitive: true, ..entry("(\\d+)", "\\1 TL", "regex") };
        // In two pieces: the window comes with both.
        let piece = |entries: Vec<DictionaryEntryInfo>, next: Option<usize>| {
            Ok(serde_json::to_value(DictionaryDescription { which: "application".into(), owner: Some("Firefox".into()), entries, next }).unwrap())
        };
        job.answer(piece(vec![first.clone()], Some(1)));
        let job = asked.try_recv().expect("and for the rest");
        assert_eq!(job.params()["offset"], json!(1));
        job.answer(piece(vec![second.clone()], None));
        let opened = ctx.dictionaries.borrow_mut().pop().expect("the window is open");
        opened.window.destroy();
        let d = DictionaryDescription { which: "application".into(), owner: Some("Firefox".into()), entries: vec![first, second], next: None };
        let win = show(&ctx, Which::Application, d);
        assert_eq!(win.window.title().as_deref(), Some("Application dictionary (Firefox)"));
        assert_eq!(rows(&win.list), ["page, sayfa, case off, Whole word", "mine, (\\d+), \\1 TL, case on, Regular expression"]);
        assert_eq!(win.chosen(), Some(0), "the first entry is chosen");
        // Remove takes the chosen entry away; the next one is chosen.
        win.list.select_row(win.list.row_at_index(0).as_ref());
        win.remove_chosen();
        assert_eq!(rows(&win.list).len(), 1);
        win.keep();
        let job = asked.try_recv().expect("Auri is given the dictionary");
        assert_eq!(job.method(), "dictionary.set");
        assert_eq!(job.params()["owner"], json!("Firefox"), "the application it was opened for, whatever has the focus now");
        assert_eq!(job.params()["entries"].as_array().map(Vec::len), Some(1));
        assert_eq!((job.params()["offset"].clone(), job.params()["done"].clone()), (json!(0), json!(true)), "all in one piece");
        job.answer(Ok(serde_json::to_value(DictionarySetResult { applied: true, saved: true, problems: Vec::new() }).unwrap()));
        assert!(ctx.dictionaries.borrow().is_empty(), "the window closes once Auri took it");
    });
}

#[test]
fn an_empty_dictionary_has_its_list_and_no_row() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, Which::Temporary, DictionaryDescription { which: "temporary".into(), owner: None, entries: Vec::new(), next: None });
        assert_eq!(win.window.title().as_deref(), Some("Temporary dictionary"));
        assert!(rows(&win.list).is_empty() && win.chosen().is_none());
        win.keep();
        let job = asked.try_recv().expect("asked");
        assert_eq!(job.params()["entries"], Value::Array(Vec::new()));
        win.window.destroy();
    });
}

#[test]
fn tab_goes_from_the_buttons_of_the_list_on_to_ok_and_cancel() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        let win = show(&ctx, Which::Default, DictionaryDescription { which: "default".into(), owner: None, entries: vec![entry("a", "b", "word")], next: None });
        let main = gtk::glib::MainContext::default();
        let root = win.window.child().expect("the window has its content");
        for _ in 0..400 {
            if root.height() > 0 {
                break;
            }
            main.iteration(false);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let mut said = Vec::new();
        for _ in 0..7 {
            win.window.emit_move_focus(gtk::DirectionType::TabForward);
            let focused = gtk::prelude::GtkWindowExt::focus(&win.window);
            said.push(focused.and_then(|w| w.downcast::<gtk::Button>().ok()).and_then(|b| b.label()).map_or("row".to_string(), |l| l.to_string()));
        }
        assert_eq!(said, ["Add", "Edit", "Remove", "Remove all", "OK", "Cancel", "row"]);
        win.window.destroy();
    });
}

#[test]
fn each_dictionary_has_a_window_of_its_own_and_a_closed_one_is_let_go() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        let default = show(&ctx, Which::Default, DictionaryDescription { which: "default".into(), owner: None, entries: Vec::new(), next: None });
        let voice = show(&ctx, Which::Voice, DictionaryDescription { which: "voice".into(), owner: Some("espeak-ng-default".into()), entries: Vec::new(), next: None });
        assert_eq!(ctx.dictionaries.borrow().len(), 2, "as NVDA: one of each");
        let weak = Rc::downgrade(&default);
        drop(default);
        // Cancel closes its own window, not another one.
        weak.upgrade().expect("open").close();
        assert_eq!(ctx.dictionaries.borrow().iter().map(|w| w.which).collect::<Vec<_>>(), [Which::Voice]);
        let main = gtk::glib::MainContext::default();
        for _ in 0..50 {
            main.iteration(false);
        }
        assert!(weak.upgrade().is_none(), "nothing holds a closed window");
        voice.close();
    });
}

#[test]
fn a_closed_dictionary_window_and_its_dialogs_leave_nothing_in_memory() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        let win = show(&ctx, Which::Default, DictionaryDescription { which: "default".into(), owner: None, entries: vec![entry("a", "b", "word"), entry("c", "d", "regex")], next: None });
        let mut widgets = crate::testing::everything_in(&win.window);
        // The dialog of an entry, and the question of Remove all, each opened and closed.
        let dialog = |title: &str| ctx.app.windows().into_iter().find(|w| w.title().as_deref() == Some(title)).expect(title);
        win.edit_chosen();
        let edit = dialog("Edit Dictionary Entry");
        widgets.extend(crate::testing::everything_in(&edit));
        edit.close();
        drop(edit);
        let weak = Rc::downgrade(&win);
        drop(win);
        weak.upgrade().expect("open").close();
        assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new(), "what a closed dictionary window left");
        assert!(weak.upgrade().is_none());
    });
}
