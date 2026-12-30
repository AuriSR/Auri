//! NVDA's configuration profiles, as far as the state owner has to do with
//! them: their triggers are told before anything they concern is said, and
//! the settings given back are in force by then. Against the in-memory
//! provider, with paused time and a stand-in keeper of profiles that writes
//! down what it was told, and how much had been said by then.
use auri_ax::{AxEvent, EventKind, NodeId, Role, State};
use auri_control::{CoreLink, CoreRequest, CoreSettings, ProfileAnswer, ProfileNews};
use auri_core::{Core, CoreConfig, EventQueue, KeyCause, SharedLog, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const OTHER_APP: &str = ":1.9";
const NOTES: u32 = 4;

use crate::support::profiles as keeper;
use keeper::*;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
    speech: auri_speech::SpeechHandle,
    link: CoreLink,
    /// What reached the speech backend.
    recording: auri_speech::recording::Recording,
}

/// Two applications: an editor with a button and a field of several lines,
/// and a browser with a button. `keeper`: the profiles; `None`: there are none.
fn start(keeper: Option<Arc<Keeper>>) -> Harness {
    let p = MockProvider::new();
    let editor = p.add(node(1), None, Role::Application, "Editor", &[]);
    let w = p.add(node(2), Some(&editor), Role::Window, "Editor", &[]);
    p.set_rect(&w, 0, 0, 400, 300);
    let price = p.add(node(3), Some(&w), Role::Button, "Price", &[State::Focusable]);
    p.set_rect(&price, 10, 10, 60, 20);
    let notes = p.add(node(NOTES), Some(&w), Role::Entry, "Notes", &[State::Focusable, State::Editable, State::MultiLine]);
    p.set_rect(&notes, 10, 40, 200, 60);
    p.set_text(&notes, "First line.\nSecond line.\nThird line.", 0);
    p.lay_out_text(&notes, 20, 8);
    let browser = p.add(NodeId::new(OTHER_APP, "/app", 0), None, Role::Application, "Firefox", &[]);
    let bw = p.add(NodeId::new(OTHER_APP, "/w", 0), Some(&browser), Role::Window, "Firefox", &[]);
    p.add(NodeId::new(OTHER_APP, "/b", 0), Some(&bw), Role::Button, "Save page", &[State::Focusable]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, recording) = RecordingBackend::new(Duration::from_millis(50));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, keys) = mpsc::unbounded_channel();
    let handle = speech.clone();
    let (link, requests) = auri_control::link(8);
    let mut core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() })
        .with_input(keys)
        .with_control(requests);
    let log = core.log();
    if let Some(keeper) = keeper {
        let _ = keeper.log.set(log.clone());
        core = core.with_profiles(keeper);
    }
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, log, speech: handle, link, recording }
}

