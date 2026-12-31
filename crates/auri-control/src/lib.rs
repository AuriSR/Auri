//! The server side of the Auri control protocol.
//!
//! Listens on a Unix domain socket that only the user can reach, turns each
//! connection into a session with a tier, and answers requests. It contains
//! no screen reader logic: whatever needs the screen reader's state is asked
//! of the state owner through [`CoreRequest`], and the state owner answers
//! when it gets to it. Reading the output log goes through [`OutputView`]
//! and never involves the state owner at all.
//!
//! A client can never slow the screen reader down: requests to the state
//! owner go through a bounded channel and are refused (`busy`) when it is
//! full; each session is rate limited; each message is bounded in size.

mod addons;
mod controller;
mod formatting;
mod math;
mod mouse;
mod reading;
mod resources;
mod said;
mod server;
mod viewer;
mod vision;

pub use addons::{addon_command, addon_command_parts, AddonAsk, AddonRun, Addons, ADDON_COMMAND};
/// What passes between Auri and an add-on, as the add-ons' own crate defines it.
pub use auri_addon::proto as addon_wire;
pub use controller::{ControllerInterrupt, ControllerSettings};
pub use formatting::{FormattingSettings, LineIndentation, TableHeaders};
pub use math::MathSettings;
pub use mouse::{MouseSettings, MouseTextUnit};
pub use reading::{
    cursor_dots, BrailleMessages, BrailleSettings, BrailleTether, BrowseSettings, FocusContext, FormattingDisplay, RoutingMovesCaret, Spelling, TextWrap, AUTO_SCROLL_RATES,
};
pub use resources::{ResourceSettings, WifiNotices};
pub use said::{AfterCopying, SaidSettings};
pub use server::{serve, Server};
pub use viewer::{SpeechViewer, ViewerState};
pub use vision::{HighlightSettings, OcrSettings, ScreenCurtainSettings};

use auri_protocol::{
    CommandInfo, ElementsAct, ElementsListing, FindDescription, FindRun, OutputEntry, OutputKind, OutputPage, RpcError, SeqRange, Settled,
    SpeechSettled, Tier,
};
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, watch};

/// What the server is told when it starts.
#[derive(Clone, Debug)]
pub struct Config {
    pub socket: PathBuf,
    /// The highest tier a session may be granted. `Basic` means automation is off.
    pub automation: Tier,
    /// Auri's version.
    pub version: String,
    pub commands: Vec<CommandInfo>,
    /// Name of the speech backend in use, for `status.get`.
    pub speech_backend: String,
    /// Who answers the methods of the `configure` tier; `None`: nobody, they are unavailable.
    pub configurator: Option<Arc<dyn Configurator>>,
    /// Which connection is Auri's own interface, asked when it is accepted.
    pub interface: Interface,
    /// NVDA's speech viewer, as the state owner turns it on and off.
    pub speech_viewer: SpeechViewer,
}

/// Answers the methods that describe and change the settings and the
/// keyboard shortcuts. The server only checks the tier and passes them on:
/// it holds no screen reader logic.
pub trait Configurator: Send + Sync + 'static {
    /// Answer `method` (one of the `configure` tier) with these parameters.
    fn call<'a>(
        &'a self,
        method: &'a str,
        params: serde_json::Value,
    ) -> Pin<Box<dyn Future<Output = Result<serde_json::Value, RpcError>> + Send + 'a>>;
}

impl std::fmt::Debug for dyn Configurator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Configurator")
    }
}

/// Keeps NVDA's configuration profiles, for the state owner: it tells when
/// something that triggers a profile happens, and works by the settings it
/// is given back before it says anything more (NVDA switches profiles before
/// it speaks). Each answers at once: no file is read or written and nothing
/// is waited for, least of all the state owner. `None`: the settings in
/// force did not change.
pub trait Profiles: Send + Sync + 'static {
    /// The focus is in the application called `name` now, as the
    /// accessibility bus names it ("" when it has no name, "auri-ui" for
    /// Auri's own windows).
    fn application(&self, name: &str) -> Option<CoreSettings>;
    /// A say all began (`true`) or ended, after the last of it was handed to speech.
    fn say_all(&self, on: bool) -> Option<CoreSettings>;
    /// The user ran a command of the profiles: what came of it, to be said
    /// once the settings given back are in force.
    fn command(&self, command: ProfileCommand) -> ProfileAnswer;
}

