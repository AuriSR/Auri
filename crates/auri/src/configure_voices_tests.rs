use super::super::tests::fixture_with;
use auri_protocol::ChoiceList;
use auri_speech::ssip::SsipConfig;
use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// A speech server that lists its voices as the eSpeak NG module is listed:
/// every voice, and every voice again in every variant.
fn speech_server(name: &str, voices: &[(String, String)], variants: &[String]) -> (SsipConfig, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("auri-voices-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let socket = dir.join("speechd.sock");
    let listener = tokio::net::UnixListener::bind(&socket).unwrap();
    let mut list = String::new();
    for (voice, language) in voices {
        list.push_str(&format!("200-{voice}\t{language}\tnone\r\n"));
        for variant in variants {
            list.push_str(&format!("200-{voice}+{variant}\t{language}\t{variant}\r\n"));
        }
    }
    list.push_str("200 OK VOICE LIST SENT\r\n");
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let list = list.clone();
            tokio::spawn(async move {
                let (read, mut write) = stream.into_split();
                let mut lines = BufReader::new(read).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let answer = match line.as_str() {
                        "LIST SYNTHESIS_VOICES" => list.as_str(),
                        "LIST OUTPUT_MODULES" => "200-espeak-ng\r\n200 OK MODULE LIST SENT\r\n",
                        "QUIT" => "231 HAPPY HACKING\r\n",
                        _ => "200 OK\r\n",
                    };
                    if write.write_all(answer.as_bytes()).await.is_err() {
                        break;
                    }
                }
            });
        }
    });
    (SsipConfig { socket: Some(socket), autospawn: false, settings: Default::default() }, dir)
}

#[tokio::test]
async fn every_voice_is_listed_however_many_variants_the_server_lists_each_in_and_the_variants_apart() {
    // As many as eSpeak NG has: 141 voices in 104 variants each, 14,805 entries, Turkish near their end.
    let mut voices: Vec<(String, String)> = (0..139).map(|i| (format!("Language {i:03}"), format!("l{i}"))).collect();
    voices.extend([("Turkish".to_string(), "tr".to_string()), ("Vietnamese (Northern)".to_string(), "vi".to_string())]);
    let variants: Vec<String> = (0..104).map(|i| format!("Variant{i:03}")).collect();
    let (server, dir) = speech_server("all", &voices, &variants);
    let f = fixture_with("voices", Some("[speech]\nmodule = \"espeak-ng\"\n"), Some(server));

    let listed: ChoiceList = f.call("config.choices", json!({"key": "speech.voice"})).await;
    assert!(!listed.more, "no voice is left out");
    assert_eq!(listed.choices.len(), 1 + 141, "\"Default\", and each voice once");
    assert!(listed.choices.iter().any(|c| c.id == "Turkish" && c.label == "Turkish, tr"));
    assert!(listed.choices.iter().all(|c| !c.id.contains('+')), "a voice in a variant is no voice of its own");

    // The variants are those of the voice that is chosen: in the window, or in force.
    let labels = |list: &ChoiceList| list.choices.iter().map(|c| c.label.clone()).collect::<Vec<_>>();
    let unchosen: ChoiceList = f.call("config.choices", json!({"key": "speech.variant"})).await;
    assert_eq!(labels(&unchosen), ["None"]);
    let of_turkish: ChoiceList = f.call("config.choices", json!({"key": "speech.variant", "given": {"speech.voice": "Turkish"}})).await;
    assert_eq!(of_turkish.choices.len(), 1 + 104);
    assert_eq!((labels(&of_turkish)[1].as_str(), of_turkish.more), ("Variant000", false));
    let unknown: ChoiceList = f.call("config.choices", json!({"key": "speech.variant", "given": {"speech.voice": "Nobody"}})).await;
    assert_eq!(labels(&unknown), ["None"]);
    let _ = std::fs::remove_dir_all(dir);
}

