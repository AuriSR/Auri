use crate::{EventQueue, Heartbeat, KeyPass, OutputLog, SharedLog, UserInput};
use auri_ax::{AxError, AxEvent, EventKind, NodeId, Protection, Provider, Role, Snapshot};
use auri_i18n::Message;
use auri_rules::{present, present_change, render_speech, Context, Cue, Lexicon, Presentation, Reason, Settings};
use auri_speech::{Fate, Group, Priority, SpeechEvent, SpeechHandle, Utterance};
use std::collections::{HashMap, VecDeque};

#[path = "addons.rs"]
mod addons;
#[path = "agent.rs"]
mod agent;
#[path = "braille.rs"]
mod braille;
#[path = "browse.rs"]
mod browse;
#[path = "changes.rs"]
mod changes;
#[path = "first_letter.rs"]
mod first_letter;
#[path = "notification_actions.rs"]
mod notification_actions;
#[path = "read_only_caret.rs"]
mod read_only_caret;
#[path = "config.rs"]
mod config;
#[path = "control.rs"]
mod control;
#[path = "core_run.rs"]
mod core_run;
#[path = "core_setup.rs"]
mod core_setup;
#[path = "cues.rs"]
mod cues;
#[path = "curtain.rs"]
mod curtain;
#[path = "dispatch.rs"]
mod dispatch;
#[path = "highlight.rs"]
mod highlight;
#[path = "doc.rs"]
mod doc;
#[path = "drop_down.rs"]
mod drop_down;
#[path = "exit.rs"]
mod exit;
#[path = "find.rs"]
mod find;
#[path = "first_look.rs"]
mod first_look;
#[path = "late_answer.rs"]
mod late_answer;
#[path = "focus.rs"]
mod focus;
#[path = "focus_untold.rs"]
mod focus_untold;
#[path = "host.rs"]
mod host;
#[path = "host_marks.rs"]
mod host_marks;
#[path = "line_indent.rs"]
mod line_indent;
#[path = "lock.rs"]
mod lock;
#[path = "login_screen.rs"]
mod login_screen;
#[path = "window_text.rs"]
mod window_text;
#[path = "link_destination.rs"]
mod link_destination;
#[path = "modal.rs"]
mod modal;
#[path = "mouse.rs"]
mod mouse;
#[path = "mouse_act.rs"]
mod mouse_act;
#[path = "misspelt.rs"]
mod misspelt;
#[path = "nav.rs"]
mod nav;
#[path = "own_keys.rs"]
mod own_keys;
#[path = "ducking.rs"]
mod ducking;
#[path = "notices.rs"]
mod notices;
#[path = "notification_history.rs"]
mod notification_history;
#[path = "office.rs"]
mod office;
#[path = "profile_switch.rs"]
mod profile_switch;
#[path = "pronounce.rs"]
mod pronounce;
#[path = "reading.rs"]
mod reading;
#[path = "math.rs"]
mod math;
#[path = "recognition.rs"]
mod recognition;
#[path = "recognition_reading.rs"]
mod recognition_reading;
#[path = "recognition_result.rs"]
mod recognition_result;
#[path = "remote.rs"]
mod remote;
#[path = "report.rs"]
mod report;
#[path = "resources.rs"]
mod resources;
#[path = "review.rs"]
mod review;
#[path = "rows_gone.rs"]
mod rows_gone;
#[path = "said.rs"]
mod said;
#[path = "say.rs"]
mod say;
#[path = "secure.rs"]
mod secure;
#[path = "spelling.rs"]
mod spelling;
#[path = "select.rs"]
mod select;
#[path = "selected.rs"]
mod selected;
#[path = "speech_ring.rs"]
mod speech_ring;
#[path = "speech_viewer.rs"]
mod speech_viewer;
#[path = "stats.rs"]
mod stats;
#[path = "system.rs"]
mod system;
#[path = "table.rs"]
mod table;
#[path = "terminal.rs"]
mod terminal;
#[path = "terminal_system.rs"]
mod terminal_system;
#[path = "without_pauses.rs"]
mod without_pauses;
#[path = "toggles.rs"]
mod toggles;
#[path = "touch.rs"]
mod touch;
#[path = "text.rs"]
mod text;
#[path = "text_end.rs"]
mod text_end;
#[path = "typed_echo.rs"]
mod typed_echo;
#[path = "typed_keys.rs"]
mod typed_keys;
#[path = "windows.rs"]
mod windows;
pub use agent::{agent_runs, AgentAct, AgentApplication, AgentAsk, AgentBlocked, AgentFocus, AgentObject, AgentRequest, AgentWindow, AgentWindowId, AGENT_ASKS};
use auri_control::CoreRequest;
pub use browse::layers;
pub use config::CoreConfig;
pub use curtain::Curtain;
pub use ducking::Ducking;
pub use highlight::{Frame, FrameKind, ScreenArea, Highlighter};
pub use host::{Battery, ClipboardUnread, Host, HostNews, PlainWindow, PowerStatus, Typing};
pub use resources::{ResourceAsk, WifiNews};
pub use host_marks::{MarkNews, Reached};
pub use mouse::{MouseButton, PointerNews};
pub use math::{MathReader, MathWords};
pub use recognition::{Recognition, RecognitionError, Recognizer};
pub use recognition_result::{RecognizedLine, RecognizedWord};
pub use remote::{RemoteOutput, RemoteRequest, REMOTE_OUTPUTS, REMOTE_SPEECH_WAITING};
use control::{event_node, Activity, SpeechInFlight, Waiter};
use focus::{context_of, resolve_focus, Outcome, Reported};
pub use stats::Stats;
use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};
pub use terminal_system::{Cells, CellsAsk, TerminalAsk, TerminalFront};
pub use text::TEXT_GROUP;
use text::{read_focus_text, FocusText, LastKey, SayAll, TextTrack};
use tokio::sync::{mpsc, watch};
use tokio::time::Instant as Tick;

