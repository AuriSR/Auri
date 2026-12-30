//! NVDA's Configuration Profiles dialog (`gui/configProfiles.py`): the
//! profiles in a list, the normal configuration first, each with its states
//! (editing, manual, triggered); Manual activate or Manual deactivate (the
//! default button), New, Rename, Delete, Triggers..., "Temporarily disable
//! all triggers", and Close. F2 renames and Delete deletes in the list, the
//! context key opens NVDA's context menu of the list. Every way of closing
//! the dialog puts the check box in force, as NVDA's does, but for the two
//! ways the New Profile dialog closes it (NVDA destroys it there).
//!
//! The New Profile and Rename Profile dialogs are in `profiles_new.rs`, the
//! Profile Triggers dialog in `profiles_triggers.rs`.

#[path = "profiles_keys.rs"]
mod keys;
#[path = "profiles_new.rs"]
mod new;
#[path = "profiles_triggers.rs"]
mod triggers;

use crate::link::Failure;
use crate::{dialogs, Ctx};
use auri_i18n::{profile_ui, ProfileUi, Ui};
use auri_protocol::{ProfileOutcome, ProfileProblem, ProfilesDescription, TriggerInfo};
use gtk::prelude::*;
use gtk::{gio, glib};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;

/// The Configuration Profiles dialog. The interface holds it while it is
/// open; its handlers, and those of its dialogs, hold it weakly.
pub(crate) struct Win {
    ctx: Rc<Ctx>,
    pub(crate) window: gtk::Window,
    list: gtk::ListBox,
    activate: gtk::Button,
    new: gtk::Button,
    rename: gtk::Button,
    delete: gtk::Button,
    triggers: gtk::Button,
    disable: gtk::CheckButton,
    close: gtk::Button,
    /// What the rows are of, in the order shown: `None` the normal
    /// configuration, then the profiles. A profile made here comes last, as in NVDA's.
    names: RefCell<Vec<Option<String>>>,
    /// What Auri said of the profiles last: their states, the triggers, the application.
    described: RefCell<ProfilesDescription>,
    /// What the context menu of the list does.
    actions: gio::SimpleActionGroup,
    /// The context menu, while it is open.
    menu: crate::dialogs::ContextMenu,
}

fn words(ctx: &Ctx, text: ProfileUi<'_>) -> String {
    profile_ui(ctx.language.get(), text)
}

/// Open the dialog; one at a time, as NVDA's: the one that is open comes to the front.
pub fn open(ctx: &Rc<Ctx>) {
    if let Some(win) = ctx.profiles.borrow().as_ref() {
        crate::front::bring(&win.window);
        ctx.close_menu();
        return;
    }
    // Asked for again while Auri is still describing the profiles: one dialog comes.
    if ctx.profiles_asked.replace(true) {
        return;
    }
    let asked = ctx.clone();
    ctx.link.call("profiles.describe", Value::Null, move |described: Result<ProfilesDescription, Failure>| {
        asked.profiles_asked.set(false);
        match described {
            Ok(d) => {
                show(&asked, d);
            }
            Err(failure) => asked.failed(None, failure),
        }
    });
}

/// The dialog as Auri described the profiles, shown with the list focused
/// on the profile edited.
pub(crate) fn show(ctx: &Rc<Ctx>, d: ProfilesDescription) -> Rc<Win> {
    let mut names = vec![None];
    names.extend(d.profiles.iter().map(|p| Some(p.name.clone())));
    let at = d.editing.as_ref().and_then(|e| names.iter().position(|n| n.as_ref() == Some(e))).unwrap_or(0);
    let win = make(ctx, names, d);
    *ctx.profiles.borrow_mut() = Some(win.clone());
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

fn make(ctx: &Rc<Ctx>, names: Vec<Option<String>>, d: ProfilesDescription) -> Rc<Win> {
    let window = gtk::Window::builder()
        .application(&ctx.app)
        .title(words(ctx, ProfileUi::Title).as_str())
        .default_width(520)
        .default_height(360)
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
    // NVDA's group of the list: the list with the activation button under it, and New, Rename, Delete beside them.
    let group = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).vexpand(true).build();
    let left = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).hexpand(true).build();
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).activate_on_single_click(false).build();
    left.append(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&list).build());
    let under = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).build();
    let activate = button(&words(ctx, ProfileUi::ManualActivate), &under);
    left.append(&under);
    group.append(&left);
    let beside = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).build();
    let (new, rename, delete) = (
        button(&words(ctx, ProfileUi::New), &beside),
        button(&words(ctx, ProfileUi::Rename), &beside),
        button(&words(ctx, ProfileUi::Delete), &beside),
    );
    group.append(&beside);
    all.append(&group);
    let line = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).build();
    let triggers = button(&words(ctx, ProfileUi::Triggers), &line);
    let disable_text = words(ctx, ProfileUi::DisableTriggers);
    let disable = gtk::CheckButton::builder().label(disable_text.as_str()).active(d.triggers_disabled).build();
    disable.update_property(&[gtk::accessible::Property::Label(disable_text.as_str())]);
    line.append(&disable);
    all.append(&line);
    all.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let closing = dialogs::closing_row();
    let close = button(&ctx.text(Ui::Close), &closing);
    all.append(&closing);
    window.set_child(Some(&all));
    window.set_default_widget(Some(&activate));
    let actions = gio::SimpleActionGroup::new();
    window.insert_action_group("profiles", Some(&actions));
    let win = Rc::new(Win {
        ctx: ctx.clone(),
        window: window.clone(),
        list,
        activate,
        new,
        rename,
        delete,
        triggers,
        disable,
        close,
        names: RefCell::new(names),
        described: RefCell::new(d),
        actions,
        menu: crate::dialogs::ContextMenu::default(),
    });
    win.connect();
    win
}

