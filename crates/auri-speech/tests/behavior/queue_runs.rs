//! A run of commands that reaches the queue together: only what is left to
//! say after all of them is handed to the backend.
use auri_speech::recording::RecordingBackend;
use auri_speech::{spawn, Fate, Priority, SpeechEvent, Utterance};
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
async fn of_a_run_of_focus_utterances_only_the_last_reaches_the_backend() {
    let (b, rec) = RecordingBackend::new(Duration::from_millis(300));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    // The queue task has not run between them: a key held down.
    q.speak(utt(1, "a", Priority::Normal, Some(FOCUS)));
    q.speak(utt(2, "b", Priority::Normal, Some(FOCUS)));
    q.speak(utt(3, "c", Priority::Normal, Some(FOCUS)));
    let f = fates(&mut rx, Duration::from_millis(900)).await;
    assert_eq!(rec.texts(), vec!["c"], "what was superseded before it was handed over is never handed over");
    assert_eq!(f, vec![(1, Fate::Superseded), (2, Fate::Superseded), (3, Fate::Spoken)]);
}

#[tokio::test(start_paused = true)]
async fn an_interruption_in_the_same_run_stops_what_was_to_be_said_next() {
    let (b, rec) = RecordingBackend::new(Duration::from_millis(100));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(utt(1, "notice", Priority::Normal, None));
    q.speak(utt(2, "Save, button", Priority::Interrupt, Some(FOCUS)));
    let f = fates(&mut rx, Duration::from_millis(500)).await;
    // As when the notice was being spoken already: it is stopped, not said after.
    assert_eq!(rec.texts(), vec!["Save, button"]);
    assert_eq!(f, vec![(1, Fate::Superseded), (2, Fate::Spoken)]);
}

#[tokio::test(start_paused = true)]
async fn a_cancel_in_the_same_run_leaves_nothing_for_the_backend() {
    let (b, rec) = RecordingBackend::new(Duration::from_millis(100));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(utt(1, "a long line", Priority::Normal, Some(FOCUS)));
    q.cancel_all();
    q.speak(utt(2, "next", Priority::Normal, Some(FOCUS)));
    let f = fates(&mut rx, Duration::from_millis(500)).await;
    assert_eq!(rec.texts(), vec!["next"]);
    assert_eq!(f, vec![(1, Fate::Cancelled), (2, Fate::Spoken)]);
}

#[tokio::test(start_paused = true)]
async fn what_must_finish_is_said_first_though_an_interruption_came_with_it() {
    let (b, rec) = RecordingBackend::new(Duration::from_millis(100));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let q = spawn(b, tx);
    q.speak(Utterance { must_finish: true, ..utt(1, "Auri exiting", Priority::Normal, None) });
    q.speak(utt(2, "Save, button", Priority::Interrupt, Some(FOCUS)));
    let f = fates(&mut rx, Duration::from_millis(500)).await;
    assert_eq!(rec.texts(), vec!["Auri exiting", "Save, button"]);
    assert_eq!(f, vec![(1, Fate::Spoken), (2, Fate::Spoken)]);
}
