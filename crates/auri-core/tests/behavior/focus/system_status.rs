//! NVDA's reports of the system status: the battery (NVDA+Shift+B), the
//! charger plugged in or pulled out, and the text on the clipboard (NVDA+C:
//! once read, twice spelled, three times spelled with words for the
//! letters). Against a stand-in for the computer, with paused time; what
//! the speech backend was given is recorded.
use auri_control::{ControllerInterrupt, ControllerSettings};
use auri_core::{Battery, Core, CoreConfig, EventQueue, Host, HostNews, MarkNews, PowerStatus, Reached, UserInput};
use auri_speech::recording::{Recording, RecordingBackend};
use auri_testkit::MockProvider;
use futures_util::future::BoxFuture;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

struct Computer {
    power: Mutex<Option<PowerStatus>>,
    clipboard: Mutex<Result<Option<String>, auri_core::ClipboardUnread>>,
    /// What it was told of game controllers.
    controllers: Mutex<Vec<ControllerSettings>>,
}

impl Host for Computer {
    fn power(&self) -> BoxFuture<'static, Option<PowerStatus>> {
        let power = *self.power.lock().unwrap();
        Box::pin(async move { power })
    }
    fn clipboard_text(&self) -> BoxFuture<'static, Result<Option<String>, auri_core::ClipboardUnread>> {
        let text = self.clipboard.lock().unwrap().clone();
        Box::pin(async move { text })
    }
    fn watch_controllers(&self, settings: ControllerSettings) {
        self.controllers.lock().unwrap().push(settings);
    }
}

struct Harness {
    computer: Arc<Computer>,
    news: mpsc::UnboundedSender<HostNews>,
    input: mpsc::UnboundedSender<UserInput>,
    recording: Recording,
}

fn start() -> Harness {
    start_speaking(Duration::from_millis(10))
}

/// With each utterance taking `taking` to be spoken.
fn start_speaking(taking: Duration) -> Harness {
    start_with(CoreConfig { announce_lifecycle: false, ..Default::default() }, taking)
}

fn start_with(cfg: CoreConfig, taking: Duration) -> Harness {
    let queue = Arc::new(EventQueue::new(64));
    let (backend, recording) = RecordingBackend::new(taking);
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, keys) = mpsc::unbounded_channel();
    let (news, told) = mpsc::unbounded_channel();
    let computer = Arc::new(Computer { power: Mutex::default(), clipboard: Mutex::new(Ok(None)), controllers: Mutex::default() });
    let core = Core::new(Arc::new(MockProvider::new()), queue, speech, rx, cfg).with_input(keys).with_host(computer.clone(), told);
    tokio::spawn(core.run(std::future::pending()));
    Harness { computer, news, input, recording }
}

