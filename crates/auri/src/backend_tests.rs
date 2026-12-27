//! What speaks, and what speaks instead. Nothing here is heard.

use super::*;
use auri_espeak::helper::{spoken, Health};
use auri_espeak::player::{Spoken, Stopped, Synth};
use auri_espeak::Voice;

/// Says nothing; nothing is heard either (there is no output).
#[derive(Default)]
struct Mute(Arc<Health>);

impl Synth for Mute {
    fn speak(&self, _: &str, _: &[auri_speech::Mark], _: &Voice, _: &Stopped) -> Spoken {
        Spoken { rate: 22050, samples: Box::new(std::iter::empty()) }
    }
    fn health(&self) -> Option<Arc<Health>> {
        Some(self.0.clone())
    }
}

/// Speaking with eSpeak NG where the speech server could not start.
fn fallen_back() -> (Live, Speaks) {
    speaking_with(Mute::default())
}

fn speaking_with(synth: Mute) -> (Live, Speaks) {
    let b = EspeakBackend::with(Box::new(synth), Box::new(|| Err("no output".into())), Vec::new(), Vec::new(), "en").unwrap();
    let config = SsipConfig { socket: Some("/nonexistent/speechd".into()), autospawn: false, settings: SpeechSettings::default() };
    let speaks = Speaks::default();
    let live = Live {
        config,
        own: Own::default(),
        engine: Engine::Espeak(Box::new(b)),
        speaks: speaks.clone(),
        failed: vec![(Synthesizer::SpeechServer, Instant::now())],
        told: None,
    };
    live.engaged();
    (live, speaks)
}

#[test]
fn what_speaks_is_told_as_it_is() {
    let (_, speaks) = fallen_back();
    assert_eq!(speaks.now(), Synthesizer::Espeak);
}

#[test]
fn a_synthesizer_that_failed_is_not_tried_again_at_once() {
    let (mut live, _) = fallen_back();
    assert!(!live.to_change(Synthesizer::SpeechServer), "it just failed");
    assert!(!live.to_change(Synthesizer::Espeak), "it speaks already");
    live.failed[0].1 = Instant::now().checked_sub(RETRY_AFTER + Duration::from_secs(1)).unwrap();
    assert!(live.to_change(Synthesizer::SpeechServer), "tried again after a while");
}

#[tokio::test]
async fn a_synthesizer_the_settings_change_to_that_cannot_start_is_told_and_the_one_before_speaks_on() {
    let (mut live, speaks) = fallen_back();
    let (told, mut heard) = tokio::sync::mpsc::unbounded_channel();
    live.told = Some(told);
    live.failed[0].1 = Instant::now().checked_sub(RETRY_AFTER + Duration::from_secs(1)).unwrap();
    let server = SpeechSettings { synthesizer: Synthesizer::SpeechServer, ..SpeechSettings::default() };
    live.configure(&server).await.unwrap();
    assert_eq!(heard.try_recv().ok(), Some(Synthesizer::SpeechServer));
    assert_eq!(speaks.now(), Synthesizer::Espeak, "eSpeak NG speaks on");
    // Not tried again, nor told again, at the next change of a setting.
    live.configure(&SpeechSettings { rate: Some(50), ..server.clone() }).await.unwrap();
    assert!(heard.try_recv().is_err());
    // Chosen by the user: tried again at once, and what came of it is told where it was chosen, not said.
    speaks.ask(Synthesizer::SpeechServer);
    live.configure(&server).await.unwrap();
    assert!(!speaks.answer(Synthesizer::SpeechServer, Duration::ZERO).await);
    assert!(heard.try_recv().is_err());
    speaks.ask(Synthesizer::Espeak);
    live.configure(&SpeechSettings { synthesizer: Synthesizer::Espeak, ..server }).await.unwrap();
    assert!(speaks.answer(Synthesizer::Espeak, Duration::ZERO).await, "it speaks already");
}

#[tokio::test]
async fn a_synthesizer_that_speaks_nothing_any_more_goes_on_only_where_no_other_can_speak() {
    let health: Arc<Health> = Arc::default();
    let (mut live, speaks) = speaking_with(Mute(health.clone()));
    let (told, mut heard) = tokio::sync::mpsc::unbounded_channel();
    live.told = Some(told);
    let fails = || {
        let child = std::process::Command::new("false").stdout(std::process::Stdio::piped()).spawn().unwrap();
        assert!(spoken("false", child, &Stopped::never(), &health).is_none());
    };
    fails();
    fails();
    assert!(!live.broken(), "a text or two it cannot speak");
    fails();
    assert!(live.broken());
    // The speech server is not there either.
    live.speak(1, "Save").await.unwrap();
    assert!(!live.broken() && heard.try_recv().is_err());
    assert_eq!(speaks.now(), Synthesizer::Espeak);
}

#[tokio::test]
async fn settings_changed_meanwhile_reach_the_synthesizer_that_speaks() {
    let (mut live, speaks) = fallen_back();
    let faster = SpeechSettings { rate: Some(50), ..SpeechSettings::default() };
    live.configure(&faster).await.unwrap();
    assert_eq!(speaks.now(), Synthesizer::Espeak, "eSpeak NG still speaks; the server was not tried again");
    assert_eq!(live.config.settings, faster);
}

#[tokio::test]
async fn one_that_stands_in_speaks_by_its_own_voice_settings_and_is_told_to_stand_in() {
    let (mut live, speaks) = fallen_back();
    let own = SpeechSettings { synthesizer: Synthesizer::Espeak, rate: Some(20), ..SpeechSettings::default() };
    let server = SpeechSettings { rate: Some(-60), stand_ins: vec![own.clone()], ..SpeechSettings::default() };
    assert_eq!((server.for_synthesizer(Synthesizer::Espeak), server.for_synthesizer(Synthesizer::Eloquence)), (own.clone(), server.clone()));
    let mut told = speaks.follow();
    live.configure(&server).await.unwrap();
    assert_eq!(speaks.instead_of(Synthesizer::SpeechServer), Some(Synthesizer::Espeak));
    let Engine::Espeak(b) = &live.engine else { panic!("eSpeak NG speaks") };
    assert_eq!(b.settings(), &own);
    assert!(tokio::time::timeout(Duration::from_millis(20), told.another()).await.is_err(), "the same one speaks on");
    // Set itself, it stands in for none.
    live.configure(&own).await.unwrap();
    assert_eq!(speaks.instead_of(Synthesizer::SpeechServer), None);
    assert_eq!(speaks.instead_of(Synthesizer::Espeak), None);
    speaks.engaged(Synthesizer::Eloquence, Synthesizer::Eloquence);
    assert!(told.another().await);
}
