//! The window of a speech dictionary, as NVDA's (`gui/speechDict.py`): its
//! entries in a list, Add, Edit, Remove, Remove all, OK and Cancel; and the
//! dialog of one entry, with its pattern, replacement, comment, whether
//! case counts, and its type. NVDA's default, voice and temporary
//! dictionaries, and Auri's application dictionary.
//!
//! What is changed is kept in the window until OK; then Auri is given the
//! whole dictionary.

use crate::link::Failure;
use crate::Ctx;
use auri_i18n::Ui;
use auri_protocol::{DictionaryDescription, DictionaryEntryInfo, DictionarySetResult};
use gtk::{gdk, glib};
use gtk::prelude::*;
use serde_json::json;
use std::cell::RefCell;
use std::rc::Rc;

/// Room the entries of one piece sent to Auri may take on a line of the protocol.
const PIECE: usize = auri_protocol::MAX_LINE / 2;

/// The kinds of entry in the order NVDA's dialog lists them.
const KINDS: [&str; 7] = ["anywhere", "word", "part-of-word", "start-of-word", "end-of-word", "regex", "unix"];

/// Which dictionary a window is of, by its name in the control protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Default,
    Voice,
    Temporary,
    Application,
}

impl Which {
    fn key(self) -> &'static str {
        match self {
            Which::Default => "default",
            Which::Voice => "voice",
            Which::Temporary => "temporary",
            Which::Application => "application",
        }
    }
}

/// The window of a dictionary. The interface holds it while it is open; its handlers hold it weakly.
pub(crate) struct Win {
    ctx: Rc<Ctx>,
    window: gtk::Window,
    which: Which,
    owner: Option<String>,
    list: gtk::ListBox,
    entries: RefCell<Vec<DictionaryEntryInfo>>,
}

/// Open the window of a dictionary; one of each, as NVDA has: the one
/// already open is brought to the front.
pub fn open(ctx: &Rc<Ctx>, which: Which) {
    if let Some(win) = ctx.dictionaries.borrow().iter().find(|w| w.which == which) {
        crate::front::bring(&win.window);
        ctx.close_menu();
        return;
    }
    // Asked for again while Auri is still describing it: one window comes.
    if ctx.dictionaries_asked.borrow().contains(&which) {
        return;
    }
    ctx.dictionaries_asked.borrow_mut().push(which);
    load(ctx.clone(), which, 0, None, Vec::new());
}

/// Fetch the entries, piece by piece (a dictionary may not fit one message); then show the window.
fn load(ctx: Rc<Ctx>, which: Which, offset: usize, owner: Option<String>, mut so_far: Vec<DictionaryEntryInfo>) {
    let asked = ctx.clone();
    let params = json!({ "which": which.key(), "offset": offset });
    let answered = move |ctx: &Rc<Ctx>| ctx.dictionaries_asked.borrow_mut().retain(|w| *w != which);
    ctx.link.call("dictionary.describe", params, move |described: Result<DictionaryDescription, Failure>| match described {
        Ok(d) => {
            so_far.extend(d.entries);
            // Whose it is: as the first piece said.
            let owner = owner.or(d.owner);
            match d.next.filter(|next| *next > offset) {
                Some(next) => load(asked, which, next, owner, so_far),
                None => {
                    answered(&asked);
                    show(&asked, which, DictionaryDescription { which: d.which, owner, entries: so_far, next: None });
                }
            }
        }
        Err(failure) => {
            answered(&asked);
            asked.failed(None, failure);
        }
    });
}

/// The window of a dictionary as Auri described it, shown.
fn show(ctx: &Rc<Ctx>, which: Which, d: DictionaryDescription) -> Rc<Win> {
    let win = make(ctx, which, d.owner.clone());
    *win.entries.borrow_mut() = d.entries;
    ctx.dictionaries.borrow_mut().push(win.clone());
    win.window.present();
    // As NVDA's: the list of entries has the focus.
    win.fill(0);
    crate::shown(&win.window);
    ctx.close_menu();
    win
}

fn button(text: &str, row: &gtk::Box) -> gtk::Button {
    let b = gtk::Button::builder().label(text).build();
    b.update_property(&[gtk::accessible::Property::Label(text)]);
    row.append(&b);
    b
}

