//! Auri Agent's chat: what the user asked, each step the agent did, and
//! what it answered, with a field to ask the next thing in.
//!
//! The agent works in the window that is in front, so the chat goes as
//! soon as a message is sent: the application the user came from has the
//! keyboard again, and the agent acts in it. What it does and answers is
//! spoken; the chat, opened again, shows all of it, and a message written
//! then goes on with the same conversation. The conversation is Auri's:
//! the window only shows it, and asks for what is new over a connection of
//! its own (a request that waits would hold up every other one).

use crate::link::{Failure, Link};
use crate::{dialogs, Ctx};
use auri_i18n::{agent_ui, AgentUi, Ui};
use auri_protocol::{method, AgentEntry, AgentEntryKind, AgentState};
use gtk::prelude::*;
use gtk::{gdk, glib};
use serde_json::{json, Value};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// How long one request waits for something new in the chat.
pub(crate) const WAIT: Duration = Duration::from_secs(20);
/// How much longer than that Auri may take to answer it.
pub(crate) const SLACK: Duration = Duration::from_secs(5);

/// The window. The interface holds it while it is shown; its handlers hold it weakly.
pub(crate) struct Win {
    ctx: Rc<Ctx>,
    window: gtk::Window,
    view: gtk::TextView,
    entry: gtk::Entry,
    send: gtk::Button,
    stop: gtk::Button,
    new: gtk::Button,
    status: gtk::Label,
    /// The connection what is new is waited for over.
    link: Link,
    /// What of Auri's chat the window shows: the conversation, its last entry, the state's number.
    conversation: Cell<u64>,
    last: Cell<u64>,
    revision: Cell<u64>,
    /// Auri has more of the chat than one answer held: the rest is asked for at once.
    more: Cell<bool>,
    /// Whether a message can be sent now: the agent is ready and works on nothing.
    ready: Cell<bool>,
}

/// Show the chat as Auri has it; one that is shown comes to the front.
/// With the agent turned off, a message says so instead.
pub fn open(ctx: &Rc<Ctx>) {
    if let Some(win) = ctx.agent_chat.borrow().as_ref() {
        crate::front::bring(&win.window);
        win.entry.grab_focus();
        return;
    }
    let ctx = ctx.clone();
    ctx.link.clone().call(method::AGENT_STATE, Value::Null, move |state: Result<AgentState, Failure>| match state {
        Ok(state) if !state.enabled => {
            let title = agent_ui(ctx.language.get(), AgentUi::ChatTitle);
            dialogs::tell(&ctx.app, None, &title, &state.unready, &ctx.text(Ui::Ok), || {});
        }
        Ok(state) => {
            // Asked for twice before Auri answered: one window.
            if ctx.agent_chat.borrow().is_some() {
                return;
            }
            let win = make(&ctx, Link::start(|_| {}));
            win.take(&state);
            win.window.present();
            win.entry.grab_focus();
            crate::opened_by_a_key(&win.window);
            crate::shown(&win.window);
            poll(&win);
        }
        Err(failure) => crate::not_shown(&ctx, failure),
    });
}

fn make(ctx: &Rc<Ctx>, link: Link) -> Rc<Win> {
    let words = |text| agent_ui(ctx.language.get(), text);
    let window = gtk::Window::builder().application(&ctx.app).title(words(AgentUi::ChatTitle)).default_width(640).default_height(460).build();
    let all = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    // What was said: read only, with a caret to read it by; Tab goes on to the message.
    let conversation = words(AgentUi::Conversation);
    let view = gtk::TextView::builder().editable(false).cursor_visible(true).accepts_tab(false).wrap_mode(gtk::WrapMode::WordChar).build();
    view.update_property(&[gtk::accessible::Property::Label(conversation.as_str())]);
    let heading = gtk::Label::builder().label(conversation.as_str()).xalign(0.0).build();
    view.update_relation(&[gtk::accessible::Relation::LabelledBy(&[heading.upcast_ref()])]);
    all.append(&heading);
    all.append(&gtk::ScrolledWindow::builder().child(&view).vexpand(true).min_content_height(200).build());
    let message = words(AgentUi::Message);
    let entry = gtk::Entry::builder().hexpand(true).build();
    let label = gtk::Label::builder().label(message.as_str()).use_underline(true).mnemonic_widget(&entry).xalign(0.0).build();
    entry.update_property(&[gtk::accessible::Property::Label(message.replace(['_', ':'], "").as_str())]);
    all.append(&label);
    all.append(&entry);
    let buttons = dialogs::closing_row();
    let button = |text: AgentUi<'static>| {
        let text = words(text);
        let b = gtk::Button::with_mnemonic(&text);
        b.update_property(&[gtk::accessible::Property::Label(text.replace('_', "").as_str())]);
        buttons.append(&b);
        b
    };
    let (send, stop, new) = (button(AgentUi::Send), button(AgentUi::Stop), button(AgentUi::NewConversation));
    all.append(&buttons);
    // Who is asked, or why nobody can be; also what the message field is described with.
    let status = gtk::Label::builder().xalign(0.0).wrap(true).build();
    all.append(&status);
    window.set_child(Some(&all));
    let win = Rc::new(Win {
        ctx: ctx.clone(),
        window,
        view,
        entry,
        send,
        stop,
        new,
        status,
        link,
        conversation: Cell::new(0),
        last: Cell::new(0),
        revision: Cell::new(0),
        more: Cell::new(false),
        ready: Cell::new(false),
    });
    win.entry.connect_activate(weakly(&win, |win| win.send_message()));
    win.send.connect_clicked(weakly(&win, |win| win.send_message()));
    win.stop.connect_clicked(weakly(&win, |win| win.ask(method::AGENT_STOP)));
    win.new.connect_clicked(weakly(&win, |win| {
        win.ask(method::AGENT_NEW);
        win.entry.grab_focus();
    }));
    // Escape closes it, as it closes Auri's other windows.
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let window = win.window.downgrade();
        keys.connect_key_pressed(move |_, key, _, _| match window.upgrade() {
            Some(window) if key == gdk::Key::Escape => {
                window.close();
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        });
    }
    win.window.add_controller(keys);
    {
        let ctx = Rc::downgrade(ctx);
        win.window.connect_close_request(move |_| {
            if let Some(ctx) = ctx.upgrade() {
                ctx.agent_chat.borrow_mut().take();
            }
            glib::Propagation::Proceed
        });
    }
    *ctx.agent_chat.borrow_mut() = Some(win.clone());
    win
}

