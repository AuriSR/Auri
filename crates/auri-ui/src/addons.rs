//! Auri's Add-ons window, after the list of installed add-ons of NVDA's
//! add-on store (`gui/addonStoreGui`): the add-ons in a list, each with
//! its status and its version; the details of the one chosen, to read with
//! the caret; NVDA's actions as buttons (Enable, Disable, Remove, Help)
//! and in the context menu of the list, Settings for an add-on that has
//! some, "Install from external source", and Close.
//!
//! Nothing here needs Auri restarted, which NVDA's does: an add-on enabled
//! runs at once, one disabled or removed is stopped at once. After each
//! change the row of the add-on has the focus again, and says its status.
//!
//! The question before an add-on is installed is in `addons_install.rs`,
//! the window of an add-on's settings in `addons_settings.rs`.

#[path = "addons_install.rs"]
pub(crate) mod install;
#[path = "addons_keys.rs"]
mod keys;
#[path = "addons_settings.rs"]
mod settings;
#[path = "addons_text.rs"]
mod text;

use crate::link::Failure;
use crate::{dialogs, Ctx};
use auri_i18n::{addon_ui, AddonUi, Ui};
use auri_protocol::{method, AddonChanged, AddonHelp, AddonInfo, AddonStatus, AddonsDescription};
use gtk::prelude::*;
use gtk::gio;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// How long Auri may take to start or stop an add-on, or to unpack one.
const CHANGE_WITHIN: Duration = Duration::from_secs(30);

/// The Add-ons window. The interface holds it while it is open; its
/// handlers, and those of its dialogs, hold it weakly.
pub(crate) struct Win {
    ctx: Rc<Ctx>,
    pub(crate) window: gtk::Window,
    /// What is said above the list: that no add-on runs, that none is installed.
    note: gtk::Label,
    list: gtk::ListBox,
    details: gtk::TextView,
    enable: gtk::Button,
    disable: gtk::Button,
    remove: gtk::Button,
    help: gtk::Button,
    settings: gtk::Button,
    install: gtk::Button,
    close: gtk::Button,
    /// What Auri said of the add-ons last; the rows are its add-ons, in its order.
    described: RefCell<AddonsDescription>,
    /// What the context menu of the list does.
    actions: gio::SimpleActionGroup,
    /// The context menu, while it is open.
    menu: crate::dialogs::ContextMenu,
}

/// What can be done with the add-on chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Can {
    enable: bool,
    disable: bool,
    remove: bool,
    help: bool,
    settings: bool,
}

impl Can {
    fn with(addon: Option<&AddonInfo>) -> Can {
        let Some(addon) = addon else { return Can::default() };
        Can {
            // One that stopped working is started again by Enable, and kept from starting by Disable.
            enable: matches!(addon.status, AddonStatus::Disabled | AddonStatus::Failed),
            disable: matches!(addon.status, AddonStatus::Enabled | AddonStatus::Failed | AddonStatus::NotRunning),
            remove: true,
            help: addon.has_help,
            settings: addon.has_settings && addon.status == AddonStatus::Enabled,
        }
    }
}

fn words(ctx: &Ctx, text: AddonUi<'_>) -> String {
    addon_ui(ctx.language.get(), text)
}

/// Auri could not: without Auri the interface ends; otherwise `text`,
/// with Auri's reason, is shown over `parent`.
fn not_done(ctx: &Rc<Ctx>, parent: Option<&gtk::Window>, failure: Failure, text: for<'a> fn(&'a str) -> AddonUi<'a>) {
    match failure {
        Failure::Lost(_) => ctx.lost(),
        Failure::Refused(why) | Failure::Unavailable(why) => {
            dialogs::tell(&ctx.app, parent, &ctx.text(Ui::Error), &words(ctx, text(&why)), &ctx.text(Ui::Ok), || {})
        }
    }
}

/// Open the window; one at a time: the one that is open comes to the front.
pub fn open(ctx: &Rc<Ctx>) {
    open_at(ctx, None);
}

