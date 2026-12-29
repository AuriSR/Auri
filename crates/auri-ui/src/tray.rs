//! The icons in the system tray, and the open windows: the two lists of
//! SysTray List, NVDA's add-on. One of them is open at a time, so that the
//! second press of the key puts the windows in the place of the icons.
//!
//! An icon is clicked with a button of the window, or from the list: Enter is
//! the left click, the Applications key the right one. Its menu, where the
//! tray is to show it, is a menu of Auri's own (`menu.rs`).

use crate::menu::Entry;
use crate::speech_viewer_place::xid;
use crate::{dialogs, menu, Ctx, Failure};
use auri_i18n::Ui;
use auri_protocol::{
    method, OpenWindow, OpenWindows, TrayAct, TrayChosen, TrayDescription, TrayIcon, TrayMenu, TrayMenuAsked, TrayMenuClosed, TrayMenuEntry,
    TrayPress, TrayPressed, WindowId,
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

/// The key was pressed again: a list that is still on its way is not shown.
pub fn asked_again() {
    next_turn();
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
    let own = OPEN.with_borrow(|open| open.as_ref().and_then(|open| xid(open.window())));
    ask(ctx, method::WINDOWS_DESCRIBE, move |ctx, open: OpenWindows| match open.windows {
        Some(mut windows) => {
            windows.retain(|window| Some(window.id) != own);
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
        let menu_before = ctx.menu.borrow().as_ref().map(|menu| menu.downgrade());
        self.ctx.link.call_within(method::TRAY_PRESS, json!(act), WITHIN, move |pressed: Result<TrayPressed, Failure>| match pressed {
            Err(Failure::Lost(_)) => ctx.lost(),
            _ if TURN.get() != mine => left(&win),
            // The window goes when the menu is there: the application behind it must not get the focus in between.
            Ok(TrayPressed { menu: true }) => open_menu(&ctx, icon, win, menu_before),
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
/// use when it is not `wanted` as it comes: the user has left what it was asked from.
fn ask_menu(
    ctx: &Rc<Ctx>,
    icon: &TrayIcon,
    under: i32,
    wanted: impl FnOnce() -> bool + 'static,
    then: impl FnOnce(&Rc<Ctx>, Vec<TrayMenuEntry>) + 'static,
) {
    let (ctx, id) = (ctx.clone(), icon.id.clone());
    let asked = TrayMenuAsked { id: id.clone(), under };
    ctx.link.clone().call_within(method::TRAY_MENU, json!(asked), WITHIN, move |menu: Result<TrayMenu, Failure>| match (menu, wanted()) {
        (Err(Failure::Lost(_)), _) => ctx.lost(),
        (Ok(menu), true) if !menu.entries.is_empty() => then(&ctx, menu.entries),
        (menu, wanted) => {
            // Its program takes it for open.
            if menu.is_ok() {
                tell_closed(&ctx, id, vec![under]);
            }
            if wanted {
                silent(&ctx, menu.err().unwrap_or(Failure::Unavailable(String::new())));
            }
        }
    });
}

/// Tell the program of an icon that these menus of it are no longer shown. Nothing depends on what it answers.
fn tell_closed(ctx: &Ctx, id: String, menus: Vec<i32>) {
    if !menus.is_empty() {
        ctx.link.call_within(method::TRAY_MENU_CLOSED, json!(TrayMenuClosed { id, menus }), WITHIN, |_: Result<Value, Failure>| {});
    }
}

/// The menu of an icon, while it is open. What its entries do holds it, and it holds its window weakly.
struct IconMenu {
    ctx: Rc<Ctx>,
    icon: TrayIcon,
    window: glib::WeakRef<gtk::Window>,
    shelf: glib::WeakRef<gtk::Box>,
    /// The entries whose menus are open, the deepest last; 0 is the menu itself.
    levels: RefCell<Vec<i32>>,
    /// The entries whose menus were asked for and have not come. One that is asked for twice would come twice, and the
    /// second answer would close the menu of the first for the program.
    asked: RefCell<Vec<i32>>,
}

/// Open the menu of an icon that was pressed in the list `win`, when `menu_before` was the menu that was open.
fn open_menu(ctx: &Rc<Ctx>, icon: TrayIcon, win: std::rc::Weak<Win>, menu_before: Option<glib::WeakRef<gtk::Window>>) {
    let mine = TURN.get();
    let asker = ctx.clone();
    let wanted = move || {
        // There is one menu at a time, and the user opened another one since.
        let before = menu_before.and_then(|menu| menu.upgrade());
        let another = asker.menu.borrow().as_ref().is_some_and(|menu| Some(menu) != before.as_ref());
        let wanted = TURN.get() == mine && !another;
        if !wanted {
            left(&win);
        }
        wanted
    };
    ask_menu(ctx, &icon.clone(), 0, wanted, move |ctx, entries| {
        let (window, shelf) = menu::window(ctx, &icon.name);
        let menu = Rc::new(IconMenu {
            ctx: ctx.clone(),
            icon,
            window: window.downgrade(),
            shelf: shelf.downgrade(),
            levels: RefCell::default(),
            asked: RefCell::default(),
        });
        let entries = menu.entries(entries);
        menu.opened(&menu::show(ctx, window, &shelf, &menu.icon.name, entries), 0);
        close();
    });
}

impl IconMenu {
    /// Whether it is the menu that is open.
    fn is_open(&self) -> bool {
        self.window.upgrade().is_some_and(|window| self.ctx.menu.borrow().as_ref() == Some(&window))
    }

    /// The level of it that is shown, and the item in it that has the focus.
    fn place(&self) -> (Option<gtk::Widget>, Option<gtk::Widget>) {
        let level = self.shelf.upgrade().and_then(|shelf| shelf.last_child());
        (level, self.window.upgrade().and_then(|window| gtk::prelude::GtkWindowExt::focus(&window)))
    }

    /// `shown` is the menu under the entry `under`. Its program is told when it goes, and what was opened from it before
    /// that: with Escape, with a choice, or because another menu takes the place of this one.
    fn opened(self: &Rc<Self>, shown: &gtk::Box, under: i32) {
        let at = self.levels.borrow().len();
        self.levels.borrow_mut().push(under);
        let menu = self.clone();
        // A window that something still holds is unrealized as it is destroyed, but not yet let go.
        shown.connect_unrealize(move |_| {
            let mut levels = menu.levels.borrow_mut();
            let still_open = at.min(levels.len());
            let closed = levels.drain(still_open..).rev().collect();
            tell_closed(&menu.ctx, menu.icon.id.clone(), closed);
        });
    }

    /// Its entries as Auri's menus have them.
    fn entries(self: &Rc<Self>, entries: Vec<TrayMenuEntry>) -> Vec<Entry> {
        let entry = |entry: TrayMenuEntry| {
            let (menu, chosen) = (self.clone(), entry.clone());
            let act: Rc<dyn Fn()> = Rc::new(move || if chosen.submenu { menu.open_submenu(&chosen) } else { menu.choose(chosen.id) });
            Entry { text: entry.text, act: entry.enabled.then_some(act), checked: entry.checked, submenu: entry.submenu }
        };
        entries.into_iter().map(entry).collect()
    }

    fn open_submenu(self: &Rc<Self>, opener: &TrayMenuEntry) {
        let under = opener.id;
        if self.asked.borrow().contains(&under) {
            return;
        }
        self.asked.borrow_mut().push(under);
        let (asker, menu, title) = (self.clone(), self.clone(), opener.text.clone());
        // Weakly: a menu that is closed meanwhile is let go.
        let weak = |place: (Option<gtk::Widget>, Option<gtk::Widget>)| (place.0.map(|w| w.downgrade()), place.1.map(|w| w.downgrade()));
        let from = weak(self.place());
        // The user may have closed the menu since, or gone to another item of it.
        let wanted = move || {
            asker.asked.borrow_mut().retain(|asked| *asked != under);
            asker.is_open() && weak(asker.place()) == from
        };
        ask_menu(&self.ctx, &self.icon, under, wanted, move |ctx, entries| {
            let (Some(window), Some(shelf)) = (menu.window.upgrade(), menu.shelf.upgrade()) else { return };
            let entries = menu.entries(entries);
            menu.opened(&menu::submenu(ctx, &window, &shelf, &title, entries), under);
        });
    }

    fn choose(self: &Rc<Self>, entry: i32) {
        let menu = self.clone();
        let chosen = TrayChosen { id: self.icon.id.clone(), entry };
        self.ctx.link.call_within(method::TRAY_CHOOSE, json!(chosen), WITHIN, move |told: Result<Value, Failure>| match told {
            Err(Failure::Lost(_)) => menu.ctx.lost(),
            // Another menu was opened meanwhile.
            _ if !menu.is_open() => {}
            Ok(_) => menu.ctx.close_menu(),
            Err(failure) => silent(&menu.ctx, failure),
        });
    }
}

#[cfg(test)]
#[path = "tray_tests.rs"]
mod tests;
