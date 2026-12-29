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
    /// What is open now.
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
    /// Counts what the user goes on to: a list asked for, shown or closed. An answer to what was asked before that is
    /// of no use any more, and would do something to a window the user did not ask it for.
    static TURN: Cell<u64> = const { Cell::new(0) };
}

/// A list, or the message in the place of one.
enum Open {
    List(Rc<Win>),
    Message(gtk::Window),
}

impl Open {
    fn window(&self) -> &gtk::Window {
        match self {
            Open::List(win) => &win.window,
            Open::Message(window) => window,
        }
    }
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

/// The user goes on; the number of what comes now.
fn next_turn() -> u64 {
    TURN.set(TURN.get() + 1);
    TURN.get()
}

fn close() {
    next_turn();
    if let Some(open) = OPEN.take() {
        open.window().destroy();
    }
}

/// Whether `question` is the message in the place of a list, which the next list takes the place of.
pub fn is_message(question: &gtk::Window) -> bool {
    OPEN.with_borrow(|open| matches!(open, Some(Open::Message(window)) if window == question))
}

/// Ask Auri for a list, unless another is asked for before it comes.
fn ask<T: serde::de::DeserializeOwned + 'static>(ctx: &Rc<Ctx>, name: &'static str, then: impl FnOnce(&Rc<Ctx>, T) + 'static) {
    let mine = next_turn();
    let ctx = ctx.clone();
    ctx.link.clone().call_within(name, Value::Null, WITHIN, move |answer: Result<T, Failure>| match answer {
        _ if TURN.get() != mine => {}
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
    // What is open here is not one of them. It stays until this list is there: the application behind it must not get
    // the focus in between.
    let own = OPEN.with_borrow(|open| open.as_ref().and_then(|open| open.window().title()));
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

/// Say something in the place of what is open, which goes once that is there.
fn tell(ctx: &Rc<Ctx>, title: Ui<'_>, text: Ui<'_>) {
    let (title, text, ok) = (ctx.text(title), ctx.text(text), ctx.text(Ui::Ok));
    let message = dialogs::ask_and_keep(&ctx.app, None, &title, &text, None, &[ok], (0, 0), |_, window| {
        if is_message(&window) {
            OPEN.take();
        }
        window.destroy();
    });
    put(Open::Message(message));
}

/// `open` is there: it takes the place of what was open.
fn put(open: Open) {
    next_turn();
    if let Some(old) = OPEN.replace(Some(open)) {
        old.window().destroy();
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
        close();
        glib::Propagation::Stop
    });
    window.present();
    if let Some(first) = list.row_at_index(0) {
        list.select_row(Some(&first));
        first.grab_focus();
    }
    crate::shown(&window);
    crate::opened_by_a_key(&window);
    put(Open::List(win));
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
        let (mine, win) = (TURN.get(), Rc::downgrade(self));
        self.ctx.link.call_within(method::TRAY_PRESS, json!(act), WITHIN, move |pressed: Result<TrayPressed, Failure>| match pressed {
            Err(Failure::Lost(_)) => ctx.lost(),
            _ if TURN.get() != mine => left(&win),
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
        let (mine, win) = (TURN.get(), Rc::downgrade(self));
        self.ctx.link.call_within(method::WINDOWS_ACTIVATE, json!(WindowId { id }), WITHIN, move |gone_to: Result<Value, Failure>| match gone_to {
            Err(Failure::Lost(_)) => ctx.lost(),
            _ if TURN.get() != mine => left(&win),
            Ok(_) => close(),
            // It was closed meanwhile, or the window manager does not go to it: what is open now.
            Err(_) => open_windows(&ctx),
        });
    }
}

/// An answer came for a list the user has left. It may still be there, when the next one could not be shown: then it
/// waits for nothing any more.
fn left(win: &std::rc::Weak<Win>) {
    if let Some(win) = win.upgrade() {
        win.waits.set(false);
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

/// What is in the menu of an icon, or in a submenu of it; one with nothing in it cannot be shown. The answer is of no
/// use once it is not `wanted`: the user has left what it was asked from.
fn ask_menu(
    ctx: &Rc<Ctx>,
    icon: &TrayIcon,
    under: i32,
    wanted: impl Fn() -> bool + 'static,
    then: impl FnOnce(&Rc<Ctx>, Vec<TrayMenuEntry>) + 'static,
) {
    let ctx = ctx.clone();
    let asked = TrayMenuAsked { id: icon.id.clone(), under };
    ctx.link.clone().call_within(method::TRAY_MENU, json!(asked), WITHIN, move |menu: Result<TrayMenu, Failure>| match menu {
        Err(Failure::Lost(_)) => ctx.lost(),
        _ if !wanted() => {}
        Ok(menu) if !menu.entries.is_empty() => then(&ctx, menu.entries),
        Ok(_) => silent(&ctx, Failure::Unavailable(String::new())),
        Err(failure) => silent(&ctx, failure),
    });
}

fn open_menu(ctx: &Rc<Ctx>, icon: TrayIcon) {
    let mine = TURN.get();
    ask_menu(
        ctx,
        &icon.clone(),
        0,
        move || TURN.get() == mine,
        move |ctx, entries| {
            let (window, shelf) = menu::window(ctx, &icon.name);
            let entries = entries_of(ctx, &window, &shelf, &icon, entries);
            menu::show(ctx, window, &shelf, &icon.name, entries);
            close();
        },
    );
}

/// Whether the menu in `window` is the one that is open.
fn is_menu(ctx: &Ctx, window: &glib::WeakRef<gtk::Window>) -> bool {
    window.upgrade().is_some_and(|window| ctx.menu.borrow().as_ref() == Some(&window))
}

/// The entries of a menu of `icon` as Auri's menus have them.
fn entries_of(ctx: &Rc<Ctx>, window: &gtk::Window, shelf: &gtk::Box, icon: &TrayIcon, entries: Vec<TrayMenuEntry>) -> Vec<Entry> {
    let entry = |entry: TrayMenuEntry| {
        let (ctx, icon, chosen) = (ctx.clone(), icon.clone(), entry.clone());
        let (window, shelf) = (window.downgrade(), shelf.downgrade());
        let act: Rc<dyn Fn()> = if entry.submenu {
            Rc::new(move || open_submenu(&ctx, &window, &shelf, &icon, &chosen))
        } else {
            Rc::new(move || choose(&ctx, &window, &icon, chosen.id))
        };
        Entry { text: entry.text, act: entry.enabled.then_some(act), checked: entry.checked, submenu: entry.submenu }
    };
    entries.into_iter().map(entry).collect()
}

fn open_submenu(ctx: &Rc<Ctx>, window: &glib::WeakRef<gtk::Window>, shelf: &glib::WeakRef<gtk::Box>, icon: &TrayIcon, opener: &TrayMenuEntry) {
    let (window, shelf, icon, title) = (window.clone(), shelf.clone(), icon.clone(), opener.text.clone());
    let last = |shelf: &glib::WeakRef<gtk::Box>| shelf.upgrade().and_then(|shelf| shelf.last_child());
    let from = last(&shelf).map(|menu| menu.downgrade());
    // A menu closed meanwhile has no submenu to show, nor one that was left for another.
    let wanted = {
        let (ctx, window, shelf) = (ctx.clone(), window.clone(), shelf.clone());
        move || is_menu(&ctx, &window) && last(&shelf) == from.as_ref().and_then(|from| from.upgrade())
    };
    ask_menu(ctx, &icon.clone(), opener.id, wanted, move |ctx, entries| {
        let (Some(window), Some(shelf)) = (window.upgrade(), shelf.upgrade()) else { return };
        let entries = entries_of(ctx, &window, &shelf, &icon, entries);
        menu::submenu(ctx, &window, &shelf, &title, entries);
    });
}

fn choose(ctx: &Rc<Ctx>, window: &glib::WeakRef<gtk::Window>, icon: &TrayIcon, entry: i32) {
    let (ctx, window) = (ctx.clone(), window.clone());
    let chosen = TrayChosen { id: icon.id.clone(), entry };
    ctx.link.clone().call_within(method::TRAY_CHOOSE, json!(chosen), WITHIN, move |told: Result<Value, Failure>| match told {
        Err(Failure::Lost(_)) => ctx.lost(),
        // Another menu was opened meanwhile.
        _ if !is_menu(&ctx, &window) => {}
        Ok(_) => ctx.close_menu(),
        Err(failure) => silent(&ctx, failure),
    });
}

#[cfg(test)]
#[path = "tray_tests.rs"]
mod tests;
