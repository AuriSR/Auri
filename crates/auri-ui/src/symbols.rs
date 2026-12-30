//! The window of symbol pronunciation, as NVDA's "Punctuation/symbol
//! pronunciation" dialog: the symbols of the language of Auri's speech in
//! a list that a filter narrows; under it the replacement, the level and
//! whether the symbol itself is sent to the synthesizer, of the symbol
//! chosen; Add and Remove (only a symbol the user added can be removed);
//! OK and Cancel.
//!
//! What is changed is kept in the window until OK; then Auri is given the
//! symbols changed and those taken away.

use crate::link::Failure;
use crate::Ctx;
use auri_i18n::Ui;
use auri_protocol::{SymbolInfo, SymbolsDescription, SymbolsSetResult};
use gtk::glib;
use gtk::prelude::*;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The levels and the choices of preserving, in the order of NVDA's lists.
const LEVELS: [&str; 5] = ["none", "some", "most", "all", "char"];
const PRESERVES: [&str; 3] = ["never", "always", "norep"];

/// How long the filter waits for more typing before it narrows the list.
const FILTER_AFTER: std::time::Duration = std::time::Duration::from_millis(300);

/// The window of symbols. The interface holds it while it is open; its handlers hold it weakly.
pub(crate) struct Win {
    ctx: Rc<Ctx>,
    window: gtk::Window,
    locale: RefCell<String>,
    filter: gtk::Entry,
    list: gtk::ListBox,
    replacement: gtk::Entry,
    level: gtk::DropDown,
    preserve: gtk::DropDown,
    remove: gtk::Button,
    /// Every symbol, as it is now in the window, and as it was when it opened.
    symbols: RefCell<Vec<SymbolInfo>>,
    opened_with: RefCell<Vec<SymbolInfo>>,
    /// The user's symbols taken away.
    removed: RefCell<Vec<String>>,
    /// The symbols the list shows, by where they are in `symbols`.
    shown: RefCell<Vec<usize>>,
    /// The symbol the fields are of.
    editing: Cell<Option<usize>>,
    /// The fields are being filled: what they say is not a change.
    filling: Cell<bool>,
    /// The wait for more typing in the filter.
    filtering: RefCell<Option<glib::SourceId>>,
}

pub fn open(ctx: &Rc<Ctx>) {
    if let Some(win) = ctx.symbols.borrow().as_ref() {
        // Asked for again while Auri is still describing the symbols: one window comes, when it is filled.
        if win.window.is_visible() {
            crate::front::bring(&win.window);
            ctx.close_menu();
        }
        return;
    }
    let win = make(ctx);
    *ctx.symbols.borrow_mut() = Some(win.clone());
    win.load(0, Vec::new());
}

fn labelled(widget: &impl IsA<gtk::Accessible>, label: &gtk::Label, text: &str) {
    widget.update_property(&[gtk::accessible::Property::Label(text)]);
    widget.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
}

fn line(text: &str, widget: &(impl IsA<gtk::Widget> + IsA<gtk::Accessible>)) -> gtk::Box {
    let row = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).build();
    let label = gtk::Label::builder().label(text.trim_end_matches(':')).xalign(0.0).width_chars(18).build();
    labelled(widget, &label, text.trim_end_matches(':'));
    row.append(&label);
    row.append(widget);
    row
}

fn button(text: &str, row: &gtk::Box) -> gtk::Button {
    let b = gtk::Button::builder().label(text).build();
    b.update_property(&[gtk::accessible::Property::Label(text)]);
    row.append(&b);
    b
}