/// A command of NVDA's configuration profiles, which the state owner runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProfileCommand {
    /// Disable every trigger, or enable them again (NVDA's `toggleConfigProfileTriggers`).
    ToggleTriggers,
    /// Say which profile is edited (NVDA's `reportActiveConfigurationProfile`).
    Report,
    /// Activate the profile of this name by hand, or deactivate it when it
    /// is the one edited (NVDA's command of each profile).
    Toggle(String),
}

/// What there is to say of the profiles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProfileNews {
    TriggersDisabled,
    TriggersEnabled,
    /// This profile is the one edited; `None`: the normal configuration.
    Active(Option<String>),
    /// An Auri window has the focus: the active profile cannot be changed.
    Suspended,
    Activated(String),
    Deactivated(String),
    /// The settings window shows the settings of this profile now (`None`:
    /// of the normal configuration).
    Editing(Option<String>),
    /// There is no profile of that name, or it cannot be read: nothing is said.
    Missing,
}

/// What came of a [`ProfileCommand`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileAnswer {
    pub news: ProfileNews,
    /// What the state owner works by from now on; `None`: what it did.
    pub settings: Option<CoreSettings>,
}

impl std::fmt::Debug for dyn Profiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Profiles")
    }
}

/// Tells whether the process with a given identifier is Auri's own
/// interface: the one Auri itself started (docs/developer/user-interface.md). Only a connection
/// from that process is granted the `configure` tier, and it is granted it
/// whatever automation allows. It is asked once for each connection, when
/// the connection is accepted, and the answer holds for as long as the
/// connection lasts: a connection that was not the interface then never
/// becomes it, whatever process is later given the same number. The default
/// knows no such process.
#[derive(Clone)]
pub struct Interface(Arc<dyn Fn(u32) -> bool + Send + Sync>);

impl Interface {
    pub fn new(is_interface: impl Fn(u32) -> bool + Send + Sync + 'static) -> Self {
        Interface(Arc::new(is_interface))
    }

    pub(crate) fn is(&self, pid: u32) -> bool {
        (self.0)(pid)
    }
}

impl Default for Interface {
    fn default() -> Self {
        Interface::new(|_| false)
    }
}

impl std::fmt::Debug for Interface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Interface")
    }
}

/// The settings the state owner works by, as they are after a change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreSettings {
    /// The language of Auri's own words: "en", "tr".
    pub language: String,
    pub announce_lifecycle: bool,
    /// The key that quits Auri asks what is to be done.
    pub exit_options: bool,
    /// The desktop is kept from going idle while Auri reads on by itself.
    pub keep_display_on: bool,
    pub progress_bars: ProgressOutput,
    /// New text in a terminal and the live regions of a page are said.
    pub dynamic_content: bool,
    /// Programs that draw the terminal's screen themselves are read by what they show.
    pub terminal_programs: bool,
    /// The name of a key that types no character is said as it is pressed.
    pub speak_command_keys: bool,
    pub first_letter: bool,
    /// A sound is played for a word typed that is misspelt.
    pub misspelt_sound: bool,
    /// A key pressed again within these milliseconds is pressed twice.
    pub multiple_press_timeout: u16,
    pub read_on_load: bool,
    pub context: bool,
    pub position: bool,
    pub description: bool,
    pub shortcut: bool,
    pub echo_characters: bool,
    pub echo_words: bool,
    pub spelling: Spelling,
    /// How what Auri said is kept and copied.
    pub said: SaidSettings,
    /// The Auri Cursor follows the focus, and the caret (NVDA's Review Cursor settings).
    pub review_follow_focus: bool,
    pub review_follow_caret: bool,
    /// The Auri Cursor goes to the object under the mouse pointer (NVDA's "Follow mouse cursor").
    pub review_follow_mouse: bool,
    /// NVDA's simple review mode of object navigation.
    pub review_simple: bool,
    pub browse: BrowseSettings,
    pub formatting: FormattingSettings,
    pub braille: BrailleSettings,
    pub mouse: MouseSettings,
    pub screen_curtain: ScreenCurtainSettings,
    pub visual_highlight: HighlightSettings,
    pub ocr: OcrSettings,
    pub math: MathSettings,
    pub controller: ControllerSettings,
    pub resources: ResourceSettings,
    /// How Auri speaks, as the speech queue is told it: the synth settings
    /// ring changes it and tells the queue itself.
    pub speech: auri_speech::SpeechSettings,
    /// When the sound of other programs is made lower (NVDA's audio ducking).
    pub audio_ducking: AudioDucking,
    /// Whether keys are captured now; `None`: as before.
    pub keyboard: Option<bool>,
    /// Say that the configuration was put back to its defaults.
    pub announce_reset: bool,
}

