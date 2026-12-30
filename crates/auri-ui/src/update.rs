//! The windows of updates, as NVDA's `updateCheck`: a check, what it found,
//! the download and the installation.
//!
//! The `auri` program does each step, in a process of its own (`auri update`);
//! these windows show how it goes and ask what is to be done next. The Auri
//! that runs is asked for one thing only: to start the new one in its place.

use crate::{dialogs, wine, Ctx};
use auri_i18n::{update_ui, Ui, UpdateUi};
use auri_protocol::{method, RemoteDescription, RemoteMode, UpdateStatus, UPDATE_NOBODY_ASKS, UPDATE_NO_NETWORK, UPDATE_REFUSED};
use gtk::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::ffi::OsStr;
use std::path::PathBuf;
use std::rc::Rc;

/// The name of the window of a step at work, by which it is found.
const WINDOW_NAME: &str = "auri-update";
/// The name of the window of a question or message of an update.
const QUESTION_NAME: &str = "auri-update-question";

/// NVDA's "Check for update...".
pub fn check(ctx: &Rc<Ctx>) {
    if let Some(steps) = Steps::begin(ctx) {
        steps.check();
    }
}

/// An automatic check found something the user is to be told of.
pub fn found(ctx: &Rc<Ctx>) {
    // An update that is on its way needs no telling.
    if at_work(ctx).is_some() {
        return;
    }
    // The question of an earlier check was not answered yet: it is asked again, not a second time.
    if let Some(open) = shown_as(ctx, QUESTION_NAME) {
        crate::front::bring(&open);
        crate::opened_by_a_key(&open);
        return;
    }
    Steps::new(ctx, wine::program()).run(
        &["update", "status"],
        None,
        |_| {},
        |steps, done| {
            if let Some(found) = done.status_printed() {
                steps.tell_of(found, true);
            }
        },
    );
}

/// NVDA's "Install pending update".
pub fn pending(ctx: &Rc<Ctx>) {
    if let Some(steps) = Steps::begin(ctx) {
        steps.install();
    }
}

fn shown_as(ctx: &Ctx, name: &str) -> Option<gtk::Window> {
    ctx.app.windows().into_iter().find(|w| w.widget_name() == name && w.is_visible())
}

fn at_work(ctx: &Ctx) -> Option<gtk::Window> {
    shown_as(ctx, WINDOW_NAME)
}

/// The window of a step at work: what is done, and how far it is.
#[derive(Clone)]
struct Progress {
    window: gtk::Window,
    text: gtk::Label,
    bar: gtk::ProgressBar,
}

/// How the `auri` program ended.
struct Done {
    status: Option<i32>,
    last: String,
    error: String,
}

impl Done {
    fn well(&self) -> bool {
        self.status == Some(0)
    }

    /// The network failed, and not something on this computer.
    fn without_network(&self) -> bool {
        self.status == Some(i32::from(UPDATE_NO_NETWORK))
    }

    /// Why it failed, as the program said it.
    fn why(&self) -> &str {
        let why = self.error.trim();
        why.strip_prefix("auri: ").unwrap_or(why)
    }

    fn status_printed(&self) -> Option<UpdateStatus> {
        serde_json::from_str(&self.last).ok().filter(|_| self.well())
    }
}

/// An answer to a question of an update, and what it does.
type Offer<'a> = (UpdateUi<'a>, fn(&Steps));

/// What the steps of an update share.
#[derive(Clone)]
struct Steps {
    ctx: Rc<Ctx>,
    program: PathBuf,
    /// The window that was answered, or whose step has ended: taken away once the next one is there, so that the
    /// application behind them does not get the focus in between.
    before: Rc<RefCell<Option<gtk::Window>>>,
}

impl Steps {
    /// `None`: a step is at work, and its window comes to the front.
    fn begin(ctx: &Rc<Ctx>) -> Option<Steps> {
        let Some(open) = at_work(ctx) else {
            return Some(Steps::new(ctx, wine::program()));
        };
        crate::front::bring(&open);
        ctx.close_menu();
        None
    }

    fn new(ctx: &Rc<Ctx>, program: PathBuf) -> Steps {
        Steps { ctx: ctx.clone(), program, before: Rc::default() }
    }

    /// The next window is there, or none comes: the menu and the window before it go.
    fn leave_before(&self) {
        self.ctx.close_menu();
        let before = self.before.take();
        if let Some(before) = before {
            before.destroy();
        }
    }

