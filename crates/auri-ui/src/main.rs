//! Auri's interface: the menu, the settings window, the shortcuts window,
//! and the windows of browse mode (the list of elements, looking for text).
//!
//! A program of its own, started by Auri. It holds no screen reader state:
//! what it shows it asks of the running Auri through the control socket,
//! and what the user changes goes back the same way. It is an ordinary GTK
//! application that Auri reads like any other.
//!
//! One instance runs at a time. `auri-ui --menu`, `--settings`,
//! `--synthesizer`, `--shortcuts`, `--elements`, `--find`, `--not-found`, `--profiles` or
//! `--speech-viewer` shows that window in the instance that runs, or becomes it.

mod addon_dialog;
mod addons;
mod agent;
mod agent_ask;
mod agent_settings;
mod curtain;
mod dialogs;
mod dictionary;
mod drop_down;
mod elements;
mod exit;
mod find;
mod front;
mod help;
mod link;
mod menu;
mod message;
mod notifications;
mod profiles;
mod remote;
mod settings;
mod shortcuts;
mod speech_viewer;
mod speech_viewer_place;
mod symbols;
mod synthesizer;
mod tray;
mod update;
mod wine;
#[cfg(test)]
mod testing;

use auri_i18n::{ui, Language, Ui};
use auri_protocol::{ConfigDescription, Tier};
use gtk::prelude::*;
use gtk::{gio, glib};
use link::{Failure, Link};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// How often the interface asks whether Auri is still there, in seconds.
const ALIVE_EVERY_SECONDS: u32 = 5;

/// How long after its start the interface waits before it shows its first
/// window. The toolkit tells a screen reader about a window only once it
/// has registered with the accessibility service, which takes a moment
/// after the first window exists; a window shown before that would get the
/// keyboard without Auri saying so.
const SETTLE: std::time::Duration = std::time::Duration::from_millis(500);
/// For how long after a window had to wait for the interface to start
/// (see [`SETTLE`]) the interface counts as newly started.
const NEWLY_STARTED: std::time::Duration = std::time::Duration::from_secs(3);
/// How long after a window of a newly started interface was shown the
/// focus is reported once more.
const REPORT_AGAIN_AFTER: std::time::Duration = std::time::Duration::from_millis(900);

thread_local! {
    /// Until when the interface counts as newly started; `None` when no
    /// window ever had to wait for it to start.
    static NEW_UNTIL: Cell<Option<std::time::Instant>> = const { Cell::new(None) };
}

/// A window was shown. In an interface that has only just started, what
/// has the focus in it cannot be read by a screen reader yet when the
/// toolkit first reports it, and Auri would say nothing. So the focus is
/// taken away and given back a moment later, which reports it once more.
/// In an interface that has been running (Auri starts it with itself) this
/// does nothing.
pub fn shown(window: &gtk::Window) {
    if NEW_UNTIL.get().is_none_or(|until| std::time::Instant::now() > until) {
        return;
    }
    let window = window.clone();
    glib::timeout_add_local_once(REPORT_AGAIN_AFTER, move || focus_again(&window));
}

/// Take the focus from what has it in the window and give it back. A window
/// that was closed meanwhile is left alone. It lives on as long as something
/// holds it, and a text in it would be selected by getting the focus, after
/// GTK has cleared up: GTK 4.14 (Ubuntu 24.04) then keeps pointing at that
/// text when it is freed, and writes there when the next one is selected.
fn focus_again(window: &gtk::Window) {
    if !window.is_mapped() {
        return;
    }
    if let Some(focused) = gtk::prelude::GtkWindowExt::focus(window) {
        gtk::prelude::GtkWindowExt::set_focus(window, None::<&gtk::Widget>);
        focused.grab_focus();
    }
}

