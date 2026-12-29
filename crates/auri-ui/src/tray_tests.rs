//! The lists of the icons and of the windows, and the menu of an icon.

use super::*;
use crate::link::Job;
use std::sync::mpsc::Receiver;

fn shown() -> Rc<Win> {
    OPEN.with_borrow(|open| match open {
        Some(Open::List(win)) => win.clone(),
        _ => panic!("no list is open"),
    })
}

/// Whether a list is open.
fn is_open() -> bool {
    OPEN.with_borrow(|open| matches!(open, Some(Open::List(_))))
}

/// The next request, which has to be `name`: what it was asked with, and Auri's answer to it.
fn answer(asked: &Receiver<Job>, name: &str, with: Result<Value, Failure>) -> Value {
    let job = asked.try_recv().unwrap_or_else(|_| panic!("{name} is asked"));
    assert_eq!(job.method(), name);
    let params = job.params().clone();
    job.answer(with);
    params
}

fn icons() -> Value {
    json!({ "icons": [{ "id": ":1.7/menu", "name": "Network" }, { "id": "x11:42", "name": "Mail", "clicked": true }] })
}

fn gone() -> Result<Value, Failure> {
    Err(Failure::Unavailable("the icon does not respond".into()))
}

/// The buttons of the window that can be pressed.
fn buttons(window: &gtk::Window) -> Vec<String> {
    let widgets = crate::testing::everything_in(window);
    let buttons = widgets.into_iter().filter_map(|(_, w)| w.upgrade()?.downcast::<gtk::Button>().ok());
    buttons.filter(|b| b.is_sensitive()).filter_map(|b| b.label()).map(|l| l.to_string()).collect()
}

/// The items of the menu that is open, or of its submenu.
fn items(ctx: &Ctx) -> Vec<gtk::Button> {
    let window = ctx.menu.borrow().clone().expect("the menu is open");
    let menu = window.child().and_then(|shelf| shelf.last_child()).expect("a menu");
    std::iter::successors(menu.first_child(), |w| w.next_sibling()).filter_map(|w| w.downcast().ok()).collect()
}

fn labels(ctx: &Ctx) -> Vec<String> {
    items(ctx).iter().filter_map(|b| b.label()).map(|l| l.to_string()).collect()
}

fn choose_row(row: i32) {
    let list = shown().list.clone();
    list.select_row(list.row_at_index(row).as_ref());
}

fn press_key(key: gdk::Key, state: gdk::ModifierType) {
    assert_eq!(shown().key(key, state), glib::Propagation::Stop);
}

const NONE: gdk::ModifierType = gdk::ModifierType::empty();

#[test]
fn enter_clicks_an_icon_with_the_left_button_and_the_applications_key_with_the_right_one() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        open(&ctx);
        answer(&asked, "tray.describe", Ok(icons()));
        assert_eq!(shown().window.title().as_deref(), Some("System tray list"));
        assert_eq!(buttons(&shown().window), ["Left click", "Right click", "Cancel"], "an icon on the bus knows no double click");
        press_key(gdk::Key::Return, NONE);
        press_key(gdk::Key::Return, NONE);
        assert!(is_open(), "until Auri answers");
        assert_eq!(answer(&asked, "tray.press", Ok(json!({}))), json!({ "id": ":1.7/menu", "press": "left" }));
        assert!(asked.try_recv().is_err(), "pressed once");
        assert!(!is_open());
        for (key, state) in [(gdk::Key::Menu, NONE), (gdk::Key::F10, gdk::ModifierType::SHIFT_MASK)] {
            open(&ctx);
            answer(&asked, "tray.describe", Ok(icons()));
            press_key(key, state);
            assert_eq!(answer(&asked, "tray.press", Ok(json!({})))["press"], "right");
        }
        open(&ctx);
        answer(&asked, "tray.describe", Ok(icons()));
        press_key(gdk::Key::Escape, NONE);
        assert!(!is_open() && asked.try_recv().is_err());
    });
}