    fn words(&self, text: UpdateUi<'_>) -> String {
        update_ui(self.ctx.language.get(), text)
    }

    /// The window of a step. With a button that cancels it, Escape does so too; without one it stays until the step
    /// has ended.
    fn progress(&self, title: UpdateUi<'_>, text: UpdateUi<'_>, bar: bool, cancel: bool) -> Progress {
        let window = gtk::Window::builder()
            .application(&self.ctx.app)
            .name(WINDOW_NAME)
            .title(self.words(title))
            .resizable(false)
            .accessible_role(gtk::AccessibleRole::Dialog)
            .build();
        let all = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).build();
        for margin in [gtk::Widget::set_margin_top, gtk::Widget::set_margin_bottom, gtk::Widget::set_margin_start, gtk::Widget::set_margin_end] {
            margin(all.upcast_ref(), 16);
        }
        let text = gtk::Label::builder().label(self.words(text)).wrap(true).max_width_chars(60).xalign(0.0).build();
        all.append(&text);
        let progress = Progress { window: window.clone(), text, bar: gtk::ProgressBar::new() };
        if bar {
            all.append(&progress.bar);
        }
        let button = gtk::Button::builder().label(self.ctx.text(Ui::Cancel)).halign(gtk::Align::End).build();
        if cancel {
            all.append(&button);
            dialogs::destroys(&button, &window);
            dialogs::escape_destroys(&window);
        } else {
            // The keyboard needs a place in the window, or nothing is said of it; a text gets it when it can be selected.
            progress.text.set_selectable(true);
            window.connect_close_request(|_| glib::Propagation::Stop);
        }
        window.set_child(Some(&all));
        window.present();
        if cancel {
            button.grab_focus();
        } else {
            progress.text.grab_focus();
            progress.text.select_region(0, 0);
        }
        crate::shown(&window);
        crate::opened_by_a_key(&window);
        self.leave_before();
        progress
    }

    /// Have the `auri` program do a step; `line` is told each line it prints, and `then` how it ended. A window of the
    /// step that is closed meanwhile ends it, and nothing comes after.
    fn run(&self, arguments: &[&str], progress: Option<Progress>, line: impl Fn(&str) + 'static, then: impl FnOnce(&Steps, Done) + 'static) {
        let steps = self.clone();
        let words: Vec<&OsStr> = std::iter::once(self.program.as_os_str()).chain(arguments.iter().map(OsStr::new)).collect();
        let started = gio::Subprocess::newv(&words, gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_PIPE);
        let canceled = Rc::new(Cell::new(false));
        if let (Some(progress), Ok(process)) = (&progress, &started) {
            let (canceled, process) = (canceled.clone(), process.clone());
            // The signal of its destruction would come only once nothing here holds the window any more.
            progress.window.connect_unrealize(move |_| {
                canceled.set(true);
                process.force_exit();
            });
        }
        glib::spawn_future_local(async move {
            let done = match started {
                Ok(process) => ended(&process, line).await,
                Err(e) => Done { status: None, last: String::new(), error: e.to_string() },
            };
            if canceled.replace(true) {
                return;
            }
            if let Some(progress) = progress {
                steps.before.replace(Some(progress.window));
            }
            then(&steps, done);
        });
    }

    fn check(&self) {
        let progress = self.progress(UpdateUi::CheckingTitle, UpdateUi::Checking, false, true);
        self.run(
            &["update", "check", "--json"],
            Some(progress),
            |_| {},
            |steps, done| match done.status_printed() {
                Some(found) => steps.tell_of(found, false),
                None if done.without_network() => steps.tell(Ui::Error, &steps.words(UpdateUi::CheckFailed)),
                None => steps.tell(Ui::Error, &steps.words(UpdateUi::CheckFailedOf { why: done.why() })),
            },
        );
    }

    fn tell(&self, title: Ui<'_>, text: &str) {
        dialogs::tell(&self.ctx.app, None, &self.ctx.text(title), text, &self.ctx.text(Ui::Ok), || {});
        self.asked();
    }

    /// A question or message was shown: a later check finds it by its name, and what was there before it goes.
    fn asked(&self) {
        if let Some(window) = dialogs::pending() {
            window.set_widget_name(QUESTION_NAME);
        }
        self.leave_before();
    }

    /// A question of an update: its answers, the place of the one Enter gives, and what each does. Escape gives the
    /// last. `close`: what a button that closes it does, for one that has it.
    ///
    /// With `changes`, what is new in the version stands under the text, in a field that has the keyboard: it is there to
    /// be read before anything is answered, and Enter in it answers nothing.
    fn ask(&self, text: &str, changes: &str, answers: Vec<Offer<'_>>, close: Option<fn(&Steps)>, default: usize) {
        let mut buttons: Vec<String> = answers.iter().map(|(text, _)| self.words(*text)).collect();
        let mut acts: Vec<fn(&Steps)> = answers.into_iter().map(|(_, act)| act).collect();
        if let Some(close) = close {
            buttons.push(self.ctx.text(Ui::Close));
            acts.push(close);
        }
        let (steps, last) = (self.clone(), buttons.len() - 1);
        let shown = (!changes.is_empty()).then(|| what_is_new(&self.words(UpdateUi::Changes), changes));
        let extra = shown.as_ref().map(|(all, _)| all.upcast_ref());
        dialogs::ask_and_keep(&self.ctx.app, None, &self.words(UpdateUi::Title), text, extra, &buttons, (default, last), move |answer, window| {
            steps.before.replace(Some(window));
            acts[answer](&steps);
        });
        if let Some((_, view)) = shown {
            view.grab_focus();
        }
        self.asked();
    }

    /// What a check found. `automatic`: the user did not ask, and can put it off.
    fn tell_of(&self, found: UpdateStatus, automatic: bool) {
        let Some(version) = found.version.as_deref() else {
            // The update found was installed meanwhile.
            if !automatic {
                dialogs::tell(&self.ctx.app, None, &self.words(UpdateUi::Title), &self.words(UpdateUi::Nothing), &self.ctx.text(Ui::Close), || {});
                self.asked();
            }
            return;
        };
        // NVDA's: "Close" on what came by itself means that the user knows. The user's own check changes nothing of that.
        let close: fn(&Steps) = if automatic { Steps::dismiss } else { Steps::leave_before };
        if found.by_hand {
            self.tell(Ui::Error, &self.words(UpdateUi::ByHand { version }));
            if automatic {
                self.run(&["update", "dismiss"], None, |_| {}, |_, _| {});
            }
            return;
        }
        if found.version == found.pending {
            let answers: Vec<Offer<'_>> = vec![(UpdateUi::UpdateTo { version }, Steps::install), (UpdateUi::DownloadAgain, Steps::download)];
            return self.ask(&self.words(UpdateUi::Downloaded { version }), &found.changes, answers, Some(close), 0);
        }
        let mut answers: Vec<Offer<'_>> = vec![(UpdateUi::Download, Steps::download)];
        if automatic {
            answers.push((UpdateUi::RemindLater, Steps::remind));
        }
        self.ask(&self.words(UpdateUi::Available { version }), &found.changes, answers, Some(close), usize::from(automatic));
    }

    /// The next automatic check, or start of Auri, tells of the version again.
    fn remind(&self) {
        self.leave_before();
        self.run(&["update", "remind"], None, |_| {}, |_, _| {});
    }

    /// No automatic check tells of the version again.
    fn dismiss(&self) {
        self.leave_before();
        self.run(&["update", "dismiss"], None, |_| {}, |_, _| {});
    }

    fn download(&self) {
        let progress = self.progress(UpdateUi::DownloadTitle, UpdateUi::Connecting, true, true);
        let (shown, downloading) = (progress.clone(), self.words(UpdateUi::Downloading));
        let line = move |text: &str| {
            if let Ok(percent) = text.parse::<u8>() {
                if shown.text.label() != downloading {
                    shown.text.set_label(&downloading);
                }
                shown.bar.set_fraction(f64::from(percent) / 100.0);
            }
        };
        self.run(&["update", "download", "--progress"], Some(progress), line, |steps, done| {
            if !done.well() {
                let why = if done.without_network() { UpdateUi::DownloadFailed } else { UpdateUi::DownloadFailedOf { why: done.why() } };
                return steps.tell(Ui::Error, &steps.words(why));
            }
            steps.run(
                &["update", "status"],
                None,
                |_| {},
                |steps, done| {
                    let version = done.status_printed().and_then(|found| found.pending).unwrap_or_default();
                    let answers: Vec<Offer<'_>> = vec![(UpdateUi::UpdateNow, Steps::install), (UpdateUi::Postpone, Steps::remind)];
                    // What is new was read before the download.
                    steps.ask(&steps.words(UpdateUi::Ready { version: &version }), "", answers, None, 0);
                },
            );
        });
    }

    /// Install the update that waits, once a user who is not at this computer knows what that means.
    fn install(&self) {
        let steps = self.clone();
        self.ctx.link.call("remote.describe", serde_json::Value::Null, move |described: Result<RemoteDescription, _>| {
            if !described.is_ok_and(|d| d.connected && d.mode == Some(RemoteMode::Follower)) {
                return steps.put_in_place();
            }
            let shown = steps.clone();
            let answers = [steps.ctx.text(Ui::Yes), steps.ctx.text(Ui::No)];
            let (title, text, app) = (steps.words(UpdateUi::Warning), steps.words(UpdateUi::ControlledRemotely), steps.ctx.app.clone());
            dialogs::ask(&app, None, &title, &text, &answers, (1, 1), move |answer| {
                if answer == 0 {
                    steps.put_in_place();
                }
            });
            shown.asked();
        });
    }

    fn put_in_place(&self) {
        let progress = self.progress(UpdateUi::InstallTitle, UpdateUi::Installing, false, false);
        let shown = progress.clone();
        self.run(
            &["update", "install", "--unattended"],
            None,
            |_| {},
            move |steps, done| {
                match done.status.and_then(|s| u8::try_from(s).ok()) {
                    Some(0) => return steps.restart(shown, done.last),
                    Some(UPDATE_REFUSED) => steps.tell(Ui::Error, &steps.words(UpdateUi::Refused)),
                    Some(UPDATE_NOBODY_ASKS) => {
                        steps.tell(Ui::Error, &steps.words(UpdateUi::NobodyAsks { program: &steps.program.to_string_lossy() }));
                    }
                    _ => steps.tell(Ui::Error, &steps.words(UpdateUi::NotInstalled { why: done.why() })),
                }
                shown.window.destroy();
            },
        );
    }

    /// Have Auri start the new one, which ends it and this program with it: the window stays until then.
    fn restart(&self, shown: Progress, version: String) {
        let steps = self.clone();
        self.ctx.link.call(method::INTERFACE_RESTART, serde_json::Value::Null, move |asked: Result<serde_json::Value, _>| {
            let failed = move || {
                dialogs::tell(
                    &steps.ctx.app,
                    None,
                    &steps.words(UpdateUi::Title),
                    &steps.words(UpdateUi::StartAgain { version: &version }),
                    &steps.ctx.text(Ui::Ok),
                    || {},
                );
                steps.asked();
                shown.window.destroy();
            };
            match asked {
                // A new Auri that does not come leaves the old one, and this window, where they are.
                Ok(_) => drop(glib::timeout_add_seconds_local_once(20, failed)),
                Err(crate::link::Failure::Lost(_)) => {}
                Err(_) => failed(),
            }
        });
    }
}

