//! The tests of the window of symbol pronunciation: the symbols in pieces,
//! the filter, a symbol changed, and what Auri is given at OK.

use super::*;

impl Win {
    /// The typing has paused: the list as the filter has it, now.
    fn filter_now(&self) {
        if let Some(waiting) = self.filtering.borrow_mut().take() {
            waiting.remove();
            self.rebuild(None);
        }
    }
}

fn symbol(identifier: &str, name: &str, replacement: &str, builtin: bool) -> SymbolInfo {
    SymbolInfo {
        identifier: identifier.into(),
        display_name: name.into(),
        replacement: replacement.into(),
        level: "most".into(),
        preserve: "never".into(),
        builtin,
    }
}

fn rows(list: &gtk::ListBox) -> Vec<String> {
    let mut rows = Vec::new();
    while let Some(row) = list.row_at_index(rows.len() as i32) {
        rows.push(row.child().and_downcast::<gtk::Label>().map(|l| l.label().to_string()).unwrap_or_default());
    }
    rows
}

fn piece(symbols: Vec<SymbolInfo>, next: Option<usize>) -> Result<serde_json::Value, Failure> {
    Ok(serde_json::to_value(SymbolsDescription { locale: "tr".into(), symbols, next }).unwrap())
}

#[test]
fn the_symbols_come_in_pieces_a_change_shows_in_its_row_and_only_changes_reach_auri() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        open(&ctx);
        let job = asked.try_recv().expect("Auri is asked for the symbols");
        assert_eq!((job.method(), job.params()), ("symbols.describe", &json!({ "offset": 0 })));
        job.answer(piece(vec![symbol("#", "#", "diyez", true), symbol("$", "$", "dolar", true)], Some(2)));
        let job = asked.try_recv().expect("and for the rest");
        assert_eq!(job.params(), &json!({ "offset": 2 }));
        job.answer(piece(vec![symbol("☺", "☺", "gülen yüz", false)], None));
        let win = ctx.symbols.borrow().clone().expect("the window is open");
        assert_eq!(win.window.title().as_deref(), Some("Symbol Pronunciation (Turkish)"));
        // Asked for again: the same window.
        open(&ctx);
        assert!(asked.try_recv().is_err(), "nothing is asked again");
        let weak = std::rc::Rc::downgrade(&win);
        drop(win);
        weak.upgrade().expect("held while open").close();
        assert!(ctx.symbols.borrow().is_none());
        let main = gtk::glib::MainContext::default();
        for _ in 0..50 {
            main.iteration(false);
        }
        assert!(weak.upgrade().is_none(), "nothing holds a closed window");
    });
}

#[test]
fn the_filter_a_change_and_remove_are_as_nvda_s() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = make(&ctx);
        *win.locale.borrow_mut() = "tr".into();
        let all = vec![symbol("#", "#", "diyez", true), symbol("$", "$", "dolar", true), symbol("☺", "☺", "gülen yüz", false)];
        *win.opened_with.borrow_mut() = all.clone();
        *win.symbols.borrow_mut() = all;
        win.rebuild(Some(0));
        assert_eq!(rows(&win.list)[0], "#, diyez, most, never");
        assert!(win.replacement.is_sensitive() && !win.remove.is_sensitive(), "a symbol of the language is not removed");
        // The filter: in the name or the replacement, whatever its capitals.
        win.filter.set_text("DOL");
        assert_eq!(rows(&win.list).len(), 3, "not at every letter: once the typing pauses");
        win.filter_now();
        assert_eq!(rows(&win.list), ["$, dolar, most, never"]);
        win.filter.set_text("");
        win.filter_now();
        // A change shows in the row at once.
        win.list.select_row(win.list.row_at_index(0).as_ref());
        win.replacement.set_text("kare");
        win.level.set_selected(0);
        assert_eq!(rows(&win.list)[0], "#, kare, none, never");
        // ChangedText under a filter, the next row the filter shows is chosen.
        {
            // "$, dolar" lies between it and the next one the filter shows, and is not shown.
            let extra = symbol("♥", "♥", "kalpe", false);
            win.symbols.borrow_mut().insert(1, extra.clone());
            win.opened_with.borrow_mut().insert(1, extra);
            win.filter.set_text("e");
            win.filter_now();
            let filtered = rows(&win.list);
            assert_eq!(filtered, ["#, kare, none, never", "♥, kalpe, most, never", "☺, gülen yüz, most, never"], "{filtered:?}");
            win.list.select_row(win.list.row_at_index(1).as_ref());
            win.remove_chosen();
            assert_eq!(win.list.selected_row().map(|r| r.index()), Some(1), "the row that came after it");
            assert_eq!(rows(&win.list)[1], "☺, gülen yüz, most, never");
            win.filter.set_text("");
            win.filter_now();
            win.removed.borrow_mut().clear();
        }
        // The user's own symbol can be removed.
        win.list.select_row(win.list.row_at_index(2).as_ref());
        assert!(win.remove.is_sensitive());
        win.remove_chosen();
        assert_eq!(rows(&win.list).len(), 2);
        win.keep();
        let job = asked.try_recv().expect("Auri is given the changes");
        assert_eq!(job.method(), "symbols.set");
        assert_eq!(job.params()["removed"], json!(["☺"]));
        let changed = job.params()["changed"].as_array().cloned().unwrap_or_default();
        assert_eq!(changed.len(), 1, "only the symbol changed: {changed:?}");
        assert_eq!(
            (changed[0]["identifier"].as_str(), changed[0]["replacement"].as_str(), changed[0]["level"].as_str()),
            (Some("#"), Some("kare"), Some("none"))
        );
        win.window.destroy();
    });
}

#[test]
fn a_symbol_of_white_space_is_said_by_its_replacement() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        let win = make(&ctx);
        let all = vec![symbol("\t", "", "tab", true), symbol("\n", "\n", "line feed", true), symbol("#", "#", "diyez", true)];
        *win.symbols.borrow_mut() = all;
        win.rebuild(Some(0));
        assert_eq!(rows(&win.list), ["tab, most, never", "line feed, most, never", "#, diyez, most, never"]);
        win.window.destroy();
    });
}

#[test]
fn a_closed_symbols_window_and_its_dialog_leave_nothing_in_memory() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        let win = make(&ctx);
        *ctx.symbols.borrow_mut() = Some(win.clone());
        *win.symbols.borrow_mut() = vec![symbol("#", "#", "diyez", true), symbol("☺", "☺", "gülen yüz", false)];
        win.window.present();
        win.rebuild(Some(1));
        win.replacement.set_text("smile");
        win.level.set_selected(2);
        let mut widgets = crate::testing::everything_in(&win.window);
        win.add();
        let asked = ctx.app.windows().into_iter().find(|w| w.title().as_deref() == Some("Add Symbol")).expect("the dialog of a symbol");
        widgets.extend(crate::testing::everything_in(&asked));
        asked.close();
        drop(asked);
        let weak = std::rc::Rc::downgrade(&win);
        drop(win);
        weak.upgrade().expect("open").close();
        assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new(), "what a closed symbols window left");
        assert!(weak.upgrade().is_none());
    });
}