#[test]
fn the_window_is_gone_before_the_pointer_clicks_an_icon() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        open(&ctx);
        answer(&asked, "tray.describe", Ok(icons()));
        choose_row(1);
        assert_eq!(buttons(&shown().window), ["Left click", "Left double click", "Right click", "Cancel"]);
        shown().press(TrayPress::LeftDouble);
        assert!(!is_open());
        assert_eq!(answer(&asked, "tray.press", gone()), json!({ "id": "x11:42", "press": "left-double" }));
        let told = dialogs::pending().expect("it is said that nothing came of it");
        assert_eq!(told.title().as_deref(), Some("System tray list"));
        told.close();
    });
}

#[test]
fn the_menu_of_an_icon_is_shown_in_a_menu_with_its_submenus() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        open(&ctx);
        answer(&asked, "tray.describe", Ok(icons()));
        shown().press(TrayPress::Right);
        answer(&asked, "tray.press", Ok(json!({ "menu": true })));
        assert!(is_open(), "until the menu is there");
        let entries = json!({ "entries": [
            { "id": 1, "text": "Wi-Fi", "enabled": true, "checked": true },
            { "id": 2, "text": "Edit", "enabled": false },
            { "id": 3, "text": "VPN", "enabled": true, "submenu": true },
        ] });
        assert_eq!(answer(&asked, "tray.menu", Ok(entries)), json!({ "id": ":1.7/menu", "under": 0 }));
        assert!(!is_open());
        assert_eq!(labels(&ctx), ["Wi-Fi", "Edit", "VPN"]);
        items(&ctx)[1].emit_clicked();
        assert!(asked.try_recv().is_err(), "one that is unavailable does nothing");
        items(&ctx)[2].emit_clicked();
        let deeper = |id: i32, text: &str| Ok(json!({ "entries": [{ "id": id, "text": text, "enabled": true, "submenu": true }] }));
        assert_eq!(answer(&asked, "tray.menu", deeper(4, "Office"))["under"], 3);
        assert_eq!(labels(&ctx), ["Office"]);
        items(&ctx)[0].emit_clicked();
        assert_eq!(answer(&asked, "tray.menu", Ok(json!({ "entries": [{ "id": 5, "text": "Connect", "enabled": true }] })))["under"], 4);
        assert_eq!(labels(&ctx), ["Connect"], "a submenu of a submenu");
        items(&ctx)[0].emit_clicked();
        assert!(ctx.menu.borrow().is_some(), "until the program was told");
        assert_eq!(answer(&asked, "tray.choose", Ok(Value::Null)), json!({ "id": ":1.7/menu", "entry": 5 }));
        assert!(ctx.menu.borrow().is_none());
    });
}

#[test]
fn a_program_that_does_not_give_its_menu_is_said_not_to_respond() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        for menu in [gone(), Ok(json!({ "entries": [] }))] {
            open(&ctx);
            answer(&asked, "tray.describe", Ok(icons()));
            shown().press(TrayPress::Right);
            answer(&asked, "tray.press", Ok(json!({ "menu": true })));
            answer(&asked, "tray.menu", menu);
            assert!(!is_open() && ctx.menu.borrow().is_none());
            dialogs::pending().expect("it is said").close();
        }
    });
}