/// When Auri makes the sound of other programs lower, to be heard over it
/// (NVDA's `AudioDuckingMode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AudioDucking {
    /// Never.
    #[default]
    None,
    /// While Auri speaks, and a moment after.
    Outputting,
    /// As long as Auri runs.
    Always,
}

impl AudioDucking {
    /// Every mode, in NVDA's order.
    pub const ALL: [AudioDucking; 3] = [AudioDucking::None, AudioDucking::Outputting, AudioDucking::Always];

    /// From the value of the setting; anything else is NVDA's default, none.
    pub fn from_key(value: &str) -> AudioDucking {
        AudioDucking::ALL.into_iter().find(|m| m.key() == value).unwrap_or_default()
    }

    /// The value of the setting.
    pub fn key(self) -> &'static str {
        match self {
            AudioDucking::None => "none",
            AudioDucking::Outputting => "outputting",
            AudioDucking::Always => "always",
        }
    }

    /// The next mode, around the end (NVDA's `script_cycleAudioDuckingMode`).
    pub fn next(self) -> AudioDucking {
        let at = AudioDucking::ALL.iter().position(|m| *m == self).unwrap_or(0);
        AudioDucking::ALL[(at + 1) % AudioDucking::ALL.len()]
    }
}

/// How the progress of progress bars is reported (NVDA's "Progress bar output").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProgressOutput {
    Off,
    /// Said every ten seconds, and when it is done.
    #[default]
    Speak,
    /// A tone that rises with the progress, at each percent.
    Beep,
    Both,
}

impl ProgressOutput {
    /// The value of the setting.
    pub fn key(self) -> &'static str {
        match self {
            ProgressOutput::Off => "off",
            ProgressOutput::Speak => "speak",
            ProgressOutput::Beep => "beep",
            ProgressOutput::Both => "both",
        }
    }

    /// From the value of the setting; an unknown one speaks.
    pub fn from_key(key: &str) -> ProgressOutput {
        match key {
            "off" => ProgressOutput::Off,
            "beep" => ProgressOutput::Beep,
            "both" => ProgressOutput::Both,
            _ => ProgressOutput::Speak,
        }
    }

    pub fn speaks(self) -> bool {
        matches!(self, ProgressOutput::Speak | ProgressOutput::Both)
    }

    pub fn beeps(self) -> bool {
        matches!(self, ProgressOutput::Beep | ProgressOutput::Both)
    }

    /// The next one, in the order of NVDA's command (NVDA+U): off, speak, beep, both.
    pub fn next(self) -> ProgressOutput {
        match self {
            ProgressOutput::Off => ProgressOutput::Speak,
            ProgressOutput::Speak => ProgressOutput::Beep,
            ProgressOutput::Beep => ProgressOutput::Both,
            ProgressOutput::Both => ProgressOutput::Off,
        }
    }
}

/// The new value of a setting that a command of the state owner changed
/// (Auri+V, the layout tables switch): it is in force already, and is
/// written to the configuration file as the settings window writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingValue {
    Bool(bool),
    Integer(i64),
    Text(String),
    /// The values chosen of a setting of several (NVDA's extra symbol dictionaries).
    List(Vec<String>),
    /// Not set: as the speech server is set up, for a voice.
    Unset,
}

/// What only the state owner knows about the running screen reader.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoreStatus {
    pub uptime: Duration,
    /// "on", "off", "released" or "lost".
    pub keyboard: &'static str,
    pub active_application: Option<String>,
    pub events_received: u64,
    pub announcements: u64,
    pub commands_run: u64,
    pub last_output: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunOutcome {
    /// No command has that identifier.
    Unknown,
    /// It cannot be run in this state, and was not.
    Unavailable,
    /// The command ran; what it made Auri present before it returned.
    Done(Option<SeqRange>),
}

/// The voices of the synthesizer in use, as the synth settings ring goes
/// through them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SynthVoices {
    /// The synthesizer that speaks, and has these voices: it may stand in
    /// for the one that is set. `None`: not known.
    pub synthesizer: Option<auri_speech::Synthesizer>,
    /// The voices, in the order the speech server lists them.
    pub voices: Vec<SynthVoice>,
    /// The variants that the voices which have variants can be spoken in.
    pub variants: Vec<String>,
}

/// One voice of the synthesizer in use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SynthVoice {
    /// The name it is set with.
    pub name: String,
    /// The words it is said with: its name and its language.
    pub words: String,
    /// Whether it can be spoken in the variants.
    pub varied: bool,
}

