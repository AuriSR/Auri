//! Looking for text in a page: the Find dialog of the established Windows
//! screen reader (its cursor manager's `FindDialog`), and its message that
//! a text was not found.
//!
//! "Type the text you wish to find", with what was looked for last in it;
//! with the search history on, Up and Down go through the texts looked for,
//! the latest first, as they go through the list of the combo box of that
//! screen reader. GTK 4 has no combo box that text can be typed into and
//! that a screen reader can read (a field given the role of one is read
//! without its text), so the field is a text field. "Case sensitive",
//! ticked as it was last time. OK and Cancel. On OK the window goes, and
//! Auri looks for the text once the page has the focus again.
//!
//! There is one at a time: asked for again while it is open, or before
//! Auri's first answer came, the window that is there starts again from
//! what Auri says now and comes to the front, as that screen reader's find
//! dialog is pointed at the new request (its `_retarget`).

use crate::link::Failure;
use crate::{dialogs, Ctx};
use auri_i18n::{Message, Ui};
use auri_protocol::{FindDescription, MAX_FIND_CHARS};
use gtk::prelude::*;
use gtk::{gdk, glib};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;

pub struct Win {
    ctx: Rc<Ctx>,
    pub(crate) window: gtk::Window,
    pub(crate) text: gtk::Entry,
    pub(crate) case_sensitive: gtk::CheckButton,
    /// The texts looked for, the latest first; `None` when the history is off.
    history: RefCell<Option<Vec<String>>>,
}

/// Close the window without looking for anything.
pub fn close(ctx: &Rc<Ctx>) {
    let open = ctx.find.borrow_mut().take();
    if let Some(win) = open {
        win.window.destroy();
    }
}

pub fn open(ctx: &Rc<Ctx>) {
    let ctx = ctx.clone();
    ctx.link.clone().call("find.describe", Value::Null, move |described: Result<FindDescription, Failure>| match described {
        Ok(description) => {
            // Asked for while it is open, or while it was being opened: the
            // window that is there starts again from what Auri says now.
            let open = ctx.find.borrow().clone();
            let win = match open {
                Some(win) => {
                    win.retarget(description);
                    win
                }
                None => {
                    let win = make(&ctx, description);
                    *ctx.find.borrow_mut() = Some(win.clone());
                    crate::focus_again_when_active(&win.window);
                    win
                }
            };
            crate::front::bring(&win.window);
            // The text is chosen as the field gets the focus: typing replaces it.
            win.text.grab_focus();
            crate::shown(&win.window);
        }
        Err(failure) => {
            // A window that is open no longer starts from what Auri has.
            close(&ctx);
            crate::not_shown(&ctx, failure);
        }
    });
}

/// The message that the text looked for last was not found.
pub fn not_found(ctx: &Rc<Ctx>) {
    let ctx = ctx.clone();
    ctx.link.clone().call("find.describe", Value::Null, move |described: Result<FindDescription, Failure>| match described {
        Ok(description) => {
            let text = auri_i18n::text(ctx.language.get(), &Message::NotFound { text: &description.text });
            dialogs::tell(&ctx.app, None, &ctx.text(Ui::NoMatches), &text, &ctx.text(Ui::Ok), || {});
        }
        Err(failure) => crate::not_shown(&ctx, failure),
    });
}

pub(crate) fn make(ctx: &Rc<Ctx>, description: FindDescription) -> Rc<Win> {
    let window = gtk::Window::builder()
        .application(&ctx.app)
        .title(ctx.text(Ui::FindTitle).as_str())
        .resizable(false)
        .accessible_role(gtk::AccessibleRole::Dialog)
        .build();
    let all = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(16)
        .margin_bottom(16)
        .margin_start(16)
        .margin_end(16)
        .build();
    let prompt = auri_i18n::text(ctx.language.get(), &Message::FindPrompt);
    let label = gtk::Label::builder().label(prompt.as_str()).xalign(0.0).build();
    // No more than Auri looks for.
    let text = gtk::Entry::builder().max_length(MAX_FIND_CHARS as i32).text(description.text.as_str()).width_chars(40).build();
    text.update_property(&[gtk::accessible::Property::Label(prompt.as_str())]);
    text.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
    all.append(&label);
    all.append(&text);
    let case_label = ctx.text(Ui::CaseSensitive);
    let case_sensitive = gtk::CheckButton::with_label(&case_label);
    case_sensitive.update_property(&[gtk::accessible::Property::Label(case_label.as_str())]);
    case_sensitive.set_active(description.case_sensitive);
    all.append(&case_sensitive);
    let buttons = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).halign(gtk::Align::End).build();
    let button = |words: String| {
        let b = gtk::Button::builder().label(words.as_str()).build();
        b.update_property(&[gtk::accessible::Property::Label(words.as_str())]);
        buttons.append(&b);
        b
    };
    let (ok, cancel) = (button(ctx.text(Ui::Ok)), button(ctx.text(Ui::Cancel)));
    all.append(&buttons);
    window.set_child(Some(&all));
    window.set_default_widget(Some(&ok));

    let history = RefCell::new(description.history);
    let win = Rc::new(Win { ctx: ctx.clone(), window: window.clone(), text: text.clone(), case_sensitive, history });
    // The interface holds the window while it is open; its handlers hold it weakly.
    let looked = dialogs::weakly(&win, |win| win.look());
    ok.connect_clicked(move |_| looked());
    let cancelled = dialogs::weakly(&win, |win| win.close());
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
    dialogs::keys_to(&window, &win, |win, key, state| win.key(key, state));
    win
}