impl Win {
    /// What the buttons, the keys, the list and the context menu do. Each
    /// handler holds the dialog weakly: a closed one is let go.
    fn connect(self: &Rc<Self>) {
        let on = |act: fn(&Rc<Win>)| dialogs::weakly(self, act);
        let pressed = on(|win| win.change_state());
        self.activate.connect_clicked(move |_| pressed());
        let pressed = on(new::new_profile);
        self.new.connect_clicked(move |_| pressed());
        let pressed = on(|win| win.rename_chosen());
        self.rename.connect_clicked(move |_| pressed());
        let pressed = on(|win| win.delete_chosen());
        self.delete.connect_clicked(move |_| pressed());
        let pressed = on(triggers::open);
        self.triggers.connect_clicked(move |_| pressed());
        let pressed = on(|win| win.close(true));
        self.close.connect_clicked(move |_| pressed());
        let chose = on(|win| win.update_buttons());
        self.list.connect_row_selected(move |_, _| chose());
        for (name, act) in [
            ("new", (|win| new::new_profile(win)) as fn(&Rc<Win>)),
            ("triggers", |win| triggers::open(win)),
            ("activate", |win| win.change_state()),
            ("rename", |win| win.rename_chosen()),
            ("delete", |win| win.delete_chosen()),
        ] {
            let action = gio::SimpleAction::new(name, None);
            let done = on(act);
            action.connect_activate(move |_, _| done());
            self.actions.add_action(&action);
        }
        dialogs::keys_to(&self.list, self, |win, key, state| win.list_key(key, state));
        dialogs::keys_to(&self.window, self, |win, key, state| win.key(key, state));
        // Closed by the window's own means: the check box is put in force as by Close.
        let weak = Rc::downgrade(self);
        self.window.connect_close_request(move |_| {
            if let Some(win) = weak.upgrade() {
                win.apply_check_box();
                win.forget();
            }
            glib::Propagation::Proceed
        });
    }

    /// A row's words: the profile, or the normal configuration, with its states.
    fn row_text(&self, name: Option<&str>) -> String {
        let d = self.described.borrow();
        let text = match name {
            None => ProfileUi::Row { name: None, editing: d.normal_editing, manual: false, triggered: false },
            Some(name) => match d.profiles.iter().find(|p| p.name == name) {
                Some(p) => ProfileUi::Row { name: Some(name), editing: p.editing, manual: p.manual, triggered: p.triggered },
                // Made in the dialog and not described since: no states, as in NVDA's.
                None => ProfileUi::Row { name: Some(name), editing: false, manual: false, triggered: false },
            },
        };
        words(&self.ctx, text)
    }

    /// The list anew, the row `at` chosen and focused.
    fn fill(&self, at: usize) {
        while let Some(row) = self.list.row_at_index(0) {
            self.list.remove(&row);
        }
        let names = self.names.borrow().clone();
        for name in &names {
            let text = self.row_text(name.as_deref());
            let row = gtk::ListBoxRow::new();
            row.set_child(Some(&gtk::Label::builder().label(text.as_str()).xalign(0.0).build()));
            row.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
            self.list.append(&row);
        }
        self.choose(at.min(names.len().saturating_sub(1)));
    }

    /// The row `at` chosen and focused.
    fn choose(&self, at: usize) {
        if let Some(row) = self.list.row_at_index(at as i32) {
            self.list.select_row(Some(&row));
            row.grab_focus();
        }
        self.update_buttons();
    }

