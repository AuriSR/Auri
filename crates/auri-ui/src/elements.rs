//! The list of elements of a page: the Elements List of the established
//! Windows screen reader (its browse mode's `ElementsListDialog`).
//!
//! The kinds are radio buttons; below them the elements of the chosen kind
//! in the order of the page, the one the reading is on (or the one before
//! it) chosen; a filter that keeps those whose name contains what was
//! typed; Activate, Move to and Cancel. Activate is the default for links
//! and buttons, and is not available for the other kinds; Move to is the
//! default for them. Typing in the list goes to the next element whose name
//! starts with what was typed.
//!
//! GTK 4 shows no tree to a screen reader, so the list is flat: where the
//! established screen reader nests headings by their level and landmarks
//! in landmarks, each row says its level ("Modes, level 2").
//!
//! The window holds only what Auri gave it. When an element is chosen the
//! window goes first, and Auri acts once the page has the focus again.
//! There is one at a time: asked for again while it is open, or before
//! Auri's first answer came, the window that is there shows what Auri lists
//! now and comes to the front, as that screen reader points its open find
//! dialog at the new request. While another kind is being listed nothing
//! can be acted on.

use crate::link::Failure;
use crate::Ctx;
use auri_i18n::Ui;
use auri_protocol::{ElementsListing, ACTIVATED_KINDS, ELEMENT_KINDS, PAGE_KINDS};
use gtk::glib;
use gtk::prelude::*;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

#[path = "elements_keys.rs"]
mod keys;

/// How long the filter waits for more typing before it narrows the list.
const FILTER_AFTER: Duration = Duration::from_millis(300);

pub struct Win {
    ctx: Rc<Ctx>,
    pub(crate) window: gtk::Window,
    pub(crate) kinds: Vec<gtk::CheckButton>,
    pub(crate) list: gtk::ListBox,
    pub(crate) filter: gtk::Entry,
    pub(crate) activate: gtk::Button,
    pub(crate) move_to: gtk::Button,
    more: gtk::Label,
    /// What Auri listed last.
    listing: RefCell<Option<ElementsListing>>,
    /// The places in the listing of the rows shown, in their order.
    shown: RefCell<Vec<usize>>,
    /// What was typed in the list to go to an element, and when last.
    typed: RefCell<(String, Option<Instant>)>,
    /// The kind is being set by the window itself, not chosen by the user.
    setting: Cell<bool>,
    /// The filter is waiting for more typing.
    filtering: RefCell<Option<glib::SourceId>>,
    /// The kinds chosen in the window so far, and how many of them Auri has
    /// listed: while they differ, the listing shown is no longer the one
    /// Auri acts on.
    asked: Cell<u64>,
    answered: Cell<u64>,
}

/// Close the window without doing anything.
pub fn close(ctx: &Rc<Ctx>) {
    let open = ctx.elements.borrow_mut().take();
    if let Some(win) = open {
        win.window.destroy();
    }
}

/// The text of a name as it is compared: capitals and the Turkish letters i do not count.
fn folded(text: &str) -> String {
    text.chars().map(|c| if matches!(c, 'ı' | 'I' | 'İ') { 'i' } else { c.to_lowercase().next().unwrap_or(c) }).collect()
}

pub fn open(ctx: &Rc<Ctx>) {
    let ctx = ctx.clone();
    ctx.link.clone().call("elements.list", json!({}), move |listed: Result<ElementsListing, Failure>| match listed {
        Ok(listing) => {
            // Asked for while it is open, or while it was being opened: the
            // window that is there shows what Auri lists now.
            let open = ctx.elements.borrow().clone();
            let win = open.unwrap_or_else(|| {
                let win = make(&ctx);
                *ctx.elements.borrow_mut() = Some(win.clone());
                crate::focus_again_when_active(&win.window);
                win
            });
            win.show(listing, true);
            crate::front::bring(&win.window);
            win.focus_list();
            crate::shown(&win.window);
        }
        Err(failure) => {
            // A window that is open no longer shows what Auri has.
            close(&ctx);
            crate::not_shown(&ctx, failure);
        }
    });
}

