//! Queue semantics, tested with the recording backend and paused time.
use auri_speech::recording::RecordingBackend;
use auri_speech::{spawn, Backend, BackendEvent, Fate, Priority, SpeechError, SpeechEvent, SpeechSettings, Utterance};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

const FOCUS: u32 = 1;

fn utt(id: u64, text: &str, priority: Priority, group: Option<u32>) -> Utterance {
    Utterance { id, text: text.into(), priority, group, must_finish: false, languages: Vec::new(), breaks: Vec::new(), symbol_level: None, marks: Vec::new(), pitches: Vec::new() }
}

async fn fates(rx: &mut mpsc::UnboundedReceiver<SpeechEvent>, settle: Duration) -> Vec<(u64, Fate)> {
    tokio::time::sleep(settle).await;
    let mut v = vec![];
    while let Ok(e) = rx.try_recv() {
        if let SpeechEvent::Finished { id, fate, .. } = e {
            v.push((id, fate));
        }
    }
    v
}

#[tokio::test(start_paused = true)]
async fn utterances_are_spoken_in_order() {
    let (b, rec) = RecordingBackend::new(Duration::from_millis(100));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(utt(1, "one", Priority::Normal, None));
    q.speak(utt(2, "two", Priority::Normal, None));
    let f = fates(&mut rx, Duration::from_millis(500)).await;
    assert_eq!(rec.texts(), vec!["one", "two"]);
    assert_eq!(f, vec![(1, Fate::Spoken), (2, Fate::Spoken)]);
}

#[tokio::test(start_paused = true)]
async fn an_utterance_in_two_languages_is_spoken_in_parts_and_ends_once() {
    let (b, rec) = RecordingBackend::new(Duration::from_millis(100));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    let text = "Merhaba, Hello world, dünya";
    q.speak(Utterance { languages: vec![(9..20, "en".into())], ..utt(1, text, Priority::Normal, None) });
    q.speak(utt(2, "two", Priority::Normal, None));
    tokio::time::sleep(Duration::from_millis(1000)).await;
    let mut events = Vec::new();
    while let Ok(e) = rx.try_recv() {
        events.push(match e {
            SpeechEvent::Sent { id, .. } => format!("sent {id}"),
            SpeechEvent::Began { id, .. } => format!("began {id}"),
            SpeechEvent::Mark { id, mark, .. } => format!("mark {id} {mark}"),
            SpeechEvent::Finished { id, fate, .. } => format!("{id} {fate:?}"),
        });
    }
    let parts: Vec<(String, Option<String>)> = rec.utterances().into_iter().map(|r| (r.text, r.language)).collect();
    assert_eq!(
        parts,
        [("Merhaba, ".into(), None), ("Hello world".into(), Some("en".into())), (", dünya".into(), None), ("two".into(), None)]
    );
    assert_eq!(events, ["sent 1", "began 1", "1 Spoken", "sent 2", "began 2", "2 Spoken"]);
}

#[tokio::test(start_paused = true)]
async fn an_utterance_with_breaks_is_spoken_in_its_parts_in_order_and_ends_once() {
    let (b, rec) = RecordingBackend::new(Duration::from_millis(100));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    // An indentation of two runs and its line: a part for each, in the voice set.
    q.speak(Utterance { breaks: vec![9, 14], ..utt(1, "2 space  tab  hello", Priority::Normal, None) });
    q.speak(utt(2, "two, three", Priority::Normal, None));
    let f = fates(&mut rx, Duration::from_millis(1000)).await;
    let parts: Vec<(String, Option<String>)> = rec.utterances().into_iter().map(|r| (r.text, r.language)).collect();
    assert_eq!(parts, [("2 space  ".into(), None), ("tab  ".into(), None), ("hello".into(), None), ("two, three".into(), None)]);
    assert_eq!(f, [(1, Fate::Spoken), (2, Fate::Spoken)]);
}

