use super::*;
use auri_control::{CoreRequest, SettingValue};
use auri_protocol::{
    ChoiceList, ConfigSetResult, KeymapChange, KeymapEdit, KeymapPreview, KeymapPreviewResult, KeymapSet, KeymapSetResult, MAX_LINE,
};
use auri_speech::recording::{Recording, RecordingBackend};
use std::sync::{Arc, Mutex};

pub(super) struct Fixture {
    pub(super) configure: Configure,
    /// What the state owner was told to work by, oldest first.
    pub(super) core: Arc<Mutex<Vec<CoreSettings>>>,
    pub(super) speech: Recording,
    pub(super) dir: PathBuf,
    /// What was left to follow a switch of profiles.
    pub(super) later: Mutex<tokio::sync::mpsc::UnboundedReceiver<profiles::Later>>,
    /// The other requests the state owner had, as they print.
    pub(super) asked: Arc<Mutex<Vec<String>>>,
}

/// The silent backend, which lists the voices of the speech server it is
/// given: as the queue asks Auri's backend for them.
struct Listing(RecordingBackend, Option<SsipConfig>);

impl auri_speech::Backend for Listing {
    async fn speak(&mut self, id: u64, text: &str) -> Result<(), auri_speech::SpeechError> {
        self.0.speak(id, text).await
    }
    async fn cancel(&mut self) -> Result<(), auri_speech::SpeechError> {
        self.0.cancel().await
    }
    async fn next_event(&mut self) -> Option<auri_speech::BackendEvent> {
        self.0.next_event().await
    }
    async fn configure(&mut self, settings: &SpeechSettings) -> Result<(), auri_speech::SpeechError> {
        self.0.configure(settings).await
    }
    async fn close(&mut self) {
        self.0.close().await
    }
    async fn voices(&mut self, module: Option<&str>) -> Result<Vec<auri_speech::voices::VoiceInfo>, auri_speech::SpeechError> {
        match &self.1 {
            Some(server) => auri_speech::ssip::list_voices(server, module).await,
            None => Ok(Vec::new()),
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A configurator without a keyboard, with a silent speech backend and a
/// stand-in state owner. `existing` is the configuration file it starts with.
pub(crate) fn fixture(name: &str, existing: Option<&str>) -> Fixture {
    fixture_with(name, existing, None)
}

/// The same, asking the speech server at `ssip` what it offers.
pub(super) fn fixture_with(name: &str, existing: Option<&str>, ssip: Option<SsipConfig>) -> Fixture {
    fixture_in(dir_for(name, existing), ssip, false)
}

/// A directory of its own for the test `name`, with the configuration file it starts with.
pub(super) fn dir_for(name: &str, existing: Option<&str>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("auri-configure-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    if let Some(text) = existing {
        std::fs::write(dir.join("config.toml"), text).unwrap();
    }
    dir
}

/// A configurator on what `dir` holds (the profiles too, as a start reads
/// them); in `safe` mode it reads and writes nothing there.
pub(super) fn fixture_in(dir: PathBuf, ssip: Option<SsipConfig>, safe: bool) -> Fixture {
    let config_path = dir.join("config.toml");
    let loaded = if safe { auri_config::safe_mode() } else { auri_config::load(&config_path) };
    let config_path = (!safe).then_some(config_path);
    let (backend, speech) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, _events) = tokio::sync::mpsc::unbounded_channel();
    let handle = auri_speech::spawn(Listing(backend, ssip.clone()), tx);
    let (link, mut requests) = auri_control::link(8);
    let (core, asked) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let (seen, others) = (core.clone(), asked.clone());
    tokio::spawn(async move {
        let _keep = _events;
        while let Some(request) = requests.recv().await {
            match request {
                CoreRequest::Configure { settings, reply } => {
                    seen.lock().unwrap().push(*settings);
                    let _ = reply.send(());
                }
                other => others.lock().unwrap().push(format!("{other:?}")),
            }
        }
    });
    let (profiles, later) = Profiles::open(config_path.as_deref(), loaded.settings, Default::default());
    let configure = Configure {
        state: tokio::sync::Mutex::new(State { keymap_path: config_path.as_ref().map(|_| dir.join("keymap.toml")), config_path, user: Vec::new() }),
        profiles,
        speech: handle,
        ssip,
        speaks: Default::default(),
        listed: Default::default(),
        voice_languages: Default::default(),
        core: link,
        keyboard: None,
        remote: None,
        agent: None,
        pending: Default::default(),
        display_keys: Default::default(),
        secure: false,
        wayland: false,
        tray: Default::default(),
        addons: None,
        interface: None,
        updates: None,
        addon_pending: Default::default(),
    };
    Fixture { configure, core, speech, dir, later: Mutex::new(later), asked }
}

impl Fixture {
    pub(super) async fn call<T: serde::de::DeserializeOwned>(&self, name: &str, value: Json) -> T {
        serde_json::from_value(self.configure.call(name, value).await.unwrap_or_else(|e| panic!("{name}: {}", e.message))).unwrap()
    }
    pub(super) fn file(&self) -> String {
        std::fs::read_to_string(self.dir.join("config.toml")).unwrap_or_default()
    }
    fn keymap(&self) -> String {
        std::fs::read_to_string(self.dir.join("keymap.toml")).unwrap_or_default()
    }
}

#[tokio::test]
async fn every_setting_is_described_with_its_words_its_value_and_what_it_can_be() {
    let f = fixture("describe", Some("[general]\nlanguage = \"tr\"\n[speech]\nrate = 30\n"));
    let d: ConfigDescription = f.call("config.describe", Json::Null).await;
    assert_eq!(d.language, "tr");
    // With whether Auri starts after the user signs in, which is no value of the configuration, and
    // whether the login screen starts it, where it can.
    let greeter = usize::from(crate::login_screen_files::greeter_installed(std::path::Path::new("/")));
    // Without those of updates, as this Auri was not installed.
    let shown = auri_config::specs().iter().filter(|s| s.kind != Kind::Kept && !s.key.starts_with("update.")).count();
    assert_eq!(d.settings.len(), shown + 1 + greeter);
    assert_eq!(
        d.categories.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(),
        [
            "Genel",
            "Konuşma",
            "Klavye ve Fare",
            "Nesneler ve Auri İmleci",
            "Tarama Kipi",
            "Belgeler",
            "Braille",
            "Görsellik ve OCR",
            "Uzaktan erişim",
            "Auri Ajanı",
            "Kaynak İzleyici",
        ]
    );
    let of = |key: &str| d.settings.iter().find(|s| s.key == key).unwrap();
    let rate = of("speech.rate");
    assert_eq!(
        (rate.kind.as_str(), rate.min, rate.max, &rate.value, &rate.default, rate.label.as_str()),
        ("integer", Some(-100), Some(100), &json!(30), &json!(0), "Hız")
    );
    let layout = of("keyboard.layout");
    assert_eq!(
        layout.choices.iter().map(|c| (c.id.as_str(), c.label.as_str())).collect::<Vec<_>>(),
        [("desktop", "masa üstü"), ("laptop", "dizüstü")]
    );
    assert_eq!(of("keyboard.auri_keys").value, json!(["insert", "kp-insert"]));
    assert_eq!(
        (of("speech.voice").dynamic, of("speech.voice").depends_on.as_slice(), &of("speech.voice").value),
        (true, &["speech.synthesizer".to_string(), "speech.module".to_string()][..], &Json::Null)
    );
    // The variants are those of the voice that is chosen, of the synthesizer that is chosen.
    assert_eq!(
        (of("speech.variant").dynamic, of("speech.variant").depends_on.as_slice()),
        (true, &["speech.synthesizer".to_string(), "speech.module".to_string(), "speech.voice".to_string()][..])
    );
    assert_eq!(of("speech.variant").label, "Konuşucu");
    assert_eq!(of("presentation.read_pages_on_load").category, "browse");
    for s in &d.settings {
        assert!(!s.label.is_empty() && !s.description.is_empty() && !s.restart, "{}", s.key);
        assert!(d.categories.iter().any(|c| c.id == s.category), "{}", s.key);
    }
    // A quarter of a message to spare: past that, the description is to be sent in parts.
    let size = serde_json::to_string(&d).unwrap().len();
    assert!(size < MAX_LINE * 3 / 4, "the description fits a message with room to grow: {size} bytes");
}

#[tokio::test]
async fn a_change_is_in_force_everywhere_and_written_when_it_returns() {
    let f = fixture("set", Some("# mine\n[speech]\nrate = 30\n"));
    let done: ConfigSetResult = f
        .call("config.set", json!({"values": {"presentation.position": false, "keyboard.echo": "words", "speech.rate": 55, "speech.pitch": -10, "general.language": "tr"}}))
        .await;
    assert_eq!(done, ConfigSetResult { applied: true, saved: true, problems: Vec::new() });
    // The state owner works by them.
    let core = f.core.lock().unwrap().last().cloned().unwrap();
    assert_eq!((core.language.as_str(), core.position, core.echo_characters, core.echo_words), ("tr", false, false, true));
    assert_eq!((core.keyboard, core.announce_reset), (None, false));
    // The speech backend was told how to speak.
    tokio::time::sleep(Duration::from_millis(50)).await;
    let spoken = f.speech.settings();
    assert_eq!(spoken.len(), 1);
    assert_eq!((spoken[0].rate, spoken[0].pitch, spoken[0].volume, spoken[0].punctuation.as_deref()), (Some(55), Some(-10), None, Some("none")));
    // The file holds what differs from the defaults, and what the user wrote in it.
    assert_eq!(f.file(), "schema_version = 1\n# mine\n[speech]\nrate = 55\npitch = -10\n\n[general]\nlanguage = \"tr\"\n\n[keyboard]\necho = \"words\"\n\n[presentation]\nposition = false\n");
    // And the description says so from now on.
    let d: ConfigDescription = f.call("config.describe", Json::Null).await;
    assert_eq!(d.settings.iter().find(|s| s.key == "keyboard.echo").unwrap().value, json!("words"));
    // A change that does not concern speech does not touch it.
    let _: ConfigSetResult = f.call("config.set", json!({"values": {"presentation.position": true}})).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(f.speech.settings().len(), 1);
    assert!(!f.file().contains("position"));
}

#[tokio::test]
async fn a_setting_a_command_changed_is_written_and_described_without_asking_the_state_owner() {
    let f = fixture("remember", Some("# mine\n[speech]\nrate = 30\n"));
    f.configure.remember("browse.screen_layout", SettingValue::Bool(false)).await;
    f.configure.remember("browse.layout_tables", SettingValue::Bool(true)).await;
    assert_eq!(f.file(), "schema_version = 1\n# mine\n[speech]\nrate = 30\n\n[browse]\nscreen_layout = false\nlayout_tables = true\n");
    let d: ConfigDescription = f.call("config.describe", Json::Null).await;
    let of = |key: &str| d.settings.iter().find(|s| s.key == key).unwrap().value.clone();
    assert_eq!((of("browse.screen_layout"), of("browse.layout_tables")), (json!(false), json!(true)));
    // The state owner made the change: it is not told it again.
    assert!(f.core.lock().unwrap().is_empty());
    // A later change in the settings window keeps it.
    let _: ConfigSetResult = f.call("config.set", json!({"values": {"presentation.position": false}})).await;
    let core = f.core.lock().unwrap().last().cloned().unwrap();
    assert_eq!((core.browse.screen_layout, core.browse.layout_tables), (false, true));
    // Back to the default: the file no longer holds it.
    f.configure.remember("browse.screen_layout", SettingValue::Bool(true)).await;
    assert!(!f.file().contains("screen_layout"));
    // A key no setting has changes nothing.
    f.configure.remember("browse.no_such", SettingValue::Bool(true)).await;
    assert!(!f.file().contains("no_such"));
}

#[tokio::test]
async fn what_was_written_into_the_file_while_auri_ran_stays_when_a_change_is_saved() {
    let f = fixture("since", Some("[speech]\nrate = 30\n"));
    // By hand, and a value only a newer Auri knows: Auri started without either.
    std::fs::write(f.dir.join("config.toml"), "[speech]\nrate = 40 # mine\n\n[keyboard]\necho = \"future\"\n").unwrap();
    let done: ConfigSetResult = f.call("config.set", json!({"values": {"speech.pitch": 5}})).await;
    assert!(done.applied && done.saved, "{done:?}");
    assert_eq!(f.file(), "schema_version = 1\n[speech]\nrate = 40 # mine\npitch = 5\n\n[keyboard]\necho = \"future\"\n");
}

#[tokio::test]
async fn one_wrong_value_changes_nothing_at_all() {
    let f = fixture("refuse", Some("[speech]\nrate = 30\n"));
    let refused: ConfigSetResult = f
        .call(
            "config.set",
            json!({"values": {"speech.rate": 500, "keyboard.auri_keys": [], "keyboard.echo": "words", "no.such": 1, "speech.pitch": {"a": 1}}}),
        )
        .await;
    assert!(!refused.applied && !refused.saved);
    let keys: Vec<&str> = refused.problems.iter().map(|p| p.key.as_str()).collect();
    assert_eq!(keys, ["keyboard.auri_keys", "no.such", "speech.pitch", "speech.rate"]);
    assert_eq!(refused.problems[3].message, "500 is not between -100 and 100");
    assert!(f.core.lock().unwrap().is_empty(), "the state owner was not told anything");
    assert_eq!(f.file(), "[speech]\nrate = 30\n", "the file was not touched");
    let d: ConfigDescription = f.call("config.describe", Json::Null).await;
    assert_eq!(d.settings.iter().find(|s| s.key == "keyboard.echo").unwrap().value, json!("characters"));
}

#[tokio::test]
async fn a_reset_puts_every_setting_back_says_so_and_empties_the_file() {
    let f = fixture("reset", Some("[speech]\nrate = 30\n[keyboard]\nlayout = \"laptop\"\n"));
    let done: ConfigSetResult = f.call("config.reset", Json::Null).await;
    assert!(done.applied && done.saved);
    assert_eq!(f.file(), "schema_version = 1\n");
    let core = f.core.lock().unwrap().last().cloned().unwrap();
    assert!(core.announce_reset && core.position && core.language == "en");
    let d: ConfigDescription = f.call("config.describe", Json::Null).await;
    assert!(d.settings.iter().all(|s| s.value == s.default));
}

#[tokio::test]
async fn a_file_that_cannot_be_understood_is_not_written_over_and_the_change_still_holds() {
    let f = fixture("broken", None);
    std::fs::write(f.dir.join("config.toml"), "[speech\n").unwrap();
    let done: ConfigSetResult = f.call("config.set", json!({"values": {"speech.rate": 40}})).await;
    assert!(done.applied && !done.saved);
    assert!(done.problems[0].message.contains("not saved"), "{:?}", done.problems);
    assert_eq!(f.file(), "[speech\n");
    let d: ConfigDescription = f.call("config.describe", Json::Null).await;
    assert_eq!(d.settings.iter().find(|s| s.key == "speech.rate").unwrap().value, json!(40));
}

#[tokio::test]
async fn a_saved_file_without_a_problem_is_kept_as_the_last_good_one_and_never_in_the_tester_s_own_place() {
    let f = fixture("last-good", None);
    let _: ConfigSetResult = f.call("config.set", json!({"values": {"speech.rate": 25}})).await;
    let copy = f.dir.join("state").join("config.last-good.toml");
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), f.file());
    // A file with a problem in it (written by hand since) is not one to go back to.
    std::fs::write(f.dir.join("config.toml"), format!("{}\n[keyboard]\nsticky = 1\n", f.file())).unwrap();
    let done: ConfigSetResult = f.call("config.set", json!({"values": {"speech.rate": 35}})).await;
    assert!(done.saved && f.file().contains("rate = 35"));
    assert!(std::fs::read_to_string(&copy).unwrap().contains("rate = 25"));
}

