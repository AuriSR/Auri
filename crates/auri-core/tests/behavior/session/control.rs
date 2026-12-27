//! What the control server asks of the state owner, against the in-memory
//! provider and a virtual clock: running commands, barriers, and waiting
//! until Auri is settled — with the reason when it is not.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_control::{CoreLink, CoreRequest, CoreStatus, RunOutcome};
use auri_core::{Core, CoreConfig, EventQueue, SharedLog, UserInput};
use auri_protocol::{SeqRange, Settled, SpeechSettled};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

const WINDOW: u32 = 2;
const PLAY: u32 = 12;
const BANNER: u32 = 13;
const NOTES: u32 = 14;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    link: CoreLink,
    log: SharedLog,
    task: tokio::task::JoinHandle<auri_core::Stats>,
}

/// `speaking` is how long the silent speech backend takes over each utterance.
fn start(speaking: Duration) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Fixture", &[]);
    let w = p.add(node(WINDOW), Some(&app), Role::Window, "Settings", &[]);
    p.add(node(PLAY), Some(&w), Role::CheckBox, "Play sound", &[State::Focusable, State::Checked]);
    p.add(node(BANNER), Some(&w), Role::CheckBox, "Show banner", &[State::Focusable]);
    p.add(node(NOTES), Some(&w), Role::Entry, "Notes", &[State::Focusable, State::Editable, State::MultiLine]);
    p.set_text(&node(NOTES), "one\ntwo\nthree\nfour\nfive\nsix", 0);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(speaking);
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let (link, requests) = auri_control::link(8);
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..Default::default() })
        .with_input(input_rx)
        .with_control(requests);
    let log = core.log();
    let task = tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, link, log, task }
}

impl Harness {
    fn push_focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
    }
    async fn focus(&self, n: u32) {
        self.push_focus(n);
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    async fn ask<T>(&self, make: impl FnOnce(oneshot::Sender<T>) -> CoreRequest) -> T {
        let (tx, rx) = oneshot::channel();
        assert!(self.link.try_send(make(tx)), "the state owner has room for the request");
        rx.await.expect("the state owner answers")
    }
    async fn run(&self, id: &str, repeat: u8) -> RunOutcome {
        self.ask(|reply| CoreRequest::Run { id: id.into(), repeat, reply }).await
    }
    async fn settled(&self, timeout_ms: u64, quiet_ms: u64, speech: SpeechSettled) -> Settled {
        let (timeout, quiet) = (Duration::from_millis(timeout_ms), Duration::from_millis(quiet_ms));
        self.ask(|reply| CoreRequest::Settled { timeout, quiet, speech, reply }).await
    }
    fn said(&self) -> Vec<(u64, String)> {
        let log = self.log.lock().unwrap();
        log.entries().filter_map(|e| if let auri_core::EntryKind::Say(t) = &e.kind { Some((e.seq, t.clone())) } else { None }).collect()
    }
    fn unmet(s: &Settled) -> (&str, &str) {
        s.unmet.as_ref().map(|u| (u.condition.as_str(), u.message.as_str())).unwrap_or_default()
    }
}

const FAST: Duration = Duration::from_millis(50);

#[tokio::test(start_paused = true)]
async fn a_command_run_for_a_client_does_what_its_key_does_and_says_what_it_produced() {
    let h = start(FAST);
    h.focus(PLAY).await;
    let before = h.said().len();
    let outcome = h.run("read.focus", 1).await;
    let said = h.said();
    assert_eq!(said.len(), before + 1);
    let (seq, text) = said.last().unwrap().clone();
    assert_eq!(text, "Play sound, check box, checked", "the same words its key produces");
    assert_eq!(outcome, RunOutcome::Done(Some(SeqRange { first: seq, last: seq })), "and exactly the output it caused");
    // Repetition is passed on like quick presses of the key.
    assert!(matches!(h.run("read.focus", 2).await, RunOutcome::Done(Some(_))));
    assert_eq!(h.said().last().unwrap().1, "P  l  a  y  space  s  o  u  n  d");
    // A command that says nothing reports no output.
    assert_eq!(h.run("speech.stop", 1).await, RunOutcome::Done(None));
    // An unknown one is refused without a word.
    let n = h.said().len();
    assert_eq!(h.run("no.such", 1).await, RunOutcome::Unknown);
    assert_eq!(h.said().len(), n);
    let status: CoreStatus = h.ask(CoreRequest::Status).await;
    assert_eq!((status.commands_run, status.keyboard, status.active_application.as_deref()), (3, "on", Some("Fixture")));
    assert_eq!(status.last_output, h.said().last().unwrap().0);
}

