//! Orca's notification list: the notifications Auri said, the newest first,
//! each with how long ago it came; Clear forgets them (Auri says there are
//! none) and closes the window, as Close (and Escape) does. Its title says how many there are. The window holds
//! what Auri gave it when it was opened: asked for again, the one that is
//! there is closed and a new one lists what Auri holds now.

use crate::link::Failure;
use crate::Ctx;
use auri_i18n::Ui;
use auri_protocol::NotificationsDescription;
use gtk::prelude::*;
use serde_json::Value;
use std::rc::Rc;

/// The name of the window, by which the one that is open is found.
const WINDOW_NAME: &str = "auri-notifications";

/// Ask Auri for the notifications, and list them.
pub fn open(ctx: &Rc<Ctx>) {
    let ctx = ctx.clone();
    ctx.link.clone().call("notifications.describe", Value::Null, move |described: Result<NotificationsDescription, Failure>| match described {
        Ok(description) => show(&ctx, description),
        Err(failure) => crate::not_shown(&ctx, failure),
    });
}

/// What a row says: the notification, and when it came.
fn row_text(text: &str, received: &str) -> String {
    format!("{text}, {received}")
}

fn show(ctx: &Rc<Ctx>, description: NotificationsDescription) {
    for old in ctx.app.windows().into_iter().filter(|w| w.widget_name() == WINDOW_NAME) {
        old.destroy();
    }
    let window = gtk::Window::builder()
        .application(&ctx.app)
        .name(WINDOW_NAME)
        .title(description.title.as_str())
        .default_width(600)
        .default_height(400)
        .build();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    let heading = ctx.text(Ui::Notifications);
    let label = gtk::Label::builder().label(heading.as_str()).xalign(0.0).build();
    content.append(&label);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).build();
    list.update_property(&[gtk::accessible::Property::Label(heading.as_str())]);
    list.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
    for notification in &description.notifications {
        let text = row_text(&notification.text, &notification.received);
        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&gtk::Label::builder().label(text.as_str()).xalign(0.0).wrap(true).build()));
        row.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
        list.append(&row);
    }
    content.append(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&list).build());
    let row = crate::dialogs::closing_row();
    let button = |words: String| {
        let b = gtk::Button::builder().label(words.as_str()).build();
        b.update_property(&[gtk::accessible::Property::Label(words.as_str())]);
        row.append(&b);
        b
    };
    let (clear, close) = (button(ctx.text(Ui::Clear)), button(ctx.text(Ui::Close)));
    content.append(&row);
    window.set_child(Some(&content));
    crate::dialogs::tab_past_rows(&list, close.upcast_ref(), clear.upcast_ref(), None);
    {
        let (ctx, list, window) = (ctx.clone(), list.downgrade(), window.downgrade());
        clear.connect_clicked(move |_| {
            let (list, window) = (list.clone(), window.clone());
            ctx.link.call("notifications.clear", Value::Null, move |cleared: Result<Value, Failure>| {
                if cleared.is_err() {
                    return;
                }
                if let Some(list) = list.upgrade() {
                    list.remove_all();
                }
                // As Orca's: Auri says there are none, and the window goes a second later, so that
                // the window coming back to the front does not cut that short.
                gtk::glib::timeout_add_local_once(std::time::Duration::from_secs(1), move || {
                    if let Some(window) = window.upgrade() {
                        window.destroy();
                    }
                });
            });
        });
    }
    crate::dialogs::destroys(&close, &window);
    crate::dialogs::escape_destroys(&window);
    window.present();
    // The newest, first in the list; with none, the buttons.
    match list.row_at_index(0) {
        Some(first) => {
            list.select_row(Some(&first));
            first.grab_focus();
        }
        None => {
            clear.set_sensitive(false);
            close.grab_focus();
        }
    }
    crate::shown(&window);
    // A row just made is reported before it can be read: once more when the window is active.
    crate::opened_by_a_key(&window);
}
