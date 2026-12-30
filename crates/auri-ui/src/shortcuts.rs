//! The window of input gestures, as NVDA's: every command of Auri with
//! its keyboard shortcuts, and adding, changing, removing and resetting them.
//!
//! As in NVDA, one tree holds it all: the categories, in each the commands
//! by what they do, under each command its shortcuts (see `shortcuts_tree`).
//! Above it the filter, below it Add, Change, Remove, Reset to factory
//! defaults, OK and Cancel. What the user changes is kept in the window
//! until OK: Auri is asked what each change would do, and told to keep the
//! changes at the end.

#[path = "shortcuts_edit.rs"]
mod edit;
#[path = "shortcuts_tree.rs"]
mod tree;

use crate::link::Failure;
use crate::Ctx;
use auri_i18n::Ui;
use auri_protocol::{BindingInfo, KeymapChange, KeymapCommand, KeymapDescription, KeymapPreviewResult, Labelled};
use gtk::prelude::*;
use gtk::{gdk, glib};
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
pub(crate) use tree::Node;

/// The window of input gestures. The interface holds it while it is open; its handlers hold it weakly.
pub(crate) struct Win {
    pub ctx: Rc<Ctx>,
    pub window: gtk::Window,
    filter: gtk::Entry,
    add: gtk::Button,
    change: gtk::Button,
    remove: gtk::Button,
    /// The tree: a list of rows that says it is one.
    pub tree: gtk::ListBox,
    pub commands: RefCell<Vec<KeymapCommand>>,
    categories: RefCell<Vec<Labelled>>,
    /// The keyboard layout in use.
    pub layout: RefCell<String>,
    /// The user's changes, with those made in this window.
    pub entries: RefCell<Vec<KeymapChange>>,
    /// The user's changes as they were when the window was opened.
    pub opened_with: RefCell<Vec<KeymapChange>>,
    /// Every shortcut that is in force with them.
    pub bindings: RefCell<Vec<BindingInfo>>,
    /// The items of the tree as they are shown, in order, and their rows.
    nodes: RefCell<Vec<Node>>,
    rows: RefCell<Vec<(Node, gtk::ListBoxRow)>>,
    open_categories: RefCell<HashSet<String>>,
    open_commands: RefCell<HashSet<String>>,
    /// The command a shortcut is being entered for.
    pending: RefCell<Option<String>>,
}

/// Close the window without keeping anything.
pub fn close(ctx: &Rc<Ctx>) {
    let open = ctx.shortcuts.borrow_mut().take();
    if let Some(win) = open {
        win.window.destroy();
    }
}

pub fn open(ctx: &Rc<Ctx>) {
    if let Some(win) = ctx.shortcuts.borrow().as_ref() {
        crate::front::bring(&win.window);
        ctx.close_menu();
        return;
    }
    let win = make(ctx);
    *ctx.shortcuts.borrow_mut() = Some(win.clone());
    win.load(0, Vec::new());
}