/// Open the window, or bring the open one up to date, on the add-on `at`.
pub(crate) fn open_at(ctx: &Rc<Ctx>, at: Option<String>) {
    let open = ctx.addons.borrow().clone();
    if let Some(win) = open {
        crate::front::bring(&win.window);
        win.describe_again(at);
        ctx.close_menu();
        return;
    }
    // Asked for again while Auri is still describing the add-ons: one window comes.
    if ctx.addons_asked.replace(true) {
        return;
    }
    let asked = ctx.clone();
    ctx.link.call(method::ADDONS_DESCRIBE, Value::Null, move |described: Result<AddonsDescription, Failure>| {
        asked.addons_asked.set(false);
        match described {
            Ok(d) => {
                show(&asked, d, at.as_deref());
            }
            // Auri runs no add-ons: said in the user's language.
            Err(Failure::Unavailable(_)) => {
                asked.close_menu();
                dialogs::tell(&asked.app, None, &words(&asked, AddonUi::Title), &words(&asked, AddonUi::Unavailable), &asked.text(Ui::Ok), || {});
            }
            Err(failure) => asked.failed(None, failure),
        }
    });
}

/// The window as Auri described the add-ons, shown with the list focused on the add-on `at`.
pub(crate) fn show(ctx: &Rc<Ctx>, d: AddonsDescription, at: Option<&str>) -> Rc<Win> {
    // Opened meanwhile by another answer of Auri's: one window, brought up to date.
    let open = ctx.addons.borrow().clone();
    if let Some(win) = open {
        *win.described.borrow_mut() = d;
        crate::front::bring(&win.window);
        win.fill(at);
        ctx.close_menu();
        return win;
    }
    let win = make(ctx, d);
    *ctx.addons.borrow_mut() = Some(win.clone());
    win.window.present();
    win.fill(at);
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

fn make(ctx: &Rc<Ctx>, d: AddonsDescription) -> Rc<Win> {
    let window = gtk::Window::builder()
        .application(&ctx.app)
        .title(words(ctx, AddonUi::Title).as_str())
        .default_width(640)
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
    let note = gtk::Label::builder().xalign(0.0).wrap(true).visible(false).build();
    all.append(&note);
    // A heading names what is under it, and says so: it is no text of the dialog, which is read as the window opens.
    let heading = |text: &str| {
        let label = gtk::Label::builder().label(text).xalign(0.0).build();
        all.append(&label);
        label
    };
    let list_name = words(ctx, AddonUi::Installed);
    let list_heading = heading(&list_name);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).activate_on_single_click(false).build();
    list.update_property(&[gtk::accessible::Property::Label(list_name.as_str())]);
    list.update_relation(&[gtk::accessible::Relation::LabelledBy(&[list_heading.upcast_ref()])]);
    all.append(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).min_content_height(120).child(&list).build());
    let details_name = words(ctx, AddonUi::Details);
    let details_heading = heading(&details_name);
    // Read only, with a caret to read it by; Tab goes on to the buttons.
    let details = gtk::TextView::builder().editable(false).cursor_visible(true).accepts_tab(false).wrap_mode(gtk::WrapMode::WordChar).build();
    details.update_property(&[gtk::accessible::Property::Label(details_name.as_str())]);
    details.update_relation(&[gtk::accessible::Relation::LabelledBy(&[details_heading.upcast_ref()])]);
    all.append(&gtk::ScrolledWindow::builder().vexpand(true).min_content_height(120).child(&details).build());
    let row = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).build();
    let (enable, disable, remove, help, settings) = (
        button(&words(ctx, AddonUi::Enable), &row),
        button(&words(ctx, AddonUi::Disable), &row),
        button(&words(ctx, AddonUi::Remove), &row),
        button(&words(ctx, AddonUi::Help), &row),
        button(&words(ctx, AddonUi::Settings), &row),
    );
    all.append(&row);
    all.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let closing = dialogs::closing_row();
    let install = button(&words(ctx, AddonUi::InstallFromFile), &closing);
    let close = button(&ctx.text(Ui::Close), &closing);
    all.append(&closing);
    window.set_child(Some(&all));
    let actions = gio::SimpleActionGroup::new();
    window.insert_action_group("addons", Some(&actions));
    let win = Rc::new(Win {
        ctx: ctx.clone(),
        window,
        note,
        list,
        details,
        enable,
        disable,
        remove,
        help,
        settings,
        install,
        close,
        described: RefCell::new(d),
        actions,
        menu: crate::dialogs::ContextMenu::default(),
    });
    win.connect();
    win
}