/// What is new in a version, under its label: a text that is read with the caret, and which Tab leaves for the buttons.
fn what_is_new(label: &str, changes: &str) -> (gtk::Box, gtk::TextView) {
    let label = gtk::Label::builder().label(label).xalign(0.0).build();
    let view = gtk::TextView::builder().editable(false).cursor_visible(true).accepts_tab(false).wrap_mode(gtk::WrapMode::WordChar).build();
    let text = view.buffer();
    text.set_text(changes);
    // Read from its start: setting the text leaves the caret at its end.
    text.place_cursor(&text.start_iter());
    view.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
    let all = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).build();
    all.append(&label);
    all.append(&gtk::ScrolledWindow::builder().child(&view).min_content_width(480).min_content_height(200).build());
    (all, view)
}

/// Read what the program prints, until it has ended.
async fn ended(process: &gio::Subprocess, line: impl Fn(&str)) -> Done {
    let mut last = String::new();
    if let Some(out) = process.stdout_pipe().map(|out| gio::DataInputStream::new(&out)) {
        while let Ok(Some(text)) = out.read_line_utf8_future(glib::Priority::DEFAULT).await {
            line(&text);
            last = text.into();
        }
    }
    let mut error = String::new();
    if let Some(err) = process.stderr_pipe().map(|err| gio::DataInputStream::new(&err)) {
        while let Ok(Some(text)) = err.read_line_utf8_future(glib::Priority::DEFAULT).await {
            error.push_str(&text);
            error.push('\n');
        }
    }
    let waited = process.wait_future().await;
    let status = (waited.is_ok() && process.has_exited()).then(|| process.exit_status());
    Done { status, last, error }
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