#[tokio::test(start_paused = true)]
async fn an_utterance_stopped_in_one_of_its_parts_stops_all_of_them() {
    let (b, rec) = RecordingBackend::new(Duration::from_millis(100));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(Utterance { languages: vec![(9..20, "en".into())], ..utt(1, "Merhaba, Hello world, dünya", Priority::Normal, None) });
    q.speak(utt(2, "two", Priority::Normal, None));
    // In its second part.
    tokio::time::sleep(Duration::from_millis(150)).await;
    q.cancel(vec![1]);
    let f = fates(&mut rx, Duration::from_millis(500)).await;
    // All its parts were handed over at once, and stopped at once.
    assert_eq!(rec.texts(), ["Merhaba, ", "Hello world", ", dünya", "two"]);
    assert_eq!(rec.cancels(), 1);
    assert_eq!(f, [(1, Fate::Cancelled), (2, Fate::Spoken)]);
}

#[tokio::test(start_paused = true)]
async fn the_end_of_one_part_does_not_end_the_utterance() {
    let (b, _rec) = RecordingBackend::new(Duration::from_millis(100));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(Utterance { languages: vec![(9..20, "en".into())], ..utt(1, "Merhaba, Hello world, dünya", Priority::Normal, None) });
    // Two of its three parts have ended.
    let f = fates(&mut rx, Duration::from_millis(250)).await;
    assert!(f.is_empty(), "{f:?}");
    let f = fates(&mut rx, Duration::from_millis(100)).await;
    assert_eq!(f, [(1, Fate::Spoken)]);
}

#[tokio::test(start_paused = true)]
async fn a_part_whose_end_is_never_reported_does_not_drop_the_rest() {
    // Each part says it began, never that it ended.
    let (b, rec) = RecordingBackend::new(Duration::from_secs(3600));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(Utterance { languages: vec![(9..20, "en".into())], ..utt(1, "Merhaba, Hello world, dünya", Priority::Normal, None) });
    let _ = fates(&mut rx, Duration::from_secs(120)).await;
    assert_eq!(rec.texts(), ["Merhaba, ", "Hello world", ", dünya"], "every part is handed over at once");
}

#[tokio::test(start_paused = true)]
async fn newer_focus_utterance_supersedes_the_one_being_spoken() {
    let (b, rec) = RecordingBackend::new(Duration::from_millis(300));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(utt(1, "Save, button", Priority::Normal, Some(FOCUS)));
    tokio::time::sleep(Duration::from_millis(50)).await;
    q.speak(utt(2, "Cancel, button", Priority::Normal, Some(FOCUS)));
    let f = fates(&mut rx, Duration::from_millis(800)).await;
    assert_eq!(rec.texts(), vec!["Save, button", "Cancel, button"]);
    assert_eq!(f, vec![(1, Fate::Superseded), (2, Fate::Spoken)]);
}

#[tokio::test(start_paused = true)]
async fn rapid_navigation_speaks_only_the_latest_target() {
    let (b, rec) = RecordingBackend::new(Duration::from_millis(300));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(utt(1, "a", Priority::Normal, Some(FOCUS)));
    tokio::time::sleep(Duration::from_millis(10)).await;
    // three more arrive while the first is speaking; the queue task has not run between them
    q.speak(utt(2, "b", Priority::Normal, Some(FOCUS)));
    q.speak(utt(3, "c", Priority::Normal, Some(FOCUS)));
    q.speak(utt(4, "d", Priority::Normal, Some(FOCUS)));
    let f = fates(&mut rx, Duration::from_millis(900)).await;
    // nothing stale is completed after a newer one: every older utterance was superseded
    assert!(f.contains(&(4, Fate::Spoken)));
    for id in 1..=3 {
        assert!(f.contains(&(id, Fate::Superseded)), "utterance {id} must be superseded: {f:?}");
    }
    assert_eq!(rec.texts().last().map(String::as_str), Some("d"));
}

