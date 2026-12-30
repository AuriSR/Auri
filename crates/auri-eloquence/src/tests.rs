//! Nothing here is heard: the sound goes into memory, or nowhere.

use super::*;
use auri_espeak::player::{Spoken, Stopped};
use auri_speech::{EloquenceSettings, Mark, ShortenPauses};
use scale::Params;
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Asked = Arc<Mutex<Vec<(String, Voice)>>>;

/// Says nothing, and keeps what it was asked to say.
struct Fake(Asked);

impl Synth<Voice> for Fake {
    fn speak(&self, text: &str, _: &[Mark], voice: &Voice, _: &Stopped) -> Spoken {
        self.0.lock().unwrap().push((text.to_string(), voice.clone()));
        Spoken { rate: 11025, samples: Box::new(std::iter::empty()) }
    }
}

struct Nowhere;

impl auri_sound::Device for Nowhere {
    fn rate(&self) -> u32 {
        48000
    }
    fn write(&mut self, _: &[f32]) -> Result<(), String> {
        Ok(())
    }
    fn rest(&mut self) {}
    fn present(&mut self) -> bool {
        true
    }
    fn describe(&self) -> String {
        "nowhere".into()
    }
}

const REED: Params = [0, 50, 65, 30, 0, 0, 50, 92];
const SHELLEY: Params = [1, 50, 81, 30, 0, 50, 50, 100];

/// US English, German and Italian.
fn presets() -> Presets {
    let all = [REED, SHELLEY, REED, REED, REED, REED, REED, REED];
    Presets(vec![(0x40000, all), (0x10000, all), (0x50000, all)])
}

fn backend(language: &str) -> (EloquenceBackend, Asked) {
    let asked = Asked::default();
    let b = EloquenceBackend::with(Box::new(Fake(asked.clone())), Box::new(|| Ok(Box::new(Nowhere))), presets(), language).unwrap();
    (b, asked)
}

/// What was asked for the messages of `parts` spoken by `settings`.
async fn asked(language: &str, settings: SpeechSettings, parts: &[Part]) -> Vec<(String, Voice)> {
    let (mut b, asked) = backend(language);
    b.configure(&settings).await.unwrap();
    let handed = b.speak_parts(1, parts).await.unwrap();
    for _ in 0..2 * handed {
        tokio::time::timeout(Duration::from_secs(5), b.next_event()).await.expect("an event in time").expect("the backend runs");
    }
    let asked = asked.lock().unwrap().clone();
    asked
}

async fn one(language: &str, settings: SpeechSettings) -> Voice {
    asked(language, settings, &[Part::new("a", None)]).await.remove(0).1
}

#[test]
fn a_language_is_a_voice_and_its_voices_are_its_variants() {
    let choice = by_variant(listed(&presets()));
    let names: Vec<(&str, &str)> = choice.voices.iter().map(|v| (v.name.as_str(), v.language.as_str())).collect();
    assert_eq!(names, [("US English", "en-US"), ("German", "de-DE"), ("Italian", "it-IT")]);
    assert_eq!(choice.variants, ["Bobby", "Glen", "Grandma", "Grandpa", "Reed", "Rocko", "Sandy", "Shelley"]);
    assert!(choice.varied.iter().all(|varied| *varied));
}

#[tokio::test]
async fn it_speaks_in_the_language_set_or_auri_s_or_us_english() {
    assert_eq!(one("it_IT.UTF-8", SpeechSettings::default()).await.language(), "it-IT");
    assert_eq!(one("pl_PL.UTF-8", SpeechSettings::default()).await.language(), "en-US", "it has no Polish");
    assert_eq!(one("de_AT", SpeechSettings::default()).await.language(), "de-DE");
    let set = SpeechSettings { language: Some("it".into()), ..Default::default() };
    assert_eq!(one("de", set.clone()).await.language(), "it-IT");
    assert_eq!(one("en", SpeechSettings { voice: Some("German".into()), ..set.clone() }).await.language(), "de-DE");
    assert_eq!(one("en", SpeechSettings { voice: Some("Polish".into()), ..set }).await.language(), "it-IT", "a voice of another synthesizer");
}

#[tokio::test]
async fn another_language_is_spoken_by_the_same_voice_of_it() {
    let settings = SpeechSettings { voice: Some("US English".into()), variant: Some("Shelley".into()), auto_language: true, ..Default::default() };
    let parts = [
        Part::new("one ", None),
        Part::new("two ", Some("en-GB")),
        Part::new("drei ", Some("de")),
        Part::new("quattro ", Some("it")),
        Part::new("pięć ", Some("pl")),
        Part { apart: true, pitch: 30, ..Part::new("A", None) },
    ];
    let said: Vec<(String, &str, u32, i32, ShortenPauses)> =
        asked("it", settings, &parts).await.into_iter().map(|(text, v)| (text, v.language(), v.preset, v.params[2], v.own.shorten_pauses)).collect();
    let end = ShortenPauses::AtEnd;
    // What it has no voice for is spoken by the voice set; before a part set apart, a pause.
    assert_eq!(
        said,
        [
            ("one two ".to_string(), "en-US", 2, 81, end),
            ("drei ".into(), "de-DE", 2, 81, end),
            ("quattro ".into(), "it-IT", 2, 81, end),
            ("pięć ".into(), "en-US", 2, 81, ShortenPauses::Never),
            ("A".into(), "en-US", 2, 100, end),
        ]
    );
}

#[tokio::test]
async fn the_settings_come_to_eloquence_s_scales() {
    assert_eq!(one("en", SpeechSettings::default()).await.params, [0, 50, 65, 30, 0, 0, 50, 100], "as the voice is, at the volume set");
    let high = SpeechSettings {
        variant: Some("shelley".into()),
        rate: Some(100),
        pitch: Some(100),
        volume: Some(0),
        inflection: Some(100),
        eloquence: EloquenceSettings { head_size: 100, roughness: 50, breathiness: -100, ..Default::default() },
        ..Default::default()
    };
    assert_eq!(one("en", high.clone()).await.params, [1, 100, 100, 100, 50, 0, 156, 50]);
    assert_eq!(one("en", SpeechSettings { rate_boost: true, ..high }).await.params[6], 249);
    let low = SpeechSettings {
        rate: Some(-100),
        pitch: Some(-50),
        volume: Some(-100),
        inflection: Some(0),
        eloquence: EloquenceSettings { head_size: -50, ..Default::default() },
        ..Default::default()
    };
    assert_eq!(one("en", low).await.params, [0, 25, 33, 0, 0, 0, 0, 0]);
}

#[tokio::test]
async fn closed_it_takes_nothing_more() {
    let (mut b, _) = backend("en");
    b.close().await;
    assert!(b.speak(1, "a").await.is_err());
}
