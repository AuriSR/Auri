//! The tests of NVDA's Configuration Profiles dialog and its dialogs: what
//! they show, what each key and button does, what Auri is asked, and that
//! a closed one leaves nothing in memory.

use super::*;
use crate::link::Job;
use auri_protocol::{ProfileInfo, TriggerInfo};
use gtk::gdk;
use std::sync::mpsc::Receiver;

/// Gedit (edited, triggered by gedit), Work (nothing), the focus was in gedit before; pluma's trigger is Work's.
pub(super) fn described() -> ProfilesDescription {
    let profile = |name: &str, editing: bool, triggered: bool| ProfileInfo { name: name.into(), editing, manual: false, triggered };
    let trigger = |spec: &str, profile: &str| TriggerInfo { spec: spec.into(), profile: Some(profile.into()) };
    ProfilesDescription {
        profiles: vec![profile("Gedit", true, true), profile("Work", false, false)],
        editing: Some("Gedit".into()),
        normal_editing: false,
        triggers_disabled: false,
        application: Some("gedit".into()),
        triggers: vec![trigger("app:gedit", "Gedit"), trigger("app:pluma", "Work")],
        writable: true,
    }
}

pub(super) fn rows(list: &gtk::ListBox) -> Vec<String> {
    let mut rows = Vec::new();
    while let Some(row) = list.row_at_index(rows.len() as i32) {
        rows.push(row.child().and_downcast::<gtk::Label>().map(|l| l.label().to_string()).unwrap_or_default());
    }
    rows
}

/// The window of the interface with this title.
pub(super) fn window(ctx: &Ctx, title: &str) -> Option<gtk::Window> {
    ctx.app.windows().into_iter().find(|w| w.title().as_deref() == Some(title))
}

/// Every widget of kind `T` in `window`, in the order of the window.
pub(super) fn all<T: IsA<gtk::Widget>>(window: &gtk::Window) -> Vec<T> {
    crate::testing::everything_in(window).into_iter().filter_map(|(_, w)| w.upgrade().and_then(|w| w.downcast::<T>().ok())).collect()
}

pub(super) fn press(window: &gtk::Window, label: &str) {
    let button = all::<gtk::Button>(window).into_iter().find(|b| b.label().as_deref() == Some(label));
    button.unwrap_or_else(|| panic!("no button {label}")).emit_clicked();
}

/// The text a message of the interface says.
pub(super) fn said(window: &gtk::Window) -> String {
    all::<gtk::Label>(window).first().map(|l| l.label().to_string()).unwrap_or_default()
}

/// The next request to Auri, which must be `method`; answered with `answer`.
pub(super) fn answer(asked: &Receiver<Job>, method: &str, answer: Value) -> Value {
    let job = asked.try_recv().unwrap_or_else(|_| panic!("Auri was not asked {method}"));
    assert_eq!(job.method(), method);
    let params = job.params().clone();
    job.answer(Ok(answer));
    params
}

fn opened(ctx: &Rc<Ctx>, asked: &Receiver<Job>, d: ProfilesDescription) -> Rc<Win> {
    open(ctx);
    open(ctx);
    answer(asked, "profiles.describe", serde_json::to_value(d).unwrap());
    assert!(asked.try_recv().is_err(), "asked for twice before it came: asked once");
    ctx.profiles.borrow().clone().expect("the dialog is open")
}

pub(super) fn no_key() -> gdk::ModifierType {
    gdk::ModifierType::empty()
}

