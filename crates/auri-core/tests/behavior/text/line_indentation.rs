//! NVDA's commands of line indentation reporting: they go through its
//! settings, say what they chose in NVDA's words, and keep it. Against the
//! in-memory provider, with paused time; what was spoken is recorded.
use auri_control::SettingValue;
use auri_core::{Category, Core, CoreConfig, EventQueue, UserInput};
use auri_i18n::Language;
use auri_speech::recording::{Recording, RecordingBackend};
use auri_testkit::MockProvider;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

struct Harness {
    input: mpsc::UnboundedSender<UserInput>,
    recording: Recording,
    saved: Arc<Mutex<Vec<(&'static str, SettingValue)>>>,
}

fn start(language: Language) -> Harness {
    let (backend, recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, keys) = mpsc::unbounded_channel();
    let saved = Arc::new(Mutex::new(Vec::new()));
    let kept = saved.clone();
    let cfg = CoreConfig { announce_lifecycle: false, language, ..Default::default() };
    let core = Core::new(Arc::new(MockProvider::new()), Arc::new(EventQueue::new(8)), speech, rx, cfg)
        .with_input(keys)
        .with_saving(move |key, value| kept.lock().unwrap().push((key, value)));
    tokio::spawn(core.run(std::future::pending()));
    Harness { input, recording, saved }
}

impl Harness {
    async fn command(&self, id: &str) -> String {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.recording.texts().last().cloned().unwrap_or_default()
    }
    fn last_saved(&self) -> Option<(&'static str, SettingValue)> {
        self.saved.lock().unwrap().last().cloned()
    }
}

#[tokio::test(start_paused = true)]
async fn the_command_goes_through_the_ways_of_reporting_line_indentation_and_keeps_each() {
    let h = start(Language::English);
    for (said, kept) in [
        ("Report line indentation Speech", "speech"),
        ("Report line indentation Tones", "tones"),
        ("Report line indentation Both Speech and Tones", "speech-and-tones"),
        ("Report line indentation Off", "off"),
    ] {
        assert_eq!(h.command("formatting.cycle-line-indentation").await, said);
        assert_eq!(h.last_saved(), Some(("formatting.line_indentation", SettingValue::Text(kept.into()))));
    }
}

#[tokio::test(start_paused = true)]
async fn ignoring_blank_lines_is_toggled_even_while_indentation_is_not_reported() {
    let h = start(Language::English);
    assert_eq!(h.command("formatting.toggle-ignore-blank-lines").await, "Ignore blank lines for line indentation reporting on");
    assert_eq!(h.last_saved(), Some(("formatting.ignore_blank_lines", SettingValue::Bool(true))));
    assert_eq!(h.command("formatting.toggle-ignore-blank-lines").await, "Ignore blank lines for line indentation reporting off");
    assert_eq!(h.last_saved(), Some(("formatting.ignore_blank_lines", SettingValue::Bool(false))));
}

#[tokio::test(start_paused = true)]
async fn in_turkish_the_commands_say_nvdas_turkish_words() {
    let h = start(Language::Turkish);
    assert_eq!(h.command("formatting.cycle-line-indentation").await, "Satır girintisi bildirimi Konuşma");
    assert_eq!(h.command("formatting.cycle-line-indentation").await, "Satır girintisi bildirimi Ses çalarak");
    assert_eq!(h.command("formatting.cycle-line-indentation").await, "Satır girintisi bildirimi Konuşarak ve Ses çalarak");
    assert_eq!(h.command("formatting.toggle-ignore-blank-lines").await, "Satır girintilerini bildirirken boş satırları yok say, açık");
}

#[test]
fn the_commands_are_nvdas_document_formatting_commands() {
    for id in ["formatting.cycle-line-indentation", "formatting.toggle-ignore-blank-lines"] {
        let command = auri_core::lookup_command(id).unwrap_or_else(|| panic!("{id}"));
        assert_eq!(command.category(), Category::DocumentFormatting);
        assert_eq!(auri_i18n::category_name(Language::English, command.category().key()), "Document formatting");
    }
    assert_eq!(auri_core::lookup_command("formatting.cycle-line-indentation").unwrap().description, "Cycles through line indentation settings");
}
