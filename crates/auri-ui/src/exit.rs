//! NVDA's exit dialog: what is to be done, asked by the key that quits Auri
//! and by Exit in the menu. Exit is chosen as it opens, so that Enter ends
//! Auri; Escape goes back.
//!
//! The dialog stays until Auri ends: closed before, the application behind
//! it would get the focus and be read once more. An Auri that could not be
//! restarted says so, and the dialog is still there for another choice.

use crate::{dialogs, Ctx, Failure};
use auri_i18n::{update_ui, Ui, UpdateUi};
use auri_protocol::ConfigDescription;
use gtk::prelude::*;
use gtk::{gdk, glib};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;

/// The setting that has the dialog shown.
const ASKS: &str = "general.show_exit_options";

/// What can be done, in NVDA's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Exit,
    Restart,
    /// While an update waits.
    InstallPending,
}

impl Action {
    fn label(self, ctx: &Ctx) -> String {
        match self {
            Action::Exit => ctx.text(Ui::ExitAction),
            Action::Restart => ctx.text(Ui::RestartAction),
            Action::InstallPending => update_ui(ctx.language.get(), UpdateUi::MenuPending),
        }
    }
}

thread_local! {
    /// The dialog, while it is open: one at a time, as NVDA's.
    static OPEN: RefCell<Option<Rc<Win>>> = const { RefCell::new(None) };
}

/// The dialog. Its handlers hold it weakly.
struct Win {
    ctx: Rc<Ctx>,
    window: gtk::Window,
    actions: Vec<Action>,
    chooser: gtk::DropDown,
}

/// Whether Auri is quit through the dialog. In secure mode there is nothing to choose.
pub fn asks(description: &ConfigDescription) -> bool {
    !description.secure && description.settings.iter().any(|s| s.key == ASKS && s.value == Value::Bool(true))
}

/// End Auri, and the interface with it.
pub fn quit(ctx: &Rc<Ctx>) {
    crate::speech_viewer::keep_place(ctx);
    let app = ctx.app.clone();
    ctx.link.call("command.run", json!({ "id": "auri.quit" }), move |_: Result<Value, Failure>| app.quit());
}

fn close() {
    if let Some(win) = OPEN.take() {
        win.window.destroy();
    }
}

pub fn open(ctx: &Rc<Ctx>, description: &ConfigDescription) {
    if let Some(win) = OPEN.with_borrow(Clone::clone) {
        win.window.present();
        ctx.close_menu();
        return;
    }
    let mut actions = vec![Action::Exit, Action::Restart];
    if description.updates.as_ref().is_some_and(|updates| updates.pending.is_some()) {
        actions.push(Action::InstallPending);
    }
    let title = ctx.text(Ui::ExitTitle);
    let window =
        gtk::Window::builder().application(&ctx.app).title(title.as_str()).resizable(false).accessible_role(gtk::AccessibleRole::Dialog).build();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(16)
        .margin_bottom(16)
        .margin_start(16)
        .margin_end(16)
        .build();
    let labels: Vec<String> = actions.iter().map(|a| a.label(ctx)).collect();
    let chooser = crate::drop_down::drop_down(&labels.iter().map(String::as_str).collect::<Vec<_>>());
    chooser.set_hexpand(true);
    let label = gtk::Label::builder().label(ctx.text(Ui::ExitQuestion)).xalign(0.0).build();
    chooser.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
    let row = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).build();
    row.append(&label);
    row.append(&chooser);
    content.append(&row);
    let closing = dialogs::closing_row();
    let button = |text: String| {
        let button = gtk::Button::builder().label(text.as_str()).build();
        button.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
        closing.append(&button);
        button
    };
    let (ok, cancel) = (button(ctx.text(Ui::Ok)), button(ctx.text(Ui::Cancel)));
    content.append(&closing);
    window.set_child(Some(&content));
    window.set_default_widget(Some(&ok));
    let win = Rc::new(Win { ctx: ctx.clone(), window: window.clone(), actions, chooser: chooser.clone() });
    let acts = dialogs::weakly(&win, |win| win.act());
    ok.connect_clicked(move |_| acts());
    cancel.connect_clicked(|_| close());
    window.connect_close_request(|_| {
        OPEN.take();
        glib::Propagation::Proceed
    });
    dialogs::keys_to(&window, &win, Win::key);
    OPEN.set(Some(win));
    window.present();
    chooser.grab_focus();
    crate::shown(&window);
    crate::opened_by_a_key(&window);
    ctx.close_menu();
}

impl Win {
    fn key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        // A list that the drop-down opened has its own Escape.
        let in_popup = gtk::prelude::GtkWindowExt::focus(&self.window).is_some_and(|w| w.ancestor(gtk::Popover::static_type()).is_some());
        if key == gdk::Key::Escape && !in_popup {
            close();
        } else if key == gdk::Key::F1 {
            crate::help::show(&self.ctx, Some(&self.window), Some(ASKS), false);
        } else if dialogs::enter_is_ok(&self.window, key, state) {
            self.act();
        } else {
            return glib::Propagation::Proceed;
        }
        glib::Propagation::Stop
    }

    /// OK: do what is chosen.
    fn act(&self) {
        match self.actions.get(self.chooser.selected() as usize) {
            Some(Action::Exit) => quit(&self.ctx),
            Some(Action::Restart) => {
                crate::speech_viewer::keep_place(&self.ctx);
                let (ctx, window) = (self.ctx.clone(), self.window.downgrade());
                self.ctx.link.call("command.run", json!({ "id": "auri.restart" }), move |asked: Result<Value, Failure>| match asked {
                    // The new Auri ends this one, and the interface with it.
                    Ok(_) | Err(Failure::Lost(_)) => {}
                    Err(failure) => ctx.failed(window.upgrade().as_ref(), failure),
                });
            }
            Some(Action::InstallPending) => {
                self.ctx.request(crate::What::UpdatePending);
                close();
            }
            None => {}
        }
    }
}

#[cfg(test)]
#[path = "exit_tests.rs"]
mod tests;
