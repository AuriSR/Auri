//! The Resource Monitor: what the computer has to do and what it has left,
//! as the add-on for NVDA of that name reports it.
//!
//! Its command (Auri+Shift+E) switches a group of plain keys on, one for
//! each report, in front of every other key. They stay until Escape or until
//! any other key is pressed, which then does what it always does. Where the
//! user chose that they are locked by a second press only, one press gives a
//! single report: the keys go off as soon as a second press of its key,
//! which copies it, can no longer come.
//!
//! The platform finds out what is reported (`Host::resources`), beside the
//! state owner. An answer that comes after another key was pressed is dropped:
//! that key has silenced whatever was being said, and would silence it too.

use super::*;
use auri_i18n::{resource_text, ResourceMessage, ResourceReport, ResourceUnits, SizeNotation};
use auri_rules::{Fragment, RemoteSound};
use tokio::task::AbortHandle;

/// How long the computer may take to answer.
const PATIENCE: Duration = Duration::from_secs(8);

/// How much longer than between two presses that belong together the keys
/// stay after a single report.
const AFTER_LAST_PRESS: Duration = Duration::from_millis(50);

/// What can be reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceAsk {
    Summary,
    Cpu,
    Memory,
    Storage,
    Wifi,
    System,
    Uptime,
    Gpu,
    GpuMemory,
}

impl ResourceAsk {
    fn of_command(id: &str) -> Option<ResourceAsk> {
        Some(match id {
            "resources.summary" => ResourceAsk::Summary,
            "resources.cpu" => ResourceAsk::Cpu,
            "resources.memory" => ResourceAsk::Memory,
            "resources.storage" => ResourceAsk::Storage,
            "resources.wifi" => ResourceAsk::Wifi,
            "resources.system" => ResourceAsk::System,
            "resources.uptime" => ResourceAsk::Uptime,
            "resources.gpu" => ResourceAsk::Gpu,
            "resources.gpu-memory" => ResourceAsk::GpuMemory,
            _ => return None,
        })
    }
}

/// What the platform tells of the wireless network by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WifiNews {
    /// Connected to a network, by its name where it is known.
    Connected(Option<String>),
    Disconnected(Option<String>),
    /// Wireless devices were switched on or off, or one was plugged in or pulled out.
    Device {
        enabled: bool,
    },
}

/// An answer that came: to which question, and what it says.
pub(super) struct Gathered {
    number: u64,
    report: Option<ResourceReport>,
}

/// The keys of the Resource Monitor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Keys {
    #[default]
    Off,
    /// For one report.
    Once,
    /// Until Escape or another key.
    Locked,
}

/// A question the computer has not answered yet.
struct Asked {
    number: u64,
    what: ResourceAsk,
    at: Instant,
    /// Its key was pressed again meanwhile: the answer is copied, not said.
    copy: bool,
    task: AbortHandle,
}

pub(super) struct Resources {
    keys: Keys,
    /// When the keys go off by themselves.
    off_at: Option<Tick>,
    asked: Option<Asked>,
    number: u64,
    /// The report said last, which its key pressed twice copies.
    said: Option<(ResourceAsk, String)>,
    tell: mpsc::UnboundedSender<Gathered>,
    news: mpsc::UnboundedReceiver<Gathered>,
}

impl Default for Resources {
    fn default() -> Self {
        let (tell, news) = mpsc::unbounded_channel();
        Resources { keys: Keys::Off, off_at: None, asked: None, number: 0, said: None, tell, news }
    }
}

impl Resources {
    /// Its keys are on.
    pub(super) fn entered(&self) -> bool {
        self.keys != Keys::Off
    }

    pub(super) fn off_at(&self) -> Option<Tick> {
        self.off_at
    }

    /// The next answer. There is always one who could tell: `tell` is held here.
    pub(super) async fn next_gathered(&mut self) -> Gathered {
        match self.news.recv().await {
            Some(gathered) => gathered,
            None => std::future::pending().await,
        }
    }

    /// What was asked is no longer wanted.
    fn forget_asked(&mut self) {
        if let Some(asked) = self.asked.take() {
            asked.task.abort();
        }
    }
}

impl<P: Provider> Core<P> {
    pub(super) fn resources_command(&mut self, id: &str, repeat: u8, at: Instant) {
        match id {
            "resources.layer" => self.enter_resources(at),
            "resources.exit" => self.exit_resources(at),
            _ => match ResourceAsk::of_command(id) {
                Some(what) => self.report_resource(what, repeat, at),
                None => self.skip("no command of the Resource Monitor", None),
            },
        }
    }

    /// Before any command: one that is not the Resource Monitor's ends its
    /// keys. The braille display is scrolled through a long report.
    pub(super) fn resources_before(&mut self, id: &str) {
        if !id.starts_with("resources.") && !id.starts_with("braille.") {
            self.leave_resources();
        }
    }

    /// The keys go off without a word, and what was asked is not said.
    pub(super) fn leave_resources(&mut self) {
        self.resources.forget_asked();
        self.resource_keys_off();
    }

    /// The user wants silence: what was asked is not said. The keys stay.
    pub(super) fn silence_resources(&mut self) {
        self.resources.forget_asked();
    }

    /// Has the keyboard type `typing` for Auri. The keys of the Resource
    /// Monitor go off first: what is typed is no key of theirs.
    pub(super) fn types(&mut self, typing: Typing) -> bool {
        self.leave_resources();
        self.typing.as_ref().is_some_and(|types| types(typing))
    }