impl Harness {
    async fn command(&self, id: &str, repeat: u8) -> String {
        self.input.send(UserInput::Command { id: id.into(), repeat, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.last_spoken()
    }
    async fn tell(&self, status: PowerStatus) {
        self.news.send(HostNews::Power(status)).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    fn last_spoken(&self) -> String {
        self.recording.texts().last().cloned().unwrap_or_default()
    }
    fn power(&self, status: Option<PowerStatus>) {
        *self.computer.power.lock().unwrap() = status;
    }
}

fn on_battery(percent: u8, seconds_left: Option<u64>) -> PowerStatus {
    PowerStatus { plugged_in: false, battery: Some(Battery { percent, seconds_left }) }
}

#[tokio::test(start_paused = true)]
async fn the_battery_is_said_as_nvda_says_it_its_charge_and_time_first() {
    let h = start();
    h.power(Some(on_battery(54, Some(3600 + 34 * 60 + 20))));
    assert_eq!(h.command("read.battery", 1).await, "54 percent 1 hour and 34 minutes remaining Unplugged");
    h.power(Some(on_battery(20, Some(2 * 3600))));
    assert_eq!(h.command("read.battery", 1).await, "20 percent 2 hours remaining Unplugged");
    h.power(Some(on_battery(3, Some(45))));
    assert_eq!(h.command("read.battery", 1).await, "3 percent Less than 1 minute remaining Unplugged");
    h.power(Some(on_battery(61, Some(60))));
    assert_eq!(h.command("read.battery", 1).await, "61 percent 1 minute remaining Unplugged");
    // Plugged in, how long it lasts is not known, and not said.
    h.power(Some(PowerStatus { plugged_in: true, battery: Some(Battery { percent: 100, seconds_left: None }) }));
    assert_eq!(h.command("read.battery", 1).await, "100 percent Plugged in");
    h.power(Some(PowerStatus { plugged_in: true, battery: None }));
    assert_eq!(h.command("read.battery", 1).await, "No system battery");
    h.power(None);
    assert_eq!(h.command("read.battery", 1).await, "Unknown power status");
}

#[tokio::test(start_paused = true)]
async fn the_charger_plugged_in_or_pulled_out_is_said_with_that_first_and_only_when_it_changed() {
    let h = start();
    // What the computer tells at start is only taken note of.
    h.tell(PowerStatus { plugged_in: true, battery: Some(Battery { percent: 80, seconds_left: None }) }).await;
    assert_eq!(h.last_spoken(), "");
    h.tell(on_battery(80, Some(5 * 3600))).await;
    assert_eq!(h.last_spoken(), "Unplugged 80 percent 5 hours remaining");
    // The same again (the battery draining) is not news.
    h.tell(on_battery(79, Some(5 * 3600))).await;
    assert_eq!(h.recording.texts().len(), 1, "{:?}", h.recording.texts());
    h.tell(PowerStatus { plugged_in: true, battery: Some(Battery { percent: 79, seconds_left: None }) }).await;
    assert_eq!(h.last_spoken(), "Plugged in 79 percent");
}

#[tokio::test(start_paused = true)]
async fn the_charger_is_said_after_what_is_being_said_which_it_does_not_cut_off() {
    let h = start_speaking(Duration::from_secs(2));
    h.tell(PowerStatus { plugged_in: true, battery: Some(Battery { percent: 80, seconds_left: None }) }).await;
    h.news.send(HostNews::Message("A long line read".into())).unwrap();
    h.tell(on_battery(80, Some(5 * 3600))).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(h.recording.cancels(), 0, "{:?}", h.recording.texts());
    assert_eq!(h.recording.texts(), ["A long line read", "Unplugged 80 percent 5 hours remaining"]);
}

#[tokio::test(start_paused = true)]
async fn the_clipboard_is_read_spelled_and_spelled_with_words_and_a_long_text_by_its_length() {
    let h = start();
    assert_eq!(h.command("read.clipboard", 1).await, "There is no text on the clipboard");
    *h.computer.clipboard.lock().unwrap() = Ok(Some("  \n".into()));
    assert_eq!(h.command("read.clipboard", 1).await, "There is no text on the clipboard");
    *h.computer.clipboard.lock().unwrap() = Ok(Some("Hi there".into()));
    assert_eq!(h.command("read.clipboard", 1).await, "Hi there");
    // Spelled, each character is an utterance of its own.
    let last_eight = |h: &Harness| {
        let all = h.recording.texts();
        all[all.len() - 8..].iter().map(|part| part.trim().to_string()).collect::<Vec<_>>()
    };
    h.command("read.clipboard", 2).await;
    assert_eq!(last_eight(&h), ["H", "i", "space", "t", "h", "e", "r", "e"]);
    h.command("read.clipboard", 3).await;
    assert_eq!(last_eight(&h), ["Hotel", "India", "space", "Tango", "Hotel", "Echo", "Romeo", "Echo"]);
    *h.computer.clipboard.lock().unwrap() = Ok(Some("ş".repeat(1023)));
    assert_eq!(h.command("read.clipboard", 1).await, "ş".repeat(1023));
    *h.computer.clipboard.lock().unwrap() = Ok(Some("ş".repeat(1024)));
    assert_eq!(h.command("read.clipboard", 1).await, "The clipboard contains a large amount of text. It is 1024 characters long");
    // Nobody could read it: that is not the same as nothing there.
    *h.computer.clipboard.lock().unwrap() = Err(auri_core::ClipboardUnread);
    assert_eq!(h.command("read.clipboard", 1).await, "The clipboard is not available");
}

#[tokio::test(start_paused = true)]
async fn what_programs_ask_through_orca_s_service_is_queued_and_their_interrupt_stops_speech() {
    let h = start();
    // Two messages at once: the second waits for the first, as Orca queues them.
    h.news.send(HostNews::Message("Build finished".into())).unwrap();
    h.news.send(HostNews::Message("3 warnings".into())).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.recording.texts(), ["Build finished", "3 warnings"]);
    // Stopped while it speaks: what was waiting is not said either.
    let before = h.recording.cancels();
    h.news.send(HostNews::Message("Compiling".into())).unwrap();
    h.news.send(HostNews::Message("still compiling".into())).unwrap();
    // It has begun: what is stopped in the same moment it is asked for never reaches the speech server.
    tokio::time::sleep(Duration::from_millis(10)).await;
    h.news.send(HostNews::Interrupt).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(h.recording.cancels() > before);
    assert_eq!(h.last_spoken(), "Compiling");
    h.news.send(HostNews::OrcaAlongside { switch: Some("Super+Alt+S") }).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.last_spoken(), "Orca is running too, so both will speak. If Orca was turned on with Super+Alt+S, press it again to turn it off.");
}

#[tokio::test(start_paused = true)]
async fn a_programs_marks_are_told_as_the_stretches_before_them_are_spoken() {
    let h = start_speaking(Duration::from_millis(500));
    let mark = |m: &str| Some(m.to_string());
    let parts = vec![("One".to_string(), mark("a")), (String::new(), mark("b")), ("two".into(), mark("c")), (String::new(), None)];
    let (reached, mut told) = Reached::channel();
    h.news.send(HostNews::SpeakMarked { parts, priority: auri_speech::Priority::Normal, symbol_level: None, reached }).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(told.try_recv().is_err(), "nothing told before the first stretch is spoken");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(told.try_recv(), Ok(MarkNews::Reached("a".into())));
    // A mark right after another is told with it.
    assert_eq!(told.try_recv(), Ok(MarkNews::Reached("b".into())));
    assert!(told.try_recv().is_err());
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(told.try_recv(), Ok(MarkNews::Reached("c".into())));
    assert_eq!(told.try_recv(), Ok(MarkNews::Done { cancelled: false }));
    assert_eq!(h.recording.texts(), ["One", "two"]);
    // Stopped while it is spoken: the end is told as stopped, and the rest is not said.
    let parts = vec![("Three".to_string(), mark("d")), ("four".into(), None)];
    let (reached, mut told) = Reached::channel();
    h.news.send(HostNews::SpeakMarked { parts, priority: auri_speech::Priority::Normal, symbol_level: None, reached }).unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    h.news.send(HostNews::Interrupt).unwrap();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(told.try_recv(), Ok(MarkNews::Done { cancelled: true }));
    assert_eq!(h.recording.texts(), ["One", "two", "Three"]);
    // Many marks: given to speech a few at a time, all spoken, every mark told in order.
    let parts: Vec<_> = (0..100).map(|n| (format!("w{n}"), mark(&n.to_string()))).collect();
    let (reached, mut told) = Reached::channel();
    h.news.send(HostNews::SpeakMarked { parts, priority: auri_speech::Priority::Normal, symbol_level: None, reached }).unwrap();
    tokio::time::sleep(Duration::from_secs(80)).await;
    let all: Vec<MarkNews> = std::iter::from_fn(|| told.try_recv().ok()).collect();
    let want: Vec<MarkNews> = (0..100).map(|n| MarkNews::Reached(n.to_string())).chain([MarkNews::Done { cancelled: false }]).collect();
    assert_eq!(all, want);
    assert_eq!(h.recording.texts().len(), 103);
}

#[tokio::test(start_paused = true)]
async fn what_is_queued_while_a_program_s_marked_speech_is_spoken_comes_after_all_of_it() {
    let h = start_speaking(Duration::from_millis(500));
    let parts: Vec<_> = (0..8).map(|n| (format!("w{n}"), Some(n.to_string()))).collect();
    let (reached, _told) = Reached::channel();
    h.news.send(HostNews::SpeakMarked { parts, priority: auri_speech::Priority::Normal, symbol_level: None, reached }).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    h.news.send(HostNews::Message("Later".into())).unwrap();
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert_eq!(h.recording.texts(), ["w0", "w1", "w2", "w3", "w4", "w5", "w6", "w7", "Later"]);
}

#[tokio::test(start_paused = true)]
async fn a_program_s_speech_beginning_with_a_mark_cuts_off_what_is_said_when_it_asks_to() {
    let h = start_speaking(Duration::from_secs(5));
    h.news.send(HostNews::Message("A long story".into())).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let before = h.recording.cancels();
    let parts = vec![(String::new(), Some("start".to_string())), ("Now".into(), None)];
    let (reached, mut told) = Reached::channel();
    h.news.send(HostNews::SpeakMarked { parts, priority: auri_speech::Priority::Interrupt, symbol_level: None, reached }).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(h.recording.cancels() > before, "what was being said is cut off");
    assert_eq!(told.try_recv(), Ok(MarkNews::Reached("start".into())));
}

#[tokio::test(start_paused = true)]
async fn a_game_controller_stops_speech_when_the_settings_say_so() {
    let buttons = ControllerSettings { mode: ControllerInterrupt::Buttons, dead_zone: 30 };
    let h = start_with(CoreConfig { announce_lifecycle: false, controller: buttons, ..Default::default() }, Duration::from_secs(5));
    h.news.send(HostNews::Message("A long story".into())).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(*h.computer.controllers.lock().unwrap(), [buttons], "the host is told to watch as Auri starts");
    let before = h.recording.cancels();
    h.news.send(HostNews::ControllerInput).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(h.recording.cancels() > before, "speech stopped");
    // Off: nothing is stopped, whatever comes.
    let h = start_with(CoreConfig { announce_lifecycle: false, ..Default::default() }, Duration::from_secs(5));
    h.news.send(HostNews::Message("A long story".into())).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let before = h.recording.cancels();
    h.news.send(HostNews::ControllerInput).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.recording.cancels(), before);
}
