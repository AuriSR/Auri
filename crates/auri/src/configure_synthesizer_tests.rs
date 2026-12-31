use super::super::tests::{fixture, fixture_with};
use super::*;
use auri_protocol::{ChoiceList, ConfigDescription, ConfigSetResult};
use auri_speech::ssip::SsipConfig;
use serde_json::{json, Value as Json};

fn no_server() -> Option<SsipConfig> {
    Some(SsipConfig { socket: Some("/nonexistent/speechd".into()), autospawn: false, settings: Default::default() })
}

#[tokio::test]
async fn each_synthesizer_keeps_the_voice_settings_it_had() {
    let f = fixture("synthesizer-own", Some("[speech]\nvoice = \"Turkish\"\nvariant = \"Max\"\nrate = 100\nvolume = 70\n"));
    let set = |values: Json| f.call::<ConfigSetResult>("config.set", json!({ "values": values }));
    let own = || {
        let s = f.configure.settings();
        (s.speech_voice.clone(), s.speech_variant.clone(), s.speech_rate, s.speech_volume)
    };
    let turkish = (Some("Turkish".to_string()), Some("Max".to_string()), 100, 70);
    // Speech Dispatcher's eSpeak NG and Auri's have the same voices: one that never spoke takes them over.
    set(json!({"speech.synthesizer": "espeak"})).await;
    assert_eq!(own(), turkish);
    set(json!({"speech.voice": "German", "speech.variant": "", "speech.rate": 20, "speech.rate_boost": true})).await;
    set(json!({"speech.synthesizer": "speech_dispatcher"})).await;
    assert_eq!(own(), turkish, "what it had, not what the other was given");
    assert!(!f.configure.settings().speech_rate_boost);
    // And back; a setting changed with the synthesizer is what the change says.
    set(json!({"speech.synthesizer": "espeak", "speech.volume": 40})).await;
    assert_eq!(own(), (Some("German".to_string()), None, 20, 40));
    assert!(f.configure.settings().speech_rate_boost);
    // Written, so that it is there after a restart; what is in force is not kept twice.
    let file = f.file();
    assert!(file.contains("kept_speech_dispatcher = [\"voice=Turkish\", \"variant=Max\", \"rate=100\""), "{file}");
    assert!(!file.contains("kept_espeak"), "{file}");
    // The same synthesizer again changes nothing.
    set(json!({"speech.synthesizer": "espeak"})).await;
    assert_eq!(f.file(), file);
}

#[tokio::test]
async fn eloquence_starts_with_settings_of_its_own() {
    let f = fixture("synthesizer-eloquence", Some("[speech]\nvoice = \"Turkish\"\nvariant = \"Max\"\nrate = 100\nvolume = 70\n"));
    let set = |values: Json| f.call::<ConfigSetResult>("config.set", json!({ "values": values }));
    let own = || {
        let s = f.configure.settings();
        (s.speech_voice.clone(), s.speech_variant.clone(), s.speech_rate, s.speech_volume)
    };
    set(json!({"speech.synthesizer": "eloquence"})).await;
    assert_eq!(own(), (None, None, 0, 100), "a rate and a voice of another mean nothing to it");
    set(json!({"speech.voice": "German", "speech.variant": "Shelley", "speech.rate": 30, "speech.head_size": 20})).await;
    let s = crate::configure::speech_settings(&f.configure.settings());
    assert_eq!((s.synthesizer, s.eloquence.head_size, s.eloquence.sample_rate), (Synthesizer::Eloquence, 20, 11025));
    set(json!({"speech.synthesizer": "speech_dispatcher"})).await;
    assert_eq!(own(), (Some("Turkish".to_string()), Some("Max".to_string()), 100, 70));
    set(json!({"speech.synthesizer": "eloquence"})).await;
    assert_eq!(own(), (Some("German".to_string()), Some("Shelley".to_string()), 30, 100));
}

#[test]
fn what_is_kept_and_cannot_be_is_the_default() {
    let kept = ["voice=Any = name", "rate=900", "rate_boost=perhaps", "pitch=-5"].map(String::from);
    assert_eq!(from_kept(&kept, "speech.voice"), Some(Value::Text("Any = name".into())));
    assert_eq!(from_kept(&kept, "speech.rate"), Some(Value::Integer(0)));
    assert_eq!(from_kept(&kept, "speech.rate_boost"), Some(Value::Bool(false)));
    assert_eq!(from_kept(&kept, "speech.pitch"), Some(Value::Integer(-5)));
    assert_eq!(from_kept(&kept, "speech.volume"), Some(Value::Integer(100)));
    assert_eq!(from_kept(&kept, "speech.variant"), Some(Value::Unset));
}