/// Make the window, empty.
pub(crate) fn make(ctx: &Rc<Ctx>) -> Rc<Win> {
    let title = ctx.text(Ui::ElementsListTitle);
    let window = gtk::Window::builder()
        .application(&ctx.app)
        .title(title.as_str())
        .default_width(520)
        .default_height(480)
        .accessible_role(gtk::AccessibleRole::Dialog)
        .build();
    let all = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    // The kinds: a group of radio buttons named by its label.
    let type_label = ctx.text(Ui::ElementType);
    let group = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).accessible_role(gtk::AccessibleRole::Group).build();
    // As in the other windows, a label says what it names without the colon.
    let label = gtk::Label::builder().label(type_label.trim_end_matches(':')).xalign(0.0).build();
    group.update_property(&[gtk::accessible::Property::Label(type_label.trim_end_matches(':'))]);
    group.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
    group.append(&label);
    let mut kinds: Vec<gtk::CheckButton> = Vec::new();
    for kind in ELEMENT_KINDS {
        let text = ctx.text(Ui::ElementKind { kind });
        let button = gtk::CheckButton::with_label(&text);
        button.set_visible(PAGE_KINDS.contains(&kind));
        button.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
        if let Some(first) = kinds.first() {
            button.set_group(Some(first));
        }
        group.append(&button);
        kinds.push(button);
    }
    all.append(&group);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).build();
    all.append(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&list).build());
    let more = gtk::Label::builder().label(ctx.text(Ui::MoreNotListed)).xalign(0.0).visible(false).build();
    all.append(&more);
    // The filter, named by its label.
    let filter_label = ctx.text(Ui::ElementsFilterBy);
    let line = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).build();
    let label = gtk::Label::builder().label(filter_label.trim_end_matches(':')).xalign(0.0).build();
    let filter = gtk::Entry::builder().hexpand(true).build();
    filter.update_property(&[gtk::accessible::Property::Label(filter_label.trim_end_matches(':'))]);
    filter.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
    line.append(&label);
    line.append(&filter);
    all.append(&line);
    let buttons = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).halign(gtk::Align::End).build();
    let button = |text: String| {
        let b = gtk::Button::builder().label(text.as_str()).build();
        b.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
        buttons.append(&b);
        b
    };
    let (activate, move_to, cancel) = (button(ctx.text(Ui::Activate)), button(ctx.text(Ui::MoveTo)), button(ctx.text(Ui::Cancel)));
    all.append(&buttons);
    window.set_child(Some(&all));

    let win = Rc::new(Win {
        ctx: ctx.clone(),
        window: window.clone(),
        kinds: kinds.clone(),
        list: list.clone(),
        filter: filter.clone(),
        activate: activate.clone(),
        move_to: move_to.clone(),
        more,
        listing: RefCell::new(None),
        shown: RefCell::new(Vec::new()),
        typed: RefCell::new((String::new(), None)),
        setting: Cell::new(false),
        filtering: RefCell::new(None),
        asked: Cell::new(0),
        answered: Cell::new(0),
    });
    // The interface holds the window while it is open; its handlers hold it weakly.
    for (kind, button) in ELEMENT_KINDS.iter().zip(&kinds) {
        let weak = Rc::downgrade(&win);
        button.connect_toggled(move |button| {
            if let Some(win) = weak.upgrade().filter(|win| button.is_active() && !win.setting.get()) {
                win.choose_kind(kind);
            }
        });
    }
    let filtered = crate::dialogs::weakly(&win, |win| win.filter_soon());
    filter.connect_changed(move |_| filtered());
    let activated = crate::dialogs::weakly(&win, |win| win.act(true));
    activate.connect_clicked(move |_| activated());
    let moved = crate::dialogs::weakly(&win, |win| win.act(false));
    move_to.connect_clicked(move |_| moved());
    let cancelled = crate::dialogs::weakly(&win, |win| win.close());
    cancel.connect_clicked(move |_| cancelled());
    {
        let ctx = Rc::downgrade(ctx);
        window.connect_close_request(move |window| {
            if let Some(ctx) = ctx.upgrade() {
                forget(&ctx, window);
            }
            glib::Propagation::Proceed
        });
    }
    crate::dialogs::keys_to(&window, &win, |win, key, state| win.key(key, state));
    win
}

/// `window` goes: the interface no longer has it, and a request for the list makes another.
fn forget(ctx: &Ctx, window: &gtk::Window) {
    let mine = ctx.elements.borrow().as_ref().is_some_and(|open| open.window == *window);
    if mine {
        ctx.elements.borrow_mut().take();
    }
}

impl Win {
    /// The kind of the listing shown.
    fn kind(&self) -> String {
        self.listing.borrow().as_ref().map(|l| l.kind.clone()).unwrap_or_default()
    }

    /// Close this window, without doing anything.
    fn close(&self) {
        forget(&self.ctx, &self.window);
        self.window.destroy();
    }

    /// Whether another kind is being listed.
    fn listing_another(&self) -> bool {
        self.asked.get() != self.answered.get()
    }

    /// Another kind was chosen: list it, from the element the reading is on.
    fn choose_kind(self: &Rc<Self>, kind: &str) {
        let asked = self.asked.get() + 1;
        self.asked.set(asked);
        self.buttons();
        let win = self.clone();
        self.ctx.link.call("elements.list", json!({ "kind": kind }), move |listed: Result<ElementsListing, Failure>| {
            // A kind chosen after this one is listed next; a window that went shows nothing.
            let open = win.ctx.elements.borrow().as_ref().is_some_and(|open| Rc::ptr_eq(open, &win));
            if win.asked.get() != asked || !open {
                return;
            }
            win.answered.set(asked);
            match listed {
                Ok(listing) => win.show(listing, true),
                // Auri has said why the page cannot be listed, or no longer waits for the window.
                Err(Failure::Unavailable(_)) => win.close(),
                Err(failure) => {
                    win.close();
                    win.ctx.failed(None, failure);
                }
            }
        });
    }

