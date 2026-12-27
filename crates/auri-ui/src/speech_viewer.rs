//! NVDA's speech viewer: a window that shows what Auri says, one utterance
//! a line, as it says it, and NVDA's check box that shows it when Auri
//! starts. It comes up without taking the keyboard (on X11; elsewhere as
//! the desktop puts up a window); brought to the front, its check box has
//! the focus, as NVDA's has. While its text has the focus, or the pointer
//! is over it, nothing is added, so that it can be read: what is said then
//! is not shown, as in NVDA. A lock screen clears it, and its check box
//! cannot be changed while one is up. It closes when the viewer is turned
//! off, and closing it turns the viewer off. As it closes, or Auri exits,
//! its place and size are kept, and it opens at them again
//! (`speech_viewer_place`), as NVDA's does; not on the login screen, where
//! nothing is written.
//!
//! What is said is waited for over a connection of its own: a request that
//! waits would hold up every other request of the interface.

use crate::link::{Failure, Link};
use crate::speech_viewer_place as place;
use crate::Ctx;
use auri_i18n::Ui;
use auri_protocol::{method, ConfigDescription, SpeechViewerPage};
use gtk::prelude::*;
use serde_json::{json, Value};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

/// The setting of its check box.
const AT_STARTUP: &str = "speech_viewer.show_at_startup";
/// How long one request waits for something to be said.
const WAIT: Duration = Duration::from_secs(20);
/// How much longer than that Auri may take to answer it.
const SLACK: Duration = Duration::from_secs(5);
/// The signal Auri asks its interface to end with (Linux's number).
const SIGTERM: i32 = 15;

/// The window. The interface holds it while it is shown; its handlers hold it weakly.
pub(crate) struct Win {
    ctx: Rc<Ctx>,
    window: gtk::Window,
    view: gtk::TextView,
    check: gtk::CheckButton,
    /// Whether the pointer is over the text.
    pointer: gtk::EventControllerMotion,
    /// The connection what is said is waited for over.
    link: Link,
    /// The time the viewer was turned on that it shows; `None` until Auri said.
    generation: Cell<Option<u64>>,
    /// It was asked for again while it was shown: an answer that the viewer
    /// is off may have been given before it was turned on again.
    asked_again: Cell<bool>,
    /// The file its place and size are kept in; none on the login screen.
    keep: Option<PathBuf>,
    /// What keeps its place when Auri ends the interface while it is shown.
    on_end: Cell<Option<gtk::glib::SourceId>>,
}

impl Drop for Win {
    fn drop(&mut self) {
        if let Some(id) = self.on_end.take() {
            id.remove();
        }
    }
}

/// Keep the viewer's place, if it is shown: Auri exits.
pub fn keep_place(ctx: &Ctx) {
    if let Some(win) = ctx.speech_viewer.borrow().as_ref() {
        win.keep_place();
    }
}

/// Show the viewer, unless it is shown already: then it stays, and goes on
/// showing what is said even if it was turned off and on again meanwhile.
pub fn open(ctx: &Rc<Ctx>, description: &ConfigDescription) {
    if let Some(win) = ctx.speech_viewer.borrow().as_ref() {
        win.asked_again.set(true);
        return;
    }
    let at_startup = description.settings.iter().find(|s| s.key == AT_STARTUP).and_then(|s| s.value.as_bool()).unwrap_or(false);
    let keep = if description.secure { None } else { place::file() };
    let win = make(ctx, at_startup, Link::start(|_| {}), keep);
    show_without_keyboard(&win.window);
    poll(&win, None, false);
}

