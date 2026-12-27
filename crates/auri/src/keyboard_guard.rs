//! What keeps the user's keyboard safe when Auri goes wrong: a process
//! that puts the keyboard description back when Auri dies with it changed
//! (Caps Lock as the Auri key, in an X11 session), and a thread that gives
//! the keyboard back when the state owner stops answering.

use super::Keyboard;
use auri_core::{Heartbeat, UserInput};
use auri_input::capslock::{self, Restored, Who};
use std::os::unix::process::CommandExt;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

/// The state owner may be silent at least this long before the keyboard is taken away from it.
const STUCK_AFTER: Duration = Duration::from_secs(10);
/// ... and at least this many call deadlines: one handler makes several calls in a row.
const STUCK_AFTER_CALLS: u32 = 12;

/// Start a small process that restores the keyboard description if this Auri
/// disappears without doing so itself (for example when it is killed).
pub(super) fn spawn_keymap_guardian(display: &str) -> Option<ChildStdin> {
    let exe = std::env::current_exe().ok()?;
    let child = Command::new(exe)
        .arg("keymap-guardian")
        .arg(display)
        .arg(std::process::id().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // Its own group: a signal sent to Auri's group must not take it along.
        .process_group(0)
        .spawn();
    match child {
        Ok(mut c) => c.stdin.take(),
        Err(e) => {
            tracing::warn!(error = %e, "could not start the keymap guardian");
            None
        }
    }
}

/// Body of `auri keymap-guardian`: wait until the Auri that started it is
/// gone, then restore the keyboard if that Auri left it modified.
pub fn keymap_guardian(display: &str, owner: u32) -> u8 {
    // Signals meant to stop Auri (a service manager signals the whole group)
    // must not stop the guardian before it has done its one job.
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().ok();
    let _ignored = runtime.as_ref().map(|rt| {
        let _in_runtime = rt.enter();
        use tokio::signal::unix::{signal, SignalKind};
        [SignalKind::terminate(), SignalKind::hangup(), SignalKind::interrupt()].map(|k| signal(k).ok())
    });
    // Returns when every holder of the pipe's write end has exited.
    let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
    match capslock::restore(display, Who::Owner(owner)) {
        Ok(_) => 0,
        Err(_) => 1,
    }
}

/// Body of `auri recover`.
pub fn recover() -> u8 {
    let Some(display) = std::env::var("DISPLAY").ok().filter(|d| !d.is_empty()) else {
        eprintln!("auri: no X11 display; nothing to recover.");
        return 0;
    };
    match capslock::restore(&display, Who::IfOwnerGone) {
        Ok(Restored::Done) => {
            println!("Keyboard description restored.");
            0
        }
        Ok(Restored::Nothing) => {
            println!("Nothing to restore.");
            0
        }
        Ok(Restored::InUse) => {
            eprintln!("auri: a running Auri is using Caps Lock as its key. Stop it first; it restores the keyboard itself.");
            1
        }
        Err(e) => {
            eprintln!("auri: {e}");
            1
        }
    }
}

/// Watches the state owner. If it stops proving it is alive, the keyboard is
/// given back to the user. Auri keeps running: if the state owner recovers it
/// goes on announcing focus, and says that its commands are off.
pub struct Guardian {
    stop: Arc<AtomicBool>,
}

impl Guardian {
    pub fn spawn(heartbeat: Arc<Heartbeat>, keyboard: Keyboard, call_timeout: Duration, tell: mpsc::UnboundedSender<UserInput>) -> Guardian {
        heartbeat.beat();
        let limit = STUCK_AFTER.max(call_timeout * STUCK_AFTER_CALLS);
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let spawned = std::thread::Builder::new().name("auri-guardian".into()).spawn(move || {
            if watch(&heartbeat, limit, Duration::from_millis(250), &flag) {
                keyboard.release();
                tracing::error!("Auri stopped responding; the keyboard was released");
                let _ = tell.send(UserInput::KeyboardReleased);
            }
        });
        if let Err(e) = spawned {
            tracing::error!(error = %e, "could not start the guardian thread");
        }
        Guardian { stop }
    }

    pub fn stop(self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// Returns true when the heartbeat stayed stale over two polls in a row (one
/// stale reading can be this very thread waking first after the whole process
/// was suspended), false when told to stop.
fn watch(heartbeat: &Heartbeat, limit: Duration, poll: Duration, stop: &AtomicBool) -> bool {
    let mut stale = 0;
    loop {
        if stop.load(Ordering::SeqCst) {
            return false;
        }
        stale = if heartbeat.age() > limit { stale + 1 } else { 0 };
        if stale >= 2 {
            return true;
        }
        std::thread::sleep(poll);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guardian_fires_only_when_the_heartbeat_stops() {
        let hb = Arc::new(Heartbeat::default());
        let stop = Arc::new(AtomicBool::new(false));
        // Beating: no alarm until stopped.
        let (h, s) = (hb.clone(), stop.clone());
        let beater = std::thread::spawn(move || {
            for _ in 0..20 {
                h.beat();
                std::thread::sleep(Duration::from_millis(10));
            }
            s.store(true, Ordering::SeqCst);
        });
        assert!(!watch(&hb, Duration::from_millis(100), Duration::from_millis(5), &stop));
        beater.join().unwrap();
        // Silent: alarm.
        let stop = AtomicBool::new(false);
        hb.beat();
        assert!(watch(&hb, Duration::from_millis(60), Duration::from_millis(5), &stop));
    }
}