#[tokio::test]
async fn a_synthesizer_that_is_chosen_is_waited_for_and_one_that_cannot_start_changes_nothing() {
    let f = fixture_with("synthesizer-choose", Some("[speech]\nvoice = \"Turkish\"\naudio_ducking = \"always\"\n"), no_server());
    let speaks = f.configure.speaks.clone();
    let backend = tokio::spawn(async move { speaks.stand_in(|s| s == Synthesizer::Espeak).await });
    let choose = |values: Json| f.call::<SynthesizerChosen>("synthesizer.choose", json!({ "values": values }));
    let chosen = choose(json!({"speech.synthesizer": "espeak", "speech.audio_ducking": "none"})).await;
    assert!(chosen.loaded && chosen.done.applied, "{chosen:?}");
    let s = f.configure.settings();
    assert_eq!((s.speech_synthesizer.as_str(), s.speech_audio_ducking.as_str()), ("espeak", "none"));
    let before = f.file();
    assert!(before.contains("synthesizer = \"espeak\""), "{before}");
    let refused = choose(json!({"speech.synthesizer": "speech_dispatcher", "speech.audio_ducking": "always", "speech.module": "x"})).await;
    assert!(!refused.loaded, "{refused:?}");
    let s = f.configure.settings();
    assert_eq!((s.speech_synthesizer.as_str(), s.speech_audio_ducking.as_str(), s.speech_module.as_deref()), ("espeak", "none", None));
    assert_eq!(s.speech_voice.as_deref(), Some("Turkish"));
    assert_eq!(f.configure.speaks.now(), Synthesizer::Espeak);
    assert_eq!(f.file(), before);
    // One that is set and could not start at the start of Auri: the windows show what speaks.
    f.call::<ConfigSetResult>("config.set", json!({"values": {"speech.synthesizer": "speech_dispatcher"}})).await;
    f.configure.speaks.engaged(Synthesizer::Espeak, Synthesizer::SpeechServer);
    let d: ConfigDescription = f.call("config.describe", Json::Null).await;
    assert_eq!(d.settings.iter().find(|s| s.key == "speech.synthesizer").map(|s| &s.value), Some(&json!("espeak")));
    // A value that cannot be is refused, and nothing is waited for.
    let wrong = choose(json!({"speech.synthesizer": "nobody"})).await;
    assert!(!wrong.loaded && !wrong.done.applied && !wrong.done.problems.is_empty());
    backend.abort();
}

#[tokio::test]
async fn the_window_is_told_what_can_be_chosen_and_never_what_auri_keeps_for_itself() {
    let f = fixture("synthesizer-describe", Some("[speech]\nsynthesizer = \"espeak\"\n"));
    let d: ConfigDescription = f.call("config.describe", Json::Null).await;
    assert!(d.settings.iter().all(|s| !s.key.starts_with("speech.kept_")));
    let of = |key: &str| d.settings.iter().find(|s| s.key == key).unwrap_or_else(|| panic!("{key}"));
    assert_eq!(of("speech.synthesizer").choices.iter().map(|c| c.id.as_str()).collect::<Vec<_>>()[..2], ["speech_dispatcher", "espeak"]);
    assert_eq!(of("speech.module").requires, [("speech.synthesizer".to_string(), json!("speech_dispatcher"))]);
    assert!(of("speech.output_device").dynamic);
    assert_eq!((of("speech.output_device").label.as_str(), of("speech.output_device").category.as_str()), ("Audio output device", "speech"));
    let outputs: ChoiceList = f.call("config.choices", json!({"key": "speech.output_device"})).await;
    assert_eq!((outputs.choices[0].id.as_str(), outputs.choices[0].label.as_str()), ("", "Default"));
}