/// What a handler of the window does with it, while it is there. The
/// handlers hold it weakly: a window that is closed is let go.
fn with(win: &Rc<Win>, act: impl Fn(&Rc<Win>) + 'static) -> impl Fn() + 'static {
    let weak = Rc::downgrade(win);
    move || {
        if let Some(win) = weak.upgrade() {
            act(&win);
        }
    }
}

fn make(ctx: &Rc<Ctx>, which: Which, owner: Option<String>) -> Rc<Win> {
    let name = owner.clone().unwrap_or_default();
    let title = ctx.text(match which {
        Which::Default => Ui::DefaultDictionaryTitle,
        Which::Voice => Ui::VoiceDictionaryTitle { voice: &name },
        Which::Temporary => Ui::TemporaryDictionaryTitle,
        Which::Application => Ui::ApplicationDictionaryTitle { application: &name },
    });
    let window = gtk::Window::builder().application(&ctx.app).title(title.as_str()).default_width(640).default_height(480).build();
    let all = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    let heading = ctx.text(Ui::DictionaryEntries);
    let label = gtk::Label::builder().label(heading.as_str()).xalign(0.0).build();
    all.append(&label);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).build();
    list.update_property(&[gtk::accessible::Property::Label(heading.as_str())]);
    list.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
    all.append(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&list).build());
    let buttons = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).halign(gtk::Align::Start).build();
    let (add, edit, remove, remove_all) = (
        button(&ctx.text(Ui::Add), &buttons),
        button(&ctx.text(Ui::Edit), &buttons),
        button(&ctx.text(Ui::Remove), &buttons),
        button(&ctx.text(Ui::RemoveAll), &buttons),
    );
    all.append(&buttons);
    let closing = crate::dialogs::closing_row();
    let (ok, cancel) = (button(&ctx.text(Ui::Ok), &closing), button(&ctx.text(Ui::Cancel), &closing));
    all.append(&closing);
    window.set_child(Some(&all));
    let win = Rc::new(Win { ctx: ctx.clone(), window: window.clone(), which, owner, list, entries: RefCell::new(Vec::new()) });
    let add_entry = with(&win, |win| {
        let title = win.ctx.text(Ui::AddDictionaryEntry);
        let then = Rc::downgrade(win);
        entry_dialog(&win.ctx, &win.window, &title, DictionaryEntryInfo { kind: "anywhere".into(), ..Default::default() }, move |e| {
            let Some(then) = then.upgrade() else { return };
            then.entries.borrow_mut().push(e);
            let last = then.entries.borrow().len() - 1;
            then.fill(last);
        });
    });
    add.connect_clicked(move |_| add_entry());
    let edit_entry = with(&win, |win| win.edit_chosen());
    edit.connect_clicked(move |_| edit_entry());
    // A row activated by the mouse is edited; Enter is OK, as in NVDA's dialog.
    let edit_entry = with(&win, |win| win.edit_chosen());
    win.list.connect_row_activated(move |_, _| edit_entry());
    let remove_entry = with(&win, |win| win.remove_chosen());
    remove.connect_clicked(move |_| remove_entry());
    // As in NVDA's list: Delete removes the entry.
    let list_keys = gtk::EventControllerKey::new();
    let remove_entry = with(&win, |win| win.remove_chosen());
    list_keys.connect_key_pressed(move |_, key, _, state| {
        let modified = state.intersects(gdk::ModifierType::SHIFT_MASK | gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK);
        if matches!(key, gdk::Key::Delete | gdk::Key::KP_Delete) && !modified {
            remove_entry();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    win.list.add_controller(list_keys);
    crate::dialogs::tab_past_rows(&win.list, cancel.upcast_ref(), add.upcast_ref(), None);
    let remove_all_entries = with(&win, |win| {
        let question = win.ctx.text(Ui::RemoveAllQuestion);
        let buttons = [win.ctx.text(Ui::Yes), win.ctx.text(Ui::No)];
        let then = Rc::downgrade(win);
        crate::dialogs::ask(&win.ctx.app, Some(&win.window), &win.ctx.text(Ui::RemoveAll), &question, &buttons, (1, 1), move |answer| {
            if let (0, Some(then)) = (answer, then.upgrade()) {
                then.entries.borrow_mut().clear();
                then.fill(0);
            }
        });
    });
    remove_all.connect_clicked(move |_| remove_all_entries());
    let keep = with(&win, |win| win.keep());
    ok.connect_clicked(move |_| keep());
    let cancelled = with(&win, |win| win.close());
    cancel.connect_clicked(move |_| cancelled());
    {
        let ctx = Rc::downgrade(ctx);
        window.connect_close_request(move |window| {
            if let Some(ctx) = ctx.upgrade() {
                ctx.dictionaries.borrow_mut().retain(|w| w.window != *window);
            }
            glib::Propagation::Proceed
        });
    }
    // Escape is Cancel; Enter is OK but on a button (NVDA's settings dialogs).
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let (cancelled, keep) = (with(&win, |win| win.close()), with(&win, |win| win.keep()));
    let weak_window = window.downgrade();
    keys.connect_key_pressed(move |_, key, _, state| {
        if key == gdk::Key::Escape {
            cancelled();
            return glib::Propagation::Stop;
        }
        if weak_window.upgrade().is_some_and(|w| crate::dialogs::enter_is_ok(&w, key, state)) {
            keep();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.add_controller(keys);
    win
}

/// An entry as its row says it: NVDA's columns, comment, pattern, replacement, case and type.
fn row_text(ctx: &Ctx, e: &DictionaryEntryInfo) -> String {
    let mut parts = Vec::new();
    if !e.comment.trim().is_empty() {
        parts.push(e.comment.clone());
    }
    parts.push(e.pattern.clone());
    parts.push(e.replacement.clone());
    parts.push(ctx.text(Ui::CaseColumn { on: e.case_sensitive }));
    parts.push(ctx.text(Ui::EntryKind { kind: &e.kind }));
    parts.join(", ")
}

impl Win {
    /// Close the window without keeping anything.
    fn close(&self) {
        self.ctx.dictionaries.borrow_mut().retain(|w| w.window != self.window);
        self.window.destroy();
    }

    /// The list anew, the row `at` chosen.
    fn fill(&self, at: usize) {
        while let Some(row) = self.list.row_at_index(0) {
            self.list.remove(&row);
        }
        for e in self.entries.borrow().iter() {
            let text = row_text(&self.ctx, e);
            let row = gtk::ListBoxRow::new();
            row.set_child(Some(&gtk::Label::builder().label(text.as_str()).xalign(0.0).build()));
            row.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
            self.list.append(&row);
        }
        let count = self.entries.borrow().len();
        match self.list.row_at_index(at.min(count.saturating_sub(1)) as i32) {
            Some(row) => {
                self.list.select_row(Some(&row));
                row.grab_focus();
            }
            None => {
                self.list.grab_focus();
            }
        }
    }

    fn chosen(&self) -> Option<usize> {
        self.list.selected_row().and_then(|r| usize::try_from(r.index()).ok())
    }

    fn remove_chosen(&self) {
        let Some(i) = self.chosen() else { return };
        self.entries.borrow_mut().remove(i);
        self.fill(i);
    }

    fn edit_chosen(self: &Rc<Self>) {
        let Some(i) = self.chosen() else { return };
        let Some(old) = self.entries.borrow().get(i).cloned() else { return };
        let title = self.ctx.text(Ui::EditDictionaryEntry);
        let then = Rc::downgrade(self);
        entry_dialog(&self.ctx, &self.window, &title, old, move |e| {
            let Some(then) = then.upgrade() else { return };
            if let Some(slot) = then.entries.borrow_mut().get_mut(i) {
                *slot = e;
            }
            then.fill(i);
        });
    }

    /// OK: Auri is given the dictionary; the window closes when it took it.
    fn keep(self: &Rc<Self>) {
        // In pieces that fit a message each; the last one changes the dictionary.
        let mut pieces: Vec<Vec<DictionaryEntryInfo>> = vec![Vec::new()];
        let mut used = 0;
        for e in self.entries.borrow().iter() {
            let size = serde_json::to_string(e).map_or(0, |t| t.len()) + 1;
            if used + size > PIECE && pieces.last().is_some_and(|p| !p.is_empty()) {
                pieces.push(Vec::new());
                used = 0;
            }
            used += size;
            if let Some(piece) = pieces.last_mut() {
                piece.push(e.clone());
            }
        }
        pieces.reverse();
        self.send(pieces, 0);
    }

    /// Send the next of the pieces (the last of the vector first), `offset` entries having gone before it.
    fn send(self: &Rc<Self>, mut pieces: Vec<Vec<DictionaryEntryInfo>>, offset: usize) {
        let piece = pieces.pop().unwrap_or_default();
        let (count, done) = (piece.len(), pieces.is_empty());
        let wanted = json!({ "which": self.which.key(), "owner": self.owner.clone(), "entries": piece, "offset": offset, "done": done });
        let win = self.clone();
        self.ctx.link.call("dictionary.set", wanted, move |answer: Result<DictionarySetResult, Failure>| match answer {
            Ok(answer) if !done && answer.problems.is_empty() => win.send(pieces, offset + count),
            Ok(answer) if answer.applied => win.close(),
            Ok(answer) => {
                let text = answer.problems.join("\n");
                crate::dialogs::tell(&win.ctx.app, Some(&win.window), &win.ctx.text(Ui::Error), &text, &win.ctx.text(Ui::Ok), || {});
            }
            Err(failure) => win.ctx.failed(Some(&win.window), failure),
        });
    }
}

/// A labelled field of a dialog.
fn field(content: &gtk::Box, label: &str, value: &str) -> gtk::Entry {
    let line = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).build();
    let text = gtk::Label::builder().label(label).xalign(0.0).width_chars(16).build();
    let entry = gtk::Entry::builder().text(value).hexpand(true).activates_default(true).build();
    entry.update_property(&[gtk::accessible::Property::Label(label)]);
    entry.update_relation(&[gtk::accessible::Relation::LabelledBy(&[text.upcast_ref()])]);
    line.append(&text);
    line.append(&entry);
    content.append(&line);
    entry
}

/// NVDA's dialog of one entry: OK gives the entry to `then` once its
/// pattern is one; a pattern that is none says why, and the dialog stays.
fn entry_dialog(ctx: &Rc<Ctx>, parent: &gtk::Window, title: &str, e: DictionaryEntryInfo, then: impl Fn(DictionaryEntryInfo) + 'static) {
    let window = gtk::Window::builder().application(&ctx.app).title(title).modal(true).transient_for(parent).resizable(false).build();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    let pattern = field(&content, &ctx.text(Ui::Pattern), &e.pattern);
    let replacement = field(&content, &ctx.text(Ui::Replacement), &e.replacement);
    let comment = field(&content, &ctx.text(Ui::Comment), &e.comment);
    let case_label = ctx.text(Ui::DictionaryCaseSensitive);
    let case = gtk::CheckButton::builder().label(case_label.as_str()).active(e.case_sensitive).build();
    content.append(&case);
    let type_label = ctx.text(Ui::EntryType);
    let group = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).accessible_role(gtk::AccessibleRole::RadioGroup).build();
    group.update_property(&[gtk::accessible::Property::Label(type_label.as_str())]);
    group.append(&gtk::Label::builder().label(type_label.as_str()).xalign(0.0).build());
    let mut radios: Vec<gtk::CheckButton> = Vec::new();
    for kind in KINDS {
        let text = ctx.text(Ui::EntryKind { kind });
        let radio = gtk::CheckButton::builder().label(text.as_str()).active(e.kind == kind).build();
        if let Some(first) = radios.first() {
            radio.set_group(Some(first));
        }
        group.append(&radio);
        radios.push(radio);
    }
    if !KINDS.contains(&e.kind.as_str()) {
        radios[0].set_active(true);
    }
    content.append(&group);
    let closing = crate::dialogs::closing_row();
    let (ok, cancel) = (button(&ctx.text(Ui::Ok), &closing), button(&ctx.text(Ui::Cancel), &closing));
    content.append(&closing);
    window.set_child(Some(&content));
    window.set_default_widget(Some(&ok));
    let first = pattern.clone();
    // The handlers hold the dialog weakly: a dialog that is closed is let go.
    let dialog = window.downgrade();
    {
        let (ctx, dialog) = (Rc::downgrade(ctx), dialog.clone());
        ok.connect_clicked(move |_| {
            let (Some(ctx), Some(window)) = (ctx.upgrade(), dialog.upgrade()) else { return };
            let kind = KINDS.iter().zip(&radios).find(|(_, r)| r.is_active()).map_or("anywhere", |(k, _)| *k);
            let made = DictionaryEntryInfo {
                pattern: pattern.text().to_string(),
                replacement: replacement.text().to_string(),
                comment: comment.text().to_string(),
                case_sensitive: case.is_active(),
                kind: kind.to_string(),
            };
            let error = ctx.text(Ui::DictionaryEntryError);
            if made.pattern.is_empty() {
                let focus = pattern.clone();
                crate::dialogs::tell(&ctx.app, Some(&window), &error, &ctx.text(Ui::PatternRequired), &ctx.text(Ui::Ok), move || {
                    focus.grab_focus();
                });
                return;
            }
            let checked = auri_pronounce::Entry {
                pattern: made.pattern.clone(),
                replacement: made.replacement.clone(),
                comment: String::new(),
                case_sensitive: made.case_sensitive,
                kind: auri_pronounce::EntryKind::parse(kind).unwrap_or_default(),
            };
            if let Err(why) = checked.compile() {
                // A group the replacement names and the pattern has not is the replacement's error (NVDA's).
                let (text, focus) = match why.as_str() {
                    "invalid group reference" => (ctx.text(Ui::ReplacementError { error: &why }), replacement.clone()),
                    _ => (ctx.text(Ui::PatternError { error: &why }), pattern.clone()),
                };
                crate::dialogs::tell(&ctx.app, Some(&window), &error, &text, &ctx.text(Ui::Ok), move || {
                    focus.grab_focus();
                });
                return;
            }
            window.destroy();
            then(made);
        });
    }
    {
        let dialog = dialog.clone();
        cancel.connect_clicked(move |_| {
            if let Some(window) = dialog.upgrade() {
                window.destroy();
            }
        });
    }
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, key, _, _| match (key, dialog.upgrade()) {
        (gdk::Key::Escape, Some(window)) => {
            window.destroy();
            glib::Propagation::Stop
        }
        _ => glib::Propagation::Proceed,
    });
    window.add_controller(keys);
    window.present();
    first.grab_focus();
    crate::shown(&window);
}

#[cfg(test)]
#[path = "dictionary_tests.rs"]
mod tests;