#[tokio::test(start_paused = true)]
async fn quitting_through_a_client_answers_first_and_then_stops() {
    let h = start(FAST);
    assert_eq!(h.run("auri.quit", 1).await, RunOutcome::Done(None));
    let stats = h.task.await.unwrap();
    assert!(stats.clean_exit);
}

#[tokio::test(start_paused = true)]
async fn a_barrier_is_reached_when_everything_waiting_before_it_has_been_handled() {
    let h = start(FAST);
    // Nothing waiting: reached at once.
    assert_eq!(h.ask(CoreRequest::Barrier).await, 0);
    // Events are waiting, and reading them takes the application a while.
    h.provider.set_delay(&node(PLAY), Duration::from_millis(200));
    h.provider.set_delay(&node(BANNER), Duration::from_millis(200));
    h.push_focus(PLAY);
    h.queue.push(AxEvent::now(EventKind::FocusLost(node(PLAY))));
    h.push_focus(BANNER);
    let began = tokio::time::Instant::now();
    let seq = h.ask(CoreRequest::Barrier).await;
    assert!(h.queue.is_empty(), "everything pushed before the barrier has been taken");
    let said = h.said();
    assert_eq!(said.last().map(|(s, t)| (*s, t.as_str())), Some((seq, "Settings, window. Show banner, check box, not checked")));
    assert!(began.elapsed() >= Duration::from_millis(200), "it waited for the work, not for a guess");
    // What arrives after the barrier was asked for is not waited for.
    h.provider.set_delay(&node(PLAY), Duration::from_secs(5));
    let barrier = h.ask(CoreRequest::Barrier);
    assert_eq!(barrier.await, seq);
}

