//! The pointer: moved, clicked and scrolled with by the helper, for which
//! it has a pointing device of its own beside its keyboard.
//!
//! One thing is done at a time, in the order asked for, and whoever asks
//! waits for the helper's answer, for a bounded time: a click where a move
//! has not led would press whatever lies under the pointer.

use super::shared::Shared;
use auri_inputd_proto::{Button, ClientMessage, Direction, Point, Pointed, BUTTON_GAP};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long the helper has to answer.
const ANSWERED_WITHIN: Duration = Duration::from_millis(300);
/// How long after a move that failed nothing is pressed: what is asked for
/// in that time was meant for the place the pointer did not come to.
const MEANT_FOR: Duration = Duration::from_secs(1);

/// Something to do with the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerAct {
    /// Put it at a place of the whole desktop: 0 is the left and the upper
    /// edge, 65535 the right and the lower.
    MoveTo { x: u16, y: u16 },
    /// Press a button and keep it down. When it fails, the button is up.
    Press(Button),
    /// Let go of it, if it is down.
    Release(Button),
    /// Press a button and let go of it.
    Click(Button),
    /// Turn the wheel by one notch.
    Wheel(Direction),
}

/// Why something was not done with the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PointerRefused {
    /// The helper does not hold the keyboards for Auri now: the session is
    /// not in front, or the user took the keyboards back.
    #[error("the key helper does not serve Auri now")]
    NotServed,
    /// The desktop has not taken up the pointing device yet.
    #[error("the pointing device was only just made")]
    NotReady,
    /// The pointing device could not be made or written to.
    #[error("the key helper has no pointing device")]
    Unavailable,
    /// Too much was asked for in a short time.
    #[error("too much was asked of the pointer at once")]
    TooMany,
    /// The button is down already.
    #[error("the button is down already")]
    NoChange,
    /// The helper did not answer in time: it may have been done or not.
    #[error("the key helper did not answer in time")]
    NoAnswer,
    /// The pointer was to be moved just before, and was not.
    #[error("the pointer is not where it was to be moved")]
    NotMoved,
}

/// What became of the pointer so far, for whoever does the next thing with it.
#[derive(Default)]
pub(super) struct Hand {
    /// Held by whoever is doing something, until it is done.
    doing: Mutex<Done>,
    /// Who waits for the answer to what was asked last, by its number.
    waiting: Mutex<Option<(u32, Sender<Pointed>)>>,
}

#[derive(Default)]
struct Done {
    /// When a button was pressed or let go of last.
    button: Option<Instant>,
    /// When the pointer was to be moved and was not.
    not_moved: Option<Instant>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Hand {
    /// The helper answered. One nobody waits for any more is let pass.
    pub(super) fn answered(&self, tag: u32, outcome: Pointed) {
        if let Some((_, waiting)) = locked(&self.waiting).take_if(|(asked, _)| *asked == tag) {
            let _ = waiting.send(outcome);
        }
    }

    /// The connection is gone: nothing is answered any more.
    pub(super) fn gone(&self) {
        *locked(&self.waiting) = None;
    }
}

/// Moves and clicks the pointer, from any thread but the one the backend
/// reports from.
#[derive(Clone)]
pub struct Pointer(Arc<Shared>);

impl Pointer {
    pub(super) fn new(shared: Arc<Shared>) -> Pointer {
        Pointer(shared)
    }

    /// Do this, after everything asked for before it. It waits for the
    /// helper about 300 milliseconds at most, for each of what a click
    /// consists of. Right after a move that failed nothing is pressed and
    /// no wheel turned: it would happen in the wrong place.
    pub fn act(&self, act: PointerAct) -> Result<(), PointerRefused> {
        let mut done = locked(&self.0.hand.doing);
        let misplaced = done.not_moved.is_some_and(|at| at.elapsed() < MEANT_FOR);
        match act {
            PointerAct::MoveTo { x, y } => {
                let moved = self.ask(Point::MoveTo { x, y });
                done.not_moved = moved.is_err().then(Instant::now);
                moved
            }
            // Letting go is never in the wrong place.
            PointerAct::Release(button) => self.let_go(&mut done, button),
            _ if misplaced => Err(PointerRefused::NotMoved),
            PointerAct::Press(button) | PointerAct::Click(button) => {
                let pressed = self.button(&mut done, button, true);
                // Nobody knows whether it went down when no answer came: it
                // must not stay down, as whoever asked takes it for up.
                match pressed {
                    Err(PointerRefused::NoAnswer) => {
                        let _ = self.let_go(&mut done, button);
                        pressed
                    }
                    Ok(()) if act == PointerAct::Click(button) => self.let_go(&mut done, button),
                    _ => pressed,
                }
            }
            PointerAct::Wheel(direction) => self.ask(Point::Wheel { direction }),
        }
    }

    /// Have a button up. One that is up already is as it was to be: the
    /// helper lets go of every button by itself when it lets go of the keyboards.
    fn let_go(&self, done: &mut Done, button: Button) -> Result<(), PointerRefused> {
        match self.button(done, button, false) {
            Err(PointerRefused::NoChange) => Ok(()),
            outcome => outcome,
        }
    }

    fn button(&self, done: &mut Done, button: Button, pressed: bool) -> Result<(), PointerRefused> {
        if let Some(changed) = done.button {
            std::thread::sleep((changed + BUTTON_GAP).saturating_duration_since(Instant::now()));
        }
        let outcome = self.ask(Point::Button { button, pressed });
        done.button = Some(Instant::now());
        outcome
    }

    /// Ask the helper, and wait for its answer.
    fn ask(&self, act: Point) -> Result<(), PointerRefused> {
        if !self.0.captures() {
            return Err(PointerRefused::NotServed);
        }
        let (tell, answer) = channel();
        let tag = self.0.link.tag();
        *locked(&self.0.hand.waiting) = Some((tag, tell));
        if !self.0.link.send(&ClientMessage::Point { tag, act }) {
            return Err(PointerRefused::NotServed);
        }
        match answer.recv_timeout(ANSWERED_WITHIN) {
            Ok(Pointed::Done) => Ok(()),
            Ok(Pointed::NotCapturing) => Err(PointerRefused::NotServed),
            Ok(Pointed::NotReady) => Err(PointerRefused::NotReady),
            Ok(Pointed::Unavailable) => Err(PointerRefused::Unavailable),
            Ok(Pointed::TooMany) => Err(PointerRefused::TooMany),
            Ok(Pointed::Refused) => Err(PointerRefused::NoChange),
            Err(RecvTimeoutError::Timeout) => Err(PointerRefused::NoAnswer),
            Err(RecvTimeoutError::Disconnected) => Err(PointerRefused::NotServed),
        }
    }
}
