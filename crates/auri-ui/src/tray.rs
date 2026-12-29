//! The icons in the system tray, and the open windows: the two lists of
//! SysTray List, NVDA's add-on. One of them is open at a time, so that the
//! second press of the key puts the windows in the place of the icons.
//!
//! An icon is clicked with a button of the window, or from the list: Enter is
//! the left click, the Applications key the right one. Its menu, where the
//! tray is to show it, is a menu of Auri's own (`menu.rs`).

use crate::menu::Entry;
use crate::{dialogs, menu, Ctx, Failure};
use auri_i18n::Ui;
use auri_protocol::{
    method, OpenWindow, OpenWindows, TrayAct, TrayChosen, TrayDescription, TrayIcon, TrayMenu, TrayMenuAsked, TrayMenuEntry, TrayPress, TrayPressed,
    WindowId,
};
use gtk::prelude::*;
use gtk::{gdk, glib};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

/// How long Auri may take to answer. It asks the program of an icon several things, one after the other, and gives
/// each its time: one that hangs is to be said not to respond, and not to be taken for an Auri that is gone.
const WITHIN: Duration = Duration::from_secs(20);

/// What is listed.
enum Rows {
    Icons(Vec<TrayIcon>),
    Windows(Vec<OpenWindow>),
}

thread_local! {
    /// The list, while it is open.
    static OPEN: RefCell<Option<Rc<Win>>> = const { RefCell::new(None) };
    /// Counts the lists asked for: an answer that comes after the next question is of no use.
    static ASKED: Cell<u64> = const { Cell::new(0) };
}

/// The window. Its handlers hold it weakly.
struct Win {
    ctx: Rc<Ctx>,
    window: gtk::Window,
    list: gtk::ListBox,
    rows: Rows,
    /// Auri was asked to do something with a row, and has not answered.
    waits: Cell<bool>,
}

fn close() {
    if let Some(win) = OPEN.take() {
        win.window.destroy();
    }
}

/// Ask Auri for a list, unless another is asked for before it comes.
fn ask<T: serde::de::DeserializeOwned + 'static>(ctx: &Rc<Ctx>, name: &'static str, then: impl FnOnce(&Rc<Ctx>, T) + 'static) {
    let mine = ASKED.get() + 1;
    ASKED.set(mine);
    let ctx = ctx.clone();
    ctx.link.clone().call_within(name, Value::Null, WITHIN, move |answer: Result<T, Failure>| match answer {
        _ if ASKED.get() != mine => {}
        Ok(answer) => then(&ctx, answer),
        Err(failure) => crate::not_shown(&ctx, failure),
    });
}

/// The icons in the system tray.
pub fn open(ctx: &Rc<Ctx>) {
    ask(ctx, method::TRAY_DESCRIBE, |ctx, tray: TrayDescription| show(ctx, Rows::Icons(tray.icons)));
}

/// The open windows.
pub fn open_windows(ctx: &Rc<Ctx>) {
    // A list that is open is not one of them. It stays until this one is there: the application behind it must not
    // get the focus in between.
    let own = OPEN.with_borrow(|win| win.as_ref().and_then(|win| win.window.title()));
    ask(ctx, method::WINDOWS_DESCRIBE, move |ctx, open: OpenWindows| match open.windows {
        Some(mut windows) => {
            if let Some(at) = own.and_then(|own| windows.iter().position(|w| w.title == own.as_str())) {
                windows.remove(at);
            }
            show(ctx, Rows::Windows(windows));
        }
        None => tell(ctx, Ui::OpenWindows, Ui::WindowsNotTold),
    });
}

/// Say something in the place of the list, which goes once that is there.
fn tell(ctx: &Rc<Ctx>, title: Ui<'_>, text: Ui<'_>) {
    let old = OPEN.take();
    dialogs::tell(&ctx.app, None, &ctx.text(title), &ctx.text(text), &ctx.text(Ui::Ok), || {});
    if let Some(old) = old {
        old.window.destroy();
    }
}

