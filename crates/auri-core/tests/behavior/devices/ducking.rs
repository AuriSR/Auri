//! NVDA's audio ducking command: it goes through the modes, says each in
//! NVDA's words, keeps it, and tells the one that makes other programs
//! quieter; where that cannot be done, it says so. A stand-in does the
//! ducking: no sound is made quieter.
use crate::support::profiles;

use auri_control::{AudioDucking, CoreSettings, SettingValue};
use auri_core::{Core, CoreConfig, Ducking, EventQueue, UserInput};
use auri_i18n::Language;
use auri_speech::recording::{Recording, RecordingBackend};
use auri_testkit::MockProvider;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

#[derive(Default)]
struct Stand {
    unsupported: bool,
    /// Every mode it was told.
    told: Mutex<Vec<AudioDucking>>,
}

impl Ducking for Stand {
    fn supported(&self) -> bool {
        !self.unsupported
    }
    fn set_mode(&self, mode: AudioDucking) {
        self.told.lock().unwrap().push(mode);
    }
}

struct Harness {
    input: mpsc::UnboundedSender<UserInput>,
    recording: Recording,
    saved: Arc<Mutex<Vec<(&'static str, SettingValue)>>>,
    stand: Arc<Stand>,
    link: auri_control::CoreLink,
}

fn start(language: Language, mode: AudioDucking, stand: Stand) -> Harness {
    let (backend, recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, keys) = mpsc::unbounded_channel();
    let (link, requests) = auri_control::link(8);
    let saved = Arc::new(Mutex::new(Vec::new()));
    let kept = saved.clone();
    let stand = Arc::new(stand);
    let cfg = CoreConfig { announce_lifecycle: false, language, audio_ducking: mode, ..Default::default() };
    let core = Core::new(Arc::new(MockProvider::new()), Arc::new(EventQueue::new(8)), speech, rx, cfg)
        .with_input(keys)
        .with_control(requests)
        .with_saving(move |key, value| kept.lock().unwrap().push((key, value)))
        .with_ducking(stand.clone());
    tokio::spawn(core.run(std::future::pending()));
    Harness { input, recording, saved, stand, link }
}

impl Harness {
    async fn command(&self) -> String {
        self.input.send(UserInput::Command { id: "speech.cycle-audio-ducking".into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.recording.texts().last().cloned().unwrap_or_default()
    }
    fn saved(&self) -> Vec<(&'static str, SettingValue)> {
        self.saved.lock().unwrap().clone()
    }
    fn told(&self) -> Vec<AudioDucking> {
        self.stand.told.lock().unwrap().clone()
    }
}

fn kept(mode: &str) -> (&'static str, SettingValue) {
    ("speech.audio_ducking", SettingValue::Text(mode.into()))
}

#[tokio::test(start_paused = true)]
async fn the_command_goes_through_the_modes_says_and_keeps_each_and_tells_the_ducking() {
    let h = start(Language::English, AudioDucking::None, Stand::default());
    assert_eq!(h.command().await, "Duck when outputting speech");
    assert_eq!(h.command().await, "Always duck");
    assert_eq!(h.command().await, "No ducking");
    assert_eq!(h.saved(), [kept("outputting"), kept("always"), kept("none")]);
    use AudioDucking::*;
    assert_eq!(h.told(), [None, Outputting, Always, None], "told the configured mode at start, then each");
}

#[tokio::test(start_paused = true)]
async fn where_other_programs_cannot_be_made_quieter_it_says_so_and_changes_nothing() {
    let h = start(Language::English, AudioDucking::None, Stand { unsupported: true, ..Default::default() });
    assert_eq!(h.command().await, "Audio ducking not supported");
    assert!(h.saved().is_empty());
    assert_eq!(h.told(), [AudioDucking::None]);
}

#[tokio::test(start_paused = true)]
async fn in_turkish_the_modes_are_nvdas_turkish_words() {
    let h = start(Language::Turkish, AudioDucking::Outputting, Stand::default());
    assert_eq!(h.command().await, "Ses zayıflaması açık, her zaman");
    assert_eq!(h.command().await, "Ses zayıflaması kapalı");
    assert_eq!(h.command().await, "Ses zayıflaması açık, Auri konuşurken");
}

#[tokio::test(start_paused = true)]
async fn a_mode_configured_anew_is_told_and_the_same_one_again_is_not() {
    let h = start(Language::English, AudioDucking::None, Stand::default());
    let configure = |mode| CoreSettings { audio_ducking: mode, ..profiles::defaults() };
    assert!(h.link.configure(configure(AudioDucking::Always), Duration::from_secs(5)).await);
    assert!(h.link.configure(configure(AudioDucking::Always), Duration::from_secs(5)).await);
    assert_eq!(h.told(), [AudioDucking::None, AudioDucking::Always]);
    // The command goes on from the mode configured.
    assert_eq!(h.command().await, "No ducking");
}

#[test]
fn the_command_is_nvdas_among_the_speech_commands() {
    let command = auri_core::lookup_command("speech.cycle-audio-ducking").expect("a command");
    assert_eq!(command.category(), auri_core::Category::Speech);
    assert_eq!(command.name, "Cycle audio ducking mode");
}
