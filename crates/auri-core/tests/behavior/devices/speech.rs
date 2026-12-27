//! How Auri speaks, changed from the keyboard: NVDA's speech modes (NVDA+S)
//! and its synth settings ring (NVDA+Control+arrows). Against the in-memory
//! provider, the recording speech backend and a made-up audio output.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_control::{CoreLink, CoreRequest, SettingValue};
use auri_core::{Core, CoreConfig, EventQueue, SharedLog, UserInput};
use auri_rules::Cue;
use auri_speech::recording::{Recording, RecordingBackend};
use auri_speech::SpeechSettings;
use auri_testkit::{node, MockProvider};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const OK: u32 = 10;
const CANCEL: u32 = 11;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    link: CoreLink,
    log: SharedLog,
    recording: Recording,
    cues: Arc<Mutex<Vec<Cue>>>,
    saved: Arc<Mutex<Vec<(&'static str, SettingValue)>>>,
    /// What input help was switched to, oldest first.
    help: Arc<Mutex<Vec<bool>>>,
}

/// A window with two buttons, and Auri speaking by `speech`.
fn start(speech: SpeechSettings) -> Harness {
    start_in(auri_i18n::Language::English, speech)
}

fn start_in(language: auri_i18n::Language, speech: SpeechSettings) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Editor", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Editor", &[]);
    p.add(node(OK), Some(&w), Role::Button, "OK", &[State::Focusable]);
    p.add(node(CANCEL), Some(&w), Role::Button, "Cancel", &[State::Focusable]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, recording) = RecordingBackend::new(Duration::from_millis(5));
    let (tx, rx) = mpsc::unbounded_channel();
    let handle = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let (link, requests) = auri_control::link(8);
    let cues = Arc::new(Mutex::new(Vec::new()));
    let saved = Arc::new(Mutex::new(Vec::new()));
    let help = Arc::new(Mutex::new(Vec::new()));
    let (heard, kept, switched) = (cues.clone(), saved.clone(), help.clone());
    let cfg = CoreConfig { announce_lifecycle: false, speech, language, ..Default::default() };
    let core = Core::new(Arc::new(p.clone()), queue.clone(), handle, rx, cfg)
        .with_input(input_rx)
        .with_control(requests)
        .with_sounds(move |cue| {
            heard.lock().unwrap().push(cue);
            true
        })
        .with_saving(move |key, value| kept.lock().unwrap().push((key, value)))
        .with_input_help(move |on| {
            switched.lock().unwrap().push(on);
            true
        });
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, link, log, recording, cues, saved, help }
}