fn show(ctx: &Rc<Ctx>, rows: Rows) {
    let (title, label, none, names): (_, _, _, Vec<&str>) = match &rows {
        Rows::Icons(icons) => (Ui::TrayTitle, Ui::TrayIcons, Ui::NoTrayIcons, icons.iter().map(|i| i.name.as_str()).collect()),
        Rows::Windows(windows) => (Ui::OpenWindows, Ui::OpenWindows, Ui::NoOpenWindows, windows.iter().map(|w| w.title.as_str()).collect()),
    };
    if names.is_empty() {
        return tell(ctx, title, none);
    }
    let old = OPEN.take();
    let window = gtk::Window::builder().application(&ctx.app).title(ctx.text(title)).default_width(500).default_height(400).build();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    let label = gtk::Label::builder().label(ctx.text(label)).xalign(0.0).build();
    content.append(&label);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).activate_on_single_click(false).build();
    list.update_property(&[gtk::accessible::Property::Label(label.text().as_str())]);
    list.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
    for name in names {
        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&gtk::Label::builder().label(name).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).build()));
        row.update_property(&[gtk::accessible::Property::Label(name)]);
        list.append(&row);
    }
    content.append(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&list).build());
    let closing = dialogs::closing_row();
    let win = Rc::new(Win { ctx: ctx.clone(), window: window.clone(), list: list.clone(), rows, waits: Cell::new(false) });
    let button = |text: Ui<'_>, act: fn(&Rc<Win>)| {
        let text = ctx.text(text);
        let button = gtk::Button::builder().label(text.as_str()).build();
        button.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
        let act = dialogs::weakly(&win, act);
        button.connect_clicked(move |_| act());
        closing.append(&button);
        button
    };
    let default = match win.rows {
        Rows::Icons(_) => {
            let left = button(Ui::TrayLeftClick, |win| win.press(TrayPress::Left));
            let double = button(Ui::TrayDoubleClick, |win| win.press(TrayPress::LeftDouble));
            button(Ui::TrayRightClick, |win| win.press(TrayPress::Right));
            // An icon that is told of a click, and not clicked, knows of no double one.
            let offered = dialogs::weakly(&win, move |win| double.set_sensitive(win.icon().is_some_and(|icon| icon.clicked)));
            list.connect_row_selected(move |_, _| offered());
            left
        }
        Rows::Windows(_) => button(Ui::Activate, Win::activate),
    };
    let cancel = button(Ui::Cancel, |_| close());
    content.append(&closing);
    window.set_child(Some(&content));
    window.set_default_widget(Some(&default));
    dialogs::tab_past_rows(&list, cancel.upcast_ref(), default.upcast_ref(), None);
    let acts = dialogs::weakly(&win, Win::act);
    list.connect_row_activated(move |_, _| acts());
    dialogs::keys_to(&window, &win, Win::key);
    window.connect_close_request(|_| {
        OPEN.take();
        glib::Propagation::Proceed
    });
    OPEN.set(Some(win));
    window.present();
    if let Some(first) = list.row_at_index(0) {
        list.select_row(Some(&first));
        first.grab_focus();
    }
    crate::shown(&window);
    crate::opened_by_a_key(&window);
    if let Some(old) = old {
        old.window.destroy();
    }
}

impl Win {
    fn chosen(&self) -> Option<usize> {
        usize::try_from(self.list.selected_row()?.index()).ok()
    }

    fn icon(&self) -> Option<&TrayIcon> {
        match &self.rows {
            Rows::Icons(icons) => icons.get(self.chosen()?),
            Rows::Windows(_) => None,
        }
    }

    fn key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        let in_list = gtk::prelude::GtkWindowExt::focus(&self.window).is_some_and(|w| w.is_ancestor(&self.list));
        let context_menu = key == gdk::Key::Menu || (key == gdk::Key::F10 && state.contains(gdk::ModifierType::SHIFT_MASK));
        if key == gdk::Key::Escape {
            close();
        } else if context_menu && in_list {
            self.press(TrayPress::Right);
        } else if dialogs::enter_is_ok(&self.window, key, state) {
            self.act();
        } else {
            return glib::Propagation::Proceed;
        }
        glib::Propagation::Stop
    }

    /// What Enter does.
    fn act(self: &Rc<Self>) {
        match self.rows {
            Rows::Icons(_) => self.press(TrayPress::Left),
            Rows::Windows(_) => self.activate(),
        }
    }

    fn press(self: &Rc<Self>, press: TrayPress) {
        let Some(icon) = self.icon().cloned() else { return };
        if self.waits.replace(true) {
            return;
        }
        let ctx = self.ctx.clone();
        // The pointer is to come to the icon, and not to this window over it.
        if icon.clicked {
            close();
        }
        let act = TrayAct { id: icon.id.clone(), press };
        self.ctx.link.call_within(method::TRAY_PRESS, json!(act), WITHIN, move |pressed: Result<TrayPressed, Failure>| match pressed {
            // The window goes when the menu is there: the application behind it must not get the focus in between.
            Ok(TrayPressed { menu: true }) => open_menu(&ctx, icon),
            Ok(_) => close(),
            Err(failure) => silent(&ctx, failure),
        });
    }

    fn activate(self: &Rc<Self>) {
        let Rows::Windows(windows) = &self.rows else { return };
        let Some(id) = self.chosen().and_then(|i| windows.get(i)).map(|w| w.id) else { return };
        if self.waits.replace(true) {
            return;
        }
        let ctx = self.ctx.clone();
        self.ctx.link.call_within(method::WINDOWS_ACTIVATE, json!(WindowId { id }), WITHIN, move |gone_to: Result<Value, Failure>| match gone_to {
            Ok(_) => close(),
            Err(Failure::Lost(_)) => ctx.lost(),
            // It was closed meanwhile: what is open now.
            Err(_) => open_windows(&ctx),
        });
    }
}