fn make(ctx: &Rc<Ctx>) -> Rc<Win> {
    let window = gtk::Window::builder().application(&ctx.app).default_width(640).default_height(560).build();
    let all = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    let filter = gtk::Entry::builder().hexpand(true).build();
    all.append(&line(&ctx.text(Ui::FilterBy), &filter));
    let heading = ctx.text(Ui::Symbols);
    let label = gtk::Label::builder().label(heading.as_str()).xalign(0.0).build();
    all.append(&label);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).build();
    labelled(&list, &label, &heading);
    all.append(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&list).build());
    // NVDA's group "Change selected symbol".
    let group_name = ctx.text(Ui::ChangeSelectedSymbol);
    let group = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).accessible_role(gtk::AccessibleRole::Group).build();
    group.update_property(&[gtk::accessible::Property::Label(group_name.as_str())]);
    group.append(&gtk::Label::builder().label(group_name.as_str()).xalign(0.0).build());
    let replacement = gtk::Entry::builder().hexpand(true).activates_default(true).build();
    group.append(&line(&ctx.text(Ui::Replacement), &replacement));
    let level_labels: Vec<String> = LEVELS.iter().map(|l| ctx.text(Ui::SymbolLevelName { level: l })).collect();
    let level = crate::drop_down::drop_down(&level_labels.iter().map(String::as_str).collect::<Vec<_>>());
    group.append(&line(&ctx.text(Ui::Level), &level));
    let preserve_labels: Vec<String> = PRESERVES.iter().map(|p| ctx.text(Ui::PreserveName { preserve: p })).collect();
    let preserve = crate::drop_down::drop_down(&preserve_labels.iter().map(String::as_str).collect::<Vec<_>>());
    group.append(&line(&ctx.text(Ui::SendActualSymbol), &preserve));
    all.append(&group);
    let buttons = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).halign(gtk::Align::Start).build();
    let (add, remove) = (button(&ctx.text(Ui::Add), &buttons), button(&ctx.text(Ui::Remove), &buttons));
    all.append(&buttons);
    let closing = crate::dialogs::closing_row();
    let (ok, cancel) = (button(&ctx.text(Ui::Ok), &closing), button(&ctx.text(Ui::Cancel), &closing));
    all.append(&closing);
    window.set_child(Some(&all));
    window.set_default_widget(Some(&ok));
    let win = Rc::new(Win {
        ctx: ctx.clone(),
        window: window.clone(),
        locale: RefCell::new(String::new()),
        filter: filter.clone(),
        list: list.clone(),
        replacement: replacement.clone(),
        level: level.clone(),
        preserve: preserve.clone(),
        remove: remove.clone(),
        symbols: RefCell::new(Vec::new()),
        opened_with: RefCell::new(Vec::new()),
        removed: RefCell::new(Vec::new()),
        shown: RefCell::new(Vec::new()),
        editing: Cell::new(None),
        filling: Cell::new(false),
        filtering: RefCell::new(None),
    });
    // The handlers hold the window weakly: one that is closed is let go.
    let on = |act: fn(&Rc<Win>)| {
        let weak = Rc::downgrade(&win);
        move || {
            if let Some(win) = weak.upgrade() {
                act(&win);
            }
        }
    };
    let filtered = on(Win::filter_soon);
    filter.connect_changed(move |_| filtered());
    crate::dialogs::tab_past_rows(&list, filter.upcast_ref(), replacement.upcast_ref(), Some(filter.upcast_ref()));
    {
        let weak = Rc::downgrade(&win);
        list.connect_row_selected(move |_, row| {
            if let Some(win) = weak.upgrade() {
                win.chose(row.and_then(|r| usize::try_from(r.index()).ok()));
            }
        });
    }
    let edited = on(|win| win.edited());
    replacement.connect_changed(move |_| edited());
    let edited = on(|win| win.edited());
    level.connect_selected_notify(move |_| edited());
    let edited = on(|win| win.edited());
    preserve.connect_selected_notify(move |_| edited());
    let added = on(|win| win.add());
    add.connect_clicked(move |_| added());
    let removed = on(|win| win.remove_chosen());
    remove.connect_clicked(move |_| removed());
    let kept = on(|win| win.keep());
    ok.connect_clicked(move |_| kept());
    let cancelled = on(|win| win.close());
    cancel.connect_clicked(move |_| cancelled());
    {
        let ctx = Rc::downgrade(ctx);
        window.connect_close_request(move |_| {
            if let Some(ctx) = ctx.upgrade() {
                ctx.symbols.borrow_mut().take();
            }
            glib::Propagation::Proceed
        });
    }
    // Escape is Cancel (a list a drop-down opened has its own, first); Enter is OK but on a button.
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Bubble);
    let cancelled = on(|win| win.close());
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            cancelled();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.add_controller(keys);
    let enter = gtk::EventControllerKey::new();
    enter.set_propagation_phase(gtk::PropagationPhase::Capture);
    let (kept, weak_window) = (on(|win| win.keep()), window.downgrade());
    enter.connect_key_pressed(move |_, key, _, state| {
        if weak_window.upgrade().is_some_and(|w| crate::dialogs::enter_is_ok(&w, key, state)) {
            kept();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.add_controller(enter);
    win
}

/// A symbol as its row says it: NVDA's columns, symbol, replacement, level and preserve.
fn row_text(ctx: &Ctx, s: &SymbolInfo) -> String {
    let name = if s.display_name.is_empty() { &s.identifier } else { &s.display_name };
    // A symbol that is white space (a tab, a line feed) shows nothing: its replacement says it.
    let shown = (!name.trim().is_empty()).then(|| name.clone());
    shown
        .into_iter()
        .chain([s.replacement.clone(), ctx.text(Ui::SymbolLevelName { level: &s.level }), ctx.text(Ui::PreserveName { preserve: &s.preserve })])
        .collect::<Vec<_>>()
        .join(", ")
}

impl Win {
    /// Close the window without keeping anything.
    fn close(&self) {
        let ours = self.ctx.symbols.borrow().as_ref().is_some_and(|w| w.window == self.window);
        if ours {
            self.ctx.symbols.borrow_mut().take();
        }
        self.window.destroy();
    }

    /// Fetch the symbols piece by piece; then show the window.
    fn load(self: &Rc<Self>, offset: usize, mut so_far: Vec<SymbolInfo>) {
        let win = self.clone();
        self.ctx.link.call("symbols.describe", json!({ "offset": offset }), move |piece: Result<SymbolsDescription, Failure>| match piece {
            Err(failure) => {
                win.close();
                win.ctx.failed(None, failure);
            }
            Ok(piece) => {
                so_far.extend(piece.symbols);
                if let Some(next) = piece.next.filter(|n| *n > offset) {
                    return win.load(next, so_far);
                }
                let title = win.ctx.text(Ui::SymbolsTitle { language: &auri_i18n::language_name(win.ctx.language.get(), &piece.locale) });
                win.window.set_title(Some(&title));
                *win.locale.borrow_mut() = piece.locale;
                *win.opened_with.borrow_mut() = so_far.clone();
                *win.symbols.borrow_mut() = so_far;
                win.window.present();
                // As NVDA's: the list has the focus, on its first symbol.
                win.rebuild(Some(0));
                crate::shown(&win.window);
                win.ctx.close_menu();
            }
        });
    }

    /// The filter changed: the list is narrowed once the typing pauses.
    /// Narrowed at every letter, some thousands of rows would be taken
    /// out and made again for each, and reported to Auri one by one.
    fn filter_soon(self: &Rc<Self>) {
        if let Some(waiting) = self.filtering.borrow_mut().take() {
            waiting.remove();
        }
        let weak = Rc::downgrade(self);
        let waiting = glib::timeout_add_local_once(FILTER_AFTER, move || {
            let Some(win) = weak.upgrade() else { return };
            win.filtering.borrow_mut().take();
            win.rebuild(None);
        });
        *self.filtering.borrow_mut() = Some(waiting);
    }

    /// The list anew, as the filter has it; `at`: the symbol to choose, by where it is in `symbols`.
    fn rebuild(&self, at: Option<usize>) {
        let wanted = self.filter.text().to_lowercase();
        let symbols = self.symbols.borrow();
        let shown: Vec<usize> = (0..symbols.len())
            .filter(|i| {
                let s = &symbols[*i];
                let name = if s.display_name.is_empty() { &s.identifier } else { &s.display_name };
                wanted.is_empty() || name.to_lowercase().contains(&wanted) || s.replacement.to_lowercase().contains(&wanted)
            })
            .collect();
        let chosen = at.or_else(|| self.editing.get()).and_then(|i| shown.iter().position(|s| *s == i)).unwrap_or(0);
        self.editing.set(None);
        while let Some(row) = self.list.row_at_index(0) {
            self.list.remove(&row);
        }
        for i in &shown {
            let text = row_text(&self.ctx, &symbols[*i]);
            let row = gtk::ListBoxRow::new();
            row.set_child(Some(&gtk::Label::builder().label(text.as_str()).xalign(0.0).build()));
            row.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
            self.list.append(&row);
        }
        drop(symbols);
        *self.shown.borrow_mut() = shown;
        let row = self.list.row_at_index(chosen as i32);
        let filtering = self.filter.has_focus();
        self.list.select_row(row.as_ref());
        if row.is_none() {
            self.chose(None);
        }
        if let (Some(row), false) = (row, filtering) {
            row.grab_focus();
        }
    }

    /// A row of the list was chosen: the fields are of its symbol.
    fn chose(&self, row: Option<usize>) {
        let index = row.and_then(|r| self.shown.borrow().get(r).copied());
        self.editing.set(index);
        let symbol = index.and_then(|i| self.symbols.borrow().get(i).cloned());
        for widget in [self.replacement.upcast_ref::<gtk::Widget>(), self.level.upcast_ref(), self.preserve.upcast_ref()] {
            widget.set_sensitive(symbol.is_some());
        }
        self.remove.set_sensitive(symbol.as_ref().is_some_and(|s| !s.builtin));
        let Some(s) = symbol else { return };
        self.filling.set(true);
        self.replacement.set_text(&s.replacement);
        self.level.set_selected(LEVELS.iter().position(|l| *l == s.level).unwrap_or(1) as u32);
        self.preserve.set_selected(PRESERVES.iter().position(|p| *p == s.preserve).unwrap_or(0) as u32);
        self.filling.set(false);
    }

    /// A field was changed: the symbol is, and its row says so.
    fn edited(&self) {
        if self.filling.get() {
            return;
        }
        let Some(i) = self.editing.get() else { return };
        let text = {
            let mut symbols = self.symbols.borrow_mut();
            let Some(s) = symbols.get_mut(i) else { return };
            s.replacement = self.replacement.text().to_string();
            s.level = LEVELS.get(self.level.selected() as usize).unwrap_or(&"some").to_string();
            s.preserve = PRESERVES.get(self.preserve.selected() as usize).unwrap_or(&"never").to_string();
            row_text(&self.ctx, s)
        };
        if let Some(row) = self.list.selected_row() {
            if let Some(label) = row.child().and_downcast::<gtk::Label>() {
                label.set_label(&text);
            }
            row.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
        }
    }

    /// NVDA's Add: the symbol asked for, at the end of the list, with no
    /// replacement yet, at the level "all", never sent itself.
    fn add(self: &Rc<Self>) {
        let win = self.clone();
        ask_symbol(&self.ctx, &self.window, move |identifier| {
            win.filter.set_text("");
            let present = win.symbols.borrow().iter().position(|s| s.identifier == identifier);
            if let Some(i) = present {
                let text = win.ctx.text(Ui::SymbolPresent { symbol: &identifier });
                let back = win.clone();
                crate::dialogs::tell(&win.ctx.app, Some(&win.window), &win.ctx.text(Ui::Error), &text, &win.ctx.text(Ui::Ok), move || {
                    back.rebuild(Some(i))
                });
                return;
            }
            win.removed.borrow_mut().retain(|r| *r != identifier);
            win.symbols.borrow_mut().push(SymbolInfo {
                identifier: identifier.clone(),
                display_name: identifier,
                replacement: String::new(),
                level: "all".into(),
                preserve: "never".into(),
                builtin: false,
            });
            let last = win.symbols.borrow().len() - 1;
            win.rebuild(Some(last));
        });
    }

    fn remove_chosen(&self) {
        let Some(i) = self.editing.get() else { return };
        if self.symbols.borrow().get(i).is_none_or(|s| s.builtin) {
            return;
        }
        // The row after it in the list as it is filtered, else the one before (by where they will be).
        let next = {
            let shown = self.shown.borrow();
            let row = shown.iter().position(|s| *s == i);
            row.and_then(|r| shown.get(r + 1).map(|after| after - 1).or_else(|| r.checked_sub(1).map(|before| shown[before])))
        };
        let gone = self.symbols.borrow_mut().remove(i);
        if self.opened_with.borrow().iter().any(|s| s.identifier == gone.identifier) {
            self.removed.borrow_mut().push(gone.identifier);
        }
        self.editing.set(None);
        self.rebuild(next);
        if self.shown.borrow().is_empty() {
            self.list.grab_focus();
        }
    }

    /// OK: Auri is given what changed; a symbol without a replacement is left as it was (NVDA's onOk).
    fn keep(self: &Rc<Self>) {
        let opened = self.opened_with.borrow();
        let changed: Vec<SymbolInfo> = self.symbols.borrow().iter().filter(|s| !s.replacement.is_empty() && !opened.contains(s)).cloned().collect();
        drop(opened);
        let removed = self.removed.borrow().clone();
        if changed.is_empty() && removed.is_empty() {
            return self.close();
        }
        let wanted = json!({ "locale": self.locale.borrow().clone(), "changed": changed, "removed": removed });
        let win = self.clone();
        self.ctx.link.call("symbols.set", wanted, move |done: Result<SymbolsSetResult, Failure>| match done {
            Ok(done) if done.applied => win.close(),
            Ok(done) => {
                let text = done.problems.join("\n");
                crate::dialogs::tell(&win.ctx.app, Some(&win.window), &win.ctx.text(Ui::Error), &text, &win.ctx.text(Ui::Ok), || {});
            }
            Err(failure) => win.ctx.failed(Some(&win.window), failure),
        });
    }
}

/// NVDA's "Add Symbol" dialog: the symbol, given to `then` when it is not empty.
fn ask_symbol(ctx: &Rc<Ctx>, parent: &gtk::Window, then: impl Fn(String) + 'static) {
    let title = ctx.text(Ui::AddSymbol);
    let window = gtk::Window::builder().application(&ctx.app).title(title.as_str()).modal(true).transient_for(parent).resizable(false).build();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    let field = gtk::Entry::builder().hexpand(true).activates_default(true).build();
    content.append(&line(&ctx.text(Ui::SymbolField), &field));
    let closing = crate::dialogs::closing_row();
    let (ok, cancel) = (button(&ctx.text(Ui::Ok), &closing), button(&ctx.text(Ui::Cancel), &closing));
    content.append(&closing);
    window.set_child(Some(&content));
    window.set_default_widget(Some(&ok));
    {
        let (window, field) = (window.downgrade(), field.clone());
        ok.connect_clicked(move |_| {
            let Some(window) = window.upgrade() else { return };
            let identifier = field.text().to_string();
            window.destroy();
            if !identifier.is_empty() {
                then(identifier);
            }
        });
    }
    crate::dialogs::destroys(&cancel, &window);
    let keys = gtk::EventControllerKey::new();
    {
        let window = window.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| match (key, window.upgrade()) {
            (gtk::gdk::Key::Escape, Some(window)) => {
                window.destroy();
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        });
    }
    window.add_controller(keys);
    window.present();
    field.grab_focus();
    crate::shown(&window);
}

#[cfg(test)]
#[path = "symbols_tests.rs"]
mod tests;
