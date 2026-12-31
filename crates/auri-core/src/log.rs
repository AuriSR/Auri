use auri_ax::NodeId;
use auri_control::OutputView;
use auri_protocol::{OutputEntry, OutputKind, OutputPage};
use auri_speech::Fate;
use std::collections::VecDeque;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::watch;

/// What an output-log entry records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntryKind {
    /// Something Auri presented.
    Say(String),
    /// Something Auri deliberately did not present, and why.
    Skip(&'static str),
    /// A sound Auri played, by its name (a beep with its pitch and length).
    Cue(String),
    /// What the braille display shows: the text of its window and the cells.
    Braille(String),
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub seq: u64,
    pub kind: EntryKind,
    pub node: Option<NodeId>,
    /// When the entry was made, by the clock on the wall.
    pub at: SystemTime,
    /// When the triggering event reached Auri.
    pub arrival: Option<Instant>,
    /// Arrival → handed to the speech backend.
    pub latency: Option<Duration>,
    pub fate: Option<Fate>,
}

/// The sequence-numbered record of everything Auri presented or chose not to.
///
/// It is the single source for the transcript used in regression tests, for the
/// speech viewer, and for programs that may observe Auri. Entries contain only
/// what Auri presented. Text of text objects is presented, and therefore logged, only
/// after it passed the rules for hidden content: content of protected objects
/// is never read, and masked text is never presented.
pub struct OutputLog {
    entries: VecDeque<Entry>,
    capacity: usize,
    next_seq: u64,
    transcript: Option<Box<dyn Write + Send>>,
    latencies: Vec<Duration>,
    /// The newest sequence number, for whoever waits for new entries.
    newest: watch::Sender<u64>,
}

pub type SharedLog = Arc<Mutex<OutputLog>>;

impl OutputLog {
    pub fn new(capacity: usize) -> Self {
        OutputLog {
            entries: VecDeque::new(),
            capacity: capacity.max(16),
            next_seq: 1,
            transcript: None,
            latencies: Vec::new(),
            newest: watch::channel(0).0,
        }
    }

    pub fn shared(capacity: usize) -> SharedLog {
        Arc::new(Mutex::new(Self::new(capacity)))
    }

    /// Also write each entry, as it is made, as one transcript line.
    pub fn set_transcript(&mut self, w: Box<dyn Write + Send>) {
        self.transcript = Some(w);
    }

    fn push(&mut self, kind: EntryKind, node: Option<NodeId>, arrival: Option<Instant>) -> u64 {
        let seq = self.next_seq;
        self.next_seq += 1;
        // What was presented is not said here: it holds text of applications.
        let after = arrival.map(|a| a.elapsed().as_millis());
        match &kind {
            EntryKind::Say(text) => tracing::debug!(seq, characters = text.chars().count(), ?node, after_ms = after, "said"),
            EntryKind::Cue(name) => tracing::debug!(seq, name, ?node, after_ms = after, "a sound"),
            EntryKind::Braille(shown) => tracing::debug!(seq, characters = shown.chars().count(), "shown in braille"),
            // Told with its reason where it was decided.
            EntryKind::Skip(_) => {}
        }
        if let Some(w) = self.transcript.as_mut() {
            let line = transcript_line(&kind);
            // A transcript that cannot be written must not stop screen reading.
            let _ = writeln!(w, "{line}").and_then(|_| w.flush());
        }
        if self.entries.len() >= self.capacity {
            self.entries.pop_front();
        }
        self.entries.push_back(Entry { seq, kind, node, at: SystemTime::now(), arrival, latency: None, fate: None });
        self.newest.send_replace(seq);
        seq
    }

    pub fn braille(&mut self, shown: String) -> u64 {
        self.push(EntryKind::Braille(shown), None, None)
    }

    pub fn say(&mut self, text: String, node: Option<NodeId>, arrival: Option<Instant>) -> u64 {
        self.push(EntryKind::Say(text), node, arrival)
    }

    pub fn skip(&mut self, reason: &'static str, node: Option<NodeId>) -> u64 {
        self.push(EntryKind::Skip(reason), node, None)
    }

    /// Record that the sound `name` was played instead of words.
    pub fn cue(&mut self, name: String, node: Option<NodeId>, arrival: Option<Instant>) -> u64 {
        self.push(EntryKind::Cue(name), node, arrival)
    }

    /// Record that entry `seq` was handed to the speech backend at `at`.
    pub fn sent(&mut self, seq: u64, at: Instant) {
        if let Some(e) = self.entries.iter_mut().rev().find(|e| e.seq == seq) {
            if let Some(a) = e.arrival {
                let l = at.saturating_duration_since(a);
                e.latency = Some(l);
                if self.latencies.len() < 100_000 {
                    self.latencies.push(l);
                }
            }
        }
    }

    pub fn finished(&mut self, seq: u64, fate: Fate) {
        tracing::debug!(seq, ?fate, "speech ended");
        if let Some(e) = self.entries.iter_mut().rev().find(|e| e.seq == seq) {
            e.fate = Some(fate);
        }
    }

    /// Sequence number of the newest entry; 0 when nothing was ever logged.
    pub fn last_seq(&self) -> u64 {
        self.next_seq - 1
    }

    /// Changes whenever an entry is added.
    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.newest.subscribe()
    }

    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter()
    }

    /// The transcript of everything currently in the log.
    pub fn transcript(&self) -> String {
        self.entries.iter().map(|e| transcript_line(&e.kind) + "\n").collect()
    }

    /// Event-arrival → speech-request latencies recorded so far.
    pub fn latencies(&self) -> &[Duration] {
        &self.latencies
    }
}