impl Win {
    /// The list anew from what Auri said last; the add-on `at` chosen and
    /// focused, or the place that was chosen before.
    fn fill(&self, at: Option<&str>) {
        let before = self.chosen().unwrap_or(0);
        while let Some(row) = self.list.row_at_index(0) {
            self.list.remove(&row);
        }
        let (rows, notes, place) = {
            let d = self.described.borrow();
            let rows: Vec<String> = d.addons.iter().map(|a| text::row(&self.ctx, a)).collect();
            let mut notes = Vec::new();
            if d.all_disabled {
                notes.push(words(&self.ctx, AddonUi::AllDisabled));
            }
            if d.addons.is_empty() {
                notes.push(words(&self.ctx, AddonUi::NoAddons));
            }
            let place = at.and_then(|id| d.addons.iter().position(|a| a.id == id)).unwrap_or(before);
            (rows, notes, place.min(d.addons.len().saturating_sub(1)))
        };
        for text in &rows {
            let row = gtk::ListBoxRow::new();
            row.set_child(Some(&gtk::Label::builder().label(text.as_str()).xalign(0.0).build()));
            row.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
            self.list.append(&row);
        }
        self.note.set_label(&notes.join("\n"));
        self.note.set_visible(!notes.is_empty());
        match self.list.row_at_index(place as i32) {
            Some(row) => {
                self.list.select_row(Some(&row));
                row.grab_focus();
            }
            // Nothing to choose: what can be done is to install one.
            None => {
                self.install.grab_focus();
            }
        }
        self.update();
    }

    /// The place of the row chosen.
    fn chosen(&self) -> Option<usize> {
        self.list.selected_row().and_then(|r| usize::try_from(r.index()).ok())
    }

    /// The add-on of the row chosen.
    fn chosen_addon(&self) -> Option<AddonInfo> {
        self.chosen().and_then(|at| self.described.borrow().addons.get(at).cloned())
    }

    fn can(&self) -> Can {
        Can::with(self.chosen_addon().as_ref())
    }

    /// The details and the buttons as the add-on chosen has them.
    fn update(&self) {
        let addon = self.chosen_addon();
        let details = addon.as_ref().map(|a| text::details(&self.ctx, a)).unwrap_or_default();
        let buffer = self.details.buffer();
        if buffer.text(&buffer.start_iter(), &buffer.end_iter(), false) != details.as_str() {
            buffer.set_text(&details);
            // Read from its start (setting the text leaves the caret at its end).
            buffer.place_cursor(&buffer.start_iter());
        }
        let can = Can::with(addon.as_ref());
        let each = [("enable", &self.enable, can.enable), ("disable", &self.disable, can.disable), ("remove", &self.remove, can.remove)];
        let each = each.into_iter().chain([("help", &self.help, can.help), ("settings", &self.settings, can.settings)]);
        for (action, button, on) in each {
            button.set_sensitive(on);
            if let Some(action) = self.actions.lookup_action(action).and_downcast::<gio::SimpleAction>() {
                action.set_enabled(on);
            }
        }
    }

    /// Ask Auri what the add-ons are now, and show them, on the add-on `at`.
    pub(crate) fn describe_again(self: &Rc<Self>, at: Option<String>) {
        let weak = Rc::downgrade(self);
        self.ctx.link.call(method::ADDONS_DESCRIBE, Value::Null, move |described: Result<AddonsDescription, Failure>| {
            let Some(win) = weak.upgrade() else { return };
            match described {
                Ok(d) => {
                    *win.described.borrow_mut() = d;
                    win.fill(at.as_deref());
                }
                Err(failure) => win.ctx.failed(Some(&win.window), failure),
            }
        });
    }

    fn tell(&self, text: AddonUi<'_>) {
        dialogs::tell(&self.ctx.app, Some(&self.window), &words(&self.ctx, AddonUi::Title), &words(&self.ctx, text), &self.ctx.text(Ui::Ok), || {});
    }

