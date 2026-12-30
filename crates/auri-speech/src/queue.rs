//! Auri's speech queue.

use crate::voices::VoiceInfo;
use crate::{Backend, BackendEvent, SpeechSettings};
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

#[path = "queue_handle.rs"]
mod handle;

/// Auri's own priorities, independent of the speech server's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priority {
    /// Speaks now, stopping what is being spoken.
    Interrupt,
    /// Speaks after the current utterance, ahead of the queue.
    Next,
    /// Queued in order.
    Normal,
    /// Speaks only when nothing else is waiting.
    Background,
}

/// A supersession group: a newer utterance of a group replaces older ones of
/// the same group, including one being spoken. Focus announcements form one
/// group, which is what makes rapid navigation speak only the latest target.
/// A newer one of background priority replaces those of its group that
/// wait, and lets the one being spoken finish: what keeps changing by itself
/// is said in whole sentences, the latest state next.
pub type Group = u32;

#[derive(Clone, Debug)]
pub struct Utterance {
    /// Caller-assigned identifier (the output-log sequence number).
    pub id: u64,
    pub text: String,
    pub priority: Priority,
    pub group: Option<Group>,
    /// Not stopped by supersession or by `cancel_all` (start-up and exit messages).
    pub must_finish: bool,
    /// The stretches of the text in a language of their own; the rest is
    /// spoken by the voice set. Spoken in parts, one after the other.
    pub languages: Vec<crate::LanguageRun>,
    /// Where a part of the text starts that is spoken apart from what comes
    /// before it, after a short pause (byte offsets; see `languages::parts`).
    pub breaks: Vec<usize>,
    /// The symbol level it is pronounced at; `None`: the user's.
    pub symbol_level: Option<auri_pronounce::SymbolLevel>,
    /// Index marks in the text (byte offsets, NVDA's `IndexCommand`): each
    /// is told ([`SpeechEvent::Mark`]) as the speech reaches it.
    pub marks: Vec<crate::languages::Mark>,
    /// The stretches of the text spoken with the pitch of the voice changed
    /// (NVDA's `PitchCommand`: a capital letter that is spelled).
    pub pitches: Vec<crate::languages::PitchRun>,
}

/// What became of an utterance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fate {
    Spoken,
    /// Stopped while being spoken.
    Cancelled,
    /// Replaced before it was spoken, or stopped by a newer one of its group.
    Superseded,
    /// The backend could not speak it.
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeechEvent {
    /// Handed to the backend.
    Sent {
        id: u64,
        at: Instant,
    },
    /// The engine began speaking it.
    Began {
        id: u64,
        at: Instant,
    },
    /// The speech of it reached one of its index marks.
    Mark {
        id: u64,
        mark: u32,
        at: Instant,
    },
    Finished {
        id: u64,
        fate: Fate,
        at: Instant,
    },
}

enum Command {
    Speak(Utterance),
    CancelAll,
    Cancel(Vec<u64>),
    Configure(SpeechSettings),
    Voices(Option<String>, tokio::sync::oneshot::Sender<Vec<VoiceInfo>>),
    Shutdown(tokio::sync::oneshot::Sender<()>),
}

/// What is spoken, and stopped, as it is handed to the queue: for a
/// computer that controls this one (Remote Access), which says it too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mirrored {
    /// An utterance, with its parts in their languages, and whether it cuts
    /// off what is being said.
    Speak { parts: Vec<(String, Option<String>)>, interrupt: bool },
    /// Everything was stopped.
    Stop,
}

/// Where what is spoken is mirrored to, while somebody wants it.
type Mirror = std::sync::Arc<std::sync::RwLock<Option<std::sync::Arc<dyn Fn(Mirrored) + Send + Sync>>>>;

/// Handle to the queue task. Cloneable; never blocks the caller.
#[derive(Clone)]
pub struct SpeechHandle {
    tx: mpsc::Sender<Command>,
    /// Counts calls of `cancel_all`, from any thread.
    cancels: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// Shared by every clone of the handle.
    mirror: Mirror,
    /// What is spoken goes through this before it is queued (NVDA's
    /// `processText`); `None`: it is spoken as it is given.
    pronouncer: Option<Pronouncing>,
    /// Something is being spoken, or waits to be.
    speaking: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// The same, as it changes.
    speaking_changes: tokio::sync::watch::Receiver<bool>,
}

/// The pronouncer every clone of a handle shares.
pub type Pronouncing = std::sync::Arc<std::sync::RwLock<auri_pronounce::Pronouncer>>;

