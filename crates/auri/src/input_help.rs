//! The keys of input help (NVDA+1): while it is on, the whole keyboard is
//! held, one key after another, and each key comes to the state owner with
//! the command it is bound to where it was pressed, which it does not run.

use crate::configure::Configure;
use crate::keyboard::{CaptureOutcome, Keyboard};
use auri_core::UserInput;
use auri_input::Gesture;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// How long one wait for a key may be: input help that was turned off ends within it.
const WAIT: Duration = Duration::from_millis(500);

/// The switch the state owner is given for input help. True when it is on,
/// or off, as asked; false when the keyboard cannot be held.
pub(crate) fn switch(
    keyboard: Keyboard,
    configure: Arc<Configure>,
    input: mpsc::UnboundedSender<UserInput>,
) -> impl Fn(bool) -> bool + Send + Sync + 'static {
    let running = Arc::new(AtomicBool::new(false));
    move |on| {
        if !on {
            running.store(false, Ordering::SeqCst);
            return true;
        }
        if !keyboard.is_running() {
            return false;
        }
        if running.swap(true, Ordering::SeqCst) {
            return true;
        }
        let (keyboard, configure, input, running) = (keyboard.clone(), configure.clone(), input.clone(), running.clone());
        let started = std::thread::Builder::new().name("auri-input-help".into()).spawn(move || {
            // The display's keys say themselves in input help, where they come.
            let (_none, display) = std::sync::mpsc::channel();
            while running.load(Ordering::SeqCst) {
                let gesture = match keyboard.capture(WAIT, &display) {
                    CaptureOutcome::Gesture(gesture) => gesture,
                    CaptureOutcome::DisplayKey(_) => continue,
                    // Escape by itself, which ends asking for a shortcut, is a key like any other here.
                    CaptureOutcome::Cancelled => Gesture::parse("escape").expect("a key name"),
                    CaptureOutcome::TimedOut => continue,
                    CaptureOutcome::Unavailable => break,
                };
                let command = configure.command_for(&gesture, keyboard.layer_mask());
                // Auri+1 again: input help ends with it, before another key is held.
                if command.as_deref() == Some("help.input") {
                    running.store(false, Ordering::SeqCst);
                }
                let _ = input.send(UserInput::Help { gesture: gesture.to_string(), command, at: Instant::now() });
            }
            running.store(false, Ordering::SeqCst);
        });
        started.is_ok()
    }
}
