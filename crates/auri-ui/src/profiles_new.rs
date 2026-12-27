//! NVDA's New Profile dialog (its name, and what the profile is used for:
//! manual activation, the current application, say all) and its Rename
//! Profile dialog, over the Configuration Profiles dialog.

use super::{words, Win};
use crate::link::Failure;
use crate::{dialogs, Ctx};
use auri_i18n::{ProfileUi, Ui};
use auri_protocol::{ProfileOutcome, ProfileProblem};
use gtk::prelude::*;
use gtk::{gdk, glib};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

/// A dialog over the Configuration Profiles dialog, which it keeps from the
/// keys while it is open, as NVDA disables it.
fn dialog(win: &Win, title: &str) -> (gtk::Window, gtk::Box) {
    let window = gtk::Window::builder()
        .application(&win.ctx.app)
        .title(title)
        .modal(true)
        .transient_for(&win.window)
        .resizable(false)
        .accessible_role(gtk::AccessibleRole::Dialog)
        .build();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    window.set_child(Some(&content));
    (window, content)
}

/// A labelled field: NVDA's label, which names it without its colon.
fn field(content: &gtk::Box, label: &str, value: &str) -> gtk::Entry {
    let line = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).build();
    let text = gtk::Label::builder().label(label).xalign(0.0).build();
    let entry = gtk::Entry::builder().text(value).hexpand(true).build();
    entry.update_property(&[gtk::accessible::Property::Label(label.trim_end_matches(':'))]);
    entry.update_relation(&[gtk::accessible::Relation::LabelledBy(&[text.upcast_ref()])]);
    line.append(&text);
    line.append(&entry);
    content.append(&line);
    entry
}