#[test]
fn the_second_press_of_the_key_puts_the_windows_in_the_place_of_the_icons() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        open(&ctx);
        let icons_asked = asked.try_recv().expect("the icons are asked for");
        open_windows(&ctx);
        answer(&asked, "windows.describe", Ok(json!({ "windows": [{ "id": 7, "title": "Notes" }, { "id": 9, "title": "Mail" }] })));
        // The icons come only now.
        icons_asked.answer(Ok(icons()));
        assert_eq!(shown().window.title().as_deref(), Some("Open windows"));
        assert_eq!(buttons(&shown().window), ["Activate", "Cancel"]);
        choose_row(1);
        press_key(gdk::Key::Return, NONE);
        // It was closed meanwhile: what is open is listed again.
        assert_eq!(answer(&asked, "windows.activate", gone()), json!({ "id": 9 }));
        answer(&asked, "windows.describe", Ok(json!({ "windows": [{ "id": 7, "title": "Notes" }] })));
        press_key(gdk::Key::Return, NONE);
        assert_eq!(answer(&asked, "windows.activate", Ok(Value::Null)), json!({ "id": 7 }));
        assert!(!is_open());
        // The list of the icons is there already: it goes when the other one comes, which does not name it.
        open(&ctx);
        answer(&asked, "tray.describe", Ok(icons()));
        let icons_shown = shown().window.clone();
        open_windows(&ctx);
        assert!(icons_shown.is_visible());
        answer(&asked, "windows.describe", Ok(json!({ "windows": [{ "id": 7, "title": "Notes" }, { "id": 8, "title": "System tray list" }] })));
        assert!(!icons_shown.is_visible());
        assert_eq!(shown().list.observe_children().n_items(), 1);
        close();
    });
}

#[test]
fn with_nothing_to_list_that_is_said() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let said = |title: &str| {
            let told = dialogs::pending().expect("a message");
            assert_eq!(told.title().as_deref(), Some(title));
            let widgets = crate::testing::everything_in(&told);
            let text = widgets.iter().filter_map(|(_, w)| w.upgrade()?.downcast::<gtk::Label>().ok()).next().map(|l| l.text().to_string());
            told.close();
            text.unwrap_or_default()
        };
        open(&ctx);
        answer(&asked, "tray.describe", Ok(json!({ "icons": [] })));
        assert_eq!(said("System tray list"), "There are no icons in the system tray");
        open_windows(&ctx);
        answer(&asked, "windows.describe", Ok(json!({ "windows": [] })));
        assert_eq!(said("Open windows"), "There are no open windows");
        open_windows(&ctx);
        answer(&asked, "windows.describe", Ok(json!({ "windows": null })));
        assert_eq!(said("Open windows"), "This desktop does not tell which windows are open");
        assert!(!is_open());
    });
}

#[test]
fn a_message_in_the_place_of_a_list_goes_when_the_next_list_comes() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        // The first press is answered before the second one comes.
        open(&ctx);
        answer(&asked, "tray.describe", Ok(json!({ "icons": [] })));
        let told = dialogs::pending().expect("it is said that there are none");
        // It keeps no window from opening that takes its place, and any other as every question does.
        ctx.request(crate::What::Settings);
        answer(&asked, "interface.dialog-pending", Ok(Value::Null));
        ctx.request(crate::What::Windows);
        assert_eq!(asked.try_recv().expect("asked").method(), "config.describe");
        open_windows(&ctx);
        assert!(told.is_visible(), "until the list is there");
        answer(&asked, "windows.describe", Ok(json!({ "windows": [{ "id": 7, "title": "Notes" }, { "id": 8, "title": "System tray list" }] })));
        assert!(!told.is_visible() && dialogs::pending().is_none(), "it would hold the keyboard");
        assert_eq!(shown().list.observe_children().n_items(), 1, "it is not listed itself");
        close();
        // A question of something else stays, and neither list opens behind it.
        dialogs::tell(&ctx.app, None, "Error", "Full", "OK", || {});
        for what in [crate::What::Tray, crate::What::Windows] {
            ctx.request(what);
            answer(&asked, "interface.dialog-pending", Ok(Value::Null));
        }
        dialogs::pending().expect("the question").close();
    });
}