    /// No second press of the key of the one report can come any more: the
    /// keys go off, and an answer still to come is said.
    pub(super) fn resources_timer(&mut self) {
        self.resource_keys_off();
    }

    fn resource_keys_off(&mut self) {
        self.resources.off_at = None;
        if std::mem::take(&mut self.resources.keys) != Keys::Off {
            self.apply_layers();
        }
    }

    fn enter_resources(&mut self, at: Instant) {
        let locked = self.cfg.resources.lock_at_once || self.resources.entered();
        self.resources.forget_asked();
        self.resources.off_at = None;
        self.resources.keys = if locked { Keys::Locked } else { Keys::Once };
        self.apply_layers();
        self.tell_resource_keys(ResourceMessage::Entered, Cue::beep(if locked { 200.0 } else { 100.0 }, 10), at);
    }

    fn exit_resources(&mut self, at: Instant) {
        if !self.resources.entered() {
            return self.skip("the keys of the Resource Monitor are off", None);
        }
        self.leave_resources();
        self.tell_resource_keys(ResourceMessage::Left, Cue::beep(120.0, 100), at);
    }

    /// By a beep, with the words in braille only; said where no beep can be heard.
    fn tell_resource_keys(&mut self, message: ResourceMessage<'_>, beep: Cue, at: Instant) {
        let words = resource_text(self.cfg.language, message);
        if self.resource_cue(beep, Some(at)) {
            self.braille_result(&words);
        } else {
            self.say_result(&words, Some(at));
        }
    }

    /// True when it was heard.
    fn resource_cue(&mut self, cue: Cue, at: Option<Instant>) -> bool {
        self.play_cues(&mut Presentation { fragments: vec![Fragment::Cue(cue)] }, None, at)
    }

    fn report_resource(&mut self, what: ResourceAsk, repeat: u8, at: Instant) {
        if self.resources.keys == Keys::Once {
            self.resources.off_at = Some(Tick::now() + self.cfg.multiple_press_timeout + AFTER_LAST_PRESS);
        }
        let under_way = self.resources.asked.as_mut().filter(|asked| asked.what == what);
        if repeat >= 2 {
            if self.secure {
                return self.say_result(&self.msg(Message::SecureContext), Some(at));
            }
            if let Some(asked) = under_way {
                asked.copy = true;
                return;
            }
            if let Some((_, text)) = self.resources.said.clone().filter(|(said, _)| *said == what) {
                return self.copy_report(&text, at);
            }
        } else if under_way.is_some() {
            return self.skip("this report is being gathered", None);
        }
        let Some(host) = self.host.clone() else { return self.say_result(&self.msg(Message::CommandNotAvailable), Some(at)) };
        self.resources.forget_asked();
        // Where this one cannot be known, a second press copies no older one.
        self.resources.said = None;
        self.resources.number += 1;
        let (number, tell) = (self.resources.number, self.resources.tell.clone());
        let answer = host.resources(what);
        let task = tokio::spawn(async move {
            let report = tokio::time::timeout(PATIENCE, answer).await.ok().flatten();
            let _ = tell.send(Gathered { number, report });
        });
        self.resources.asked = Some(Asked { number, what, at, copy: repeat >= 2, task: task.abort_handle() });
    }

    /// The computer answered.
    pub(super) fn on_gathered(&mut self, gathered: Gathered) {
        let Some(asked) = self.resources.asked.take_if(|asked| asked.number == gathered.number) else {
            return self.skip("a report no longer asked for", None);
        };
        let Some(report) = gathered.report else { return self.unread(None) };
        let settings = &self.cfg.resources;
        let units = ResourceUnits { sizes: SizeNotation::from_key(&settings.size_notation), fahrenheit: settings.fahrenheit };
        let text = auri_i18n::resource_report(self.cfg.language, &report, units);
        // The answer to a command that reports: it is said in on-demand mode too.
        self.on_demand = true;
        if asked.copy {
            self.copy_report(&text, asked.at);
        } else {
            self.say_result(&text, Some(asked.at));
        }
        self.on_demand = false;
        self.resources.said = Some((asked.what, text));
    }

    fn copy_report(&mut self, text: &str, at: Instant) {
        // The one report was given, and copied.
        if self.resources.keys == Keys::Once {
            self.resource_keys_off();
        }
        let copied = self.clipboard.as_ref().is_some_and(|copy| copy(text));
        self.say_result(&self.msg(if copied { Message::CopiedToClipboard } else { Message::UnableToCopy }), Some(at));
    }

    /// The computer was connected to a wireless network, or disconnected.
    pub(super) fn on_wifi(&mut self, news: WifiNews) {
        let notices = self.cfg.resources.wifi_notices;
        if !notices.said() && !notices.sounds() {
            return self.skip("notices of the wireless network are off", None);
        }
        let (message, sound) = match &news {
            WifiNews::Connected(network) => (ResourceMessage::WifiConnected(network.as_deref()), RemoteSound::Connected),
            WifiNews::Disconnected(network) => (ResourceMessage::WifiDisconnected(network.as_deref()), RemoteSound::Disconnected),
            WifiNews::Device { enabled: true } => (ResourceMessage::WifiDevice { enabled: true }, RemoteSound::Connected),
            WifiNews::Device { enabled: false } => (ResourceMessage::WifiDevice { enabled: false }, RemoteSound::Disconnected),
        };
        let text = resource_text(self.cfg.language, message);
        let heard = notices.sounds() && self.resource_cue(Cue::Remote(sound), None);
        // It is said after what is being said. A sound that cannot be heard is said as well.
        if notices.said() || !heard {
            self.say_message(&text, Priority::Normal, false);
        }
    }
}