/// A window that a key of Auri's opened (the menu, the Connect dialog), or
/// that came by itself (what a check for updates found), was shown: its focus is reported once more, once. In an interface that has
/// only just started [`shown`] does that already.
pub fn opened_by_a_key(window: &gtk::Window) {
    if NEW_UNTIL.get().is_none_or(|until| std::time::Instant::now() > until) {
        focus_again_when_active(window);
    }
}

/// A window of browse mode was shown. Its focus is reported once more as
/// soon as the window is active: the toolkit can report the focus of a
/// window that has just come up before the objects in it can be read, or
/// not report it at all, and the screen reader would say nothing. A report
/// that came through is followed so closely by the second one that Auri
/// takes the second for the same.
pub fn focus_again_when_active(window: &gtk::Window) {
    let done = Rc::new(Cell::new(false));
    window.connect_is_active_notify(move |window| {
        if !window.is_active() || done.replace(true) {
            return;
        }
        let window = window.clone();
        glib::idle_add_local_once(move || focus_again(&window));
    });
}

/// A window of browse mode cannot be shown: what it would show cannot be
/// had. A refusal means that Auri no longer waits for the window (it said
/// what the window would have shown or why that cannot be had, or the page
/// is gone), or that the request did not reach it and it will speak what
/// the window would have shown: nothing is shown.
pub fn not_shown(ctx: &Rc<Ctx>, failure: link::Failure) {
    match failure {
        link::Failure::Refused(why) | link::Failure::Unavailable(why) => eprintln!("auri-ui: the window is not shown: {why}"),
        lost => ctx.failed(None, lost),
    }
}

/// Whether Enter on `focus` presses it. On a button it does. Everywhere
/// else in a window Enter is OK, on a drop-down that is not open as well,
/// though the toolkit makes the part of it that has the focus a button:
/// Space opens its list.
pub fn enter_presses(focus: &gtk::Widget) -> bool {
    focus.is::<gtk::Button>() && focus.ancestor(gtk::DropDown::static_type()).is_none()
}

/// The window that is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Menu,
    Settings,
    Shortcuts,
    /// The list of elements of the page browse mode is in.
    Elements,
    /// Looking for text in that page.
    Find,
    /// The message that the text looked for was not found.
    NotFound,
    /// Remote Access: the Connect dialog.
    RemoteConnect,
    /// Remote Access: whether to trust a server's certificate.
    RemoteTrust,
    /// Remote Access: whether to disconnect, this computer being controlled.
    RemoteConfirm,
    /// The settings window, on the category of Remote Access.
    RemoteSettings,
    /// The settings window, on this category (NVDA's NVDA+Control+G and the like).
    SettingsAt(&'static str),
    /// NVDA's Select Synthesizer dialog.
    Synthesizer,
    /// A speech dictionary: NVDA's default, voice and temporary ones, Auri's application dictionary.
    Dictionary(dictionary::Which),
    /// NVDA's punctuation/symbol pronunciation.
    Symbols,
    /// NVDA's Configuration Profiles dialog.
    Profiles,
    /// NVDA's browseable message: a text to read at leisure (the destination of a link).
    Message,
    /// Orca's list of the notifications said.
    Notifications,
    /// NVDA's warning before the Screen Curtain makes the screen black.
    CurtainWarning,
    /// NVDA's speech viewer: what Auri says, as it says it.
    SpeechViewer,
    /// The add-ons installed, as the list of NVDA's add-on store.
    Addons,
    /// NVDA's question before an add-on is installed, about the bundle Auri was asked to show.
    AddonInstall,
    /// What an add-on asks the user: NVDA's message dialog, as add-ons open it.
    AddonDialog,
    /// Auri Agent: its chat, and what it asks the user while it works.
    AgentChat,
    AgentAsk,
    /// The Wine prefixes there are, and Auri set up in them.
    Wine,
    /// NVDA's check for updates, asked for in the menu.
    UpdateCheck,
    /// What an automatic check for updates found.
    UpdateFound,
    /// NVDA's "Install pending update".
    UpdatePending,
    /// NVDA's exit dialog: exit, restart.
    Exit,
    /// The icons in the system tray, and the open windows.
    Tray,
    Windows,
}