impl Harness {
    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    async fn command(&self, id: &str) {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    fn said(&self) -> Vec<String> {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
    fn saved(&self) -> Vec<(&'static str, SettingValue)> {
        std::mem::take(&mut *self.saved.lock().unwrap())
    }
}

#[tokio::test(start_paused = true)]
async fn the_speech_modes_go_round_as_nvda_s_and_each_says_or_beeps_as_its_name_says() {
    let h = start(SpeechSettings::default());
    h.focus(OK).await;
    assert_eq!(h.last(), "Editor, window. OK, button");
    // From talk: on-demand, off, beeps, and talk again, each said in talk.
    h.command("speech.mode").await;
    assert_eq!(h.last(), "Speech mode on-demand");
    // On demand: focus moving says nothing; asking for it does.
    let before = h.said().len();
    h.focus(CANCEL).await;
    assert_eq!(h.said().len(), before);
    h.command("read.focus").await;
    assert_eq!(h.last(), "Cancel, button");
    h.command("speech.mode").await;
    assert_eq!(h.last(), "Speech mode off");
    let before = h.said().len();
    h.focus(OK).await;
    h.command("read.focus").await;
    assert_eq!(h.said().len(), before, "off: nothing at all");
    assert!(h.cues.lock().unwrap().is_empty());
    h.command("speech.mode").await;
    assert_eq!(h.last(), "Speech mode beeps");
    // Beeps: a beep in place of each thing that would be said.
    let before = h.said().len();
    h.focus(CANCEL).await;
    assert_eq!(h.said().len(), before);
    assert_eq!(*h.cues.lock().unwrap(), [Cue::SpeechBeep]);
    h.command("speech.mode").await;
    assert_eq!(h.last(), "Speech mode talk");
    h.focus(OK).await;
    assert_eq!(h.last(), "OK, button");
    // Not kept in the configuration: Auri starts in talk, as NVDA does.
    assert!(h.saved().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_ring_goes_through_rate_pitch_and_volume_and_changes_them_at_once() {
    let h = start(SpeechSettings { rate: Some(30), ..Default::default() });
    h.focus(OK).await;
    // It starts at the rate, as NVDA's does.
    h.command("speech.ring-increase").await;
    assert_eq!(h.last(), "Rate 40");
    // In force before it is said, and kept.
    let told = h.recording.settings();
    assert_eq!(told.last().map(|s| s.rate), Some(Some(40)));
    assert_eq!(h.saved(), [("speech.rate", SettingValue::Integer(40))]);
    h.command("speech.ring-decrease-large").await;
    assert_eq!(h.last(), "Rate 0");
    // The middle of the scale is "as the speech server is set up": not sent.
    assert_eq!(h.recording.settings().last().map(|s| s.rate), Some(None));
    h.command("speech.ring-next").await;
    assert_eq!(h.last(), "Pitch 0");
    h.command("speech.ring-next").await;
    assert_eq!(h.last(), "Volume 100");
    // At its end it stays there, and says so.
    h.command("speech.ring-increase").await;
    assert_eq!(h.last(), "Volume 100");
    h.command("speech.ring-decrease").await;
    assert_eq!(h.last(), "Volume 90");
    // Round again: without voices, the rate comes after the volume.
    h.command("speech.ring-next").await;
    assert_eq!(h.last(), "Rate 0");
    h.command("speech.ring-previous").await;
    assert_eq!(h.last(), "Volume 90");
    let kept: Vec<&str> = h.saved().into_iter().map(|(k, _)| k).collect();
    assert_eq!(kept, ["speech.rate", "speech.volume"]);
}

/// The voices of a synthesizer (name, words, whether it has the variants) and its variants.
fn voices(listed: &[(&str, &str, bool)], variants: &[&str]) -> auri_control::SynthVoices {
    auri_control::SynthVoices {
        synthesizer: None,
        voices: listed
            .iter()
            .map(|(name, words, varied)| auri_control::SynthVoice { name: name.to_string(), words: words.to_string(), varied: *varied })
            .collect(),
        variants: variants.iter().map(|v| v.to_string()).collect(),
    }
}

#[tokio::test(start_paused = true)]
async fn the_variants_of_the_voice_are_in_the_ring_after_it_while_the_voice_has_them() {
    let h = start(SpeechSettings::default());
    h.focus(OK).await;
    let listed =
        voices(&[("Afrikaans", "Afrikaans, af", true), ("Turkish", "Turkish, tr", true), ("mbrola-tr1", "mbrola-tr1, tr", false)], &["Alex", "max"]);
    assert!(h.link.try_send(CoreRequest::Voices(listed)));
    tokio::time::sleep(Duration::from_millis(50)).await;
    // No voice is chosen: the server's own has no variant to be set in.
    h.command("speech.ring-previous").await;
    assert_eq!(h.last(), "Voice Default");
    h.command("speech.ring-next").await;
    assert_eq!(h.last(), "Rate 0");
    h.command("speech.ring-previous").await;
    h.command("speech.ring-increase-large").await;
    assert_eq!(h.last(), "Voice mbrola-tr1, tr");
    h.command("speech.ring-decrease").await;
    assert_eq!(h.last(), "Voice Turkish, tr");
    h.command("speech.ring-next").await;
    assert_eq!(h.last(), "Variant None");
    h.command("speech.ring-increase").await;
    assert_eq!(h.last(), "Variant Alex");
    let spoken = h.recording.settings().last().cloned().unwrap_or_default();
    assert_eq!((spoken.voice.as_deref(), spoken.variant.as_deref()), (Some("Turkish"), Some("Alex")));
    // Another voice that has the variants is spoken in the same one, as NVDA keeps it.
    h.command("speech.ring-previous").await;
    h.command("speech.ring-decrease").await;
    assert_eq!(h.last(), "Voice Afrikaans, af");
    assert_eq!(h.recording.settings().last().and_then(|s| s.variant.clone()).as_deref(), Some("Alex"));
    // A voice that has none is not: the variant is given up, and the ring holds it no longer.
    h.command("speech.ring-increase-large").await;
    assert_eq!(h.last(), "Voice mbrola-tr1, tr");
    assert_eq!(h.recording.settings().last().and_then(|s| s.variant.clone()), None);
    h.command("speech.ring-next").await;
    assert_eq!(h.last(), "Rate 0");
    assert_eq!(
        h.saved(),
        [
            ("speech.voice", SettingValue::Text("mbrola-tr1".into())),
            ("speech.voice", SettingValue::Text("Turkish".into())),
            ("speech.variant", SettingValue::Text("Alex".into())),
            ("speech.voice", SettingValue::Text("Afrikaans".into())),
            ("speech.voice", SettingValue::Text("mbrola-tr1".into())),
            ("speech.variant", SettingValue::Unset),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn the_voices_the_server_lists_are_in_the_ring_before_the_rate() {
    let h = start(SpeechSettings::default());
    h.focus(OK).await;
    assert!(h.link.try_send(CoreRequest::Voices(voices(&[("en", "en, English", false), ("tr", "tr, Turkish", false)], &[]))));
    tokio::time::sleep(Duration::from_millis(50)).await;
    h.command("speech.ring-previous").await;
    assert_eq!(h.last(), "Voice Default");
    h.command("speech.ring-increase").await;
    assert_eq!(h.last(), "Voice en, English");
    assert_eq!(h.recording.settings().last().and_then(|s| s.voice.clone()).as_deref(), Some("en"));
    h.command("speech.ring-increase-large").await;
    assert_eq!(h.last(), "Voice tr, Turkish");
    h.command("speech.ring-decrease-large").await;
    assert_eq!(h.last(), "Voice Default");
    assert_eq!(
        h.saved(),
        [("speech.voice", SettingValue::Text("en".into())), ("speech.voice", SettingValue::Text("tr".into())), ("speech.voice", SettingValue::Unset)]
    );
}

/// NVDA's ring is that of the synthesizer it fell back to.
#[tokio::test(start_paused = true)]
async fn the_ring_is_that_of_the_synthesizer_that_stands_in_for_the_one_that_is_set() {
    use auri_speech::Synthesizer;
    let espeak = SpeechSettings { synthesizer: Synthesizer::Espeak, voice: Some("Turkish".into()), rate: Some(20), ..Default::default() };
    let set = SpeechSettings { synthesizer: Synthesizer::SpeechServer, rate: Some(-60), stand_ins: vec![espeak], ..Default::default() };
    let h = start(set.clone());
    h.focus(OK).await;
    let listed = auri_control::SynthVoices { synthesizer: Some(Synthesizer::Espeak), ..voices(&[("Turkish", "Turkish, tr", false)], &[]) };
    assert!(h.link.try_send(CoreRequest::Voices(listed)));
    tokio::time::sleep(Duration::from_millis(50)).await;
    h.command("speech.ring-increase").await;
    assert_eq!(h.last(), "Rate 30");
    h.command("speech.ring-next").await;
    assert_eq!(h.last(), "Rate boost off", "what it has and the speech server has not");
    let told = h.recording.settings().last().cloned().unwrap();
    assert_eq!((told.synthesizer, told.rate), (set.synthesizer, set.rate), "the one that is set keeps its own");
    assert_eq!((told.stand_ins[0].rate, told.stand_ins[0].voice.as_deref()), (Some(30), Some("Turkish")));
    assert_eq!(h.saved(), [("speech.rate", SettingValue::Integer(30))]);
}

#[tokio::test(start_paused = true)]
async fn turkish_says_the_modes_and_the_ring_in_nvda_s_turkish_words() {
    let h = start_in(auri_i18n::Language::Turkish, SpeechSettings::default());
    h.focus(OK).await;
    h.command("speech.mode").await;
    assert_eq!(h.last(), "Konuşma modu, isteğe bağlı");
    h.command("speech.mode").await;
    assert_eq!(h.last(), "Konuşma modu, kapalı");
    h.command("speech.mode").await;
    assert_eq!(h.last(), "Konuşma modu, bipleme");
    h.command("speech.mode").await;
    assert_eq!(h.last(), "Konuşma modu, konuşma");
    h.command("speech.ring-increase").await;
    assert_eq!(h.last(), "Hız 10");
    h.command("speech.ring-next").await;
    assert_eq!(h.last(), "Ses Perdesi 0");
    h.command("speech.ring-next").await;
    assert_eq!(h.last(), "Ses seviyesi 100");
}

#[tokio::test(start_paused = true)]
async fn an_application_in_sleep_mode_is_not_read_and_waking_it_says_its_focus() {
    let h = start(SpeechSettings::default());
    h.focus(OK).await;
    h.command("app.sleep").await;
    assert_eq!(h.last(), "Sleep mode on");
    // Its focus moving says nothing, and no command but sleep mode runs.
    let before = h.said().len();
    h.focus(CANCEL).await;
    h.command("read.focus").await;
    h.command("speech.ring-increase").await;
    assert_eq!(h.said().len(), before);
    assert!(h.saved().is_empty());
    // Waking it: said, then what has focus now.
    h.command("app.sleep").await;
    assert_eq!(h.said()[before..], ["Sleep mode off", "Cancel, button"]);
    h.command("read.focus").await;
    assert_eq!(h.last(), "Cancel, button");
}

#[tokio::test(start_paused = true)]
async fn input_help_says_each_key_and_what_its_command_does_and_auri_1_ends_it() {
    let h = start(SpeechSettings::default());
    h.focus(OK).await;
    h.command("help.input").await;
    assert_eq!(h.last(), "input help on. Press Auri+1 again to turn it off.");
    assert_eq!(*h.help.lock().unwrap(), [true]);
    let key =
        |gesture: &str, command: Option<&str>| UserInput::Help { gesture: gesture.into(), command: command.map(str::to_string), at: Instant::now() };
    h.input.send(key("auri+t", Some("read.window-title"))).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.last(), "Auri+T. Reads the title of the active window. Twice: spells it. Three times: copies it to the clipboard.");
    // A key with no command is said by its name; nothing runs.
    h.input.send(key("control+shift+x", None)).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.last(), "Control+Shift+X");
    // Auri+1 again: off.
    h.input.send(key("auri+1", Some("help.input"))).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.last(), "input help off");
    assert_eq!(*h.help.lock().unwrap(), [true, false]);
    // A key that comes after it is not said.
    let before = h.said().len();
    h.input.send(key("h", None)).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.said().len(), before);
}