/// NVDA says the symbols in the language of the voice, whatever else is set.
#[tokio::test]
async fn the_symbols_are_said_in_the_language_of_the_voice_that_is_set() {
    let voices = [("English (America)", "en-US"), ("German", "de"), ("Turkish", "tr")].map(|(v, l)| (v.to_string(), l.to_string()));
    let (server, dir) = speech_server("symbols", &voices, &["Max".to_string()]);
    let config = "[speech]\nmodule = \"espeak-ng\"\nlanguage = \"en\"\nvoice = \"Turkish\"\nvariant = \"Max\"\n";
    let mut f = fixture_with("voice-symbols", Some(config), Some(server));
    let pronouncer = std::sync::Arc::new(std::sync::RwLock::new(auri_pronounce::Pronouncer::default()));
    f.configure.speech = f.configure.speech.clone().with_pronouncer(pronouncer.clone());
    let said = || pronouncer.read().unwrap().process("a # b", None);

    f.configure.tell_core_voices().await;
    assert_eq!(said(), "a  diyez  b", "as Auri starts, once the voices are known");
    let set = |values: serde_json::Value| f.call::<auri_protocol::ConfigSetResult>("config.set", json!({ "values": values }));
    set(json!({"speech.voice": "German"})).await;
    assert_eq!(said(), "a  Nummernzeichen  b", "another voice: at once");
    set(json!({"speech.trust_voice_language": false})).await;
    assert_eq!(said(), "a  number  b", "Auri's own language");
    set(json!({"speech.trust_voice_language": true, "speech.voice": "Turkish"})).await;
    assert_eq!(said(), "a  diyez  b");
    // Chosen with a command (the synth settings ring), not in the window.
    f.configure.remember("speech.voice", auri_control::SettingValue::Text("German".into())).await;
    assert_eq!(said(), "a  Nummernzeichen  b");
    // A voice written with its variant, as the speech server lists the pair.
    set(json!({"speech.voice": "Turkish+Max"})).await;
    assert_eq!(said(), "a  diyez  b");
    // A voice the synthesizer does not list, or none: the language that is set.
    set(json!({"speech.voice": "Nobody"})).await;
    assert_eq!(said(), "a  number  b");
    set(json!({"speech.voice": "", "speech.language": "tr"})).await;
    assert_eq!(said(), "a  diyez  b");
    let _ = std::fs::remove_dir_all(dir);
}

/// Eloquence without a voice chosen speaks US English to a user of a language that is not installed.
#[tokio::test]
async fn the_symbols_are_said_in_english_where_the_synthesizer_has_no_voice_of_the_language() {
    let config = "[general]\nlanguage = \"tr\"\n[speech]\nsynthesizer = \"eloquence\"\n";
    let mut f = fixture_with("voice-none", Some(config), None);
    let pronouncer = std::sync::Arc::new(std::sync::RwLock::new(auri_pronounce::Pronouncer::default()));
    f.configure.speech = f.configure.speech.clone().with_pronouncer(pronouncer.clone());
    let spoken = |voices: &[(&str, &str)]| {
        f.configure.voices_speak(voices.iter().map(|(v, l)| (v.to_string(), l.to_string())).collect());
        pronouncer.read().unwrap().default_locale().to_string()
    };
    assert_eq!(spoken(&[("American English", "en-US"), ("German", "de-DE")]), "en");
    assert_eq!(spoken(&[("American English", "en-US"), ("Turkish", "tr-TR")]), "tr");
}

/// Auri's first words wait for this: not for a synthesizer that could not start.
#[tokio::test]
async fn as_auri_starts_the_voices_are_those_of_what_speaks_whatever_the_settings_ask_for() {
    let (server, dir) = speech_server("fallen-back", &[("Turkish".to_string(), "tr".to_string())], &[]);
    let mut f = fixture_with("voice-fallen-back", Some("[speech]\nsynthesizer = \"espeak\"\nvoice = \"Turkish\"\n"), Some(server));
    let pronouncer = std::sync::Arc::new(std::sync::RwLock::new(auri_pronounce::Pronouncer::default()));
    f.configure.speech = f.configure.speech.clone().with_pronouncer(pronouncer.clone());
    let start = std::time::Instant::now();
    f.configure.tell_voices().await;
    assert!(start.elapsed() < std::time::Duration::from_secs(1), "{:?}", start.elapsed());
    assert_eq!(pronouncer.read().unwrap().default_locale(), "tr");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn braille_tables_are_listed_without_a_speech_server_the_one_that_is_set_among_them() {
    let f = fixture_with("tables", Some("[braille]\ntable = \"none-such.ctb\"\n"), None);
    for key in ["braille.table", "braille.input_table"] {
        let listed: ChoiceList = f.call("config.choices", json!({"key": key})).await;
        assert_eq!((listed.choices[0].id.as_str(), listed.choices[0].label.as_str()), ("", "Automatic"), "{key}");
        assert_eq!(listed.choices.iter().any(|c| c.id == "none-such.ctb"), key == "braille.table");
        assert!(!listed.more, "all tables of liblouis fit");
    }
}