#[tokio::test(start_paused = true)]
async fn ungrouped_speech_is_not_stopped_by_focus_speech() {
    let (b, rec) = RecordingBackend::new(Duration::from_millis(100));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(utt(1, "notice", Priority::Normal, None));
    q.speak(utt(2, "Save, button", Priority::Normal, Some(FOCUS)));
    let f = fates(&mut rx, Duration::from_millis(500)).await;
    assert_eq!(f, vec![(1, Fate::Spoken), (2, Fate::Spoken)]);
    assert_eq!(rec.texts(), vec!["notice", "Save, button"]);
}

#[tokio::test(start_paused = true)]
async fn interrupt_stops_current_speech_and_must_finish_resists() {
    let (b, rec) = RecordingBackend::new(Duration::from_millis(300));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(utt(1, "long text", Priority::Normal, None));
    tokio::time::sleep(Duration::from_millis(20)).await;
    q.speak(utt(2, "alert", Priority::Interrupt, None));
    let f = fates(&mut rx, Duration::from_millis(800)).await;
    assert_eq!(f, vec![(1, Fate::Superseded), (2, Fate::Spoken)]);

    q.speak(Utterance {
        id: 3,
        text: "Auri exiting".into(),
        priority: Priority::Normal,
        group: None,
        must_finish: true,
        languages: Vec::new(),
        breaks: Vec::new(),
        marks: Vec::new(),
        symbol_level: None,
        pitches: Vec::new(),
    });
    tokio::time::sleep(Duration::from_millis(20)).await;
    q.speak(utt(4, "alert", Priority::Interrupt, None));
    q.cancel_all();
    let f = fates(&mut rx, Duration::from_millis(800)).await;
    assert!(f.contains(&(3, Fate::Spoken)), "{f:?}");
    assert!(f.contains(&(4, Fate::Cancelled)), "{f:?}");
    assert_eq!(rec.texts().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn priorities_order_the_queue() {
    let (b, rec) = RecordingBackend::new(Duration::from_millis(100));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(utt(1, "first", Priority::Normal, None));
    tokio::time::sleep(Duration::from_millis(10)).await;
    q.speak(utt(2, "background", Priority::Background, None));
    q.speak(utt(3, "normal", Priority::Normal, None));
    q.speak(utt(4, "next", Priority::Next, None));
    fates(&mut rx, Duration::from_millis(900)).await;
    assert_eq!(rec.texts(), vec!["first", "next", "normal", "background"]);
}

#[tokio::test(start_paused = true)]
async fn cancel_all_reports_fates_and_shutdown_completes() {
    let (b, _rec) = RecordingBackend::new(Duration::from_millis(300));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(utt(1, "one", Priority::Normal, None));
    q.speak(utt(2, "two", Priority::Normal, None));
    tokio::time::sleep(Duration::from_millis(20)).await;
    q.cancel_all();
    let f = fates(&mut rx, Duration::from_millis(100)).await;
    assert!(f.contains(&(1, Fate::Cancelled)) && f.contains(&(2, Fate::Cancelled)), "{f:?}");
    q.shutdown(Duration::from_secs(1)).await;
}

#[tokio::test(start_paused = true)]
async fn chosen_utterances_can_be_taken_back_without_touching_the_others() {
    let (b, rec) = RecordingBackend::new(Duration::from_millis(100));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    for (id, text) in [(1, "one"), (2, "two"), (3, "three"), (4, "four")] {
        q.speak(utt(id, text, Priority::Normal, None));
    }
    tokio::time::sleep(Duration::from_millis(20)).await;
    // The one being spoken and one that is waiting.
    q.cancel(vec![1, 3]);
    let f = fates(&mut rx, Duration::from_millis(600)).await;
    assert_eq!(rec.texts(), vec!["one", "two", "four"], "three never reached the backend");
    assert_eq!(f, vec![(3, Fate::Cancelled), (1, Fate::Cancelled), (2, Fate::Spoken), (4, Fate::Spoken)]);
    assert_eq!(q.cancel_epoch(), 0, "taking utterances back is not a cancel-everything");
    q.cancel_all();
    assert_eq!(q.cancel_epoch(), 1);
}

#[tokio::test(start_paused = true)]
async fn spelled_text_is_given_the_time_it_takes() {
    // A line of 80 characters spelled out: "a, b, c, ..." takes far longer to
    // say than its length suggests. The backend speaks for 40 seconds.
    let spelled: String = (0..80).map(|_| "a").collect::<Vec<_>>().join(", ");
    let (b, rec) = RecordingBackend::new(Duration::from_secs(40));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(utt(1, &spelled, Priority::Normal, None));
    // Not given up as finished while it is still being spoken …
    assert_eq!(fates(&mut rx, Duration::from_secs(39)).await, vec![]);
    // … so that a key press can still silence it.
    q.cancel_all();
    assert_eq!(fates(&mut rx, Duration::from_millis(100)).await, vec![(1, Fate::Cancelled)]);
    assert_eq!(rec.cancels(), 1);
}

#[tokio::test(start_paused = true)]
async fn an_utterance_whose_end_is_never_reported_is_stopped_not_forgotten() {
    // The backend never says that it finished (an hour is as good as never).
    let (b, rec) = RecordingBackend::new(Duration::from_secs(3600));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(utt(1, "hello", Priority::Normal, None));
    q.speak(utt(2, "next", Priority::Normal, None));
    // The queue stops waiting after a while and goes on …
    let f = fates(&mut rx, Duration::from_secs(30)).await;
    assert_eq!(f.first(), Some(&(1, Fate::Spoken)));
    assert_eq!(rec.texts(), vec!["hello", "next"]);
    // … but not by leaving the first one speaking where nothing can reach it:
    // the backend was told to stop before the next utterance was handed over.
    assert!(rec.cancels() >= 1);
}

#[tokio::test(start_paused = true)]
async fn a_background_utterance_of_a_group_lets_the_spoken_one_finish_and_replaces_those_that_wait() {
    // The value of something that changes by itself: whole sentences, the latest state next.
    let (b, rec) = RecordingBackend::new(Duration::from_millis(300));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(utt(1, "1 second", Priority::Background, Some(4)));
    tokio::time::sleep(Duration::from_millis(50)).await;
    q.speak(utt(2, "2 seconds", Priority::Background, Some(4)));
    q.speak(utt(3, "3 seconds", Priority::Background, Some(4)));
    let f = fates(&mut rx, Duration::from_millis(900)).await;
    assert_eq!(rec.texts(), vec!["1 second", "3 seconds"]);
    assert_eq!(f, vec![(2, Fate::Superseded), (1, Fate::Spoken), (3, Fate::Spoken)]);
    // One of ordinary priority in the same group still replaces the one being spoken.
    q.speak(utt(4, "4 seconds", Priority::Background, Some(4)));
    tokio::time::sleep(Duration::from_millis(50)).await;
    q.speak(utt(5, "5 seconds", Priority::Normal, Some(4)));
    let f = fates(&mut rx, Duration::from_millis(900)).await;
    assert_eq!(f, vec![(4, Fate::Superseded), (5, Fate::Spoken)]);
}

/// A backend that, like the speech server when it is connected to anew for
/// new settings, never reports the end of an utterance that was in flight
/// when its settings changed. It writes down what it was asked to do.
struct Reconnecting {
    duration: Duration,
    events: (mpsc::UnboundedSender<BackendEvent>, mpsc::UnboundedReceiver<BackendEvent>),
    calls: Arc<Mutex<Vec<String>>>,
}

impl Backend for Reconnecting {
    async fn speak(&mut self, id: u64, text: &str) -> Result<(), SpeechError> {
        self.calls.lock().unwrap().push(format!("speak {text}"));
        let (tx, d) = (self.events.0.clone(), self.duration);
        tokio::spawn(async move {
            tokio::time::sleep(d).await;
            let _ = tx.send(BackendEvent::Ended(id));
        });
        Ok(())
    }
    async fn cancel(&mut self) -> Result<(), SpeechError> {
        Ok(())
    }
    async fn next_event(&mut self) -> Option<BackendEvent> {
        self.events.1.recv().await
    }
    async fn configure(&mut self, _settings: &SpeechSettings) -> Result<(), SpeechError> {
        self.calls.lock().unwrap().push("configure".into());
        // A new connection: whatever the old one would still have reported is lost.
        self.events = mpsc::unbounded_channel();
        Ok(())
    }
    async fn close(&mut self) {}
}

#[tokio::test(start_paused = true)]
async fn new_speech_settings_wait_for_the_end_of_what_is_being_spoken() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let b = Reconnecting { duration: Duration::from_millis(300), events: mpsc::unbounded_channel(), calls: calls.clone() };
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(utt(1, "Yes, button", Priority::Normal, None));
    tokio::time::sleep(Duration::from_millis(50)).await;
    // The configuration is put back to its defaults while the button is being said.
    assert!(q.configure(SpeechSettings { rate: Some(30), ..Default::default() }));
    q.speak(utt(2, "Configuration restored to factory defaults", Priority::Normal, None));
    // Both are spoken in the time they take: the first is not left waiting for an end that never comes.
    let f = fates(&mut rx, Duration::from_millis(1000)).await;
    assert_eq!(f, vec![(1, Fate::Spoken), (2, Fate::Spoken)]);
    assert_eq!(*calls.lock().unwrap(), ["speak Yes, button", "configure", "speak Configuration restored to factory defaults"]);
    // While nothing is being spoken, new settings are given at once.
    assert!(q.configure(SpeechSettings { rate: Some(40), ..Default::default() }));
    assert!(q.configure(SpeechSettings { rate: Some(50), ..Default::default() }));
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert_eq!(calls.lock().unwrap().iter().filter(|c| *c == "configure").count(), 3);
}

/// A backend that writes down when it was handed an utterance and when it
/// was asked for its voices, which it takes a while to list.
struct Timed {
    began: tokio::time::Instant,
    calls: Arc<Mutex<Vec<(String, u64)>>>,
    events: (mpsc::UnboundedSender<BackendEvent>, mpsc::UnboundedReceiver<BackendEvent>),
}

impl Timed {
    fn note(&self, what: String) {
        self.calls.lock().unwrap().push((what, self.began.elapsed().as_millis() as u64));
    }
}

impl Backend for Timed {
    async fn speak(&mut self, id: u64, text: &str) -> Result<(), SpeechError> {
        self.note(format!("speak {text}"));
        let tx = self.events.0.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(2000)).await;
            let _ = tx.send(BackendEvent::Ended(id));
        });
        Ok(())
    }
    async fn cancel(&mut self) -> Result<(), SpeechError> {
        self.note("cancel".into());
        Ok(())
    }
    async fn next_event(&mut self) -> Option<BackendEvent> {
        self.events.1.recv().await
    }
    async fn configure(&mut self, _settings: &SpeechSettings) -> Result<(), SpeechError> {
        Ok(())
    }
    async fn close(&mut self) {}
    async fn voices(&mut self, module: Option<&str>) -> Result<Vec<auri_speech::voices::VoiceInfo>, SpeechError> {
        self.note(format!("voices of {}", module.unwrap_or("the default")));
        tokio::time::sleep(Duration::from_millis(100)).await;
        self.note("listed".into());
        Ok(vec![auri_speech::voices::VoiceInfo { name: "Turkish".into(), language: "tr".into(), variant: "none".into() }])
    }
}