/// `window` goes: the interface no longer has it, and a request to look for text makes another.
fn forget(ctx: &Ctx, window: &gtk::Window) {
    let mine = ctx.find.borrow().as_ref().is_some_and(|open| open.window == *window);
    if mine {
        ctx.find.borrow_mut().take();
    }
}

impl Win {
    /// Close this window, without looking for anything.
    fn close(&self) {
        forget(&self.ctx, &self.window);
        self.window.destroy();
    }

    /// Start again from what Auri says now: the text looked for last,
    /// chosen, the capitals as they counted then, and the history.
    fn retarget(&self, description: FindDescription) {
        self.case_sensitive.set_active(description.case_sensitive);
        *self.history.borrow_mut() = description.history;
        self.text.set_text(&description.text);
        self.text.select_region(0, -1);
    }

    /// OK: the window goes, and Auri looks for the text in the page.
    pub(crate) fn look(self: &Rc<Self>) {
        let asked = json!({ "text": self.text.text().as_str(), "case_sensitive": self.case_sensitive.is_active() });
        let ctx = self.ctx.clone();
        self.close();
        ctx.link.clone().call("find.run", asked, move |done: Result<Value, Failure>| {
            if let Err(failure) = done {
                ctx.failed(None, failure);
            }
        });
    }

    /// Down and Up in a field with a history: the text looked for before (or
    /// after) the one the field shows, as in a list that holds them, the
    /// latest first; from a text that is not in it, Down goes to the latest.
    /// No further than either end. The text that comes is chosen, and said:
    /// a screen reader is not told of a text that changes by itself.
    pub(crate) fn through_history(&self, older: bool) -> bool {
        let history = self.history.borrow();
        let Some(history) = history.as_ref().filter(|h| !h.is_empty()) else { return false };
        let shown = self.text.text().to_string();
        let next = match (history.iter().position(|h| *h == shown), older) {
            (None, true) => 0,
            (None, false) => return true,
            (Some(at), true) => (at + 1).min(history.len() - 1),
            (Some(at), false) => at.saturating_sub(1),
        };
        if history[next] != shown {
            self.text.set_text(&history[next]);
            self.text.select_region(0, -1);
            self.text.announce(&history[next], gtk::AccessibleAnnouncementPriority::Medium);
        }
        true
    }