/// A question to the state owner. Each carries where the answer goes; a
/// dropped sender means the asker went away, which is not an error.
#[derive(Debug)]
pub enum CoreRequest {
    Status(oneshot::Sender<CoreStatus>),
    /// Run a command exactly as its key would; but one that ends Auri asks nothing back.
    Run {
        id: String,
        repeat: u8,
        reply: oneshot::Sender<RunOutcome>,
    },
    /// Answer once everything that was waiting when this arrived has been handled.
    Barrier(oneshot::Sender<u64>),
    /// Work by these settings from now on.
    Configure {
        settings: Box<CoreSettings>,
        reply: oneshot::Sender<()>,
    },
    /// The voices the synthesizer in use has, for the synth settings ring.
    Voices(SynthVoices),
    /// Answer when the screen reader is settled, or at `timeout` with what was not.
    Settled {
        timeout: Duration,
        quiet: Duration,
        speech: SpeechSettled,
        reply: oneshot::Sender<Settled>,
    },
    /// The elements of one kind of the page the list of elements was
    /// opened for; `None`: of the kind acted on last.
    ElementsList {
        kind: Option<String>,
        reply: oneshot::Sender<Result<ElementsListing, RpcError>>,
    },
    /// Go to, or activate, an element of the listing given last, once the
    /// page has the focus again.
    ElementsAct {
        act: ElementsAct,
        reply: oneshot::Sender<Result<(), RpcError>>,
    },
    /// What the window to look for text starts with.
    FindDescribe(oneshot::Sender<FindDescription>),
    /// Look for a text in the page the window was opened for, once the page
    /// has the focus again.
    FindRun {
        run: FindRun,
        reply: oneshot::Sender<Result<(), RpcError>>,
    },
    /// Say this of the configuration profiles: for the settings window, which profile it edits now.
    SayProfile(ProfileNews),
    /// A window of Auri's was asked for while a question of Auri's interface
    /// waits for an answer: say that it cannot open now, as NVDA does.
    DialogPending,
    /// A window of Auri's interface came up and did not get the keyboard: say where it is.
    WindowBehind,
    /// The synthesizer the settings chose (its value of `speech.synthesizer`)
    /// could not start, and the one before speaks on: say so, as NVDA does.
    SynthesizerFailed(String),
    /// The window with the exit options is shown.
    ExitShown,
    /// Auri was to be started again, and no new one came: say so.
    NotRestarted,
    /// The answer to Auri's warning before the screen is made black
    /// (NVDA's Screen Curtain): yes, make it black; no, leave it.
    CurtainAnswer(bool),
    /// What the window of a message shows; `None` when there is none to show.
    MessageDescribe(oneshot::Sender<Option<auri_protocol::MessageDescription>>),
    /// The text of a message's window on the clipboard; false when it could not be put there.
    MessageCopy {
        text: String,
        reply: oneshot::Sender<bool>,
    },
    /// The notifications Auri said, for the window that lists them.
    NotificationsDescribe(oneshot::Sender<auri_protocol::NotificationsDescription>),
    /// The notifications forgotten (the Clear button of that window).
    NotificationsClear(oneshot::Sender<()>),
}

/// The server's way to the state owner.
#[derive(Clone, Debug)]
pub struct CoreLink(pub(crate) mpsc::Sender<CoreRequest>);

impl CoreLink {
    /// Hand a request to the state owner without waiting for room. False when
    /// it has no room for it now, or is gone.
    pub fn try_send(&self, request: CoreRequest) -> bool {
        self.0.try_send(request).is_ok()
    }

    /// Hand the state owner new settings and wait until it works by them.
    /// False when it has no room for the request, is gone, or does not
    /// answer within `wait`.
    pub async fn configure(&self, settings: CoreSettings, wait: Duration) -> bool {
        let (reply, done) = oneshot::channel();
        self.try_send(CoreRequest::Configure { settings: Box::new(settings), reply }) && matches!(tokio::time::timeout(wait, done).await, Ok(Ok(())))
    }
}

/// A link to the state owner that holds at most `capacity` unanswered requests.
pub fn link(capacity: usize) -> (CoreLink, mpsc::Receiver<CoreRequest>) {
    let (tx, rx) = mpsc::channel(capacity.max(1));
    (CoreLink(tx), rx)
}

/// Read access to the output log.
pub trait OutputView: Send + Sync + 'static {
    /// Entries of `kinds` after sequence number `since`, oldest first, at most `limit`.
    fn page(&self, since: u64, limit: usize, kinds: &[OutputKind]) -> OutputPage;
    /// The newest thing said.
    fn last_speech(&self) -> Option<OutputEntry>;
    /// Changes whenever an entry is added; holds the newest sequence number.
    fn watch(&self) -> watch::Receiver<u64>;
}