impl What {
    /// NVDA's windows that do not open while one of its questions waits for
    /// an answer (`blockAction.Context.MODAL_DIALOG_OPEN`): its menu, its
    /// settings, input gestures, the dictionaries, the symbols, the profiles.
    fn waits_for_answers(self) -> bool {
        matches!(
            self,
            What::Menu
                | What::Settings
                | What::RemoteSettings
                | What::SettingsAt(_)
                | What::Synthesizer
                | What::Shortcuts
                | What::Dictionary(_)
                | What::Symbols
                | What::Profiles
                | What::Addons
                | What::Wine
                | What::UpdateCheck
                | What::UpdatePending
                | What::Exit
                | What::Tray
                | What::Windows
        )
    }
}

/// What every window of the interface shares.
pub struct Ctx {
    pub app: gtk::Application,
    pub link: Link,
    /// The language of Auri's own words, as Auri last said it is.
    pub language: Cell<Language>,
    /// Whether Auri let this process change settings; `None` until it has answered.
    allowed: Cell<Option<bool>>,
    /// Windows asked for before Auri answered.
    asked: RefCell<Vec<What>>,
    /// From when on a window may be shown (see [`SETTLE`]).
    ready_at: std::time::Instant,
    pub menu: RefCell<Option<gtk::Window>>,
    pub(crate) settings: RefCell<Option<Rc<settings::Win>>>,
    /// The Select Synthesizer dialog (one at a time, as NVDA's).
    pub(crate) synthesizer: RefCell<Option<Rc<synthesizer::Win>>>,
    pub(crate) shortcuts: RefCell<Option<Rc<shortcuts::Win>>>,
    /// The windows of the dictionaries (one of each, as NVDA's), and that of the symbols.
    pub(crate) dictionaries: RefCell<Vec<Rc<dictionary::Win>>>,
    /// The dictionaries Auri is being asked for, whose windows are not there yet.
    pub dictionaries_asked: RefCell<Vec<dictionary::Which>>,
    pub(crate) symbols: RefCell<Option<Rc<symbols::Win>>>,
    /// The windows of browse mode: one of each at a time, which a request
    /// for another points at what Auri says now.
    pub elements: RefCell<Option<Rc<elements::Win>>>,
    pub find: RefCell<Option<Rc<find::Win>>>,
    /// The Configuration Profiles dialog (one at a time, as NVDA's), and
    /// whether Auri is being asked for the profiles it is to show.
    pub(crate) profiles: RefCell<Option<Rc<profiles::Win>>>,
    pub profiles_asked: Cell<bool>,
    /// NVDA's speech viewer, while it is shown.
    pub(crate) speech_viewer: RefCell<Option<Rc<speech_viewer::Win>>>,
    /// The Add-ons window (one at a time), and whether Auri is being asked for the add-ons it is to show.
    pub(crate) addons: RefCell<Option<Rc<addons::Win>>>,
    pub addons_asked: Cell<bool>,
    /// Auri Agent's chat, while it is shown.
    pub(crate) agent_chat: RefCell<Option<Rc<agent::Win>>>,
}

impl Ctx {
    pub fn text(&self, text: Ui<'_>) -> String {
        ui(self.language.get(), text)
    }

    /// Close the menu, if it is open.
    pub fn close_menu(&self) {
        if let Some(menu) = self.menu.borrow_mut().take() {
            menu.destroy();
        }
    }

    /// Auri is gone or does not answer: there is nothing left to show.
    /// Asked now and then, so that an interface whose Auri was killed ends too.
    fn watch(self: &Rc<Self>) {
        let ctx = self.clone();
        glib::timeout_add_seconds_local(ALIVE_EVERY_SECONDS, move || {
            let asked = ctx.clone();
            ctx.link.call("session.info", serde_json::Value::Null, move |answer: Result<serde_json::Value, Failure>| {
                if matches!(answer, Err(Failure::Lost(_))) {
                    asked.lost();
                }
            });
            glib::ControlFlow::Continue
        });
    }

