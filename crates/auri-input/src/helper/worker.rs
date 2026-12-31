//! The two threads of the backend. One reads what the helper says and hands
//! it on. The other is the key thread: it answers every key in turn, and
//! keeps time for what happens by the clock: the heartbeat, a key that is
//! held down and repeats, a key typed for the application that is let go of
//! a moment later. Everything that is decided or reported is decided and
//! reported there, in the order it happened.

use super::shared::{Shared, Timed};
use crate::InputEvent;
use auri_inputd_proto::{ClientMessage, Emitted, Frames, HelperMessage, KeyValue, Released};
use std::io::{ErrorKind, Read};
use std::os::unix::net::UnixStream;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What is allowed for on top of the helper's own bound before its silence
/// counts as the end: a helper that is slow is not one that is gone.
const SILENCE_SLACK: Duration = Duration::from_secs(1);

/// What the key thread is woken by.
pub(super) enum Incoming {
    /// The helper said this.
    Said(HelperMessage),
    /// The connection ended, and why.
    Ended(String),
    /// A key event to have typed for the application, and when.
    Later(Timed),
    /// Something that goes by the clock changed, or the backend stops: look again.
    Wake,
    /// A command of a key Auri pressed for itself (braille input) runs.
    Run(String),
    /// A character Auri typed for itself goes to a group that takes characters.
    Typed(char),
    /// A key another computer sent (Remote Access): down or up.
    Remote(u16, bool),
}