#[tokio::test(start_paused = true)]
async fn the_voices_are_not_asked_for_as_an_utterance_is_handed_over_and_none_is_handed_over_meanwhile() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let b = Timed { began: tokio::time::Instant::now(), calls: calls.clone(), events: mpsc::unbounded_channel() };
    let (tx, _rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    // The category that shows the voices is said, and its window asks for them at once.
    q.speak(utt(1, "Speech, 2 of 7", Priority::Interrupt, None));
    tokio::time::sleep(Duration::from_millis(30)).await;
    let asking = {
        let q = q.clone();
        tokio::spawn(async move { q.voices(Some("espeak-ng".into())).await })
    };
    // The user goes on while the list is awaited.
    tokio::time::sleep(Duration::from_millis(70)).await;
    q.speak(utt(2, "Keyboard, 3 of 7", Priority::Interrupt, None));
    let voices = asking.await.unwrap();
    assert_eq!(voices.len(), 1);
    tokio::time::sleep(Duration::from_millis(50)).await;
    let calls = calls.lock().unwrap().clone();
    let quiet = auri_speech::queue::LIST_QUIET.as_millis() as u64;
    assert_eq!(
        calls,
        [
            ("speak Speech, 2 of 7".to_string(), 0),
            // A moment after the utterance was handed over, not with it.
            ("voices of espeak-ng".to_string(), quiet),
            ("listed".to_string(), quiet + 100),
            // What was said meanwhile waited for the list, and is said after it.
            ("cancel".to_string(), quiet + 100),
            ("speak Keyboard, 3 of 7".to_string(), quiet + 100),
        ]
    );
    // With nothing handed over for a while, the list is asked for at once.
    tokio::time::sleep(Duration::from_millis(3000)).await;
    let before = tokio::time::Instant::now();
    assert_eq!(q.voices(None).await.len(), 1);
    assert_eq!(before.elapsed(), Duration::from_millis(100));
}

