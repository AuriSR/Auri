//! NVDA's browseable message: a text in a window of its own, to be read at
//! leisure by line, word and character, with a button that copies it and
//! one that closes the window (the destination of a link, NVDA+K pressed
//! twice). Escape closes it too. The window asks Auri what it shows; Copy
//! asks Auri to put its text (this window's, not the one opened last) on
//! the clipboard, and Auri says it did, as NVDA says it.

use crate::link::Failure;
use crate::Ctx;
use auri_i18n::Ui;
use auri_protocol::MessageDescription;
use gtk::prelude::*;
use serde_json::Value;
use std::rc::Rc;

/// Ask Auri for the message, and show it.
pub fn open(ctx: &Rc<Ctx>) {
    let ctx = ctx.clone();
    ctx.link.clone().call("message.describe", Value::Null, move |described: Result<MessageDescription, Failure>| match described {
        Ok(message) => show(&ctx, message),
        Err(failure) => crate::not_shown(&ctx, failure),
    });
}

fn show(ctx: &Rc<Ctx>, message: MessageDescription) {
    let window = gtk::Window::builder().application(&ctx.app).title(message.title.as_str()).default_width(520).default_height(220).build();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(16)
        .margin_bottom(16)
        .margin_start(16)
        .margin_end(16)
        .build();
    let buffer = gtk::TextBuffer::new(None);
    buffer.set_text(&message.text);
    // Read from its start, as NVDA's message is (setting the text leaves the caret at its end).
    buffer.place_cursor(&buffer.start_iter());
    // Read only, with a caret to read it by; Tab goes on to the buttons.
    let view = gtk::TextView::builder()
        .buffer(&buffer)
        .editable(false)
        .cursor_visible(true)
        .accepts_tab(false)
        .wrap_mode(gtk::WrapMode::WordChar)
        .vexpand(true)
        .build();
    let scrolled = gtk::ScrolledWindow::builder().child(&view).vexpand(true).min_content_height(80).build();
    content.append(&scrolled);
    let row = crate::dialogs::closing_row();
    let button = |words: String| {
        let b = gtk::Button::builder().label(words.as_str()).build();
        b.update_property(&[gtk::accessible::Property::Label(words.as_str())]);
        row.append(&b);
        b
    };
    let (copy, close) = (button(ctx.text(Ui::Copy)), button(ctx.text(Ui::Close)));
    content.append(&row);
    window.set_child(Some(&content));
    {
        let (ctx, text) = (ctx.clone(), message.text.clone());
        copy.connect_clicked(move |_| ctx.link.call("message.copy", serde_json::json!({ "text": text }), |_: Result<Value, Failure>| {}));
    }
    crate::dialogs::destroys(&close, &window);
    crate::dialogs::escape_destroys(&window);
    window.present();
    view.grab_focus();
    crate::shown(&window);
}