    /// Auri changed the add-on `id`: its row says what it is now, chosen
    /// and focused; the commands it brought that were left without a key are named.
    pub(crate) fn changed(&self, id: &str, changed: AddonChanged) {
        {
            let mut d = self.described.borrow_mut();
            let at = d.addons.iter().position(|a| a.id == id);
            match (at, changed.addon) {
                (Some(at), Some(now)) => d.addons[at] = now,
                (Some(at), None) => {
                    d.addons.remove(at);
                }
                (None, Some(now)) => {
                    d.addons.push(now);
                    d.addons.sort_by_key(|a| a.name.to_lowercase());
                }
                (None, None) => {}
            }
        }
        self.fill(Some(id));
        self.say_unbound(&changed.unbound);
    }

    /// Orca's note: these commands of an add-on were left without a key,
    /// the keys it proposes being taken.
    pub(crate) fn say_unbound(&self, unbound: &[String]) {
        if !unbound.is_empty() {
            self.tell(AddonUi::Unbound { commands: &unbound.join(", ") });
        }
    }

    /// Enable the add-on chosen, which starts it, or disable it, which stops it.
    fn set_enabled(self: &Rc<Self>, enabled: bool) {
        let Some(addon) = self.chosen_addon() else { return };
        let weak = Rc::downgrade(self);
        let asked = json!({ "id": addon.id, "enabled": enabled });
        self.ctx.link.call_within(method::ADDONS_SET_ENABLED, asked, CHANGE_WITHIN, move |done: Result<AddonChanged, Failure>| {
            let Some(win) = weak.upgrade() else { return };
            match done {
                Ok(changed) => win.changed(&addon.id, changed),
                Err(failure) => not_done(&win.ctx, Some(&win.window), failure, |why| AddonUi::NotChanged { why }),
            }
        });
    }

    /// Remove the add-on chosen, once NVDA's question is answered with Yes
    /// (No is its default, as NVDA's).
    fn remove_chosen(self: &Rc<Self>) {
        let Some(addon) = self.chosen_addon() else { return };
        let weak = Rc::downgrade(self);
        let (title, question) = (words(&self.ctx, AddonUi::RemoveTitle), words(&self.ctx, AddonUi::RemoveQuestion { name: &addon.name }));
        let buttons = [self.ctx.text(Ui::Yes), self.ctx.text(Ui::No)];
        dialogs::ask(&self.ctx.app, Some(&self.window), &title, &question, &buttons, (1, 1), move |answer| {
            let Some(win) = weak.upgrade().filter(|_| answer == 0) else { return };
            let weak = Rc::downgrade(&win);
            win.ctx.link.call_within(method::ADDONS_REMOVE, json!({ "id": addon.id }), CHANGE_WITHIN, move |done: Result<AddonChanged, Failure>| {
                let Some(win) = weak.upgrade() else { return };
                match done {
                    Ok(changed) => win.changed(&addon.id, changed),
                    Err(failure) => not_done(&win.ctx, Some(&win.window), failure, |why| AddonUi::RemoveFailed { why }),
                }
            });
        });
    }

    /// Show the documentation of the add-on chosen: Auri opens it.
    fn help_chosen(self: &Rc<Self>) {
        let Some(addon) = self.chosen_addon().filter(|a| a.has_help) else { return };
        let weak = Rc::downgrade(self);
        self.ctx.link.call(method::ADDONS_HELP, json!({ "id": addon.id }), move |done: Result<AddonHelp, Failure>| {
            let Some(win) = weak.upgrade() else { return };
            match done {
                Ok(help) if help.shown => {}
                Ok(_) => win.tell(AddonUi::NoHelp),
                Err(failure) => not_done(&win.ctx, Some(&win.window), failure, |_| AddonUi::NoHelp),
            }
        });
    }

    /// The interface no longer holds the window, nor the window its context menu.
    fn forget(&self) {
        self.menu.close();
        let mut open = self.ctx.addons.borrow_mut();
        if open.as_ref().is_some_and(|w| w.window == self.window) {
            open.take();
        }
    }

    pub(crate) fn close(&self) {
        self.forget();
        self.window.destroy();
    }
}

#[cfg(test)]
#[path = "addons_tests.rs"]
mod tests;
