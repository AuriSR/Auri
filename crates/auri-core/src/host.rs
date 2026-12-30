//! What the computer Auri runs on is asked for, as NVDA's global commands
//! ask Windows: the state of its power (NVDA+Shift+B) and the text on its
//! clipboard (NVDA+C). The program that starts the state owner gives it a
//! [`Host`]; without one these commands are not available.
//!
//! NVDA's power tracking is here too: when the charger is plugged in or
//! pulled out, the host tells the state owner ([`HostNews::Power`]) and that
//! is said, the AC status first (NVDA's `_ReportContext.AC_STATUS_CHANGE`).
//!
//! The host also tells of a window that is active and offers nothing
//! through the platform's accessibility (mpv, games, SDL and other programs
//! that draw their windows themselves): it has the focus itself, and its
//! title is said, as NVDA says the title of such a window on Windows.

use super::*;
use futures_util::future::BoxFuture;

/// The battery of the computer, as NVDA reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    /// How full it is, 0 to 100.
    pub percent: u8,
    /// How long it lasts, where that is known: while it runs the computer.
    pub seconds_left: Option<u64>,
}

/// A window that is active and offers nothing through the platform's
/// accessibility: its application is not on the accessibility bus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlainWindow {
    /// The window system's identifier of the window.
    pub id: u32,
    pub title: String,
    /// The process the window is of, where the window system says.
    pub pid: Option<u32>,
    /// What Wine shows in it, when it is one of Wine's own that nothing else can be read of.
    pub wine: Option<auri_i18n::WineWindow>,
    /// When the window system said it became active.
    pub since: Instant,
}

/// The state of the computer's power.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerStatus {
    /// Whether the computer is plugged in (NVDA's `ACLineStatus`).
    pub plugged_in: bool,
    /// Its battery; `None` when it has none (NVDA's "No system battery").
    pub battery: Option<Battery>,
}

/// The clipboard could not be read: what is on it is not known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipboardUnread;

/// What the computer is asked for. Each answer may take time: the state
/// owner goes on with other work meanwhile only in that it does not block.
pub trait Host: Send + Sync {
    /// The state of the power; `None` when it cannot be known (NVDA's "Unknown power status").
    fn power(&self) -> BoxFuture<'static, Option<PowerStatus>>;
    /// The text on the clipboard; `Ok(None)` when there is none, or it is not text.
    fn clipboard_text(&self) -> BoxFuture<'static, Result<Option<String>, ClipboardUnread>>;
    /// Watch game controllers, or stop, as the settings say: what is
    /// pressed comes back as [`HostNews::ControllerInput`].
    fn watch_controllers(&self, _settings: auri_control::ControllerSettings) {}
    /// What the Resource Monitor reports. It may take seconds; `None` when it cannot be known.
    fn resources(&self, _ask: super::ResourceAsk) -> BoxFuture<'static, Option<auri_i18n::ResourceReport>> {
        Box::pin(async { None })
    }
    /// Where the active window's application draws on the screen, without
    /// the shadow its toolkit draws around it: where the places of a toolkit
    /// that tells none on the screen start. `None` where that is not known
    /// (no X session).
    fn active_window_area(&self) -> BoxFuture<'static, Option<auri_ax::Rect>> {
        Box::pin(async { None })
    }
    /// The program in front in a terminal. `None` where the system does not say.
    fn terminal_front(&self, _ask: TerminalAsk) -> BoxFuture<'static, Option<TerminalFront>> {
        Box::pin(async { None })
    }
    /// What the screen shows of the cells of a terminal. `None` where the
    /// screen cannot be looked at (no X session).
    fn terminal_cells(&self, _ask: CellsAsk) -> BoxFuture<'static, Option<Cells>> {
        Box::pin(async { None })
    }
}