    /// The words of every row, from what Auri said last; the row chosen stays chosen.
    fn refresh(&self) {
        let names = self.names.borrow().clone();
        for (i, name) in names.iter().enumerate() {
            let Some(row) = self.list.row_at_index(i as i32) else { continue };
            let text = self.row_text(name.as_deref());
            if let Some(label) = row.child().and_downcast::<gtk::Label>() {
                label.set_label(&text);
            }
            row.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
        }
        self.update_buttons();
    }

    /// Ask Auri what the profiles are now, and show their states.
    pub(crate) fn describe_again(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.ctx.link.call("profiles.describe", Value::Null, move |described: Result<ProfilesDescription, Failure>| {
            let Some(win) = weak.upgrade() else { return };
            match described {
                Ok(d) => {
                    *win.described.borrow_mut() = d;
                    win.refresh();
                }
                Err(failure) => win.ctx.failed(Some(&win.window), failure),
            }
        });
    }

    /// The place of the row chosen.
    pub(crate) fn chosen(&self) -> usize {
        self.list.selected_row().and_then(|r| usize::try_from(r.index()).ok()).unwrap_or(0)
    }

    /// The profile of the row chosen; `None` for the normal configuration.
    fn chosen_name(&self) -> Option<String> {
        self.names.borrow().get(self.chosen()).cloned().flatten()
    }

    fn is_manual(&self, name: &str) -> bool {
        self.described.borrow().profiles.iter().any(|p| p.name == name && p.manual)
    }

    /// The buttons as the row chosen has them: Manual deactivate for the
    /// profile activated by hand; nothing but New and Triggers for the
    /// normal configuration; nothing that writes when Auri cannot write.
    fn update_buttons(&self) {
        let name = self.chosen_name();
        let manual = name.as_deref().is_some_and(|n| self.is_manual(n));
        let label = words(&self.ctx, if manual { ProfileUi::ManualDeactivate } else { ProfileUi::ManualActivate });
        self.activate.set_label(&label);
        self.activate.update_property(&[gtk::accessible::Property::Label(label.as_str())]);
        let writable = self.described.borrow().writable;
        self.activate.set_sensitive(name.is_some());
        self.rename.set_sensitive(name.is_some() && writable);
        self.delete.set_sensitive(name.is_some() && writable);
        self.new.set_sensitive(writable);
        self.triggers.set_sensitive(writable);
        for (action, on) in [("new", writable), ("triggers", writable), ("rename", writable), ("delete", writable)] {
            if let Some(action) = self.actions.lookup_action(action).and_downcast::<gio::SimpleAction>() {
                action.set_enabled(on);
            }
        }
    }

    /// Show an error of NVDA's over the dialog; `then` once it is closed.
    fn tell(&self, text: ProfileUi<'_>, then: impl FnOnce() + 'static) {
        dialogs::tell(&self.ctx.app, Some(&self.window), &self.ctx.text(Ui::Error), &words(&self.ctx, text), &self.ctx.text(Ui::Ok), then);
    }

    /// Manual activate the profile chosen, or Manual deactivate it: the
    /// dialog closes without a word; when Auri cannot, NVDA's error.
    pub(crate) fn change_state(self: &Rc<Self>) {
        let Some(name) = self.chosen_name() else { return };
        let wanted = if self.is_manual(&name) { None } else { Some(name) };
        let weak = Rc::downgrade(self);
        self.ctx.link.call("profiles.activate", json!({ "name": wanted }), move |done: Result<ProfileOutcome, Failure>| {
            let Some(win) = weak.upgrade() else { return };
            match done {
                Ok(done) if done.problem.is_none() => win.close(true),
                Ok(_) => win.tell(ProfileUi::ActivateError, || {}),
                Err(failure) => win.ctx.failed(Some(&win.window), failure),
            }
        });
    }

    /// The check box, as it is, put in force (NVDA's `onClose`). The
    /// dialog is gone by the answer: what Auri could not do is said alone.
    fn apply_check_box(&self) {
        let ctx = self.ctx.clone();
        self.ctx.link.call("profiles.disable-triggers", json!({ "disabled": self.disable.is_active() }), move |done: Result<Value, Failure>| {
            match done {
                // Triggered profiles may have left: the settings window edits another one.
                Ok(_) => crate::settings::follow_profile(&ctx),
                Err(failure) => ctx.failed(None, failure),
            }
        });
    }

    /// The interface no longer holds the dialog, nor the dialog its context menu.
    fn forget(&self) {
        self.menu.close();
        let mut open = self.ctx.profiles.borrow_mut();
        if open.as_ref().is_some_and(|w| w.window == self.window) {
            open.take();
        }
    }