    fn key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        if state.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK) {
            return glib::Propagation::Proceed;
        }
        let focus = gtk::prelude::GtkWindowExt::focus(&self.window);
        let in_text = focus.as_ref().is_some_and(|w| w == self.text.upcast_ref::<gtk::Widget>() || w.is_ancestor(&self.text));
        match key {
            gdk::Key::Escape => {
                self.close();
                glib::Propagation::Stop
            }
            gdk::Key::Return | gdk::Key::KP_Enter => {
                // On a button Enter presses it; everywhere else it is OK.
                if focus.as_ref().is_some_and(crate::enter_presses) {
                    return glib::Propagation::Proceed;
                }
                self.look();
                glib::Propagation::Stop
            }
            gdk::Key::Down | gdk::Key::KP_Down | gdk::Key::Up | gdk::Key::KP_Up if in_text => {
                let older = matches!(key, gdk::Key::Down | gdk::Key::KP_Down);
                if self.through_history(older) {
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            }
            _ => glib::Propagation::Proceed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn described(text: &str, history: Option<&[&str]>) -> FindDescription {
        FindDescription { text: text.into(), case_sensitive: true, history: history.map(|h| h.iter().map(|t| t.to_string()).collect()) }
    }

    #[test]
    fn a_closed_window_to_find_text_leaves_nothing_in_memory() {
        crate::testing::with_toolkit(|| {
            let (ctx, _asked) = crate::testing::interface();
            let win = make(&ctx, described("typing", Some(&["typing", "Modes"])));
            *ctx.find.borrow_mut() = Some(win.clone());
            win.window.present();
            let widgets = crate::testing::everything_in(&win.window);
            let weak = Rc::downgrade(&win);
            drop(win);
            close(&ctx);
            assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new(), "what a closed window to find text left");
            assert!(weak.upgrade().is_none());
        });
    }

    #[test]
    fn the_window_starts_with_what_was_looked_for_last_and_goes_through_the_history() {
        crate::testing::with_toolkit(|| {
            let (ctx, _asked) = crate::testing::interface();
            let win = make(&ctx, described("typing", Some(&["typing", "Modes", "Links"])));
            assert_eq!((win.text.text().as_str(), win.case_sensitive.is_active()), ("typing", true));
            // The field shows the latest: Down goes on to the one before it.
            assert!(win.through_history(true));
            assert_eq!(win.text.text().as_str(), "Modes");
            assert!(win.through_history(true) && win.through_history(true));
            assert_eq!(win.text.text().as_str(), "Links", "no further than the oldest");
            assert!(win.through_history(false));
            assert_eq!(win.text.text().as_str(), "Modes");
            // From what was typed, Down goes to the latest, Up nowhere.
            win.text.set_text("mo");
            assert!(win.through_history(false));
            assert_eq!(win.text.text().as_str(), "mo");
            assert!(win.through_history(true));
            assert_eq!(win.text.text().as_str(), "typing", "the latest first");
            win.window.destroy();
            // Without a history the arrows are the field's own.
            let win = make(&ctx, described("", None));
            assert!(!win.through_history(true));
            win.window.destroy();
        });
    }

    #[test]
    fn ok_closes_the_window_and_asks_auri_to_look_for_the_text() {
        crate::testing::with_toolkit(|| {
            let (ctx, asked) = crate::testing::interface();
            let win = make(&ctx, described("", Some(&[])));
            *ctx.find.borrow_mut() = Some(win.clone());
            win.text.set_text("Typing");
            win.look();
            assert!(ctx.find.borrow().is_none(), "the window goes first");
            let job = asked.try_recv().expect("Auri is asked");
            assert_eq!(job.method(), "find.run");
            assert_eq!(job.params(), &json!({ "text": "Typing", "case_sensitive": true }));
        });
    }

    #[test]
    fn asked_for_again_the_one_window_starts_from_what_auri_says_now() {
        crate::testing::with_toolkit(|| {
            let (ctx, asked) = crate::testing::interface();
            let told = |description: FindDescription| Ok(serde_json::to_value(description).unwrap());
            // Twice before Auri answers: Auri is asked twice, and there is one window.
            open(&ctx);
            open(&ctx);
            let (first, second) = (asked.try_recv().expect("Auri is asked"), asked.try_recv().expect("and asked again"));
            first.answer(told(described("typing", Some(&["typing"]))));
            let win = ctx.find.borrow().clone().expect("the window");
            // What was typed in it gives way to what Auri says now.
            win.text.set_text("half typed");
            second.answer(told(FindDescription {
                text: "Modes".into(),
                case_sensitive: false,
                history: Some(vec!["Modes".into(), "typing".into()]),
            }));
            assert!(ctx.find.borrow().as_ref().is_some_and(|open| Rc::ptr_eq(open, &win)), "one window");
            assert_eq!((win.text.text().as_str(), win.case_sensitive.is_active()), ("Modes", false));
            assert!(win.through_history(true));
            assert_eq!(win.text.text().as_str(), "typing", "the history Auri gave now");
            // No more is taken than Auri looks for.
            win.text.set_text(&"x".repeat(MAX_FIND_CHARS + 50));
            assert_eq!(win.text.text().chars().count(), MAX_FIND_CHARS);
            win.look();
            assert!(ctx.find.borrow().is_none(), "the window goes");
            assert_eq!(asked.try_recv().expect("Auri looks").method(), "find.run");
        });
    }
}