fn make(ctx: &Rc<Ctx>, at_startup: bool, link: Link, keep: Option<PathBuf>) -> Rc<Win> {
    let window = gtk::Window::builder().application(&ctx.app).title(ctx.text(Ui::SpeechViewerTitle)).default_width(520).default_height(320).build();
    // Where it was when it closed, on the displays it was on then.
    let kept = keep.as_deref().and_then(place::load).filter(|p| p.fits(&place::displays(&WidgetExt::display(&window))));
    if let Some(kept) = kept {
        place::restore(&window, &kept);
    }
    let content =
        gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).margin_top(6).margin_bottom(6).margin_start(6).margin_end(6).build();
    // Read only, with a caret to read it by; Tab goes on to the check box.
    let view = gtk::TextView::builder().editable(false).cursor_visible(true).accepts_tab(false).wrap_mode(gtk::WrapMode::WordChar).build();
    let scrolled = gtk::ScrolledWindow::builder().child(&view).vexpand(true).min_content_height(120).build();
    let pointer = gtk::EventControllerMotion::new();
    scrolled.add_controller(pointer.clone());
    let check = gtk::CheckButton::with_mnemonic(&ctx.text(Ui::SpeechViewerAtStartup));
    check.set_active(at_startup);
    content.append(&scrolled);
    content.append(&check);
    window.set_child(Some(&content));
    {
        let ctx = ctx.clone();
        check.connect_toggled(move |check| {
            ctx.link.call(method::CONFIG_SET, json!({ "values": { AT_STARTUP: check.is_active() } }), |_: Result<Value, Failure>| {});
        });
    }
    // Brought to the front, its check box has the focus: it says what the
    // window is for, and how to stop it from coming up.
    {
        let check = check.downgrade();
        window.connect_is_active_notify(move |window| {
            if let (true, Some(check)) = (window.is_active(), check.upgrade()) {
                check.grab_focus();
            }
        });
    }
    let win = Rc::new(Win {
        ctx: ctx.clone(),
        window,
        view,
        check,
        pointer,
        link,
        generation: Cell::new(None),
        asked_again: Cell::new(false),
        keep,
        on_end: Cell::new(None),
    });
    // Auri ends its interface as it exits: the place is kept then too, as
    // NVDA keeps it as it exits.
    {
        let weak = Rc::downgrade(&win);
        let id = glib_unix::unix_signal_add_local(SIGTERM, move || {
            if let Some(win) = weak.upgrade() {
                win.keep_place();
                win.ctx.app.quit();
            }
            gtk::glib::ControlFlow::Continue
        });
        win.on_end.set(Some(id));
    }
    // Closed, it turns the viewer off.
    {
        let weak = Rc::downgrade(&win);
        win.window.connect_close_request(move |_| {
            if let Some(win) = weak.upgrade() {
                win.keep_place();
                win.ctx.link.call(method::SPEECH_VIEWER_SET, json!({ "shown": false }), |_: Result<Value, Failure>| {});
                win.ctx.speech_viewer.borrow_mut().take();
            }
            gtk::glib::Propagation::Proceed
        });
    }
    *ctx.speech_viewer.borrow_mut() = Some(win.clone());
    win
}

/// Shown without the keyboard, as NVDA's: the user goes on where they were.
/// On X11 a window whose user time is 0 is not given the focus as it comes
/// up (the window manager specification's `_NET_WM_USER_TIME`).
fn show_without_keyboard(window: &gtk::Window) {
    WidgetExt::realize(window);
    if let Some(surface) = window.surface().and_downcast::<gdk_x11::X11Surface>() {
        surface.set_user_time(0);
    }
    window.set_visible(true);
}

/// Wait for what is said after `since`, show it, and wait again.
fn poll(win: &Rc<Win>, since: Option<u64>, locked: bool) {
    ask(win, since, locked, WAIT);
}

fn ask(win: &Rc<Win>, since: Option<u64>, locked: bool, wait: Duration) {
    let weak = Rc::downgrade(win);
    let asked = json!({ "since": since, "locked": locked, "generation": win.generation.get(), "wait_ms": wait.as_millis() as u64 });
    win.link.call_within(method::SPEECH_VIEWER_GET, asked, wait + SLACK, move |page: Result<SpeechViewerPage, Failure>| {
        let Some(win) = weak.upgrade() else { return };
        match page {
            Ok(page) if page.shown => {
                win.asked_again.set(false);
                // Turned off and on again: what it showed is of before, as NVDA's new window would not show it.
                if win.generation.replace(Some(page.generation)).is_some_and(|g| g != page.generation) {
                    win.view.buffer().set_text("");
                }
                win.take(&page, locked);
                poll(&win, Some(page.last), page.locked);
            }
            // Off, as said before it was asked for again: whether it is on now is asked at once.
            Ok(_) if win.asked_again.replace(false) => ask(&win, since, locked, Duration::ZERO),
            // Turned off: there is nothing more to show.
            Ok(_) => {
                win.keep_place();
                win.ctx.speech_viewer.borrow_mut().take();
                win.window.destroy();
            }
            // Not answered: the window goes, and Auri is told it is off, as when it is closed, so
            // that the menu and the command do not find it on with no window.
            Err(_) => {
                win.keep_place();
                win.ctx.link.call(method::SPEECH_VIEWER_SET, json!({ "shown": false }), |_: Result<Value, Failure>| {});
                win.ctx.speech_viewer.borrow_mut().take();
                win.window.destroy();
            }
        }
    });
}

impl Win {
    /// Keep where it is and how big, as it closes.
    fn keep_place(&self) {
        let (Some(path), Some(now)) = (&self.keep, place::of(&self.window)) else { return };
        if let Err(e) = place::save(path, &now) {
            eprintln!("auri-ui: the speech viewer's place could not be kept in {}: {e}", path.display());
        }
    }

