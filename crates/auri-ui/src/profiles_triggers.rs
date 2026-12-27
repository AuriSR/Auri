//! NVDA's Profile Triggers dialog: the triggers in a list (the current
//! application, say all, then every other application that has one, in the
//! order of the file), the profile of the one chosen in a drop-down, and
//! Close, which keeps what was chosen; Enter and Escape close it too.

use super::{words, Win};
use crate::link::Failure;
use crate::{dialogs, drop_down};
use auri_i18n::{ProfileUi, Ui};
use auri_protocol::{ProfileOutcome, TriggerInfo};
use gtk::prelude::*;
use gtk::{gdk, glib};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// One row of the list: its trigger, its words, and the profile it activates
/// (`None`: the normal configuration, which is no profile at all).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) spec: String,
    pub(crate) display: String,
    pub(crate) profile: Option<String>,
}

/// The rows of the dialog, as NVDA's: the current application (when Auri
/// knows it) and say all, then the other applications' triggers in the order
/// of the file. Other triggers are not shown.
pub(crate) fn rows(win: &Win) -> Vec<Row> {
    let d = win.described.borrow();
    let mapped = |spec: &str| d.triggers.iter().find(|t| t.spec == spec).and_then(|t| t.profile.clone());
    let mut rows = Vec::new();
    if let Some(app) = &d.application {
        let spec = format!("app:{app}");
        rows.push(Row { display: words(&win.ctx, ProfileUi::CurrentApplication { application: app }), profile: mapped(&spec), spec });
    }
    rows.push(Row { spec: "sayAll".into(), display: words(&win.ctx, ProfileUi::SayAll), profile: mapped("sayAll") });
    for t in &d.triggers {
        let Some(app) = t.spec.strip_prefix("app:") else { continue };
        if rows.iter().any(|r| r.spec == t.spec) {
            continue;
        }
        rows.push(Row {
            spec: t.spec.clone(),
            display: words(&win.ctx, ProfileUi::ApplicationTrigger { application: app }),
            profile: t.profile.clone(),
        });
    }
    rows
}

/// What the dialog keeps while it is open.
struct Triggers {
    rows: RefCell<Vec<Row>>,
    /// The choices of the drop-down: `None` the normal configuration, then the profiles.
    names: Vec<Option<String>>,
    /// The row whose profile the drop-down shows.
    at: Cell<usize>,
    /// Close was pressed, and Auri has not answered yet: it is not sent again.
    closing: Cell<bool>,
}