/// OK and Cancel at the foot of `content`, after a separator; Escape is
/// Cancel, Enter OK but on a button. Each holds the dialog weakly.
fn ok_and_cancel(ctx: &Ctx, window: &gtk::Window, content: &gtk::Box, ok: impl Fn() + Clone + 'static) -> gtk::Button {
    content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let closing = dialogs::closing_row();
    let ok_button = super::button(&ctx.text(Ui::Ok), &closing);
    let cancel = super::button(&ctx.text(Ui::Cancel), &closing);
    content.append(&closing);
    window.set_default_widget(Some(&ok_button));
    let pressed = ok.clone();
    ok_button.connect_clicked(move |_| pressed());
    let weak = window.downgrade();
    cancel.connect_clicked(move |_| {
        if let Some(window) = weak.upgrade() {
            window.destroy();
        }
    });
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = window.downgrade();
    keys.connect_key_pressed(move |_, key, _, state| {
        let Some(window) = weak.upgrade() else { return glib::Propagation::Proceed };
        if key == gdk::Key::Escape {
            window.destroy();
            return glib::Propagation::Stop;
        }
        if dialogs::enter_is_ok(&window, key, state) {
            ok();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.add_controller(keys);
    ok_button
}

/// What the new profile is used for: its trigger (`None`: manual
/// activation), the words of its choice, and the name it suggests.
struct Use {
    spec: Option<String>,
    label: String,
    name: String,
}

/// NVDA's choices: manual activation, the current application (when Auri
/// knows the one the focus was in), say all.
fn uses(win: &Win) -> Vec<Use> {
    let ctx = &win.ctx;
    let mut uses = vec![Use { spec: None, label: words(ctx, ProfileUi::ManualActivation), name: String::new() }];
    if let Some(app) = win.described.borrow().application.clone() {
        let label = words(ctx, ProfileUi::CurrentApplication { application: &app });
        uses.push(Use { spec: Some(format!("app:{app}")), label, name: app });
    }
    let say_all = words(ctx, ProfileUi::SayAll);
    uses.push(Use { spec: Some("sayAll".into()), label: say_all.clone(), name: say_all });
    uses
}

/// The New Profile dialog.
pub(super) fn new_profile(win: &Rc<Win>) {
    if !win.described.borrow().writable {
        return;
    }
    let ctx = win.ctx.clone();
    let (window, content) = dialog(win, &words(&ctx, ProfileUi::NewTitle));
    let name = field(&content, &words(&ctx, ProfileUi::ProfileName), "");
    let group_label = words(&ctx, ProfileUi::UseFor);
    let group = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).accessible_role(gtk::AccessibleRole::RadioGroup).build();
    group.update_property(&[gtk::accessible::Property::Label(group_label.trim_end_matches(':'))]);
    let shown = gtk::Label::builder().label(group_label.as_str()).xalign(0.0).build();
    // The words are the group's (NVDA's radio box), not something more the dialog says when it opens.
    group.update_relation(&[gtk::accessible::Relation::LabelledBy(&[shown.upcast_ref()])]);
    group.append(&shown);
    let uses = Rc::new(uses(win));
    let mut radios: Vec<gtk::CheckButton> = Vec::new();
    for choice in uses.iter() {
        let radio = gtk::CheckButton::builder().label(choice.label.as_str()).active(radios.is_empty()).build();
        radio.update_property(&[gtk::accessible::Property::Label(choice.label.as_str())]);
        if let Some(first) = radios.first() {
            radio.set_group(Some(first));
        }
        group.append(&radio);
        radios.push(radio);
    }
    content.append(&group);
    // NVDA's names: a choice fills the field only while it holds what a choice filled it with.
    let auto = Rc::new(RefCell::new(String::new()));
    for (i, radio) in radios.iter().enumerate() {
        let (field, auto, uses) = (name.downgrade(), auto.clone(), uses.clone());
        radio.connect_toggled(move |radio| {
            let (true, Some(field)) = (radio.is_active(), field.upgrade()) else { return };
            let suggested = uses[i].name.clone();
            if field.text() == *auto.borrow() {
                field.set_text(&suggested);
                field.select_region(0, -1);
            }
            *auto.borrow_mut() = suggested;
        });
    }
    let chosen = {
        let radios: Vec<glib::WeakRef<gtk::CheckButton>> = radios.iter().map(|r| r.downgrade()).collect();
        move || radios.iter().position(|r| r.upgrade().is_some_and(|r| r.is_active())).unwrap_or(0)
    };
    // While Auri makes the profile, OK is not pressed again (NVDA's OK waits for it).
    let busy = Rc::new(Cell::new(false));
    let ok = {
        let (win, dialog, field, uses) = (Rc::downgrade(win), window.downgrade(), name.downgrade(), uses.clone());
        move || {
            let (Some(win), Some(dialog), Some(field), false) = (win.upgrade(), dialog.upgrade(), field.upgrade(), busy.get()) else { return };
            let spec = uses[chosen()].spec.clone();
            asked_ok(&win, &dialog, &field, spec, busy.clone());
        }
    };
    ok_and_cancel(&ctx, &window, &content, ok);
    window.present();
    name.grab_focus();
    crate::shown(&window);
}

/// NVDA's OK, in its order: the trigger chosen has a profile (Yes goes
/// on); the name is empty; then the profile is made.
fn asked_ok(win: &Rc<Win>, dialog: &gtk::Window, field: &gtk::Entry, spec: Option<String>, busy: Rc<Cell<bool>>) {
    let taken = spec.as_ref().is_some_and(|spec| win.described.borrow().triggers.iter().any(|t| t.spec == *spec && t.profile.is_some()));
    let (weak, dialog_weak, field_weak) = (Rc::downgrade(win), dialog.downgrade(), field.downgrade());
    let go_on = move || {
        let (Some(win), Some(dialog), Some(field)) = (weak.upgrade(), dialog_weak.upgrade(), field_weak.upgrade()) else { return };
        make_profile(&win, &dialog, &field, spec, &busy);
    };
    if !taken {
        return go_on();
    }
    let ctx = &win.ctx;
    let answers = [ctx.text(Ui::Yes), ctx.text(Ui::No)];
    let (title, text) = (words(ctx, ProfileUi::WarningTitle), words(ctx, ProfileUi::TriggerTaken));
    dialogs::ask(&ctx.app, Some(dialog), &title, &text, &answers, (0, 1), move |answer| {
        if answer == 0 {
            go_on();
        }
    });
}

/// Tell an error of NVDA's over `parent`; `then` once it is closed.
fn tell(ctx: &Ctx, parent: &gtk::Window, text: ProfileUi<'_>, then: impl FnOnce() + 'static) {
    dialogs::tell(&ctx.app, Some(parent), &ctx.text(Ui::Error), &words(ctx, text), &ctx.text(Ui::Ok), then);
}

fn make_profile(win: &Rc<Win>, dialog: &gtk::Window, field: &gtk::Entry, spec: Option<String>, busy: &Rc<Cell<bool>>) {
    let ctx = win.ctx.clone();
    let typed = field.text().to_string();
    if typed.is_empty() {
        let field = field.downgrade();
        return tell(&ctx, dialog, ProfileUi::MustChooseName, move || {
            if let Some(field) = field.upgrade() {
                field.grab_focus();
            }
        });
    }
    let (weak, dialog_weak, busy) = (Rc::downgrade(win), dialog.downgrade(), busy.clone());
    let asked = json!({ "name": typed, "trigger": spec });
    busy.set(true);
    ctx.link.call("profiles.create", asked, move |done: Result<ProfileOutcome, Failure>| {
        busy.set(false);
        let (Some(win), Some(dialog)) = (weak.upgrade(), dialog_weak.upgrade()) else { return };
        let ctx = win.ctx.clone();
        match done {
            Ok(ProfileOutcome { name: Some(made), problem }) => {
                let then = {
                    let (weak, dialog) = (Rc::downgrade(&win), dialog.downgrade());
                    move || {
                        if let (Some(win), Some(dialog)) = (weak.upgrade(), dialog.upgrade()) {
                            made_profile(&win, &dialog, made, spec);
                        }
                    }
                };
                match problem {
                    Some(ProfileProblem::CannotSaveTriggers) => tell(&ctx, &dialog, ProfileUi::SaveTriggersError, then),
                    _ => then(),
                }
            }
            Ok(ProfileOutcome { problem: Some(ProfileProblem::Exists), .. }) => tell(&ctx, &dialog, ProfileUi::Exists, || {}),
            Ok(ProfileOutcome { problem: Some(ProfileProblem::EmptyName), .. }) => tell(&ctx, &dialog, ProfileUi::MustChooseName, || {}),
            // NVDA's: the New Profile dialog closes after its error.
            Ok(_) => {
                let dialog_weak = dialog.downgrade();
                tell(&ctx, &dialog, ProfileUi::CreateError, move || {
                    if let Some(dialog) = dialog_weak.upgrade() {
                        dialog.destroy();
                    }
                });
            }
            Err(failure) => ctx.failed(Some(&dialog), failure),
        }
    });
}

/// The profile `made` is there. For an application both dialogs close:
/// it is used when the focus comes back to the application. Otherwise
/// NVDA asks whether to activate it now: Yes activates it and closes both,
/// No goes back to the list with the profile chosen.
fn made_profile(win: &Rc<Win>, dialog: &gtk::Window, made: String, spec: Option<String>) {
    if spec.as_deref().is_some_and(|s| s.starts_with("app:")) {
        dialog.destroy();
        return win.close(false);
    }
    let ctx = win.ctx.clone();
    let answers = [ctx.text(Ui::Yes), ctx.text(Ui::No)];
    let (title, text) = (words(&ctx, ProfileUi::ManualActivationTitle), words(&ctx, ProfileUi::ManualActivationQuestion));
    let (weak, dialog_weak, hidden) = (Rc::downgrade(win), dialog.downgrade(), dialog.downgrade());
    let name = made.clone();
    dialogs::ask(&ctx.app, Some(dialog), &title, &text, &answers, (0, 1), move |answer| {
        let Some(win) = weak.upgrade() else { return };
        let done = move |win: &Rc<Win>, closes: bool| {
            if let Some(dialog) = dialog_weak.upgrade() {
                dialog.destroy();
            }
            if closes {
                win.close(false);
            } else {
                win.added(made.clone(), spec.clone());
            }
        };
        if answer != 0 {
            return done(&win, false);
        }
        // NVDA activates the profile and closes both dialogs at once: none of
        // them has the focus again while Auri switches the profile.
        if let Some(dialog) = hidden.upgrade() {
            dialog.set_visible(false);
        }
        win.window.set_visible(false);
        let weak: Weak<Win> = Rc::downgrade(&win);
        win.ctx.link.call("profiles.activate", json!({ "name": name }), move |activated: Result<ProfileOutcome, Failure>| {
            let Some(win) = weak.upgrade() else { return };
            match activated {
                Ok(o) if o.problem.is_none() => done(&win, true),
                Ok(_) => {
                    win.window.present();
                    let again = win.clone();
                    win.tell(ProfileUi::ActivateError, move || done(&again, false));
                }
                // As for NVDA's error: the New Profile dialog goes, and the profile is in the list.
                Err(failure) => {
                    win.window.present();
                    win.ctx.failed(Some(&win.window), failure);
                    done(&win, false);
                }
            }
        });
    });
}

/// NVDA's Rename Profile dialog, the field holding `value`. An empty name
/// is refused, and the dialog comes again with the old name.
pub(super) fn rename(win: &Rc<Win>, index: usize, old: String, value: &str) {
    let ctx = win.ctx.clone();
    let (window, content) = dialog(win, &words(&ctx, ProfileUi::RenameTitle));
    let entry = field(&content, &words(&ctx, ProfileUi::NewName), value);
    let ok = {
        let (win, dialog, entry, old) = (Rc::downgrade(win), window.downgrade(), entry.downgrade(), old.clone());
        let asked = Rc::new(std::cell::Cell::new(false));
        move || {
            let (Some(win), Some(dialog), Some(entry)) = (win.upgrade(), dialog.upgrade(), entry.upgrade()) else { return };
            if !asked.replace(true) {
                renamed(&win, &dialog, index, old.clone(), entry.text().to_string());
            }
        }
    };
    ok_and_cancel(&ctx, &window, &content, ok);
    window.present();
    entry.grab_focus();
    entry.select_region(0, -1);
    crate::shown(&window);
}

/// Rename the profile, and close the dialog once the list has its new name:
/// the focus comes back to its row, which would else be said with the old one.
fn renamed(win: &Rc<Win>, dialog: &gtk::Window, index: usize, old: String, typed: String) {
    if typed.is_empty() {
        dialog.destroy();
        let weak = Rc::downgrade(win);
        return win.tell(ProfileUi::EmptyName, move || {
            if let Some(win) = weak.upgrade() {
                rename(&win, index, old.clone(), &old);
            }
        });
    }
    let (weak, dialog) = (Rc::downgrade(win), dialog.downgrade());
    let asked = json!({ "name": old, "new_name": typed });
    win.ctx.link.call("profiles.rename", asked, move |done: Result<ProfileOutcome, Failure>| {
        let close = || {
            if let Some(dialog) = dialog.upgrade() {
                dialog.destroy();
            }
        };
        let Some(win) = weak.upgrade() else { return close() };
        if !matches!(done, Ok(ProfileOutcome { name: Some(_), .. })) {
            close();
        }
        match done {
            // Renamed; what came after it could not all be saved.
            Ok(ProfileOutcome { name: Some(new), problem }) => {
                win.renamed(index, &old, new);
                close();
                match problem {
                    Some(ProfileProblem::CannotSaveTriggers) => win.tell(ProfileUi::SaveTriggersError, || {}),
                    Some(_) => win.tell(ProfileUi::RenameError, || {}),
                    None => {}
                }
            }
            Ok(ProfileOutcome { problem: Some(ProfileProblem::Exists), .. }) => win.tell(ProfileUi::Exists, || {}),
            Ok(_) => win.tell(ProfileUi::RenameError, || {}),
            Err(failure) => win.ctx.failed(Some(&win.window), failure),
        }
    });
}