#[test]
fn the_list_shows_every_profile_with_its_states_and_chooses_the_one_edited() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = opened(&ctx, &asked, described());
        assert_eq!(win.window.title().as_deref(), Some("Configuration Profiles"));
        assert_eq!(rows(&win.list), ["(normal configuration)", "Gedit (editing, triggered)", "Work"]);
        assert_eq!(win.chosen(), 1, "the profile edited");
        assert!(win.activate.is_sensitive() && win.rename.is_sensitive() && win.delete.is_sensitive());
        assert_eq!(win.activate.label().as_deref(), Some("Manual activate"));
        // The normal configuration can only be chosen: New and Triggers are all there is for it.
        win.choose(0);
        assert!(!win.activate.is_sensitive() && !win.rename.is_sensitive() && !win.delete.is_sensitive());
        assert!(win.new.is_sensitive() && win.triggers.is_sensitive());
        // Asked for while it is open: the one there comes to the front.
        open(&ctx);
        assert!(asked.try_recv().is_err());
        win.close(false);
        // In Turkish, a profile activated by hand, and the normal configuration edited.
        ctx.language.set(auri_i18n::Language::Turkish);
        let mut d = described();
        d.profiles[1].manual = true;
        d.profiles[1].editing = true;
        d.profiles[0].editing = false;
        let win = show(&ctx, ProfilesDescription { editing: Some("Work".into()), ..d });
        assert_eq!(rows(&win.list), ["(normal konfigürasyon)", "Gedit (tetiklendi)", "Work (düzenleniyor, manuel)"]);
        assert_eq!((win.chosen(), win.activate.label().as_deref()), (2, Some("Manuel devre dışı bırak")));
        assert_eq!(win.window.title().as_deref(), Some("Konfigürasyon Profilleri"));
        let win = {
            win.close(false);
            show(&ctx, ProfilesDescription { profiles: Vec::new(), editing: None, normal_editing: true, ..described() })
        };
        assert_eq!(rows(&win.list), ["(normal konfigürasyon) (düzenleniyor)"]);
        win.close(false);
    });
}

#[test]
fn enter_activates_the_profile_chosen_and_the_dialog_closes_with_its_check_box_in_force() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, described());
        win.choose(2);
        win.disable.set_active(true);
        assert_eq!(win.key(gdk::Key::Return, no_key()), glib::Propagation::Stop);
        assert_eq!(answer(&asked, "profiles.activate", json!({})), json!({"name": "Work"}));
        assert_eq!(answer(&asked, "profiles.disable-triggers", json!({})), json!({"disabled": true}));
        assert!(ctx.profiles.borrow().is_none() && window(&ctx, "Configuration Profiles").is_none(), "closed, without a word");
        // The profile activated by hand is deactivated; when Auri cannot, NVDA's error and the dialog stays.
        let mut d = described();
        d.profiles[1].manual = true;
        let win = show(&ctx, d);
        win.choose(2);
        win.change_state();
        assert_eq!(answer(&asked, "profiles.activate", json!({"problem": "cannot-activate"})), json!({"name": null}));
        let error = window(&ctx, "Error").expect("NVDA's error");
        assert_eq!(said(&error), "Error activating profile.");
        error.close();
        assert!(asked.try_recv().is_err() && ctx.profiles.borrow().is_some());
        // Enter on the normal configuration does nothing: its button is unavailable.
        win.choose(0);
        win.key(gdk::Key::Return, no_key());
        assert!(asked.try_recv().is_err());
        win.close(false);
    });
}

#[test]
fn the_check_box_is_put_in_force_by_close_by_escape_and_by_the_window_s_own_close() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, ProfilesDescription { triggers_disabled: true, ..described() });
        assert!(win.disable.is_active(), "as Auri has the triggers");
        press(&win.window, "Close");
        assert_eq!(answer(&asked, "profiles.disable-triggers", json!({})), json!({"disabled": true}));
        let win = show(&ctx, described());
        win.key(gdk::Key::Escape, no_key());
        assert_eq!(answer(&asked, "profiles.disable-triggers", json!({})), json!({"disabled": false}));
        let win2 = show(&ctx, described());
        drop(win);
        win2.window.close();
        assert_eq!(answer(&asked, "profiles.disable-triggers", json!({})), json!({"disabled": false}));
        assert!(ctx.profiles.borrow().is_none());
    });
}