/// The thread that reads: every message of the helper, handed to the key
/// thread in the order it came, until the connection ends. `frames` holds
/// what was read already.
pub(super) fn read(mut stream: UnixStream, mut frames: Frames, to: Sender<Incoming>) {
    let mut buffer = [0u8; 1024];
    let why = 'connection: loop {
        while let Some(frame) = frames.next_frame() {
            let Ok(message) = frame.and_then(|f| HelperMessage::decode(&f)) else {
                break 'connection "the key helper sent what is no message of its protocol".to_string();
            };
            if to.send(Incoming::Said(message)).is_err() {
                return; // nobody answers any more
            }
        }
        match stream.read(&mut buffer) {
            Ok(0) => break "the connection to the key helper ended".to_string(),
            Ok(n) => frames.push(&buffer[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => break format!("the connection to the key helper failed: {e}"),
        }
    };
    let _ = to.send(Incoming::Ended(why));
}

/// The key thread. Every `every` it says that Auri is alive; a helper that
/// has said nothing for `silence` and more is taken for gone.
pub(super) fn run(shared: Arc<Shared>, inbox: Receiver<Incoming>, every: Duration, silence: Duration, sink: impl Fn(InputEvent)) {
    let mut count = 0u32;
    // The keys to have typed later, by their time.
    let mut waiting: Vec<Timed> = Vec::new();
    let mut next_beat = Instant::now() + every;
    let mut heard = Instant::now();
    let why = loop {
        // Asleep until the helper says something, or the clock does.
        let repeat = shared.machine().repeat_due();
        let wake = [waiting.first().map(|first| first.0), repeat].into_iter().flatten().fold(next_beat, Instant::min);
        match inbox.recv_timeout(wake.saturating_duration_since(Instant::now())) {
            Ok(Incoming::Said(message)) => {
                heard = Instant::now();
                if let Some(why) = answer(&shared, message, &sink) {
                    break why;
                }
            }
            Ok(Incoming::Ended(why)) => break why,
            Ok(Incoming::Later(timed)) => {
                waiting.push(timed);
                // By their time, and those of one time in the order they came.
                waiting.sort_by_key(|timed| timed.0);
            }
            Ok(Incoming::Run(id)) => sink(InputEvent::Command { id, repeat: 1, at: Instant::now() }),
            Ok(Incoming::Typed(character)) => sink(InputEvent::Typed { character, at: Instant::now() }),
            Ok(Incoming::Remote(code, pressed)) => {
                let decision = shared.machine().remote_typed(code, pressed, Instant::now());
                shared.link.emit(&decision.emit);
                decision.events.into_iter().for_each(&sink);
            }
            Ok(Incoming::Wake) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break "the connection to the key helper ended".to_string(),
        }
        if shared.stop.load(Ordering::SeqCst) {
            break String::new();
        }
        let now = Instant::now();
        let due = waiting.iter().take_while(|timed| timed.0 <= now).count();
        if due != 0 {
            let events: Vec<(u16, bool)> = waiting.drain(..due).map(|(_, code, pressed)| (code, pressed)).collect();
            shared.link.emit(&events);
        }
        // The key that is held down does again what it did.
        let repeated = shared.machine().repeat_now(now);
        repeated.into_iter().for_each(&sink);
        if now < next_beat {
            continue;
        }
        count = count.wrapping_add(1);
        if !shared.link.send(&ClientMessage::Heartbeat { count }) {
            break "the connection to the key helper failed".to_string();
        }
        if now.saturating_duration_since(next_beat) > every * 2 {
            // This thread was kept from running: so was, perhaps, the
            // helper, and its silence is counted afresh from now.
            heard = now;
        } else if now.saturating_duration_since(heard) > silence + every * 2 + SILENCE_SLACK {
            break "the key helper stopped answering".to_string();
        }
        next_beat = now + every;
    };
    // The keys are gone with the connection: every one is up, for Auri too.
    shared.gone.store(true, Ordering::SeqCst);
    shared.hand.gone();
    let ended = shared.machine().all_up(Instant::now());
    if shared.stop.load(Ordering::SeqCst) {
        // Whoever stops the backend ends the connection, once the helper has been asked to let go.
        return;
    }
    ended.into_iter().for_each(&sink);
    sink(InputEvent::Lost(why));
    // The helper lets go when its client is gone, and the thread that reads ends.
    shared.link.close();
}

/// Answer one message of the helper. `Some` is the end of the connection,
/// and why.
fn answer(shared: &Shared, message: HelperMessage, sink: &impl Fn(InputEvent)) -> Option<String> {
    let now = Instant::now();
    match message {
        HelperMessage::Key { seq, code, value, asks, .. } => {
            // Decided under the lock, said without it: the verdict first,
            // then what the rest of Auri is told, which may take its time.
            let decision = shared.machine().key(seq, code, value, asks, now);
            shared.link.emit(&decision.emit);
            if value == KeyValue::Press && asks {
                shared.link.send(&ClientMessage::Verdict { seq, keep: decision.keep });
            }
            decision.events.into_iter().for_each(sink);
        }
        HelperMessage::Locks { num, caps, scroll } => {
            let said = shared.machine().set_locks(num, caps, scroll, now);
            said.into_iter().for_each(sink);
        }
        HelperMessage::Device { id, state, name } => shared.device(id, state, name),
        HelperMessage::Expired { seq } => {
            // By its number only: which key it was is never written down.
            tracing::debug!(seq, "the key helper passed a key on before Auri answered");
            shared.machine().expired(seq);
        }
        HelperMessage::Released { reason } => {
            tracing::debug!(?reason, "the key helper let go of the keyboards");
            // Every key is up, for the helper and so for Auri.
            let ended = shared.machine().all_up(now);
            ended.into_iter().for_each(sink);
            match reason {
                // The user asked for the keyboard back: it is taken again
                // only when the user asks for that.
                Released::Emergency => {
                    shared.paused.store(true, Ordering::SeqCst);
                    sink(InputEvent::Panic);
                }
                Released::Stopped => shared.paused.store(true, Ordering::SeqCst),
                // The helper captures again by itself when the session is back.
                Released::Background | Released::Sleep => {}
                Released::VirtualKeyboard => return Some("the key helper let go of the keyboards: its virtual keyboard failed".to_string()),
                Released::Failed => return Some("the key helper let go of the keyboards: something failed in it".to_string()),
            }
        }
        HelperMessage::Emitted { tag, outcome } => {
            if outcome != Emitted::Out {
                tracing::debug!(tag, ?outcome, "a key was not typed for the application");
            }
        }
        HelperMessage::Pointed { tag, outcome } => shared.hand.answered(tag, outcome),
        HelperMessage::Goodbye { reason, text } => {
            return Some(format!("the key helper ended the connection: {}", super::link::goodbye(reason, &text)))
        }
        // The answer to a heartbeat says that the helper is there, which
        // every message does; a second welcome says nothing new.
        HelperMessage::Heartbeat { .. } | HelperMessage::Welcome { .. } => {}
    }
    None
}