    /// Close the dialog; `apply`: putting the check box in force first.
    /// The settings window learns which profile it edits now.
    pub(crate) fn close(&self, apply: bool) {
        if apply {
            self.apply_check_box();
        } else {
            crate::settings::follow_profile(&self.ctx);
        }
        self.forget();
        self.window.destroy();
    }

    /// Rename the profile chosen (NVDA's Rename and F2).
    pub(crate) fn rename_chosen(self: &Rc<Self>) {
        let Some(old) = self.chosen_name().filter(|_| self.described.borrow().writable) else { return };
        new::rename(self, self.chosen(), old.clone(), &old);
    }

    /// The profile at `index`, `old`, is called `new` now: its row says so,
    /// chosen and focused, and its triggers are its own still, as Auri moved them.
    fn renamed(&self, index: usize, old: &str, new: String) {
        {
            let mut d = self.described.borrow_mut();
            for p in d.profiles.iter_mut().filter(|p| p.name == old) {
                p.name = new.clone();
            }
            for t in d.triggers.iter_mut().filter(|t| t.profile.as_deref() == Some(old)) {
                t.profile = Some(new.clone());
            }
        }
        crate::settings::follow_profile(&self.ctx);
        if let Some(slot) = self.names.borrow_mut().get_mut(index) {
            *slot = Some(new);
        }
        self.refresh();
        self.choose(index);
    }

    /// A profile made in the New Profile dialog, not activated: the last
    /// row, without states, chosen and focused (NVDA's). Its trigger, `spec`,
    /// is its own now, as Auri mapped it.
    fn added(&self, name: String, spec: Option<String>) {
        if let Some(spec) = spec {
            let mut d = self.described.borrow_mut();
            d.triggers.retain(|t| t.spec != spec);
            d.triggers.push(TriggerInfo { spec, profile: Some(name.clone()) });
        }
        self.names.borrow_mut().push(Some(name.clone()));
        let text = self.row_text(Some(&name));
        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&gtk::Label::builder().label(text.as_str()).xalign(0.0).build()));
        row.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
        self.list.append(&row);
        self.choose(self.names.borrow().len() - 1);
    }

    /// Delete the profile chosen, once the user said OK (Cancel is the default).
    pub(crate) fn delete_chosen(self: &Rc<Self>) {
        let Some(name) = self.chosen_name().filter(|_| self.described.borrow().writable) else { return };
        let index = self.chosen();
        let question = words(&self.ctx, ProfileUi::DeleteQuestion { name: &name });
        let buttons = [self.ctx.text(Ui::Ok), self.ctx.text(Ui::Cancel)];
        let weak = Rc::downgrade(self);
        dialogs::ask(&self.ctx.app, Some(&self.window), &words(&self.ctx, ProfileUi::DeleteTitle), &question, &buttons, (1, 1), move |answer| {
            let (0, Some(win)) = (answer, weak.upgrade()) else { return };
            let weak = Rc::downgrade(&win);
            win.ctx.link.call("profiles.delete", json!({ "name": name }), move |done: Result<ProfileOutcome, Failure>| {
                let Some(win) = weak.upgrade() else { return };
                match done.map(|d| (d.name.is_some(), d.problem)) {
                    Ok((_, None)) => win.deleted(index),
                    // Deleted; the triggers that were its could not be saved.
                    Ok((_, Some(ProfileProblem::CannotSaveTriggers))) => {
                        win.deleted(index);
                        win.tell(ProfileUi::SaveTriggersError, || {});
                    }
                    // Deleted; the shortcuts of its command could not be saved.
                    Ok((true, Some(_))) => {
                        win.deleted(index);
                        win.tell(ProfileUi::DeleteError, || {});
                    }
                    Ok((false, Some(_))) => win.tell(ProfileUi::DeleteError, || {}),
                    Err(failure) => win.ctx.failed(Some(&win.window), failure),
                }
            });
        });
    }

    /// The profile at `index` is gone: its row too; the normal
    /// configuration is chosen and focused, and the states said anew.
    fn deleted(self: &Rc<Self>, index: usize) {
        if index < self.names.borrow().len() {
            self.names.borrow_mut().remove(index);
        }
        if let Some(row) = self.list.row_at_index(index as i32) {
            self.list.remove(&row);
        }
        self.choose(0);
        self.describe_again();
        crate::settings::follow_profile(&self.ctx);
    }
}

#[cfg(test)]
#[path = "profiles_dialogs_tests.rs"]
mod dialogs_tests;
#[cfg(test)]
#[path = "profiles_tests.rs"]
mod tests;