fn transcript_line(kind: &EntryKind) -> String {
    match kind {
        EntryKind::Say(t) => format!("say  \"{}\"", t.replace('\n', " ")),
        EntryKind::Skip(r) => format!("skip {r}"),
        EntryKind::Cue(name) => format!("cue  {name}"),
        EntryKind::Braille(shown) => format!("brl  {shown}"),
    }
}

fn wire(e: &Entry) -> OutputEntry {
    let (kind, text) = match &e.kind {
        EntryKind::Say(t) => (OutputKind::Speech, t.clone()),
        EntryKind::Skip(r) => (OutputKind::Skip, r.to_string()),
        EntryKind::Cue(name) => (OutputKind::Cue, name.clone()),
        EntryKind::Braille(shown) => (OutputKind::Braille, shown.clone()),
    };
    OutputEntry {
        seq: e.seq,
        time_ms: e.at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64),
        // Anything said may contain what an application shows. Auri's own
        // fixed wording is not told apart yet, so all of it is marked.
        untrusted: kind == OutputKind::Speech,
        kind,
        text,
        fate: e.fate.map(|f| {
            match f {
                Fate::Spoken => "spoken",
                Fate::Cancelled => "cancelled",
                Fate::Superseded => "superseded",
                Fate::Failed => "failed",
            }
            .to_string()
        }),
        latency_ms: e.latency.map(|l| l.as_secs_f64() * 1000.0),
    }
}

/// The output log as the control server reads it. Reading takes the log's
/// lock for a moment and never involves the state owner.
pub struct LogView(pub SharedLog);

impl LogView {
    fn log(&self) -> std::sync::MutexGuard<'_, OutputLog> {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl OutputView for LogView {
    fn page(&self, since: u64, limit: usize, kinds: &[OutputKind]) -> OutputPage {
        let log = self.log();
        let oldest = log.entries.front().map_or(log.next_seq, |e| e.seq);
        // Chosen by kind before anything is copied: this runs under the lock
        // the state owner takes for every announcement.
        let kind = |e: &Entry| match e.kind {
            EntryKind::Say(_) => OutputKind::Speech,
            EntryKind::Skip(_) => OutputKind::Skip,
            EntryKind::Cue(_) => OutputKind::Cue,
            EntryKind::Braille(_) => OutputKind::Braille,
        };
        let mut wanted = log.entries.iter().filter(|e| e.seq > since && kinds.contains(&kind(e)));
        let entries: Vec<OutputEntry> = wanted.by_ref().take(limit).map(wire).collect();
        OutputPage { more: wanted.next().is_some(), entries, last: log.last_seq(), gap: since > 0 && since.saturating_add(1) < oldest }
    }

    fn last_speech(&self) -> Option<OutputEntry> {
        self.log().entries.iter().rev().find(|e| matches!(e.kind, EntryKind::Say(_))).map(wire)
    }

    fn watch(&self) -> watch::Receiver<u64> {
        self.log().subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_beyond_everything_is_not_a_gap() {
        let view = LogView(OutputLog::shared(16));
        view.0.lock().unwrap().say("one".into(), None, None);
        let page = view.page(u64::MAX, 10, &[OutputKind::Speech]);
        assert!(page.entries.is_empty() && !page.gap && !page.more);
    }

    #[test]
    fn pages_are_read_by_sequence_number_and_say_what_is_missing() {
        let view = LogView(OutputLog::shared(16));
        let speech = [OutputKind::Speech];
        assert_eq!(view.page(0, 10, &speech), OutputPage { entries: vec![], last: 0, gap: false, more: false });
        assert!(view.last_speech().is_none());
        let news = view.watch();
        for i in 1..=20u64 {
            let mut log = view.0.lock().unwrap();
            if i % 5 == 0 {
                log.skip("duplicate", None);
            } else {
                log.say(format!("line {i}"), None, None);
            }
        }
        assert_eq!(*news.borrow(), 20, "waiters see the newest sequence number");
        // Sixteen are kept: 5 to 20.
        let all = view.page(0, 100, &speech);
        assert_eq!(all.entries.first().map(|e| e.seq), Some(6), "from the oldest kept; skips are not asked for");
        assert_eq!((all.entries.len(), all.last, all.gap, all.more), (12, 20, false, false));
        assert!(all.entries.iter().all(|e| e.untrusted && e.kind == OutputKind::Speech && e.time_ms > 0));
        let page = view.page(16, 2, &speech);
        assert_eq!(page.entries.iter().map(|e| e.seq).collect::<Vec<_>>(), [17, 18]);
        assert!(page.more && !page.gap);
        assert!(!view.page(17, 2, &speech).more, "only a skip follows");
        assert!(view.page(2, 1, &speech).gap, "entries 3 and 4 are gone");
        assert!(!view.page(4, 1, &speech).gap);
        let skips = view.page(0, 100, &[OutputKind::Skip]);
        assert_eq!(
            skips.entries.iter().map(|e| (e.seq, e.text.as_str(), e.untrusted)).collect::<Vec<_>>(),
            [(5, "duplicate", false), (10, "duplicate", false), (15, "duplicate", false), (20, "duplicate", false)]
        );
        assert_eq!(view.last_speech().map(|e| e.seq), Some(19));
        view.0.lock().unwrap().finished(19, Fate::Superseded);
        assert_eq!(view.last_speech().and_then(|e| e.fate).as_deref(), Some("superseded"));
        assert!(view.page(20, 5, &speech).entries.is_empty());
    }
}