#[test]
fn delete_asks_with_cancel_the_default_and_takes_the_row_away() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, described());
        // Not for the normal configuration.
        win.choose(0);
        assert_eq!(win.list_key(gdk::Key::Delete, no_key()), glib::Propagation::Proceed);
        assert!(window(&ctx, "Confirm Deletion").is_none());
        win.choose(2);
        assert_eq!(win.list_key(gdk::Key::Delete, no_key()), glib::Propagation::Stop);
        let confirm = window(&ctx, "Confirm Deletion").expect("NVDA's question");
        assert_eq!(said(&confirm), "The profile Work will be permanently deleted. This action cannot be undone.");
        let focused = gtk::prelude::GtkWindowExt::focus(&confirm).and_downcast::<gtk::Button>().and_then(|b| b.label());
        assert_eq!(focused.as_deref(), Some("Cancel"), "Cancel is the default");
        press(&confirm, "Cancel");
        assert!(asked.try_recv().is_err());
        win.delete_chosen();
        press(&window(&ctx, "Confirm Deletion").unwrap(), "OK");
        assert_eq!(answer(&asked, "profiles.delete", json!({})), json!({"name": "Work"}));
        assert_eq!((rows(&win.list).len(), win.chosen()), (2, 0), "the row is gone, the normal configuration chosen");
        let mut d = described();
        d.profiles.pop();
        answer(&asked, "profiles.describe", serde_json::to_value(d).unwrap());
        assert_eq!(rows(&win.list), ["(normal configuration)", "Gedit (editing, triggered)"]);
        // Auri could not: NVDA's error, and the row stays.
        win.choose(1);
        win.delete_chosen();
        press(&window(&ctx, "Confirm Deletion").unwrap(), "OK");
        answer(&asked, "profiles.delete", json!({"problem": "cannot-delete"}));
        assert_eq!(said(&window(&ctx, "Error").unwrap()), "Error deleting profile.");
        assert_eq!(rows(&win.list).len(), 2);
        window(&ctx, "Error").unwrap().close();
        win.close(false);
    });
}

#[test]
fn the_context_menu_has_nvdas_items_and_nothing_writes_where_auri_cannot() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        let win = show(&ctx, described());
        let items = |model: gio::Menu| -> Vec<String> {
            (0..model.n_items()).filter_map(|i| model.item_attribute_value(i, "label", None).and_then(|v| v.get::<String>())).collect()
        };
        win.choose(0);
        assert_eq!(items(win.context_model()), ["New", "Triggers..."]);
        win.choose(2);
        assert_eq!(items(win.context_model()), ["New", "Triggers...", "Manual activate", "Rename", "Delete"]);
        assert_eq!(win.list_key(gdk::Key::Menu, no_key()), glib::Propagation::Stop);
        // While it is open, its keys are its own: Delete does not ask, Shift+F10 does not make another one.
        assert_eq!(win.list_key(gdk::Key::Delete, no_key()), glib::Propagation::Proceed);
        assert_eq!(win.list_key(gdk::Key::F10, gdk::ModifierType::SHIFT_MASK), glib::Propagation::Proceed);
        assert!(window(&ctx, "Confirm Deletion").is_none());
        win.menu.close();
        assert_eq!(win.list_key(gdk::Key::F10, gdk::ModifierType::SHIFT_MASK), glib::Propagation::Stop);
        win.menu.close();
        WidgetExt::activate_action(&win.window, "profiles.delete", None).unwrap();
        assert!(window(&ctx, "Confirm Deletion").is_some(), "the menu's Delete asks as the button does");
        window(&ctx, "Confirm Deletion").unwrap().close();
        win.close(false);
        // Auri runs without its files: New, Rename, Delete and Triggers are unavailable.
        let win = show(&ctx, ProfilesDescription { writable: false, ..described() });
        assert!(!win.new.is_sensitive() && !win.rename.is_sensitive() && !win.delete.is_sensitive() && !win.triggers.is_sensitive());
        assert!(win.activate.is_sensitive(), "manual activation works, as in NVDA's secure mode");
        assert!(!win.actions.lookup_action("new").is_some_and(|a| a.is_enabled()));
        win.list_key(gdk::Key::F2, no_key());
        assert!(window(&ctx, "Rename Profile").is_none());
        win.close(false);
    });
}