/// Make the window, empty: it is filled with what Auri says, then shown.
fn make(ctx: &Rc<Ctx>) -> Rc<Win> {
    let title = ctx.text(Ui::ShortcutsTitle);
    let window = gtk::Window::builder().application(&ctx.app).title(title.as_str()).default_width(720).default_height(600).build();
    let all = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).margin_top(12).margin_bottom(12).margin_start(12).margin_end(12).build();
    let filter = gtk::Entry::new();
    {
        let line = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).build();
        let text = ctx.text(Ui::FilterBy);
        let label = gtk::Label::builder().label(text.trim_end_matches(':')).xalign(0.0).build();
        filter.set_hexpand(true);
        filter.update_property(&[gtk::accessible::Property::Label(text.trim_end_matches(':'))]);
        filter.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
        line.append(&label);
        line.append(&filter);
        all.append(&line);
    }
    let tree = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).accessible_role(gtk::AccessibleRole::Tree).build();
    all.append(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&tree).build());
    let buttons = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).halign(gtk::Align::Start).build();
    let button = |text: String, row: &gtk::Box| {
        let b = gtk::Button::builder().label(text.as_str()).build();
        b.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
        row.append(&b);
        b
    };
    let (add, change, remove, reset) = (
        button(ctx.text(Ui::Add), &buttons),
        button(ctx.text(Ui::Change), &buttons),
        button(ctx.text(Ui::Remove), &buttons),
        button(ctx.text(Ui::ResetToFactoryDefaults), &buttons),
    );
    all.append(&buttons);
    let closing = crate::dialogs::closing_row();
    let (ok, cancel) = (button(ctx.text(Ui::Ok), &closing), button(ctx.text(Ui::Cancel), &closing));
    all.append(&closing);
    window.set_child(Some(&all));

    let win = Rc::new(Win {
        ctx: ctx.clone(),
        window: window.clone(),
        filter: filter.clone(),
        add: add.clone(),
        change: change.clone(),
        remove: remove.clone(),
        tree: tree.clone(),
        commands: RefCell::new(Vec::new()),
        categories: RefCell::new(Vec::new()),
        layout: RefCell::new(String::new()),
        entries: RefCell::new(Vec::new()),
        opened_with: RefCell::new(Vec::new()),
        bindings: RefCell::new(Vec::new()),
        nodes: RefCell::new(Vec::new()),
        rows: RefCell::new(Vec::new()),
        open_categories: RefCell::new(HashSet::new()),
        open_commands: RefCell::new(HashSet::new()),
        pending: RefCell::new(None),
    });
    // The handlers hold the window weakly: the interface holds it while it is open, and one that is closed is let go.
    let on = |act: fn(&Rc<Win>)| {
        let weak = Rc::downgrade(&win);
        move || {
            if let Some(win) = weak.upgrade() {
                act(&win);
            }
        }
    };
    let filtered = on(|win| {
        let kept = win.chosen();
        win.rebuild(kept, false);
    });
    filter.connect_changed(move |_| filtered());
    let chosen = on(|win| win.refresh_buttons());
    tree.connect_row_selected(move |_, _| chosen());
    let added = on(|win| edit::add(win, None));
    add.connect_clicked(move |_| added());
    let changed = on(|win| {
        if let Some(old) = win.chosen_gesture() {
            edit::add(win, Some(old));
        }
    });
    change.connect_clicked(move |_| changed());
    let removed = on(edit::remove);
    remove.connect_clicked(move |_| removed());
    let reset_all = on(edit::reset);
    reset.connect_clicked(move |_| reset_all());
    let kept = on(edit::keep);
    ok.connect_clicked(move |_| kept());
    {
        let ctx = Rc::downgrade(ctx);
        cancel.connect_clicked(move |_| {
            if let Some(ctx) = ctx.upgrade() {
                close(&ctx);
            }
        });
    }
    {
        let ctx = Rc::downgrade(ctx);
        window.connect_close_request(move |_| {
            if let Some(ctx) = ctx.upgrade() {
                ctx.shortcuts.borrow_mut().take();
            }
            glib::Propagation::Proceed
        });
    }
    crate::dialogs::keys_to(&window, &win, |win, key, state| win.key(key, state));
    win
}

impl Win {
    /// Fetch the commands, piece by piece, then the shortcuts; then show the window.
    fn load(self: &Rc<Self>, offset: usize, mut so_far: Vec<KeymapCommand>) {
        let win = self.clone();
        self.ctx.link.call("keymap.describe", json!({ "offset": offset }), move |piece: Result<KeymapDescription, Failure>| match piece {
            Err(failure) => {
                close(&win.ctx);
                win.ctx.failed(None, failure);
            }
            Ok(piece) => {
                so_far.extend(piece.commands);
                if let Some(next) = piece.next.filter(|n| *n > offset) {
                    return win.load(next, so_far);
                }
                *win.layout.borrow_mut() = piece.layout;
                *win.categories.borrow_mut() = piece.categories;
                *win.commands.borrow_mut() = so_far;
                let for_shortcuts = win.clone();
                win.ctx.link.call("keymap.preview", serde_json::Value::Null, move |shown: Result<KeymapPreviewResult, Failure>| match shown {
                    Err(failure) => {
                        close(&for_shortcuts.ctx);
                        for_shortcuts.ctx.failed(None, failure);
                    }
                    Ok(shown) => for_shortcuts.fill(shown),
                });
            }
        });
    }

    fn fill(self: &Rc<Self>, shown: KeymapPreviewResult) {
        *self.opened_with.borrow_mut() = shown.entries.clone();
        *self.entries.borrow_mut() = shown.entries;
        *self.bindings.borrow_mut() = shown.bindings;
        self.rebuild(None, false);
        self.window.present();
        // As NVDA's: the tree has the focus, on its first category.
        if let Some(row) = self.tree.selected_row() {
            row.grab_focus();
        }
        crate::shown(&self.window);
        self.ctx.close_menu();
    }