    /// Auri is gone or does not answer: there is nothing left to show.
    pub fn lost(&self) {
        self.app.quit();
    }

    /// What to do with a request that failed: without Auri the interface
    /// ends; a refusal is shown.
    pub fn failed(self: &Rc<Self>, parent: Option<&gtk::Window>, failure: Failure) {
        self.close_menu();
        match failure {
            Failure::Lost(_) => self.lost(),
            Failure::Refused(message) | Failure::Unavailable(message) => {
                dialogs::tell(&self.app, parent, &self.text(Ui::Error), &message, &self.text(Ui::Ok), || {})
            }
        }
    }

    /// Show a window, once Auri has said that this process may.
    pub fn request(self: &Rc<Self>, what: What) {
        // One request waits for the other: the first list is not to come up in between, when the second is asked for.
        if matches!(what, What::Tray | What::Windows) {
            tray::asked_again();
        }
        let wait = self.ready_at.saturating_duration_since(std::time::Instant::now());
        if !wait.is_zero() {
            NEW_UNTIL.set(Some(std::time::Instant::now() + NEWLY_STARTED));
            let ctx = self.clone();
            glib::timeout_add_local_once(wait, move || ctx.request(what));
            return;
        }
        match self.allowed.get() {
            None => self.asked.borrow_mut().push(what),
            Some(false) => self.refuse(),
            Some(true) => {
                // As NVDA's: Auri says that the window does not open now, then the question comes to the front.
                // Only a message in the place of the tray icons or the windows is no obstacle to the next list of them.
                let in_its_place = |question: &gtk::Window| matches!(what, What::Tray | What::Windows) && tray::is_message(question);
                if let Some(question) = what.waits_for_answers().then(dialogs::pending).flatten().filter(|question| !in_its_place(question)) {
                    self.link
                        .call("interface.dialog-pending", serde_json::Value::Null, move |_: Result<serde_json::Value, Failure>| front::bring(&question));
                    return;
                }
                // Every window starts from what Auri says now: its language first of all.
                let ctx = self.clone();
                self.link.call("config.describe", serde_json::Value::Null, move |described: Result<ConfigDescription, Failure>| match described {
                    Ok(description) => {
                        if let Some(language) = Language::from_code(&description.language) {
                            ctx.language.set(language);
                            // Windows opened from now on are laid out as the language is read.
                            gtk::Widget::set_default_direction(if language.right_to_left() { gtk::TextDirection::Rtl } else { gtk::TextDirection::Ltr });
                        }
                        match what {
                            What::Menu => menu::open(&ctx, &description),
                            What::Settings => settings::open(&ctx, description),
                            What::Shortcuts => shortcuts::open(&ctx),
                            What::Elements => elements::open(&ctx),
                            What::Find => find::open(&ctx),
                            What::NotFound => find::not_found(&ctx),
                            What::RemoteConnect => remote::open_connect(&ctx),
                            What::RemoteTrust => remote::open_trust(&ctx),
                            What::RemoteConfirm => remote::open_confirm(&ctx),
                            What::RemoteSettings => settings::open_at(&ctx, description, Some("remote")),
                            What::SettingsAt(category) => settings::open_at(&ctx, description, Some(category)),
                            What::Synthesizer => synthesizer::open(&ctx, &description, None),
                            What::Dictionary(which) => dictionary::open(&ctx, which),
                            What::Symbols => symbols::open(&ctx),
                            What::Profiles => profiles::open(&ctx),
                            What::Message => message::open(&ctx),
                            What::Notifications => notifications::open(&ctx),
                            What::CurtainWarning => curtain::open(&ctx),
                            What::SpeechViewer => speech_viewer::open(&ctx, &description),
                            What::Addons => addons::open(&ctx),
                            What::AddonInstall => addons::install::open(&ctx),
                            What::AddonDialog => addon_dialog::open(&ctx),
                            What::AgentChat => agent::open(&ctx),
                            What::AgentAsk => agent_ask::open(&ctx),
                            What::Wine => wine::open(&ctx),
                            What::UpdateCheck => update::check(&ctx),
                            What::UpdateFound => update::found(&ctx),
                            What::UpdatePending => update::pending(&ctx),
                            What::Exit => exit::open(&ctx, &description),
                            What::Tray => tray::open(&ctx),
                            What::Windows => tray::open_windows(&ctx),
                        }
                    }
                    Err(failure) => ctx.failed(None, failure),
                });
            }
        }
    }