/// The key of a voice's dictionary: the synthesizer and the voice (NVDA's
/// `<synth>-<voice>.dic`), `default` for what the speech server chooses.
pub fn voice_key(settings: &SpeechSettings) -> String {
    let part = |v: &Option<String>| v.as_deref().map(str::trim).filter(|v| !v.is_empty()).unwrap_or("default").replace(['/', '\\'], "_");
    // Those in Auri itself are synthesizers of their own, as NVDA's are.
    let module = match settings.synthesizer {
        crate::Synthesizer::SpeechServer => settings.output_module.clone(),
        own => Some(own.key().to_string()),
    };
    format!("{}-{}", part(&module), part(&settings.voice))
}

/// How long after an utterance was handed to the engine, or stopped, the
/// engine is not asked for its voices.
///
/// Measured with Speech Dispatcher 0.12.1 and eSpeak NG, whose list has
/// fifteen thousand entries: when an utterance is handed to the server, or
/// one is stopped, while it answers a request for its voices, the server
/// now and then stops speaking. It goes on accepting utterances and plays
/// none of them, or stops answering altogether, for longer than anyone
/// waits (once in ten to thirty tries with the two requests 5 ms apart;
/// never for the list of its synthesizers). The settings window asked for
/// the voices at the very moment Auri said the category that shows them,
/// and the user went on from there. With nothing handed over until the
/// list has come, the server kept speaking in every one of 335 tries, the
/// list asked for 3 ms after an utterance or 250 ms after it. So the queue
/// asks: it alone hands utterances over and stops them, and while it waits
/// for the list it does neither. This pause before it asks is a margin on
/// top of that, not something the measurements showed to be needed.
pub const LIST_QUIET: Duration = Duration::from_millis(250);
/// How long the engine may take over the list of its voices.
const LIST_WAIT: Duration = Duration::from_secs(3);

/// Commands the queue accepts before it starts dropping.
const COMMAND_CAPACITY: usize = 256;
/// Utterances kept waiting; beyond this the oldest lowest-priority one is dropped.
const PENDING_CAPACITY: usize = 64;

struct Current {
    id: u64,
    group: Option<Group>,
    must_finish: bool,
    deadline: Instant,
    /// The messages of it handed over whose end has not come.
    outstanding: usize,
    /// Its beginning was reported.
    began: bool,
}

/// Start the queue task. Progress is reported on `events`.
pub fn spawn<B: Backend>(backend: B, events: mpsc::UnboundedSender<SpeechEvent>) -> SpeechHandle {
    let (tx, rx) = mpsc::channel(COMMAND_CAPACITY);
    let speaking: std::sync::Arc<std::sync::atomic::AtomicBool> = Default::default();
    let (changes, speaking_changes) = tokio::sync::watch::channel(false);
    tokio::spawn(run(backend, rx, events, (speaking.clone(), changes)));
    SpeechHandle { tx, cancels: Default::default(), mirror: Default::default(), pronouncer: None, speaking, speaking_changes }
}