/// A handler of a widget of the window: it holds the window weakly.
fn weakly<W>(win: &Rc<Win>, act: impl Fn(&Rc<Win>) + 'static) -> impl Fn(&W) + 'static {
    let weak = Rc::downgrade(win);
    move |_| {
        if let Some(win) = weak.upgrade() {
            act(&win);
        }
    }
}

/// Wait for what is new in the chat, show it, and wait again; until the window is gone.
fn poll(win: &Rc<Win>) {
    let weak = Rc::downgrade(win);
    let asked = json!({
        "since": win.last.get(),
        "conversation": win.conversation.get(),
        "revision": win.revision.get(),
        "wait_ms": if win.more.get() { 0 } else { WAIT.as_millis() as u64 },
    });
    win.link.call_within(method::AGENT_STATE, asked, WAIT + SLACK, move |state: Result<AgentState, Failure>| {
        let Some(win) = weak.upgrade() else { return };
        // A window that was closed meanwhile shows nothing more.
        if !win.ctx.agent_chat.borrow().as_ref().is_some_and(|shown| Rc::ptr_eq(shown, &win)) {
            return;
        }
        match state {
            // Turned off in the settings while it was shown: there is nothing to ask.
            Ok(state) if !state.enabled => win.window.close(),
            Ok(state) => {
                win.take(&state);
                poll(&win);
            }
            Err(_) => win.window.close(),
        }
    });
}

/// A line of the chat, as it is shown.
fn line(ctx: &Ctx, entry: &AgentEntry) -> String {
    let text = entry.text.as_str();
    match entry.kind {
        AgentEntryKind::User => agent_ui(ctx.language.get(), AgentUi::You { text }),
        AgentEntryKind::Agent => agent_ui(ctx.language.get(), AgentUi::Agent { text }),
        AgentEntryKind::Step => agent_ui(ctx.language.get(), AgentUi::Step { text }),
        AgentEntryKind::Notice => text.to_string(),
    }
}

impl Win {
    /// Show what Auri says the chat is now.
    fn take(&self, state: &AgentState) {
        let words = |text| agent_ui(self.ctx.language.get(), text);
        let buffer = self.view.buffer();
        // Another conversation: what is shown is of the one before.
        if self.conversation.replace(state.conversation) != state.conversation {
            buffer.set_text("");
            self.last.set(0);
        }
        // Where the newest answer starts: the caret is put there, so that reading on from it reads the answer.
        let mut answer_at = None;
        for entry in state.entries.iter().filter(|entry| entry.number > self.last.get()) {
            let mut end = buffer.end_iter();
            if matches!(entry.kind, AgentEntryKind::Agent | AgentEntryKind::Notice) {
                answer_at = Some(end.offset());
            }
            buffer.insert(&mut end, &format!("{}\n", line(&self.ctx, entry)));
        }
        self.last.set(state.last.max(self.last.get()));
        self.revision.set(state.revision);
        self.more.set(state.more);
        // Not while the text is being read: the caret is the reader's then.
        if let Some(at) = answer_at.filter(|_| !self.view.has_focus()) {
            buffer.place_cursor(&buffer.iter_at_offset(at));
            self.view.scroll_mark_onscreen(&buffer.get_insert());
        }
        let status = match (state.working, state.unready.is_empty()) {
            (true, _) => words(AgentUi::WorkingStatus),
            (false, true) => words(AgentUi::Asking { provider: &state.provider, model: &state.model }),
            (false, false) => state.unready.clone(),
        };
        if self.status.text() != status {
            self.status.set_text(&status);
            self.entry.update_property(&[gtk::accessible::Property::Description(status.as_str())]);
        }
        self.ready.set(!state.working && state.unready.is_empty());
        self.send.set_sensitive(self.ready.get());
        // The focus is not left on a button that can no longer be pressed.
        for (button, usable) in [(&self.stop, state.working), (&self.new, !state.working)] {
            if !usable && button.has_focus() {
                self.entry.grab_focus();
            }
            button.set_sensitive(usable);
        }
    }

    fn ask(&self, method: &'static str) {
        self.ctx.link.call(method, Value::Null, |_: Result<Value, Failure>| {});
    }

    /// Send what the message field holds, and leave the screen to the agent.
    /// While the agent cannot take it (it works on something, no key is
    /// kept) it is sent all the same: Auri says why nothing comes of it,
    /// and the window stays with the message in it.
    fn send_message(&self) {
        let text = self.entry.text().trim().to_string();
        if text.is_empty() {
            return;
        }
        self.ctx.link.call(method::AGENT_SEND, json!({ "text": text }), |_: Result<Value, Failure>| {});
        if self.ready.get() {
            self.window.close();
        }
    }
}

#[cfg(test)]
#[path = "agent_tests.rs"]
mod tests;