pub(super) fn open(win: &Rc<Win>) {
    if !win.described.borrow().writable {
        return;
    }
    let ctx = win.ctx.clone();
    let title = words(&ctx, ProfileUi::TriggersTitle);
    let window = gtk::Window::builder()
        .application(&ctx.app)
        .title(title.as_str())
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
    let names = win.names.borrow().clone();
    // A trigger of a profile that is not there is the normal configuration's, and is cleared at Close (NVDA's).
    let mut rows = rows(win);
    for row in &mut rows {
        if !names.contains(&row.profile) {
            row.profile = None;
        }
    }
    let state = Rc::new(Triggers { rows: RefCell::new(rows), names, at: Cell::new(0), closing: Cell::new(false) });
    let heading = words(&ctx, ProfileUi::TriggersList);
    let label = gtk::Label::builder().label(heading.as_str()).xalign(0.0).build();
    content.append(&label);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).activate_on_single_click(false).build();
    list.update_property(&[gtk::accessible::Property::Label(heading.as_str())]);
    list.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
    for row in state.rows.borrow().iter() {
        let item = gtk::ListBoxRow::new();
        item.set_child(Some(&gtk::Label::builder().label(row.display.as_str()).xalign(0.0).build()));
        item.update_property(&[gtk::accessible::Property::Label(row.display.as_str())]);
        list.append(&item);
    }
    content.append(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).min_content_height(120).child(&list).build());
    let choices: Vec<String> =
        state.names.iter().map(|n| words(&ctx, ProfileUi::Row { name: n.as_deref(), editing: false, manual: false, triggered: false })).collect();
    let profile = drop_down::drop_down(&choices.iter().map(String::as_str).collect::<Vec<_>>());
    let profile_text = words(&ctx, ProfileUi::Profile);
    let line = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).build();
    let profile_label = gtk::Label::builder().label(profile_text.as_str()).xalign(0.0).build();
    profile.update_property(&[gtk::accessible::Property::Label(profile_text.as_str())]);
    profile.update_relation(&[gtk::accessible::Relation::LabelledBy(&[profile_label.upcast_ref()])]);
    line.append(&profile_label);
    line.append(&profile);
    content.append(&line);
    content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let closing = dialogs::closing_row();
    let close = super::button(&ctx.text(Ui::Close), &closing);
    content.append(&closing);
    window.set_child(Some(&content));
    window.set_default_widget(Some(&close));
    dialogs::tab_past_rows(&list, close.upcast_ref(), profile.upcast_ref(), None);
    // The row chosen shows its profile.
    {
        let (state, profile) = (state.clone(), profile.downgrade());
        list.connect_row_selected(move |_, row| {
            let (Some(row), Some(profile)) = (row, profile.upgrade()) else { return };
            let at = usize::try_from(row.index()).unwrap_or(0);
            state.at.set(at);
            let shown = state.rows.borrow().get(at).and_then(|r| r.profile.clone());
            profile.set_selected(state.names.iter().position(|n| *n == shown).unwrap_or(0) as u32);
        });
    }
    // Another profile chosen: only the row in the dialog changes, until Close.
    {
        let state = state.clone();
        profile.connect_selected_notify(move |profile| {
            let chosen = state.names.get(profile.selected() as usize).cloned().flatten();
            if let Some(row) = state.rows.borrow_mut().get_mut(state.at.get()) {
                row.profile = chosen;
            }
        });
    }
    let closed = {
        let (win, dialog, state) = (Rc::downgrade(win), window.downgrade(), Rc::downgrade(&state));
        move || {
            if let (Some(win), Some(dialog), Some(state)) = (win.upgrade(), dialog.upgrade(), state.upgrade()) {
                if !state.closing.replace(true) {
                    keep(&win, &dialog, &state);
                }
            }
        }
    };
    let pressed = closed.clone();
    close.connect_clicked(move |_| pressed());
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let (closed, weak) = (closed.clone(), window.downgrade());
        keys.connect_key_pressed(move |_, key, _, state| {
            let Some(window) = weak.upgrade() else { return glib::Propagation::Proceed };
            if key == gdk::Key::Escape || dialogs::enter_is_ok(&window, key, state) {
                closed();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    window.add_controller(keys);
    window.connect_close_request(move |_| {
        closed();
        glib::Propagation::Stop
    });
    window.present();
    if let Some(first) = list.row_at_index(0) {
        list.select_row(Some(&first));
        first.grab_focus();
    }
    crate::shown(&window);
}

/// NVDA's Close: every row is given to Auri, a profile mapping its trigger
/// to it and the normal configuration taking the mapping away. Then the
/// dialog closes, after NVDA's error when the triggers could not be saved.
fn keep(win: &Rc<Win>, dialog: &gtk::Window, state: &Rc<Triggers>) {
    let rows = state.rows.borrow();
    let triggers: Vec<TriggerInfo> = rows.iter().map(|r| TriggerInfo { spec: r.spec.clone(), profile: r.profile.clone() }).collect();
    let (weak, dialog_weak, state) = (Rc::downgrade(win), dialog.downgrade(), state.clone());
    win.ctx.link.call("profiles.set-triggers", json!({ "triggers": triggers }), move |done: Result<ProfileOutcome, Failure>| {
        let Some(win) = weak.upgrade() else { return };
        let Some(dialog) = dialog_weak.upgrade() else { return };
        let gone = {
            let (win, dialog) = (Rc::downgrade(&win), dialog.downgrade());
            move || {
                if let Some(dialog) = dialog.upgrade() {
                    dialog.destroy();
                }
                // The profiles have other triggers now: what New asks about is said anew.
                if let Some(win) = win.upgrade() {
                    win.describe_again();
                }
            }
        };
        match done {
            Ok(ProfileOutcome { problem: None, .. }) => gone(),
            // Every problem of saving the triggers is NVDA's one error.
            Ok(ProfileOutcome { problem: Some(_), .. }) => {
                let ctx = &win.ctx;
                let text = words(ctx, ProfileUi::SaveTriggersError);
                dialogs::tell(&ctx.app, Some(&dialog), &ctx.text(Ui::Error), &text, &ctx.text(Ui::Ok), gone);
            }
            // The dialog stays: Close can be pressed again.
            Err(failure) => {
                state.closing.set(false);
                win.ctx.failed(Some(&dialog), failure);
            }
        }
    });
}