/// The program of an icon did not answer, or the icon is gone.
fn silent(ctx: &Rc<Ctx>, failure: Failure) {
    match failure {
        Failure::Lost(_) => ctx.lost(),
        Failure::Refused(_) | Failure::Unavailable(_) => {
            tell(ctx, Ui::TrayTitle, Ui::TrayIconSilent);
            ctx.close_menu();
        }
    }
}

/// What is in the menu of an icon, or in a submenu of it; one with nothing in it cannot be shown.
fn ask_menu(ctx: &Rc<Ctx>, icon: &TrayIcon, under: i32, then: impl FnOnce(&Rc<Ctx>, Vec<TrayMenuEntry>) + 'static) {
    let ctx = ctx.clone();
    let asked = TrayMenuAsked { id: icon.id.clone(), under };
    ctx.link.clone().call_within(method::TRAY_MENU, json!(asked), WITHIN, move |menu: Result<TrayMenu, Failure>| match menu {
        Ok(menu) if !menu.entries.is_empty() => then(&ctx, menu.entries),
        Ok(_) => silent(&ctx, Failure::Unavailable(String::new())),
        Err(failure) => silent(&ctx, failure),
    });
}

fn open_menu(ctx: &Rc<Ctx>, icon: TrayIcon) {
    let mine = ASKED.get();
    ask_menu(ctx, &icon.clone(), 0, move |ctx, entries| {
        // Another list was asked for meanwhile.
        if ASKED.get() != mine {
            return;
        }
        let (window, shelf) = menu::window(ctx, &icon.name);
        let entries = entries_of(ctx, &window, &shelf, &icon, entries);
        menu::show(ctx, window, &shelf, &icon.name, entries);
        close();
    });
}

/// The entries of a menu of `icon` as Auri's menus have them.
fn entries_of(ctx: &Rc<Ctx>, window: &gtk::Window, shelf: &gtk::Box, icon: &TrayIcon, entries: Vec<TrayMenuEntry>) -> Vec<Entry> {
    let entry = |entry: TrayMenuEntry| {
        let (ctx, icon, chosen) = (ctx.clone(), icon.clone(), entry.clone());
        let act: Rc<dyn Fn()> = if entry.submenu {
            let (window, shelf) = (window.downgrade(), shelf.downgrade());
            Rc::new(move || open_submenu(&ctx, &window, &shelf, &icon, &chosen))
        } else {
            Rc::new(move || choose(&ctx, &icon, chosen.id))
        };
        Entry { text: entry.text, act: entry.enabled.then_some(act), checked: entry.checked, submenu: entry.submenu }
    };
    entries.into_iter().map(entry).collect()
}

fn open_submenu(ctx: &Rc<Ctx>, window: &glib::WeakRef<gtk::Window>, shelf: &glib::WeakRef<gtk::Box>, icon: &TrayIcon, opener: &TrayMenuEntry) {
    let (window, shelf, icon, title) = (window.clone(), shelf.clone(), icon.clone(), opener.text.clone());
    let from = shelf.upgrade().and_then(|shelf| shelf.last_child()).map(|menu| menu.downgrade());
    ask_menu(ctx, &icon.clone(), opener.id, move |ctx, entries| {
        // A menu closed meanwhile has no submenu to show, nor one that was left for another.
        let (Some(window), Some(shelf)) = (window.upgrade(), shelf.upgrade()) else { return };
        if shelf.last_child() != from.and_then(|from| from.upgrade()) {
            return;
        }
        let entries = entries_of(ctx, &window, &shelf, &icon, entries);
        menu::submenu(ctx, &window, &shelf, &title, entries);
    });
}

fn choose(ctx: &Rc<Ctx>, icon: &TrayIcon, entry: i32) {
    let done = ctx.clone();
    let chosen = TrayChosen { id: icon.id.clone(), entry };
    ctx.link.call_within(method::TRAY_CHOOSE, json!(chosen), WITHIN, move |told: Result<Value, Failure>| match told {
        Ok(_) => done.close_menu(),
        Err(failure) => silent(&done, failure),
    });
}

#[cfg(test)]
#[path = "tray_tests.rs"]
mod tests;