    /// This process was not started by Auri: say how the windows are opened, and end.
    fn refuse(self: &Rc<Self>) {
        let wait = self.ready_at.saturating_duration_since(std::time::Instant::now());
        if !wait.is_zero() {
            NEW_UNTIL.set(Some(std::time::Instant::now() + NEWLY_STARTED));
            let ctx = self.clone();
            glib::timeout_add_local_once(wait, move || ctx.refuse());
            return;
        }
        let text = self.text(Ui::OpenFromAuri);
        eprintln!("auri-ui: {text}");
        let ctx = self.clone();
        dialogs::tell(&self.app, None, "Auri", &text, &self.text(Ui::Ok), move || ctx.app.quit());
    }

    fn answered(self: &Rc<Self>, granted: Result<Vec<Tier>, Failure>) {
        match granted {
            Ok(tiers) => {
                self.allowed.set(Some(tiers.contains(&Tier::Configure)));
                self.watch();
                let asked = std::mem::take(&mut *self.asked.borrow_mut());
                if self.allowed.get() == Some(false) {
                    self.refuse();
                } else {
                    for what in asked {
                        self.request(what);
                    }
                }
            }
            Err(failure) => {
                eprintln!(
                    "auri-ui: {}",
                    match failure {
                        Failure::Lost(why) | Failure::Refused(why) | Failure::Unavailable(why) => why,
                    }
                );
                self.app.quit();
            }
        }
    }
}