    /// Show a listing. `anew`: a kind newly listed, the filter is emptied
    /// and the element of the reading chosen; otherwise the element chosen
    /// stays chosen while it is shown.
    pub(crate) fn show(self: &Rc<Self>, listing: ElementsListing, anew: bool) {
        let keep = if anew { listing.selected } else { self.chosen() };
        if anew {
            self.setting.set(true);
            if let Some(place) = ELEMENT_KINDS.iter().position(|k| *k == listing.kind) {
                self.kinds[place].set_active(true);
            }
            // A page has other kinds than a text of an office program.
            for (kind, button) in ELEMENT_KINDS.iter().zip(&self.kinds) {
                button.set_visible(if listing.kinds.is_empty() { PAGE_KINDS.contains(kind) } else { listing.kinds.iter().any(|k| k == kind) });
            }
            self.filter.set_text("");
            if let Some(waiting) = self.filtering.borrow_mut().take() {
                waiting.remove();
            }
            self.setting.set(false);
        }
        self.more.set_visible(listing.more);
        *self.listing.borrow_mut() = Some(listing);
        self.fill(keep);
    }

    /// Put the rows of the elements whose name has what the filter holds
    /// into the list, and choose `keep` when it is among them, else the first.
    fn fill(self: &Rc<Self>, keep: Option<usize>) {
        while let Some(old) = self.list.row_at_index(0) {
            self.list.remove(&old);
        }
        let wanted = folded(self.filter.text().as_str());
        let mut shown = Vec::new();
        if let Some(listing) = self.listing.borrow().as_ref() {
            for (place, item) in listing.items.iter().enumerate() {
                if !wanted.is_empty() && !folded(&item.label).contains(&wanted) {
                    continue;
                }
                let said = match item.level {
                    Some(level) => self.ctx.text(Ui::ElementAtLevel { label: &item.label, level }),
                    None => item.label.clone(),
                };
                let indent = 8 + 16 * item.level.unwrap_or(1).saturating_sub(1).min(8) as i32;
                let row = gtk::ListBoxRow::new();
                let text =
                    gtk::Label::builder().label(item.label.as_str()).xalign(0.0).margin_start(indent).margin_end(8).margin_top(3).margin_bottom(3);
                row.set_child(Some(&text.build()));
                row.update_property(&[gtk::accessible::Property::Label(said.as_str())]);
                self.list.append(&row);
                shown.push(place);
            }
        }
        let index = keep.and_then(|k| shown.iter().position(|p| *p == k)).unwrap_or(0);
        let any = !shown.is_empty();
        *self.shown.borrow_mut() = shown;
        if let Some(row) = self.list.row_at_index(index as i32).filter(|_| any) {
            self.list.select_row(Some(&row));
        }
        self.buttons();
    }

    /// Activate is for what can be pressed; with nothing listed, or while
    /// another kind is being listed, neither button can be used.
    fn buttons(&self) {
        let ready = !self.shown.borrow().is_empty() && !self.listing_another();
        let pressable = ACTIVATED_KINDS.contains(&self.kind().as_str());
        self.activate.set_sensitive(ready && pressable);
        self.move_to.set_sensitive(ready);
        self.window.set_default_widget(Some(if pressable { &self.activate } else { &self.move_to }));
    }

    /// The filter changed: narrow the list once the typing pauses.
    fn filter_soon(self: &Rc<Self>) {
        if self.setting.get() {
            return;
        }
        if let Some(waiting) = self.filtering.borrow_mut().take() {
            waiting.remove();
        }
        let weak = Rc::downgrade(self);
        let waiting = glib::timeout_add_local_once(FILTER_AFTER, move || {
            let Some(win) = weak.upgrade() else { return };
            win.filtering.borrow_mut().take();
            let keep = win.chosen();
            win.fill(keep);
        });
        *self.filtering.borrow_mut() = Some(waiting);
    }

    /// The element chosen in the list, by its place in the listing.
    pub(crate) fn chosen(&self) -> Option<usize> {
        let row = self.list.selected_row()?;
        self.shown.borrow().get(row.index().max(0) as usize).copied()
    }

    /// The focus goes to the element chosen in the list.
    fn focus_list(&self) {
        match self.list.selected_row().or_else(|| self.list.row_at_index(0)) {
            Some(row) => row.grab_focus(),
            None => self.list.grab_focus(),
        };
    }

    /// Activate or Move to: the window goes, and Auri acts in the page.
    /// Not while another kind is being listed: what is chosen is not of the
    /// listing Auri acts on.
    pub(crate) fn act(self: &Rc<Self>, activate: bool) {
        let listing = self.listing.borrow().as_ref().map(|l| l.listing);
        let (Some(item), Some(listing), false) = (self.chosen(), listing, self.listing_another()) else {
            return self.window.error_bell();
        };
        let ctx = self.ctx.clone();
        self.close();
        let asked = json!({ "listing": listing, "item": item, "activate": activate });
        ctx.link.clone().call("elements.act", asked, move |done: Result<Value, Failure>| {
            if let Err(failure) = done {
                ctx.failed(None, failure);
            }
        });
    }
}

#[cfg(test)]
#[path = "elements_tests.rs"]
mod tests;