/// As NVDA has it: what is changed while another synthesizer speaks is that one's.
#[tokio::test]
async fn while_another_stands_in_its_own_voice_settings_are_shown_and_changed() {
    let config = "[speech]\nsynthesizer = \"eloquence\"\nvoice = \"German\"\nrate = 30\nkept_espeak = [\"voice=Turkish\", \"rate=60\"]\n";
    let f = fixture_with("synthesizer-stands-in", Some(config), no_server());
    let set = |values: Json| f.call::<ConfigSetResult>("config.set", json!({ "values": values }));
    let own = || {
        let s = f.configure.settings();
        (s.speech_synthesizer.clone(), s.speech_voice.clone(), s.speech_rate, s.speech_volume)
    };
    let eloquence = ("eloquence".to_string(), Some("German".to_string()), 30, 100);
    let espeak = || crate::configure::speech_settings(&f.configure.settings()).for_synthesizer(Synthesizer::Espeak);
    let shown = async |key: &str| {
        let d: ConfigDescription = f.call("config.describe", Json::Null).await;
        d.settings.into_iter().find(|s| s.key == key).unwrap().value
    };
    // Not tried yet: what is changed is the one's that is set.
    assert_eq!(shown("speech.rate").await, json!(30));
    f.configure.speaks.engaged(Synthesizer::Espeak, Synthesizer::Eloquence);
    assert_eq!((shown("speech.synthesizer").await, shown("speech.voice").await), (json!("espeak"), json!("Turkish")));
    assert_eq!((espeak().voice.as_deref(), espeak().rate), (Some("Turkish"), Some(60)));
    // In the window, and with the keys of the synth settings ring.
    set(json!({"speech.rate": 50, "speech.symbol_level": "all"})).await;
    f.configure.remember("speech.volume", SettingValue::Integer(80)).await;
    assert_eq!(own(), eloquence);
    assert_eq!((espeak().voice.as_deref(), espeak().rate, espeak().volume), (Some("Turkish"), Some(50), Some(80)));
    assert_eq!((shown("speech.rate").await, shown("speech.symbol_level").await), (json!(50), json!("all")));
    assert!(f.file().contains("rate = 30") && f.file().contains("\"rate=50\""), "{}", f.file());
    // Chosen itself, it has them.
    set(json!({"speech.synthesizer": "espeak"})).await;
    assert_eq!(own(), ("espeak".to_string(), Some("Turkish".to_string()), 50, 80));
}

#[tokio::test]
async fn a_profile_with_a_synthesizer_of_its_own_has_all_its_voice_settings_and_one_that_cannot_start_leaves_it_as_it_was() {
    let dir = super::super::tests::dir_for("synthesizer-profile", Some("[speech]\nvoice = \"Turkish\"\nrate = 20\n"));
    std::fs::create_dir_all(dir.join("profiles")).unwrap();
    std::fs::write(dir.join("profiles/Reading.toml"), "[speech]\npitch = 10\n").unwrap();
    std::fs::write(dir.join("profile-triggers.toml"), "[triggers]\nsayAll = \"Reading\"\n").unwrap();
    let f = super::super::tests::fixture_in(dir, no_server(), false);
    let profile = || std::fs::read_to_string(f.dir.join("profiles/Reading.toml")).unwrap();
    let speaks = f.configure.speaks.clone();
    let backend = tokio::spawn(async move { speaks.stand_in(|s| s == Synthesizer::Eloquence).await });
    let choose = |name: &str| f.call::<SynthesizerChosen>("synthesizer.choose", json!({ "values": { "speech.synthesizer": name } }));
    use auri_control::Profiles as _;
    f.configure.say_all(true);
    let (before, settings) = (profile(), f.configure.settings());
    assert!(!choose("espeak").await.loaded);
    assert_eq!((profile(), f.configure.settings()), (before, settings));
    assert!(choose("eloquence").await.loaded);
    let own = || {
        let s = f.configure.settings();
        (s.speech_voice.clone(), s.speech_rate, s.speech_pitch, s.speech_volume)
    };
    assert_eq!(own(), (None, 0, 0, 100));
    // What is changed for the synthesizer of the normal configuration does not reach it.
    f.configure.say_all(false);
    f.call::<ConfigSetResult>("config.set", json!({"values": {"speech.volume": 60, "speech.rate": 40}})).await;
    assert_eq!(own(), (Some("Turkish".to_string()), 40, 0, 60));
    f.configure.say_all(true);
    assert_eq!(own(), (None, 0, 0, 100), "{}", profile());
    backend.abort();
}