#[test]
fn tab_goes_through_the_dialog_in_nvdas_order() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        let win = show(&ctx, described());
        let main = gtk::glib::MainContext::default();
        let root = win.window.child().expect("the dialog has its content");
        for _ in 0..400 {
            if root.height() > 0 {
                break;
            }
            main.iteration(false);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let named = |w: Option<gtk::Widget>| match w {
            Some(w) if w.is::<gtk::Button>() => w.downcast::<gtk::Button>().ok().and_then(|b| b.label()).map(|l| l.to_string()),
            Some(w) if w.is::<gtk::CheckButton>() => w.downcast::<gtk::CheckButton>().ok().and_then(|b| b.label()).map(|l| l.to_string()),
            _ => None,
        };
        // From the button under the list (the toolkit's own Tab goes from row to row in a list: see `list_key`).
        win.activate.grab_focus();
        let mut said = Vec::new();
        for _ in 0..7 {
            win.window.emit_move_focus(gtk::DirectionType::TabForward);
            said.push(named(gtk::prelude::GtkWindowExt::focus(&win.window)).unwrap_or_else(|| "row".into()));
        }
        assert_eq!(said, ["New", "Rename", "Delete", "Triggers...", "Temporarily disable all triggers", "Close", "row"]);
        // The key Tab in the list: to the button under it, or past it when it is unavailable for the normal configuration.
        win.choose(2);
        win.list_key(gdk::Key::Tab, no_key());
        assert_eq!(named(gtk::prelude::GtkWindowExt::focus(&win.window)).as_deref(), Some("Manual activate"));
        win.choose(0);
        win.list_key(gdk::Key::Tab, no_key());
        assert_eq!(named(gtk::prelude::GtkWindowExt::focus(&win.window)).as_deref(), Some("New"));
        win.choose(0);
        win.list_key(gdk::Key::ISO_Left_Tab, gdk::ModifierType::SHIFT_MASK);
        assert_eq!(named(gtk::prelude::GtkWindowExt::focus(&win.window)).as_deref(), Some("Close"));
        win.close(false);
    });
}

#[test]
fn a_closed_profiles_dialog_and_its_dialogs_leave_nothing_in_memory() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        let win = show(&ctx, described());
        let mut widgets = crate::testing::everything_in(&win.window);
        for (open, title) in [
            (Box::new(|win: &Rc<Win>| new::new_profile(win)) as Box<dyn Fn(&Rc<Win>)>, "New Profile"),
            (Box::new(|win: &Rc<Win>| win.rename_chosen()), "Rename Profile"),
            (Box::new(|win: &Rc<Win>| triggers::open(win)), "Profile Triggers"),
            (Box::new(|win: &Rc<Win>| win.delete_chosen()), "Confirm Deletion"),
        ] {
            open(&win);
            let dialog = window(&ctx, title).expect(title);
            widgets.extend(crate::testing::everything_in(&dialog));
            dialog.destroy();
        }
        // The context menu, opened and closed; and one left open when the dialog closes.
        win.context_menu();
        let popover = all::<gtk::PopoverMenu>(&win.window).pop().expect("the context menu");
        let gone = popover.downgrade();
        popover.popdown();
        drop(popover);
        crate::testing::left_alive(&[]);
        win.context_menu();
        let open = all::<gtk::PopoverMenu>(&win.window).pop().expect("the context menu").downgrade();
        let weak = Rc::downgrade(&win);
        drop(win);
        weak.upgrade().expect("open").close(false);
        assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new(), "what a closed profiles dialog left");
        assert!(weak.upgrade().is_none() && gone.upgrade().is_none() && open.upgrade().is_none());
    });
}