async fn run<B: Backend>(
    mut backend: B,
    mut rx: mpsc::Receiver<Command>,
    events: mpsc::UnboundedSender<SpeechEvent>,
    (speaking, changes): (std::sync::Arc<std::sync::atomic::AtomicBool>, tokio::sync::watch::Sender<bool>),
) {
    let mut pending: VecDeque<Utterance> = VecDeque::new();
    let mut current: Option<Current> = None;
    // The utterance that is said next, chosen and not yet handed to the
    // backend: it is handed over once no command waits to be taken. Keys
    // pressed in a run bring a run of utterances, each stopping the one
    // before: handed over one by one, each would be given to the speech
    // server and stopped there before the next, a question and an answer
    // each time, and the synthesizer would start on words nobody hears.
    // To every command it is what the utterance being spoken is, but for
    // the backend, which knows nothing of it yet.
    let mut staged: Option<Utterance> = None;
    let mut closing: Option<tokio::sync::oneshot::Sender<()>> = None;
    // The newest settings, kept until nothing is being spoken.
    let mut settings: Option<SpeechSettings> = None;
    // When an utterance was last handed to the backend, or stopped there.
    let mut handed: Option<tokio::time::Instant> = None;
    let finish = |id: u64, fate: Fate| {
        let _ = events.send(SpeechEvent::Finished { id, fate, at: Instant::now() });
    };
    loop {
        // New settings are given between utterances: a backend may have to
        // connect anew for them, and the end of an utterance in flight would
        // then never be reported, leaving everything after it to wait.
        if current.is_none() {
            if let Some(s) = settings.take() {
                if let Err(e) = backend.configure(&s).await {
                    tracing::warn!(error = %e, "the speech backend did not take the new speech settings");
                }
            }
        }
        // Start the next utterance when idle.
        while current.is_none() {
            if staged.is_none() {
                let Some(next) = pop_next(&mut pending) else { break };
                // Nothing to say (what pronouncing left nothing of): it is done
                // at once, and no backend is asked to speak nothing.
                if next.text.trim().is_empty() {
                    let _ = events.send(SpeechEvent::Sent { id: next.id, at: Instant::now() });
                    finish(next.id, Fate::Spoken);
                    continue;
                }
                staged = Some(next);
            }
            // More commands wait: they are taken first (the select below has one ready).
            if !rx.is_empty() {
                break;
            }
            let Some(next) = staged.take() else { break };
            // All its parts at once, each in its language: the backend
            // speaks them in order, and each reports its own end.
            let mut parts = crate::languages::parts_pitched(&next.text, &next.languages, &next.breaks, &next.marks, &next.pitches);
            if parts.is_empty() {
                parts.push(crate::languages::Part::new(next.text.clone(), None));
            }
            if parts.iter().any(|p| p.language.is_some()) {
                let languages: Vec<&str> = parts.iter().map(|p| p.language.as_deref().unwrap_or("-")).collect();
                tracing::debug!(languages = %languages.join(" "), "spoken in languages of its own");
            }
            let spoken = backend.speak_parts(next.id, &parts).await;
            handed = Some(tokio::time::Instant::now());
            match spoken {
                Ok(messages) => {
                    let _ = events.send(SpeechEvent::Sent { id: next.id, at: Instant::now() });
                    current = Some(Current {
                        id: next.id,
                        group: next.group,
                        must_finish: next.must_finish,
                        deadline: Instant::now() + watchdog(&next.text),
                        outstanding: messages.max(1),
                        began: false,
                    });
                }
                Err(e) => {
                    tracing::warn!(error = %e, "speech backend rejected an utterance");
                    finish(next.id, Fate::Failed);
                }
            }
        }
        let now = current.is_some() || staged.is_some() || !pending.is_empty();
        speaking.store(now, std::sync::atomic::Ordering::Relaxed);
        changes.send_if_modified(|was| std::mem::replace(was, now) != now);
        if current.is_none() && staged.is_none() && pending.is_empty() {
            if let Some(done) = closing.take() {
                backend.close().await;
                let _ = done.send(());
                return;
            }
        }
        let deadline = current.as_ref().map(|c| c.deadline);
        tokio::select! {
            biased;
            cmd = rx.recv() => match cmd {
                None => { backend.close().await; return }
                Some(Command::Speak(u)) => {
                    if let Some(g) = u.group {
                        pending.retain(|p| {
                            let same = p.group == Some(g) && !p.must_finish;
                            if same { finish(p.id, Fate::Superseded) }
                            !same
                        });
                    }
                    let stops = |must_finish: bool, group: Option<Group>| {
                        !must_finish && (u.priority == Priority::Interrupt || (u.group.is_some() && group == u.group && u.priority != Priority::Background))
                    };
                    if let Some(s) = staged.take_if(|s| stops(s.must_finish, s.group)) {
                        finish(s.id, Fate::Superseded);
                    }
                    let stop_current = current.as_ref().is_some_and(|c| stops(c.must_finish, c.group));
                    if stop_current {
                        let c = current.take().expect("checked above");
                        if let Err(e) = backend.cancel().await {
                            tracing::warn!(error = %e, "speech cancel failed");
                        }
                        handed = Some(tokio::time::Instant::now());
                        finish(c.id, Fate::Superseded);
                    }
                    if pending.len() >= PENDING_CAPACITY {
                        if let Some(i) = drop_candidate(&pending) {
                            if let Some(d) = pending.remove(i) { finish(d.id, Fate::Superseded) }
                        }
                    }
                    pending.push_back(u);
                }
                Some(Command::CancelAll) => {
                    pending.retain(|p| {
                        if !p.must_finish { finish(p.id, Fate::Cancelled) }
                        p.must_finish
                    });
                    if let Some(s) = staged.take_if(|s| !s.must_finish) {
                        finish(s.id, Fate::Cancelled);
                    }
                    if current.as_ref().is_some_and(|c| !c.must_finish) {
                        let c = current.take().expect("checked above");
                        let _ = backend.cancel().await;
                        handed = Some(tokio::time::Instant::now());
                        finish(c.id, Fate::Cancelled);
                    }
                }
                Some(Command::Cancel(ids)) => {
                    pending.retain(|p| {
                        let hit = ids.contains(&p.id);
                        if hit { finish(p.id, Fate::Cancelled) }
                        !hit
                    });
                    if let Some(s) = staged.take_if(|s| ids.contains(&s.id)) {
                        finish(s.id, Fate::Cancelled);
                    }
                    if current.as_ref().is_some_and(|c| ids.contains(&c.id)) {
                        let c = current.take().expect("checked above");
                        let _ = backend.cancel().await;
                        handed = Some(tokio::time::Instant::now());
                        finish(c.id, Fate::Cancelled);
                    }
                }
                Some(Command::Configure(newest)) => settings = Some(newest),
                Some(Command::Voices(module, reply)) => {
                    // Not within a moment of an utterance handed over, and
                    // none is handed over until the list has come.
                    if let Some(wait) = handed.and_then(|at| LIST_QUIET.checked_sub(at.elapsed())) {
                        tokio::time::sleep(wait).await;
                    }
                    let listed = tokio::time::timeout(LIST_WAIT, backend.voices(module.as_deref())).await;
                    let _ = reply.send(listed.ok().and_then(Result::ok).unwrap_or_default());
                }
                Some(Command::Shutdown(done)) => {
                    pending.retain(|p| {
                        if !p.must_finish { finish(p.id, Fate::Cancelled) }
                        p.must_finish
                    });
                    if let Some(s) = staged.take_if(|s| !s.must_finish) {
                        finish(s.id, Fate::Cancelled);
                    }
                    if current.as_ref().is_some_and(|c| !c.must_finish) {
                        let c = current.take().expect("checked above");
                        let _ = backend.cancel().await;
                        handed = Some(tokio::time::Instant::now());
                        finish(c.id, Fate::Cancelled);
                    }
                    closing = Some(done);
                }
            },
            ev = backend.next_event() => match ev {
                None => {
                    if let Some(c) = current.take() { finish(c.id, Fate::Failed) }
                    for p in staged.take().into_iter().chain(pending.drain(..)) { finish(p.id, Fate::Failed) }
                    if let Some(done) = closing.take() { let _ = done.send(()); }
                    return;
                }
                Some(BackendEvent::Began(id)) => {
                    // Once for the utterance, not again for each of its parts.
                    if let Some(c) = current.as_mut().filter(|c| c.id == id && !c.began) {
                        c.began = true;
                        let _ = events.send(SpeechEvent::Began { id, at: Instant::now() });
                    }
                }
                Some(BackendEvent::Mark(id, mark)) => {
                    if let Some(c) = current.as_mut().filter(|c| c.id == id) {
                        // A mark is reached as what comes after it begins: the utterance began too.
                        if !c.began {
                            c.began = true;
                            let _ = events.send(SpeechEvent::Began { id, at: Instant::now() });
                        }
                        let _ = events.send(SpeechEvent::Mark { id, mark, at: Instant::now() });
                    }
                }
                Some(BackendEvent::Ended(id)) => {
                    // Spoken once the last of its messages has ended.
                    if let Some(c) = current.as_mut().filter(|c| c.id == id) {
                        c.outstanding = c.outstanding.saturating_sub(1);
                        if c.outstanding == 0 {
                            current = None;
                            finish(id, Fate::Spoken);
                        }
                    }
                }
                Some(BackendEvent::Cancelled(id)) => {
                    // Cancelled by someone else (the speech server is shared).
                    if current.as_ref().is_some_and(|c| c.id == id) {
                        current = None;
                        finish(id, Fate::Cancelled);
                    }
                }
            },
            // Completion events are best-effort in the speech server: never wait forever.
            _ = sleep_until(deadline), if deadline.is_some() => {
                if let Some(c) = current.take() {
                    tracing::debug!(id = c.id, "no completion event; assuming the utterance ended");
                    // If it has not ended after all, it must not go on where
                    // nothing can reach it: no key press could silence speech
                    // the queue no longer knows about.
                    if let Err(e) = backend.cancel().await {
                        tracing::warn!(error = %e, "speech cancel failed");
                    }
                    finish(c.id, Fate::Spoken);
                }
            }
        }
    }
}