#[tokio::test(start_paused = true)]
async fn settled_means_handled_handed_to_speech_and_quiet_for_a_while() {
    let h = start(Duration::from_secs(2));
    let began = tokio::time::Instant::now();
    h.push_focus(PLAY);
    let s = h.settled(5000, 150, SpeechSettled::Sent).await;
    let said = h.said();
    assert_eq!((s.settled, s.seq, &s.unmet), (true, said.last().unwrap().0, &None));
    assert_eq!(said.last().unwrap().1, "Settings, window. Play sound, check box, checked");
    let waited = began.elapsed();
    assert!(waited >= Duration::from_millis(150) && waited < Duration::from_millis(1000), "after the quiet period, not after the speech: {waited:?}");
    // Asked to wait for the speech itself, it does.
    let s = h.settled(5000, 150, SpeechSettled::Finished).await;
    assert!(s.settled);
    assert!(began.elapsed() >= Duration::from_secs(2), "the utterance takes two seconds");
    // Already settled: answered as soon as asked, when no quiet period is wanted.
    let again = tokio::time::Instant::now();
    assert!(h.settled(5000, 0, SpeechSettled::Finished).await.settled);
    assert_eq!(again.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn when_not_settled_in_time_the_answer_says_what_was_in_the_way() {
    let h = start(Duration::from_secs(2));
    h.focus(PLAY).await;

    // Still speaking.
    let s = h.settled(100, 0, SpeechSettled::Finished).await;
    assert_eq!((s.settled, Harness::unmet(&s)), (false, ("speaking", "Auri is still speaking")));
    assert!(h.settled(5000, 0, SpeechSettled::Finished).await.settled);

    // An application that never goes quiet.
    let (queue, provider) = (h.queue.clone(), h.provider.clone());
    let noise = tokio::spawn(async move {
        loop {
            provider.set_focus(&node(PLAY));
            queue.push(AxEvent::now(EventKind::FocusLost(node(PLAY))));
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
    });
    let began = tokio::time::Instant::now();
    let s = h.settled(1000, 150, SpeechSettled::Sent).await;
    assert_eq!((s.settled, Harness::unmet(&s)), (false, ("activity", "events were still arriving from Fixture")));
    assert_eq!(began.elapsed(), Duration::from_millis(1000), "answered at the deadline, not later");
    noise.abort();
    assert!(h.settled(1000, 150, SpeechSettled::Sent).await.settled, "quiet again");

    // The user is typing.
    let input = h.input.clone();
    let typing = tokio::spawn(async move {
        loop {
            let _ = input.send(UserInput::KeyReleased { at: Instant::now() });
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
    });
    let s = h.settled(500, 150, SpeechSettled::Sent).await;
    assert_eq!(Harness::unmet(&s).0, "activity");
    assert!(Harness::unmet(&s).1.starts_with("keys or commands"));
    typing.abort();

    // A continuous reading.
    h.focus(NOTES).await;
    assert!(matches!(h.run("read.say-all", 1).await, RunOutcome::Done(Some(_))));
    let s = h.settled(300, 50, SpeechSettled::Sent).await;
    assert_eq!((s.settled, Harness::unmet(&s)), (false, ("reading", "continuous reading is in progress")));
    assert_eq!(h.run("speech.stop", 1).await, RunOutcome::Done(None));
    tokio::time::sleep(Duration::from_millis(100)).await;
    let s = h.settled(1000, 50, SpeechSettled::Finished).await;
    assert!(s.settled, "stopped: {:?}", s.unmet);
}

#[tokio::test(start_paused = true)]
async fn a_page_about_to_say_that_it_is_still_loading_is_not_settled() {
    let h = start(FAST);
    let page = h.provider.add(node(30), Some(&node(WINDOW)), Role::Document, "Shop", &[State::Focusable, State::Busy]);
    h.provider.add(node(31), Some(&page), Role::Paragraph, "Welcome to the shop.", &[]);
    h.push_focus(30);
    let s = h.settled(500, 100, SpeechSettled::Sent).await;
    assert_eq!((s.settled, Harness::unmet(&s).0), (false, "page"), "{:?}", h.said());
    // A second after focus came, the page says so; then Auri is settled.
    let s = h.settled(3000, 100, SpeechSettled::Sent).await;
    assert!(s.settled, "{:?}", s.unmet);
    assert_eq!(h.said().last().map(|(seq, text)| (*seq, text.as_str())), Some((s.seq, "Loading document...")));
}

#[tokio::test(start_paused = true)]
async fn clients_that_wait_never_hold_the_screen_reader_up() {
    let h = start(Duration::from_secs(30));
    h.focus(PLAY).await;
    // Many clients wait for the end of a long utterance; one gave up.
    let mut waiting = Vec::new();
    for _ in 0..8 {
        let (tx, rx) = oneshot::channel();
        assert!(h.link.try_send(CoreRequest::Settled {
            timeout: Duration::from_secs(600),
            quiet: Duration::ZERO,
            speech: SpeechSettled::Finished,
            reply: tx
        }));
        waiting.push(rx);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    drop(waiting.pop());
    // Focus changes are announced as promptly as ever meanwhile.
    let began = tokio::time::Instant::now();
    h.push_focus(BANNER);
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert_eq!(h.said().last().unwrap().1, "Show banner, check box, not checked");
    assert!(began.elapsed() <= Duration::from_millis(20));
    // The link holds only so many unanswered requests; more are refused, not queued without bound.
    let mut refused = 0;
    let mut kept = Vec::new();
    for _ in 0..200 {
        let (tx, rx) = oneshot::channel();
        if h.link.try_send(CoreRequest::Barrier(tx)) {
            kept.push(rx);
        } else {
            refused += 1;
        }
    }
    assert!(refused >= 190, "refused {refused}");
    for rx in kept {
        rx.await.unwrap();
    }
}

#[tokio::test(start_paused = true)]
async fn programs_that_keep_asking_do_not_keep_what_applications_report_waiting() {
    let h = start(Duration::from_millis(10));
    // Before the state owner has run at all: eight requests are waiting, and
    // then an application reports focus.
    let mut answers = Vec::new();
    for _ in 0..8 {
        let (reply, answer) = oneshot::channel();
        assert!(h.link.try_send(CoreRequest::Run { id: "speech.repeat-last".into(), repeat: 1, reply }));
        answers.push(answer);
    }
    h.push_focus(PLAY);
    tokio::time::sleep(Duration::from_millis(300)).await;
    for a in answers {
        a.await.expect("every request is answered");
    }
    // A request served before the focus was presented has nothing to repeat;
    // one served after it repeats the announcement. The application's report
    // must not wait until every program is done.
    let said: Vec<String> = h.said().into_iter().map(|(_, t)| t).collect();
    let before = said.iter().filter(|t| t.as_str() == "Nothing to repeat").count();
    assert!(before <= 2, "{before} requests were served before the focus event: {said:?}");
    assert!(said.iter().filter(|t| t.contains("Play sound")).count() >= 6, "{said:?}");
}