/// Supersession group of focus announcements: a newer one replaces older ones.
pub const FOCUS_GROUP: Group = 1;
/// Tolerance when comparing a key's time stamp with an event's.
const MODIFIER_SKEW: Duration = Duration::from_millis(50);
/// Supersession group of command results.
pub const COMMAND_GROUP: Group = 2;
/// Supersession group of changes on the focused object: a newer one replaces
/// older ones, and none of them cuts off a focus announcement.
pub const CHANGE_GROUP: Group = 4;

#[derive(Default)]
struct Tracker {
    /// The object the user is on.
    focus: Option<NodeId>,
    /// The object the application reports as focused. Not `focus` when the
    /// user is on an item inside it (an active descendant, a selected tab),
    /// or when it is a part that stands for its control (the button of a
    /// combo box).
    reported: Option<NodeId>,
    /// The user is on an item inside `reported`, which keeps the focus.
    on_item: bool,
    /// That item was named by `reported` as its active descendant: the
    /// container says where the user is, and its selection is something else.
    item_by_descendant: bool,
    /// The control keeps its selection in a container nested inside it.
    nests_selection: bool,
    /// The focused object and its ancestors, nearest first.
    chain: Vec<NodeId>,
    last_focus_at: Option<Tick>,
    /// A window the focus is in was reported as left since the focus was
    /// said: the focus reported again there is a return, and is said again.
    window_left: bool,
    /// Another program had something said since: the switcher of the window
    /// manager, which names the windows the user goes through.
    told_elsewhere: bool,
    /// The focused object as it was last presented: what a change is measured against.
    presented: Option<Snapshot>,
    /// Focus is on a drop-down, or in its list, that Auri opens and closes.
    opener: Option<drop_down::Opener>,
}

enum Wake {
    Shutdown,
    SayAllFeed,
    Input(UserInput),
    Beat,
    Speech(SpeechEvent),
    WindowTimer,
    LeaveTimer,
    Event(AxEvent),
    /// A terminal that reports nothing about its text is to be looked at.
    TerminalLook,
    /// A page browse mode came to may still be loading.
    PageTimer,
    Control(CoreRequest),
    Remote(RemoteOutput),
    /// The computer told something by itself.
    Host(HostNews),
    /// A client waiting for Auri to settle may have its answer now.
    Settle,
    /// Everything else had its turn after a request of a program was served.
    Yielded,
    /// The office part has something to look at again.
    OfficeTimer,
    /// A typed character whose insertion was not reported is to be said.
    TypedTimer,
    /// A second went by after the letter the cursor moved onto: its word is said.
    DescriptionTimer,
    MisspeltTimer,
    /// The braille display was taken or lost, or a key of it pressed.
    Braille(auri_braille::DisplayNews),
    /// The message on the braille display is to go.
    BrailleTimer,
    /// The pointer moved, or a button of it went down.
    Pointer(Vec<PointerNews>),
    /// The pointer's new shape is to be said.
    ShapeTimer,
    /// A recognition of the screen is done.
    Recognized(recognition::Recognized),
    /// A recognition result is to be recognized again.
    RecognitionTimer,
    /// The computer answered to a report of the Resource Monitor.
    Gathered(resources::Gathered),
    /// The Resource Monitor's keys are to go off.
    ResourcesTimer,
    /// An add-on asks something.
    Addon(auri_control::AddonAsk),
    /// Auri Agent asks something.
    Agent(AgentAsk),
}