    fn take(&self, page: &SpeechViewerPage, was_locked: bool) {
        let buffer = self.view.buffer();
        if page.locked && !was_locked {
            buffer.set_text("");
        }
        self.check.set_sensitive(!page.locked);
        // Nothing is added while the text is being read, as in NVDA.
        if page.said.is_empty() || self.view.has_focus() || self.pointer.contains_pointer() {
            return;
        }
        let mut end = buffer.end_iter();
        for said in &page.said {
            buffer.insert(&mut end, &format!("{said}\n"));
        }
        // The newest in sight, and the caret at it, as NVDA's text is.
        buffer.place_cursor(&buffer.end_iter());
        self.view.scroll_mark_onscreen(&buffer.get_insert());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_is_shown_a_lock_screen_clears_it_and_turned_off_it_closes() {
        crate::testing::with_toolkit(|| {
            let (ctx, asked) = crate::testing::interface();
            let (link, waits) = Link::recording();
            let win = make(&ctx, true, link, None);
            show_without_keyboard(&win.window);
            poll(&win, None, false);
            let next = || waits.try_recv().expect("it waits for what is said");
            let page =
                |locked: bool, said: &[&str], last: u64| Ok(json!({ "shown": true, "locked": locked, "generation": 1, "said": said, "last": last }));
            let text = |win: &Win| {
                let b = win.view.buffer();
                b.text(&b.start_iter(), &b.end_iter(), false).to_string()
            };
            let first = next();
            assert_eq!(first.params()["since"], Value::Null, "from when it was turned on");
            first.answer(page(false, &["speech viewer enabled", "Firefox"], 5));
            assert_eq!(text(&win), "speech viewer enabled\nFirefox\n");
            let second = next();
            assert_eq!((second.params()["since"].clone(), second.params()["generation"].clone()), (json!(5), json!(1)));
            // A lock screen comes: what was shown before is gone, and the check box cannot be changed.
            second.answer(page(true, &["Password"], 6));
            assert_eq!((text(&win), win.check.is_sensitive()), ("Password\n".to_string(), false));
            let third = next();
            assert_eq!(third.params()["locked"], json!(true));
            third.answer(page(false, &["Desktop"], 7));
            assert_eq!((text(&win), win.check.is_sensitive()), ("Password\nDesktop\n".to_string(), true));
            // Its check box is the setting.
            assert!(crate::testing::calls(&asked).is_empty());
            win.check.set_active(false);
            assert_eq!(crate::testing::calls(&asked), vec![("config.set".to_string(), json!({ "values": { AT_STARTUP: false } }))]);
            // Turned off: it closes, and is let go.
            let widgets = crate::testing::everything_in(&win.window);
            next().answer(Ok(json!({ "shown": false, "locked": false, "said": [], "last": 7 })));
            assert!(ctx.speech_viewer.borrow().is_none());
            drop(win);
            assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new());
            assert!(waits.try_recv().is_err(), "nothing more is waited for");
        });
    }

    #[test]
    fn turned_off_and_on_again_before_it_heard_it_stays_and_starts_afresh() {
        crate::testing::with_toolkit(|| {
            let (ctx, _asked) = crate::testing::interface();
            let (link, waits) = Link::recording();
            let win = make(&ctx, false, link, None);
            show_without_keyboard(&win.window);
            poll(&win, None, false);
            let next = || waits.try_recv().expect("it waits for what is said");
            let text = |win: &Win| {
                let b = win.view.buffer();
                b.text(&b.start_iter(), &b.end_iter(), false).to_string()
            };
            next().answer(Ok(json!({ "shown": true, "locked": false, "generation": 1, "said": ["Firefox"], "last": 3 })));
            // Off, then on again: the window is asked for while it is still up.
            open(&ctx, &ConfigDescription::default());
            assert!(Rc::ptr_eq(ctx.speech_viewer.borrow().as_ref().unwrap(), &win), "the same window");
            // The answer that it is off, given before: whether it is on now is asked at once.
            next().answer(Ok(json!({ "shown": false, "locked": false, "generation": 1, "said": [], "last": 4 })));
            let again = next();
            assert_eq!((again.params()["wait_ms"].clone(), again.params()["since"].clone()), (json!(0), json!(3)));
            again.answer(Ok(json!({ "shown": true, "locked": false, "generation": 2, "said": ["speech viewer enabled"], "last": 6 })));
            assert_eq!(text(&win), "speech viewer enabled\n", "what it showed before is gone");
            assert!(ctx.speech_viewer.borrow().is_some());
            // Off for good later: it closes.
            next().answer(Ok(json!({ "shown": false, "locked": false, "generation": 2, "said": [], "last": 6 })));
            assert!(ctx.speech_viewer.borrow().is_none());
        });
    }

    #[test]
    fn closed_it_turns_the_viewer_off() {
        crate::testing::with_toolkit(|| {
            let (ctx, asked) = crate::testing::interface();
            let (link, _waits) = Link::recording();
            let win = make(&ctx, false, link, None);
            // Only a window that is up can be closed.
            show_without_keyboard(&win.window);
            win.window.close();
            assert_eq!(crate::testing::calls(&asked), vec![("speech-viewer.set".to_string(), json!({ "shown": false }))]);
            let main = gtk::glib::MainContext::default();
            for _ in 0..100 {
                main.iteration(false);
            }
            assert!(ctx.speech_viewer.borrow().is_none());
        });
    }
}