#[tokio::test(start_paused = true)]
async fn what_pronouncing_leaves_nothing_of_is_not_spoken_and_still_ends() {
    use auri_pronounce::{Dictionary, Entry, EntryKind, Pronouncer, SymbolLevel, Which};
    let (b, rec) = RecordingBackend::new(Duration::from_millis(100));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut p = Pronouncer::new(SymbolLevel::None, "en");
    let silent = Entry { pattern: "clickable".into(), replacement: String::new(), comment: String::new(), case_sensitive: false, kind: EntryKind::WholeWord };
    p.set_dictionary(Which::Default, Dictionary::new(vec![silent]));
    let q = spawn(b, tx).with_pronouncer(Arc::new(std::sync::RwLock::new(p)));
    q.speak(utt(1, "clickable", Priority::Normal, None));
    // NVDA's English symbols keep parentheses for the synthesizer (preserve "always"): those are said.
    q.speak(utt(2, "()", Priority::Normal, None));
    q.speak(utt(3, "Save", Priority::Normal, None));
    let f = fates(&mut rx, Duration::from_millis(500)).await;
    assert_eq!(rec.texts(), vec!["()", "Save"], "as NVDA: nothing is said of what is left nothing of");
    assert_eq!(f, vec![(1, Fate::Spoken), (2, Fate::Spoken), (3, Fate::Spoken)], "and what waits for its end is not left waiting");
}