/// Puts text on the clipboard; false when it could not.
type ClipboardFn = Box<dyn Fn(&str) -> bool + Send + Sync>;
/// Types for Auri (braille input); false when it could not.
type TypingFn = Box<dyn Fn(Typing) -> bool + Send + Sync>;
/// Told `true` when Auri starts reading on by itself and `false` when it stops.
type ReadingOnFn = Box<dyn Fn(bool) + Send + Sync>;
/// Where the pointer is on the screen, when the session tells.
type PointerAtFn = Box<dyn Fn() -> Option<(i32, i32)> + Send + Sync>;
/// Opens a window of Auri's interface ("menu", "settings", "shortcuts");
/// false when it could not be started.
type InterfaceFn = Box<dyn Fn(&str) -> bool + Send + Sync>;
/// Starts Auri again, in debug mode or not.
type RestartFn = Box<dyn Fn(bool) + Send + Sync>;
/// Opens an address with the program the desktop has for it.
type OpenAddressFn = Box<dyn Fn(&str) -> bool + Send + Sync>;
/// Plays a sound; false when it cannot be heard.
type SoundFn = Box<dyn Fn(Cue) -> bool + Send + Sync>;
/// Switches input help on and off: while it is on, every key comes to the
/// state owner as `UserInput::Help`. False when it cannot be switched on.
type InputHelpFn = Box<dyn Fn(bool) -> bool + Send + Sync>;
/// Writes a setting a command changed to the configuration file, without
/// waiting for it.
type SaveFn = Box<dyn Fn(&'static str, auri_control::SettingValue) + Send + Sync>;

/// The state owner.
pub struct Core<P: Provider> {
    provider: Arc<P>,
    queue: Arc<EventQueue>,
    speech: SpeechHandle,
    speech_events: mpsc::UnboundedReceiver<SpeechEvent>,
    log: SharedLog,
    cfg: CoreConfig,
    lexicon: Lexicon,
    tracker: Tracker,
    /// A window activation waiting for its focus event.
    pending_window: Option<(NodeId, Tick)>,
    /// The window focus is in was reported as left: believed at this time,
    /// unless it is entered again or receives focus before. With it, when
    /// the report arrived.
    leaving: Option<(NodeId, Tick, Instant)>,
    unresponsive_noticed: HashMap<Arc<str>, Tick>,
    /// The announcement said last: whose, what, and when.
    last_announcement: Option<(Arc<str>, String, Tick)>,
    /// What applications asked to be said at the moment of the last such request, and when each came.
    announced_together: Vec<(Arc<str>, String, Tick)>,
    /// Keys pressed that no announcement has answered yet: each lets one
    /// announcement be said though it repeats the one before.
    keys_unannounced: u8,
    /// The alert said last: its application, what it said, and when. A live
    /// region with the alert role is reported both as an alert that appears
    /// and as a change of a live region: it is said once.
    last_alert: Option<(Arc<str>, String, Tick)>,
    /// Documents: the mode of each application and the reading position.
    browse: browse::Browse,
    /// Switches the groups of plain keys that are Auri's: a bit for each
    /// group that is on (see [`layers`]).
    layer: Option<Box<dyn Fn(u32) + Send + Sync>>,
    /// Typed characters said from the keyboard, where the application reports none.
    typed: typed_echo::TypedEcho,
    /// The keys that type whose characters were not seen yet.
    typed_keys: typed_keys::TypedKeys,
    /// Passes keys on to the application (see [`KeyPass`]).
    pass: Option<Box<dyn Fn(KeyPass) + Send + Sync>>,
    /// The cell of a table of an application that was presented last: its
    /// table, row and column. A row is read whole when it is come to; along
    /// a row, the heading of the column and the cell.
    last_cell: Option<focus::LastCell>,
    /// The row or column heading read for the cell that is about to be
    /// presented; taken when it is.
    row_reading: Option<focus::RowReading>,
    /// What a dialog that focus is entering says, read just before the
    /// focus is presented: the dialog, and the text of its labels.
    dialog_text: Option<focus::DialogText>,
    /// The dialog whose text was said last. It is not said again when focus
    /// comes back to it from something of its own (the list of one of its
    /// combo boxes is a window of its own to some toolkits).
    dialog_said: Option<NodeId>,
    /// The platform connection was lost, and has not been made again.
    disconnected: bool,
    /// What is active is looked for again: nothing was found at the start.
    first_look: first_look::Next,
    /// What could not be read when it got the focus, asked for again (see `late_answer.rs`).
    awaited: Option<late_answer::Awaited>,
    /// What had the focus lost it, and what has it now was not reported.
    focus_untold: Option<focus_untold::Untold>,
    /// An alert that is a window of its own and appeared: said when focus
    /// arrives in it, or after a short while when none does.
    pending_alert: Option<(NodeId, Instant, Tick)>,
    /// The alert or notification said last, and when.
    last_appeared: Option<(NodeId, Tick)>,
    /// The progress bar reported last: which, what percentage, and when.
    last_progress: Option<(NodeId, i64, Tick)>,
    /// The progress bar beeped for last, and at what percent.
    last_progress_beep: Option<(NodeId, i64)>,
    announcements: u64,
    input: Option<mpsc::UnboundedReceiver<UserInput>>,
    heartbeat: Option<Arc<Heartbeat>>,
    /// The last thing said, for the repeat command.
    last_said: Option<String>,
    /// What was said, to go back through it.
    said: said::Said,
    /// The letters typed to go to an item of a list.
    by_letter: first_letter::ByLetter,
    /// The symbol level of the next thing said, when not the user's: a program's (NVDA's speakSsml).
    symbol_level: Option<auri_pronounce::SymbolLevel>,
    /// The utterance whose index marks from [`spelling::BEEP_MARKS`] on are the beeps of the capitals spelled in it.
    capital_beeps: Option<u64>,
    /// The word that stands for the letter the cursor moved onto, to be said a second after the letter.
    described: spelling::Described,
    /// The words typed that may be misspelt.
    misspelt: misspelt::Misspelt,
    /// A program's speech with marks, while it is spoken.
    marked: Vec<host_marks::Marked>,
    commands_run: u64,
    /// When the Auri modifier, or a plain key of Auri's, went down, and up
    /// again (`None` while it is down): the last few times, oldest first.
    modifier_spans: VecDeque<(Instant, Option<Instant>)>,
    /// The focused text object, if focus is in one.
    text: Option<TextTrack>,
    /// The focused terminal, when that text object is one.
    terminal: Option<terminal::Terminal>,
    /// The prompt of each terminal seen, kept when the focus leaves it: a
    /// terminal come back to says, at its first look, what is typed after
    /// its prompt as well, which is no prompt (see `terminal`).
    prompts: HashMap<NodeId, String>,
    /// What was seen of each terminal beside its text, kept when the focus leaves it.
    sights: HashMap<NodeId, terminal::Sight>,
    /// Table mode in terminals.
    terminal_tables: terminal::Tables,
    /// What terminals do not say because the user asked it.
    terminal_quiet: terminal::Quiet,
    last_key: Option<LastKey>,
    say_all: Option<SayAll>,
    clipboard: Option<ClipboardFn>,
    /// The keyboard's typing, for braille input.
    typing: Option<TypingFn>,
    /// The commands the braille display's keys run.
    display_keys: auri_braille::DisplayKeys,
    /// Told when continuous reading starts and stops, to keep the desktop awake.
    reading_on: Option<ReadingOnFn>,
    /// Asked where the pointer is on the screen (an X11 session).
    pointer_at: Option<PointerAtFn>,
    /// The size of the screen, when the session tells.
    screen_size: Option<PointerAtFn>,
    /// What it was told last.
    reading_was_on: bool,
    interface: Option<InterfaceFn>,
    /// The user asked to quit, and no window with the exit options has come since.
    exit_asked: Option<Tick>,
    /// Starts Auri again, without waiting for it.
    restart: Option<RestartFn>,
    /// Without it the links of an office document lead nowhere outside it.
    open_address: Option<OpenAddressFn>,
    /// NVDA's speech viewer, shared with the control server its window asks.
    speech_viewer: auri_control::SpeechViewer,
    /// Where cues are heard; without it they are said in words.
    sounds: Option<SoundFn>,
    /// Where a setting a command changed is kept; without it the change
    /// lasts until Auri exits.
    save: Option<SaveFn>,
    /// Requests from the control server, or from within Auri where it has none.
    control: Option<mpsc::Receiver<CoreRequest>>,
    /// Auri's windows can be reached: the control server they talk to runs.
    windows: bool,
    /// Where requests for the Remote Access session go, and what it asks for comes from.
    remote: Option<mpsc::UnboundedSender<RemoteRequest>>,
    /// Bounded: speech of another computer is dropped rather than piled up (see [`REMOTE_OUTPUTS`]).
    remote_outputs: Option<mpsc::Receiver<RemoteOutput>>,
    /// Where the commands of Auri Agent go, and what its task asks comes from.
    agent: Option<mpsc::UnboundedSender<AgentRequest>>,
    agent_asks: Option<mpsc::Receiver<AgentAsk>>,
    /// The application the user was in last, for the agent's conversations: never one of Auri's own windows.
    agent_application: Option<AgentApplication>,
    /// The computer, asked for its power and its clipboard, and what it tells by itself.
    host: Option<Arc<dyn Host>>,
    host_news: Option<mpsc::UnboundedReceiver<HostNews>>,
    /// Whether the computer was plugged in when that was last known.
    plugged_in: Option<bool>,
    /// The message shown last in a window of its own (NVDA's browseable message).
    shown_message: Option<auri_protocol::MessageDescription>,
    /// The notifications said (Orca's notification presenter).
    notifications: notification_history::History,
    /// Makes the sound of other programs lower (NVDA's audio ducking).
    ducking: Option<Arc<dyn ducking::Ducking>>,
    /// The name of the key pressed last was said (NVDA's command keys).
    key_named: toggles::KeyNamed,
    /// NVDA's Screen Curtain.
    curtain: curtain::CurtainState,
    /// NVDA's Visual Highlight.
    highlight: highlight::HighlightState,
    recognition: recognition::RecognitionState,
    resources: resources::Resources,
    /// What reads formulas, and the one the user is in.
    math: math::MathState,
    /// NVDA's secure mode, on the login screen.
    secure: bool,
    /// Clients waiting for a barrier: the number of events that must have left the queue.
    barriers: Vec<(u64, tokio::sync::oneshot::Sender<u64>)>,
    /// Clients waiting for Auri to be settled.
    waiters: Vec<Waiter>,
    /// When something last happened, and what.
    last_activity: (Tick, Activity),
    speech_in_flight: SpeechInFlight,
    started: Instant,
    /// "on", "off", "released" or "lost".
    keyboard: &'static str,
    /// The change announcement that may still be waiting or being spoken.
    /// The window the user is in and its title as it was last known.
    window_title: Option<(NodeId, String)>,
    /// The active window, which offers nothing through the accessibility
    /// bus and has the focus itself, by the window system's identifier, with
    /// its title as it was last said.
    plain_window: Option<(u32, String)>,
    /// What Wine shows in it, when it is one of Wine's own.
    plain_wine: Option<auri_i18n::WineWindow>,
    /// When an application last reported a window becoming active or a focus.
    accessible_since: Option<Instant>,
    change_said: Option<u64>,
    /// The change said before that one, when it may still be being spoken
    /// (a value that changes by itself does not cut itself off).
    change_before: Option<u64>,
    /// The Auri Cursor (NVDA's review cursor): its mode, what it reviews and the place in it.
    review: review::Review,
    braille: braille::Braille,
    /// The pointer, as NVDA's mouse tracking follows it.
    mouse: mouse::Mouse,
    /// The Touch Cursor, while it is on.
    touch: Option<touch::Touch>,
    /// The application the focus is in, by its bus name and its name, as the pronouncer and the profiles were told.
    pronounce_app: Option<(Arc<str>, Option<String>)>,
    /// NVDA's configuration profiles, told of their triggers.
    profiles: profile_switch::Switch,
    /// The speech mode in force (NVDA's, Auri+S).
    speech_mode: speech_ring::SpeechMode,
    /// A command that reports something runs: it speaks in on-demand mode.
    on_demand: bool,
    /// The synth settings ring.
    ring: speech_ring::Ring,
    /// Sleep mode: the applications, by their connection, that are not read.
    asleep: std::collections::HashSet<Arc<str>>,
    /// What has focus as it was reported last, in whatever application: an
    /// application in sleep mode is known to have it this way.
    reported_focus: Option<NodeId>,
    /// Switches input help on and off, where keys are captured.
    input_help: Option<InputHelpFn>,
    /// Input help is on.
    helping: bool,
    /// A lock screen.
    lock: lock::Lock,
    /// A login screen that no key reaches Auri in.
    login: login_screen::LoginScreen,
    /// What LibreOffice's documents need beyond what every application gets.
    office: office::Office,
    indent: line_indent::IndentState,
    addons: addons::AddonLink,
}

impl<P: Provider> Core<P> {
    /// The output log, shared with whoever observes it.
    pub fn log(&self) -> SharedLog {
        self.log.clone()
    }
}