/// What the computer tells by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostNews {
    /// The power changed: it is now this.
    Power(PowerStatus),
    /// A program asked the screen reader to say this (Orca's PresentMessage).
    Message(String),
    /// A program asked the screen reader to stop speaking (Orca's InterruptSpeech, NVDA's cancelSpeech).
    Interrupt,
    /// A program asked the screen reader to speak this, and only speak it
    /// (NVDA's speakText, queued; speakSsml, with NVDA's priority as Auri's:
    /// normal queued, next after what is being said, now cutting that off;
    /// and its symbol level, `None` for the user's).
    Speak { text: String, priority: Priority, symbol_level: Option<auri_pronounce::SymbolLevel> },
    /// The same, waited for, in stretches each followed by its mark (NVDA's
    /// speakSsml with marks): each mark is told to `reached` as it is
    /// reached, then the end.
    SpeakMarked {
        parts: Vec<(String, Option<String>)>,
        priority: Priority,
        symbol_level: Option<auri_pronounce::SymbolLevel>,
        reached: super::Reached,
    },
    /// A program asked the screen reader to show this on the braille display (NVDA's brailleMessage).
    Braille(String),
    /// Orca was found running too, in a Wayland session; `switch` is the
    /// desktop's shortcut that starts and stops it, when it is known.
    OrcaAlongside { switch: Option<&'static str> },
    /// The active window offers nothing through the platform's
    /// accessibility (`Some`), or another is active now (`None`).
    PlainWindow(Option<PlainWindow>),
    /// The title of a window that is active changed.
    PlainWindowTitle { id: u32, title: String },
    /// A lock screen came up (`true`) or went: only what draws it is read
    /// while it is up (the provider is told which that is).
    Locked(bool),
    /// The session of the login screen Auri reads came to the front
    /// (`true`), or another one did: nothing of it is said then.
    InFront(bool),
    /// The screen made black shows again by itself: the platform lost the
    /// Screen Curtain (the X server's connection closed, say).
    CurtainLost,
    /// A game controller was used: a button, the D-pad, or a stick pushed
    /// far enough, as the settings choose.
    ControllerInput,
    /// Something happened to the computer's wireless network.
    Wifi(super::WifiNews),
}