#[tokio::test]
async fn a_file_auri_did_not_read_is_not_written_over_and_the_change_still_holds() {
    let huge = format!("[speech]\nrate = 30\nmodule = \"espeak-ng\"\n# {}\n", "x".repeat(1024 * 1024));
    let f = fixture("huge", Some(&huge));
    let done: ConfigSetResult = f.call("config.set", json!({"values": {"speech.pitch": 5}})).await;
    assert!(done.applied && !done.saved, "{done:?}");
    assert!(done.problems[0].message.contains("not saved"), "{:?}", done.problems);
    assert_eq!(f.file(), huge);
}

#[tokio::test]
async fn without_a_speech_server_the_lists_hold_not_set_and_what_is_set() {
    let f = fixture("choices", Some("[speech]\nmodule = \"espeak-ng\"\n"));
    let modules: ChoiceList = f.call("config.choices", json!({"key": "speech.module"})).await;
    assert_eq!(modules.choices.iter().map(|c| (c.id.as_str(), c.label.as_str())).collect::<Vec<_>>(), [("", "Default"), ("espeak-ng", "espeak-ng")]);
    let voices: ChoiceList = f.call("config.choices", json!({"key": "speech.voice", "given": {"speech.module": "x"}})).await;
    assert_eq!(voices.choices.len(), 1);
    assert!(f.configure.call("config.choices", json!({"key": "speech.rate"})).await.is_err());
}

#[path = "configure_addons_tests.rs"]
mod addons;

#[path = "configure_keymap_tests.rs"]
mod keymap;

#[path = "configure_remote_tests.rs"]
mod remote;

#[path = "configure_formatting_tests.rs"]
mod formatting;

#[path = "configure_pronounce_tests.rs"]
mod pronounce;

#[tokio::test]
async fn an_auri_that_does_not_update_itself_offers_no_settings_of_it() {
    let f = fixture("no-updates", None);
    let described: ConfigDescription = f.call("config.describe", Json::Null).await;
    assert_eq!(described.updates, None);
    assert!(described.settings.iter().all(|s| !s.key.starts_with("update.")) && described.settings.iter().any(|s| s.key == "general.language"));
    assert!(f.configure.call("interface.restart", Json::Null).await.is_err(), "nor is there anything to restart for");
}