impl Harness {
    async fn focus(&self, n: NodeId) {
        self.provider.set_focus(&n);
        self.queue.push(AxEvent::now(EventKind::FocusGained(n)));
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    fn command(&self, id: &str) {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
    }
    fn said(&self) -> Vec<String> {
        said_in(&self.log)
    }
    /// The field holds forty lines.
    fn long_text(&self) {
        self.provider.set_text(&node(NOTES), &(0..40).map(|i| format!("Line number {i}.\n")).collect::<String>(), 0);
        self.provider.lay_out_text(&node(NOTES), 20, 8);
    }
}

fn reading_keeper() -> Arc<Keeper> {
    Arc::new(Keeper { reading: Some(turkish()), ..Default::default() })
}

#[tokio::test(start_paused = true)]
async fn the_first_words_in_an_application_with_a_profile_follow_that_profile() {
    let keeper = Arc::new(Keeper { apps: HashMap::from([("Firefox".to_string(), turkish())]), ..Default::default() });
    let h = start(Some(keeper.clone()));
    h.focus(node(3)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("Editor, window. Price, button"));
    h.focus(NodeId::new(OTHER_APP, "/b", 0)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("Firefox pencere. Save page düğmesi"), "said by the profile's settings");
    // Back: the profile is left before anything of the editor is said.
    h.focus(node(3)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("Editor, window. Price, button"));
    // Each application is told once, before anything of it is said; the
    // same application again is no news.
    h.focus(node(NOTES)).await;
    assert_eq!(keeper.told(), [("application Editor".to_string(), 0), ("application Firefox".to_string(), 1), ("application Editor".to_string(), 2)]);
}

#[tokio::test(start_paused = true)]
async fn say_all_follows_its_profile_from_its_first_line_and_leaves_it_once_at_its_end() {
    let keeper = reading_keeper();
    let h = start(Some(keeper.clone()));
    h.focus(node(NOTES)).await;
    let before = h.said().len();
    h.command("read.say-all");
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(h.said()[before..], ["First line.", "Second line.", "Third line."]);
    // On before the first line was handed to speech; off once, after the last.
    assert_eq!(keeper.readings(), [("say all on".to_string(), before), ("say all off".to_string(), before + 3)]);
    // The settings of before are in force again.
    h.focus(node(3)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("Price, button"));
}

#[tokio::test(start_paused = true)]
async fn a_key_ends_say_all_and_its_profile_before_the_key_s_own_command_speaks() {
    let keeper = reading_keeper();
    let h = start(Some(keeper.clone()));
    h.long_text();
    h.focus(node(NOTES)).await;
    h.command("read.say-all");
    tokio::time::sleep(Duration::from_millis(120)).await;
    // What a key press does: silence speech from the key thread, then tell the state owner; its command comes after.
    h.speech.cancel_all();
    h.input.send(UserInput::Key { cause: KeyCause::Other, at: Instant::now() }).unwrap();
    h.command("read.window-title");
    tokio::time::sleep(Duration::from_secs(2)).await;
    let readings = keeper.readings();
    assert_eq!(readings.iter().map(|(what, _)| what.as_str()).collect::<Vec<_>>(), ["say all on", "say all off"]);
    let said = h.said();
    assert_eq!(said.last().map(String::as_str), Some("Editor"), "the command was said in the settings of before: {said:?}");
    assert_eq!(readings[1].1, said.len() - 1, "the profile was left before the command spoke");
}

#[tokio::test(start_paused = true)]
async fn a_command_alone_ends_a_say_all_and_its_profile_before_it_speaks() {
    // An Auri chord reaches Auri as its command only: no key press is told before it (NVDA cancels speech, and say all, before every command).
    for say_all in ["read.say-all", "review.say-all"] {
        let keeper = reading_keeper();
        let h = start(Some(keeper.clone()));
        h.long_text();
        h.focus(node(NOTES)).await;
        h.command(say_all);
        tokio::time::sleep(Duration::from_millis(120)).await;
        h.command("read.window-title");
        tokio::time::sleep(Duration::from_secs(5)).await;
        let readings = keeper.readings();
        assert_eq!(readings.iter().map(|(what, _)| what.as_str()).collect::<Vec<_>>(), ["say all on", "say all off"], "{say_all}");
        let said = h.said();
        assert_eq!(said.last().map(String::as_str), Some("Editor"), "{say_all}");
        assert_eq!(readings[1].1, said.len() - 1, "{say_all}: the profile was left before the command spoke");
        let spoken = h.recording.texts();
        assert_eq!(spoken.last().map(String::as_str), Some("Editor"), "{say_all}: nothing of the say all is spoken after the command: {spoken:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn the_first_cell_come_to_in_an_application_is_read_by_that_application_s_profile() {
    // Firefox's profile reads tables that only lay out as tables; the normal configuration does not.
    let mut tables = defaults();
    tables.browse.layout_tables = true;
    let keeper = Arc::new(Keeper { apps: HashMap::from([("Firefox".to_string(), tables)]), ..Default::default() });
    let h = start(Some(keeper));
    let table = h.provider.add(NodeId::new(OTHER_APP, "/t", 0), Some(&NodeId::new(OTHER_APP, "/w", 0)), Role::Table, "Week", &[]);
    h.provider.set_layout_table(&table);
    let (monday, rain) = (NodeId::new(OTHER_APP, "/c0", 0), NodeId::new(OTHER_APP, "/c1", 0));
    h.provider.add(monday.clone(), Some(&table), Role::Cell, "Monday", &[State::Focusable]);
    h.provider.add(rain.clone(), Some(&table), Role::Cell, "Rain", &[]);
    h.provider.set_cell(&monday, &table, 0, 0, 1, 1, &[], &[]);
    h.provider.set_cell(&rain, &table, 0, 1, 1, 1, &[], &[]);
    h.focus(node(3)).await;
    h.focus(monday).await;
    let first = h.said().last().cloned().unwrap_or_default();
    assert!(first.contains("Monday, Rain"), "the row, read as a row of a table, the first time: {first}");
}

#[tokio::test(start_paused = true)]
async fn a_say_all_that_starts_while_one_is_on_ends_that_one_first() {
    let keeper = reading_keeper();
    let h = start(Some(keeper.clone()));
    h.long_text();
    h.focus(node(NOTES)).await;
    h.command("read.say-all");
    tokio::time::sleep(Duration::from_millis(120)).await;
    h.command("read.say-all");
    tokio::time::sleep(Duration::from_millis(120)).await;
    // The Auri Cursor's say all, while the caret's is on.
    h.command("review.say-all");
    tokio::time::sleep(Duration::from_secs(30)).await;
    let readings: Vec<String> = keeper.readings().into_iter().map(|(what, _)| what).collect();
    assert_eq!(readings, ["say all on", "say all off", "say all on", "say all off", "say all on", "say all off"]);
}

#[tokio::test(start_paused = true)]
async fn without_profiles_and_with_profiles_that_change_nothing_auri_says_the_same() {
    async fn run(keeper: Option<Arc<Keeper>>) -> Vec<String> {
        let h = start(keeper);
        h.focus(node(3)).await;
        h.focus(NodeId::new(OTHER_APP, "/b", 0)).await;
        h.focus(node(NOTES)).await;
        h.command("read.say-all");
        tokio::time::sleep(Duration::from_secs(2)).await;
        h.command("review.say-all");
        tokio::time::sleep(Duration::from_secs(2)).await;
        h.said()
    }
    let keeper = Arc::new(Keeper::default());
    let with = run(Some(keeper.clone())).await;
    assert_eq!(with, run(None).await);
    assert_eq!(keeper.told().len(), 7, "three applications, two say alls: {:?}", keeper.told());
}

fn answer(news: ProfileNews, settings: Option<CoreSettings>) -> ProfileAnswer {
    ProfileAnswer { news, settings }
}

#[tokio::test(start_paused = true)]
async fn the_commands_of_the_profiles_say_what_came_of_them_in_the_settings_they_leave_in_force() {
    let keeper = Arc::new(Keeper::default());
    keeper.answers.lock().unwrap().extend([
        answer(ProfileNews::Activated("Okuma".into()), Some(turkish())),
        answer(ProfileNews::Active(Some("Okuma".into())), None),
        answer(ProfileNews::Deactivated("Okuma".into()), Some(defaults())),
        answer(ProfileNews::Active(None), None),
        answer(ProfileNews::TriggersDisabled, None),
        answer(ProfileNews::TriggersEnabled, None),
        answer(ProfileNews::Suspended, None),
        answer(ProfileNews::Missing, None),
    ]);
    let h = start(Some(keeper.clone()));
    h.focus(node(3)).await;
    for id in ["profile:Okuma", "profiles.report", "profile:Okuma", "profiles.report", "profiles.toggle-triggers", "profiles.toggle-triggers"] {
        h.command(id);
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let said = h.said();
    assert_eq!(
        said[said.len() - 6..],
        [
            "Okuma profili etkin",
            "Okuma konfigürasyon profili etkin",
            "Okuma profile deactivated",
            "normal configuration profile active",
            "Configuration profile triggers disabled",
            "Configuration profile triggers enabled"
        ],
        "each said in the language of the settings it left in force"
    );
    h.command("profile:Work");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("Can't change the active profile while an Auri dialog is open"));
    // A profile that is not there any more: nothing is said.
    let before = h.said().len();
    h.command("profile:Gone");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(h.said().len(), before);
    let asked: Vec<String> = keeper.told().into_iter().map(|(what, _)| what).filter(|what| !what.starts_with("application")).collect();
    assert_eq!(asked[0], "Toggle(\"Okuma\")");
    assert_eq!(asked[1..6], ["Report", "Toggle(\"Okuma\")", "Report", "ToggleTriggers", "ToggleTriggers"]);
    assert_eq!(asked[6..], ["Toggle(\"Work\")", "Toggle(\"Gone\")"]);
}

#[tokio::test(start_paused = true)]
async fn without_profiles_only_the_normal_configuration_is_reported() {
    let h = start(None);
    h.focus(node(3)).await;
    h.command("profiles.report");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("normal configuration profile active"));
    // NVDA's secure mode still switches the triggers off and on (only nothing is written).
    h.command("profiles.toggle-triggers");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("Configuration profile triggers disabled"));
    h.command("profiles.toggle-triggers");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("Configuration profile triggers enabled"));
    let before = h.said().len();
    h.command("profile:Work");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(h.said().len(), before, "there is no such profile");
}