    /// A shortcut as it is shown: its keys, and the keyboards it is for.
    pub fn display(&self, binding: &BindingInfo) -> String {
        let language = self.ctx.language.get();
        let gesture = auri_i18n::gesture_display(language, &binding.gesture);
        let source = match auri_i18n::display_source(&binding.gesture) {
            Some(display) => display.to_string(),
            None => auri_i18n::gesture_source(language, binding.layout.as_deref()),
        };
        self.ctx.text(Ui::GestureWithSource { gesture: &gesture, source: &source })
    }

    pub fn chosen_command(&self) -> Option<KeymapCommand> {
        let id = self.chosen()?.command()?.to_string();
        self.commands.borrow().iter().find(|c| c.id == id).cloned()
    }

    pub fn chosen_gesture(&self) -> Option<BindingInfo> {
        let Some(Node::Gesture { command, index }) = self.chosen() else { return None };
        self.bindings.borrow().iter().filter(|b| b.command == command).nth(index).cloned()
    }

    /// Take over what Auri says the changes come to, and show it.
    pub fn adopt(self: &Rc<Self>, result: KeymapPreviewResult) {
        *self.entries.borrow_mut() = result.entries;
        *self.bindings.borrow_mut() = result.bindings;
        let kept = self.chosen();
        self.rebuild(kept, false);
    }

    /// A shortcut is being entered for `command`: its row says so, and has the focus.
    pub fn begin_entering(&self, command: &str) {
        *self.pending.borrow_mut() = Some(command.to_string());
        self.focus_node(Node::Pending(command.to_string()));
    }

    pub fn end_entering(&self) {
        let Some(command) = self.pending.borrow_mut().take() else { return };
        self.rebuild(Some(Node::Command(command)), false);
    }

    /// Put the focus on the shortcut `gesture` of `command`, or on the command.
    pub fn focus_gesture(&self, command: &str, gesture: Option<&str>) {
        let index = gesture.and_then(|g| self.bindings.borrow().iter().filter(|b| b.command == command).position(|b| b.gesture == g));
        match index {
            Some(index) => self.focus_node(Node::Gesture { command: command.to_string(), index }),
            None => self.focus_node(Node::Command(command.to_string())),
        }
    }

    fn key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        if state.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK) {
            return glib::Propagation::Proceed;
        }
        let focus = gtk::prelude::GtkWindowExt::focus(&self.window);
        let in_popup = focus.as_ref().is_some_and(|w| w.ancestor(gtk::Popover::static_type()).is_some());
        let in_tree = focus.as_ref().is_some_and(|w| w.is_ancestor(&self.tree));
        let back = state.contains(gdk::ModifierType::SHIFT_MASK) || key == gdk::Key::ISO_Left_Tab;
        match key {
            // Tab leaves the tree for the first button that works, Shift+Tab for the filter.
            gdk::Key::Tab | gdk::Key::ISO_Left_Tab if in_tree => {
                if back {
                    self.filter.grab_focus();
                } else {
                    let first = [&self.add, &self.change, &self.remove].into_iter().find(|b| b.is_sensitive()).cloned();
                    match first {
                        Some(b) => b.grab_focus(),
                        None => self.remove.next_sibling().map(|w| w.grab_focus()).unwrap_or(false),
                    };
                }
                glib::Propagation::Stop
            }
            // From the filter, Tab goes into the tree, to the item that is chosen.
            gdk::Key::Tab if focus.as_ref().is_some_and(|w| w.is_ancestor(&self.filter)) && !back => match self.tree.selected_row() {
                Some(row) => {
                    row.grab_focus();
                    glib::Propagation::Stop
                }
                None => glib::Propagation::Proceed,
            },
            gdk::Key::Escape if !in_popup => {
                close(&self.ctx);
                glib::Propagation::Stop
            }
            gdk::Key::Return | gdk::Key::KP_Enter if !in_popup => {
                // On a button Enter presses the button; everywhere else it is OK.
                if focus.as_ref().is_some_and(crate::enter_presses) {
                    return glib::Propagation::Proceed;
                }
                edit::keep(self);
                glib::Propagation::Stop
            }
            gdk::Key::Delete | gdk::Key::KP_Delete if in_tree && matches!(self.chosen(), Some(Node::Gesture { .. })) => {
                edit::remove(self);
                glib::Propagation::Stop
            }
            _ if in_tree && !state.contains(gdk::ModifierType::SHIFT_MASK) => self.tree_key(key),
            _ => glib::Propagation::Proceed,
        }
    }
}