fn main() -> glib::ExitCode {
    // The translations Auri itself uses beside those built in.
    if let Some(folder) = std::env::var_os(auri_i18n::TRANSLATIONS_ENV).filter(|f| !f.is_empty()) {
        auri_i18n::use_translations(std::path::Path::new(&folder));
    }
    let app = gtk::Application::builder().application_id("org.auri.Ui").flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE).build();
    let shared: Rc<RefCell<Option<Rc<Ctx>>>> = Rc::new(RefCell::new(None));
    {
        let shared = shared.clone();
        app.connect_startup(move |app| {
            // The instance stays when its windows are closed, so that the next menu opens at once.
            std::mem::forget(app.hold());
            // A window that is never shown: making it starts the registration
            // with the accessibility service (see `SETTLE`).
            let unseen = gtk::Window::builder().application(app).title("Auri").build();
            gtk::prelude::WidgetExt::realize(&unseen);
            // Laying a text out once loads the fonts, which can take a second
            // where they were never loaded before: not while the first window
            // is shown, when the interface would not answer the screen reader.
            let text = gtk::Label::new(Some("Auri"));
            unseen.set_child(Some(&text));
            let _ = text.measure(gtk::Orientation::Horizontal, -1);
            std::mem::forget(unseen);
            let waiting: Rc<RefCell<Option<Rc<Ctx>>>> = Rc::new(RefCell::new(None));
            let for_answer = waiting.clone();
            let link = Link::start(move |granted| {
                if let Some(ctx) = for_answer.borrow().clone() {
                    ctx.answered(granted);
                }
            });
            let ctx = Rc::new(Ctx {
                app: app.clone(),
                link,
                language: Cell::new(Language::of_the_session()),
                allowed: Cell::new(None),
                asked: RefCell::new(Vec::new()),
                ready_at: std::time::Instant::now() + SETTLE,
                menu: RefCell::new(None),
                settings: RefCell::new(None),
                synthesizer: RefCell::new(None),
                shortcuts: RefCell::new(None),
                dictionaries: RefCell::new(Vec::new()),
                dictionaries_asked: RefCell::new(Vec::new()),
                symbols: RefCell::new(None),
                elements: RefCell::new(None),
                find: RefCell::new(None),
                profiles: RefCell::new(None),
                profiles_asked: Cell::new(false),
                speech_viewer: RefCell::new(None),
                addons: RefCell::new(None),
                addons_asked: Cell::new(false),
                agent_chat: RefCell::new(None),
            });
            front::watch(&ctx);
            *waiting.borrow_mut() = Some(ctx.clone());
            *shared.borrow_mut() = Some(ctx);
        });
    }
    app.connect_command_line(move |_, line| {
        let wanted = line.arguments().iter().skip(1).find_map(|a| match a.to_str() {
            Some("--menu") => Some(What::Menu),
            Some("--settings") => Some(What::Settings),
            Some("--synthesizer") => Some(What::Synthesizer),
            Some("--shortcuts") => Some(What::Shortcuts),
            Some("--elements") => Some(What::Elements),
            Some("--find") => Some(What::Find),
            Some("--not-found") => Some(What::NotFound),
            Some("--remote-connect") => Some(What::RemoteConnect),
            Some("--remote-trust") => Some(What::RemoteTrust),
            Some("--remote-confirm") => Some(What::RemoteConfirm),
            Some("--dictionary-default") => Some(What::Dictionary(dictionary::Which::Default)),
            Some("--dictionary-voice") => Some(What::Dictionary(dictionary::Which::Voice)),
            Some("--dictionary-temporary") => Some(What::Dictionary(dictionary::Which::Temporary)),
            Some("--dictionary-application") => Some(What::Dictionary(dictionary::Which::Application)),
            Some("--symbols") => Some(What::Symbols),
            Some("--profiles") => Some(What::Profiles),
            Some("--message") => Some(What::Message),
            Some("--notifications") => Some(What::Notifications),
            Some("--curtain-warning") => Some(What::CurtainWarning),
            Some("--speech-viewer") => Some(What::SpeechViewer),
            Some("--addons") => Some(What::Addons),
            Some("--addon-install") => Some(What::AddonInstall),
            Some("--addon-dialog") => Some(What::AddonDialog),
            Some("--agent-chat") => Some(What::AgentChat),
            Some("--agent-ask") => Some(What::AgentAsk),
            Some("--update-found") => Some(What::UpdateFound),
            Some("--exit") => Some(What::Exit),
            Some("--tray") => Some(What::Tray),
            Some("--windows") => Some(What::Windows),
            Some(other) => settings_at(other),
            _ => None,
        });
        // `--idle` only starts the interface: Auri does that when it starts itself.
        let idle = line.arguments().iter().any(|a| a.to_str() == Some("--idle"));
        if let (Some(ctx), false) = (shared.borrow().clone(), idle) {
            ctx.request(wanted.unwrap_or(What::Menu));
        }
        glib::ExitCode::SUCCESS
    });
    app.run()
}

/// `--settings-speech`: the settings on a category. One there was once is where its settings are now.
fn settings_at(argument: &str) -> Option<What> {
    let wanted = auri_i18n::setting_category_home(argument.strip_prefix("--settings-")?);
    auri_i18n::SETTING_CATEGORIES.iter().find(|(id, _)| *id == wanted).map(|(id, _)| What::SettingsAt(id))
}

#[cfg(test)]
#[path = "main_tests.rs"]
mod tests;