async fn sleep_until(deadline: Option<Instant>) {
    match deadline {
        Some(d) => tokio::time::sleep_until(d.into()).await,
        None => std::future::pending().await,
    }
}

/// How long to wait for a completion event before assuming one was lost.
/// Generous on purpose: giving up early cuts off speech. Pauses are counted
/// as well as characters, because text that is spelled out ("a, b, c") is
/// mostly pauses.
fn watchdog(text: &str) -> Duration {
    let characters = text.chars().count() as u32;
    let pauses = text.chars().filter(|c| matches!(c, ',' | '.' | ';' | ':' | '!' | '?' | '\n')).count() as u32;
    Duration::from_secs(5) + Duration::from_millis(120) * characters + Duration::from_millis(500) * pauses
}

fn pop_next(pending: &mut VecDeque<Utterance>) -> Option<Utterance> {
    let best = pending.iter().map(|u| u.priority).min()?;
    let i = pending.iter().position(|u| u.priority == best)?;
    pending.remove(i)
}

/// The oldest utterance of the lowest priority that may be dropped.
fn drop_candidate(pending: &VecDeque<Utterance>) -> Option<usize> {
    let worst = pending.iter().filter(|u| !u.must_finish).map(|u| u.priority).max()?;
    pending.iter().position(|u| u.priority == worst && !u.must_finish)
}