#[test]
fn an_answer_for_a_list_the_user_left_does_nothing_to_what_is_open_now() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let list = |ctx: &Rc<Ctx>| {
            open(ctx);
            answer(&asked, "tray.describe", Ok(icons()));
        };
        let windows = || Ok(json!({ "windows": [{ "id": 7, "title": "Notes" }] }));
        for late in [Ok(json!({})), Ok(json!({ "menu": true })), gone()] {
            // Left with Escape, and for the other list.
            for other in [false, true] {
                list(&ctx);
                shown().press(TrayPress::Right);
                let pressed = asked.try_recv().expect("pressed");
                if other {
                    open_windows(&ctx);
                    answer(&asked, "windows.describe", windows());
                } else {
                    press_key(gdk::Key::Escape, NONE);
                }
                pressed.answer(late.clone());
                assert!(asked.try_recv().is_err() && dialogs::pending().is_none() && ctx.menu.borrow().is_none());
                assert_eq!(is_open(), other);
                close();
            }
        }
        // The menu was on its way.
        for late in [Ok(json!({ "entries": [{ "id": 1, "text": "Quit", "enabled": true }] })), gone()] {
            list(&ctx);
            shown().press(TrayPress::Right);
            answer(&asked, "tray.press", Ok(json!({ "menu": true })));
            press_key(gdk::Key::Escape, NONE);
            answer(&asked, "tray.menu", late);
            assert!(dialogs::pending().is_none() && ctx.menu.borrow().is_none());
        }
        // So was going to a window, by when the icons are asked for again.
        for late in [Ok(Value::Null), gone()] {
            open_windows(&ctx);
            answer(&asked, "windows.describe", windows());
            press_key(gdk::Key::Return, NONE);
            let activated = asked.try_recv().expect("gone to");
            list(&ctx);
            activated.answer(late);
            assert!(asked.try_recv().is_err());
            assert_eq!(shown().window.title().as_deref(), Some("System tray list"));
            close();
        }
        // A list that stays, because the next one did not come, can be used again.
        list(&ctx);
        shown().press(TrayPress::Left);
        let pressed = asked.try_recv().expect("pressed");
        open_windows(&ctx);
        answer(&asked, "windows.describe", gone());
        pressed.answer(Ok(json!({})));
        assert!(is_open());
        shown().press(TrayPress::Left);
        answer(&asked, "tray.press", Ok(json!({})));
        assert!(!is_open());
    });
}

#[test]
fn an_answer_for_a_menu_the_user_left_does_nothing_to_the_next_one() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let menu = |ctx: &Rc<Ctx>| {
            open(ctx);
            answer(&asked, "tray.describe", Ok(icons()));
            shown().press(TrayPress::Right);
            answer(&asked, "tray.press", Ok(json!({ "menu": true })));
            let entries = json!([{ "id": 1, "text": "Quit", "enabled": true }, { "id": 2, "text": "VPN", "enabled": true, "submenu": true }]);
            answer(&asked, "tray.menu", Ok(json!({ "entries": entries })));
        };
        for (entry, late) in [(0, Ok(Value::Null)), (0, gone()), (1, Ok(json!({ "entries": [] }))), (1, gone())] {
            menu(&ctx);
            items(&ctx)[entry].emit_clicked();
            let chosen = asked.try_recv().expect("chosen");
            menu(&ctx);
            chosen.answer(late);
            assert!(dialogs::pending().is_none());
            assert_eq!(labels(&ctx), ["Quit", "VPN"], "the next menu is open");
            ctx.close_menu();
        }
    });
}

#[test]
fn a_closed_list_and_a_closed_menu_leave_nothing_in_memory() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        for by_its_frame in [false, true] {
            open(&ctx);
            answer(&asked, "tray.describe", Ok(icons()));
            let window = shown().window.clone();
            let widgets = crate::testing::everything_in(&window);
            if by_its_frame {
                window.close();
            } else {
                shown().press(TrayPress::Right);
                answer(&asked, "tray.press", Ok(json!({ "menu": true })));
                answer(&asked, "tray.menu", Ok(json!({ "entries": [{ "id": 1, "text": "Quit", "enabled": true }] })));
            }
            drop(window);
            assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new());
        }
        let menu = crate::testing::everything_in(ctx.menu.borrow().as_ref().expect("the menu is open"));
        items(&ctx)[0].emit_clicked();
        answer(&asked, "tray.choose", Ok(Value::Null));
        assert_eq!(crate::testing::left_alive(&menu), Vec::<String>::new());
    });
}