/// What braille input asks the keyboard to type, as the keyboard would type it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Typing {
    /// These characters, where the caret is.
    Text(String),
    /// A key pressed with modifiers: a character, or a key's name (`enter`,
    /// `backspace`, `space`); the modifiers by name (`control`, `alt`,
    /// `shift`, `super`, `auri`). One that is Auri's runs its command.
    Key { key: String, modifiers: Vec<&'static str> },
    /// The same for Auri Agent: one that is Auri's runs its command only
    /// when the agent may run that command (`agent_runs`); else nothing is pressed.
    AgentKey { key: String, modifiers: Vec<&'static str> },
}

/// NVDA's limit: a longer text on the clipboard is not read, its length is said.
const CLIPBOARD_READ_LIMIT: usize = 1024;

pub(super) async fn next_news(news: &mut Option<mpsc::UnboundedReceiver<HostNews>>) -> HostNews {
    match news {
        Some(rx) => match rx.recv().await {
            Some(n) => n,
            None => {
                *news = None;
                std::future::pending().await
            }
        },
        None => std::future::pending().await,
    }
}

impl<P: Provider> Core<P> {
    /// Attach the computer: what is asked of it, and what it tells by itself.
    pub fn with_host(mut self, host: Arc<dyn Host>, news: mpsc::UnboundedReceiver<HostNews>) -> Self {
        self.host = Some(host);
        self.host_news = Some(news);
        self
    }

    /// The host watches game controllers as the settings say.
    pub(super) fn controllers_configured(&self) {
        if let Some(host) = &self.host {
            host.watch_controllers(self.cfg.controller);
        }
    }

    /// The words NVDA says for a state of the power: the battery first when
    /// asked for (`plugged_first` false), the AC status first when it changed.
    fn power_words(&self, status: Option<PowerStatus>, plugged_first: bool) -> String {
        let Some(status) = status else { return self.msg(Message::PowerUnknown) };
        let Some(battery) = status.battery else { return self.msg(Message::NoSystemBattery) };
        let ac = self.msg(if status.plugged_in { Message::PluggedIn } else { Message::Unplugged });
        let mut battery_words = vec![self.msg(Message::Percent { value: i64::from(battery.percent) })];
        // NVDA says nothing of the time when it is not known, or 0 (likely wrong).
        if let Some(seconds) = battery.seconds_left.filter(|s| *s > 0) {
            let (hours, minutes) = (seconds / 3600, (seconds % 3600) / 60);
            battery_words.push(self.msg(Message::BatteryLeft { hours, minutes }));
        }
        let words = if plugged_first { [vec![ac], battery_words].concat() } else { [battery_words, vec![ac]].concat() };
        words.join(" ")
    }

    /// NVDA+Shift+B: the battery and whether the computer is plugged in.
    pub(super) async fn read_battery(&mut self, at: Instant) {
        let Some(host) = self.host.clone() else { return self.say_result(&self.msg(Message::CommandNotAvailable), Some(at)) };
        let status = host.power().await;
        if let Some(s) = status {
            self.plugged_in = Some(s.plugged_in);
        }
        let words = self.power_words(status, false);
        self.say_result(&words, Some(at));
    }

    /// The computer told something by itself.
    pub(super) async fn on_host_news(&mut self, news: HostNews) {
        if matches!(news, HostNews::PlainWindow(_)) {
            // The window system said which window is in front: who holds the keyboard is asked again.
            self.keyboard_holder_may_have_changed();
        }
        match news {
            HostNews::Power(status) => {
                // The same state told again (NVDA: the event fires twice, and as the battery drains) is not news.
                let before = self.plugged_in.replace(status.plugged_in);
                if before.is_none() || before == Some(status.plugged_in) || status.battery.is_none() {
                    return;
                }
                // Queued, as NVDA's ui.message is: a say all goes on.
                let words = self.power_words(Some(status), true);
                self.say_message(&words, Priority::Normal, false);
            }
            // Queued after what is being said, as Orca queues it.
            HostNews::Message(text) => self.say_message(&text, Priority::Normal, false),
            // As the program asked, of NVDA's priorities; not shown.
            HostNews::Speak { text, priority, symbol_level } => {
                // At the level the program asked for, this once (NVDA's speak with a symbolLevel).
                self.symbol_level = symbol_level;
                self.say(Presentation::message(text), None, None, None, priority, false);
                self.symbol_level = None;
            }
            HostNews::SpeakMarked { parts, priority, symbol_level, reached } => self.speak_marked(parts, priority, symbol_level, reached),
            HostNews::Braille(text) => self.braille_message(&text),
            HostNews::Interrupt => {
                self.stop_say_all();
                self.speech.cancel_all();
            }
            // Said whole, before the focus it comes with can cut it off.
            HostNews::OrcaAlongside { switch } => self.say_message(&self.msg(Message::OrcaAlongside { switch }), Priority::Normal, true),
            HostNews::PlainWindow(window) if self.plain_window_while_locked(window.clone()) => {}
            HostNews::PlainWindow(window) => self.on_plain_window(window).await,
            HostNews::Locked(up) => self.on_lock(up).await,
            HostNews::InFront(front) => self.on_front(front).await,
            HostNews::CurtainLost => self.curtain_lost(),
            // As a key stops speech; not in an application in sleep mode, which has the keys to itself.
            HostNews::ControllerInput if self.cfg.controller.mode != auri_control::ControllerInterrupt::Off && !self.focus_asleep() => {
                self.stop_say_all();
                self.stop_reading();
                self.speech.cancel_all();
            }
            HostNews::ControllerInput => {}
            HostNews::Wifi(news) => self.on_wifi(news),
            HostNews::PlainWindowTitle { id, title } => self.on_plain_window_title(id, title),
        }
    }

    /// The active window offers nothing through the accessibility bus: it
    /// has the focus itself, and its title is said (NVDA says nothing of a
    /// frame's role). A window or focus that an application reported after
    /// the window system said this one became active is where the user is,
    /// and so is a window an application says is active: one in a sandbox
    /// or a container, whose process the window system and the bus do not
    /// agree on, before it has reported anything (as Auri starts).
    pub(super) async fn on_plain_window(&mut self, window: Option<PlainWindow>) {
        let Some(window) = window else {
            self.plain_window = None;
            return;
        };
        if self.accessible_since.is_some_and(|at| at >= window.since) {
            return self.skip("an application reported its window after the window system said another was active", None);
        }
        let title = window.title.trim().to_string();
        if self.plain_window.as_ref().is_some_and(|(id, _)| *id == window.id) {
            self.plain_window = Some((window.id, title));
            return;
        }
        // A program read through a bridge says itself that its window is in front: not over the window system.
        if let Ok(Some(active)) = self.provider.active_window_on_bus().await {
            return self.skip("an application says its window is active", Some(active));
        }
        tracing::debug!(window = window.id, "the active window offers nothing through the accessibility bus: it has the focus itself");
        self.forget_focus();
        self.drop_text();
        self.pending_window = None;
        self.leaving = None;
        // An application in sleep mode no longer has the focus: commands and their keys work again.
        self.reported_focus = None;
        self.apply_layers();
        self.plain_window = Some((window.id, title.clone()));
        self.plain_wine = window.wine;
        // The agent's conversation is the one of the program this window is of.
        self.agent_application = Some(window.pid.map_or(AgentApplication::Window(window.id), AgentApplication::Process));
        if title.is_empty() {
            return self.unread(None);
        }
        let said = self.plain_window_said(title);
        self.say(Presentation::message(said), None, Some(window.since), Some(FOCUS_GROUP), Priority::Normal, false);
    }

    /// The window that has the focus itself, by its title and what is known of it.
    pub(super) fn plain_window_said(&self, title: String) -> String {
        match self.plain_wine {
            Some(wine) => format!("{title}. {}", auri_i18n::wine_window_text(self.cfg.language, wine)),
            None => title,
        }
    }

    /// The window that has the focus itself was given another title: said, as NVDA says a name that changed on the focus.
    fn on_plain_window_title(&mut self, id: u32, title: String) {
        let title = title.trim().to_string();
        let Some((_, said)) = self.plain_window.as_mut().filter(|(known, _)| *known == id) else { return };
        if title.is_empty() || *said == title {
            return;
        }
        *said = title.clone();
        self.say(Presentation::message(title), None, Some(Instant::now()), None, Priority::Normal, false);
    }

    /// NVDA+C: the text on the clipboard; pressed twice spelled, three
    /// times spelled with the words for its letters. A text of 1,024
    /// characters or more is not read: its length is said.
    pub(super) async fn read_clipboard(&mut self, repeat: u8, at: Instant) {
        let Some(host) = self.host.clone() else { return self.say_result(&self.msg(Message::CommandNotAvailable), Some(at)) };
        let text = match host.clipboard_text().await {
            Ok(text) => text.filter(|t| !t.trim().is_empty()),
            Err(ClipboardUnread) => return self.say_result(&self.msg(Message::ClipboardUnavailable), Some(at)),
        };
        let Some(text) = text else { return self.say_result(&self.msg(Message::NoClipboardText), Some(at)) };
        let length = text.chars().count();
        if length >= CLIPBOARD_READ_LIMIT {
            return self.say_result(&self.msg(Message::ClipboardTooLong { length }), Some(at));
        }
        let said = match repeat {
            0 | 1 => text,
            2 => self.spelled(&text),
            _ => self.spelled_in_words(&text),
        };
        self.say_result(&said, Some(at));
    }
}