#[tokio::test(start_paused = true)]
async fn the_settings_window_has_auri_say_which_profile_it_edits_now() {
    let h = start(Some(Arc::new(Keeper::default())));
    h.focus(node(3)).await;
    assert!(h.link.try_send(CoreRequest::SayProfile(ProfileNews::Editing(Some("Gedit".into())))));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("Editing profile Gedit"));
    assert!(h.link.try_send(CoreRequest::SayProfile(ProfileNews::Editing(None))));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("Editing profile normal configuration"));
}

#[tokio::test(start_paused = true)]
async fn a_window_asked_for_while_a_question_waits_is_said_not_to_open() {
    let h = start(Some(Arc::new(Keeper::default())));
    h.focus(node(3)).await;
    assert!(h.link.try_send(CoreRequest::DialogPending));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("Action unavailable while a dialog requires a response"));
}

#[tokio::test(start_paused = true)]
async fn a_synthesizer_that_could_not_start_is_said_in_nvda_s_words() {
    let h = start(Some(Arc::new(Keeper::default())));
    h.focus(node(3)).await;
    assert!(h.link.try_send(CoreRequest::SynthesizerFailed("espeak".into())));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("Could not load the eSpeak NG synthesizer."));
}

#[tokio::test(start_paused = true)]
async fn a_window_of_auri_s_that_did_not_get_the_keyboard_is_said_to_be_behind() {
    let h = start(Some(Arc::new(Keeper::default())));
    h.focus(node(3)).await;
    assert!(h.link.try_send(CoreRequest::WindowBehind));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("The window is open behind other windows. Press Alt+Tab to go to it"));
}