#[tokio::test(start_paused = true)]
async fn an_utterance_given_a_symbol_level_is_pronounced_at_it() {
    use auri_pronounce::{Pronouncer, SymbolLevel};
    let (b, rec) = RecordingBackend::new(Duration::from_millis(100));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx).with_pronouncer(Arc::new(std::sync::RwLock::new(Pronouncer::new(SymbolLevel::None, "en"))));
    let mirrored = Arc::new(std::sync::Mutex::new(Vec::new()));
    let to = mirrored.clone();
    q.mirror(Some(Arc::new(move |m| {
        if let auri_speech::Mirrored::Speak { parts, .. } = m {
            to.lock().unwrap().push(parts.into_iter().map(|(text, _)| text).collect::<String>());
        }
    })));
    // NVDA's speakSsml with a symbol level of its own; then the user's.
    q.speak(Utterance { symbol_level: Some(SymbolLevel::All), ..utt(1, "Yes, sir", Priority::Normal, None) });
    q.speak(utt(2, "Yes, sir", Priority::Normal, None));
    fates(&mut rx, Duration::from_millis(500)).await;
    // NVDA keeps the comma itself for the synthesizer's pause.
    assert_eq!(rec.texts(), vec!["Yes comma, sir", "Yes, sir"]);
    // Remote Access: the first as said at its level, the other as given, for the other end's level.
    assert_eq!(*mirrored.lock().unwrap(), ["Yes comma, sir", "Yes, sir"]);
}
