//! The Screen Curtain's guard: a process of its own, with a connection of
//! its own to the display, that puts the gamma ramps back once Auri's end
//! of its pipe closes, however Auri ended. A dead screen reader over a
//! black screen would leave its user no speech and anyone helping no picture.
//!
//! Auri writes it lines of JSON: `{"crtcs": ...}` (the ramps found, sent
//! again whenever a CRTC is added), `"release"` (the curtain was lifted:
//! end), `"lift"` (put the ramps back, then end). It answers `ready` once it
//! holds the ramps. A signal that would end it puts them back first.

use super::screen_curtain_ramps as ramps;
use std::io::{BufRead, Write};
use std::path::Path;
use std::sync::mpsc;

enum Said {
    Ramps(ramps::Saved),
    Release,
    Lift,
}

/// Body of `auri curtain-guard`.
pub fn guard(display: &str, record: &Path, token: &str) -> u8 {
    let Ok(mut screens) = ramps::connect(display) else { return 1 };
    let (tx, rx) = mpsc::channel::<Said>();
    // A signal meant to end it lifts the curtain first.
    let signalled = tx.clone();
    let _ = std::thread::Builder::new().name("auri-curtain-signals".into()).spawn(move || {
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
        runtime.block_on(async {
            use tokio::signal::unix::{signal, SignalKind};
            let (Ok(mut term), Ok(mut hang_up), Ok(mut interrupt)) =
                (signal(SignalKind::terminate()), signal(SignalKind::hangup()), signal(SignalKind::interrupt()))
            else {
                return;
            };
            tokio::select! {
                _ = term.recv() => {}
                _ = hang_up.recv() => {}
                _ = interrupt.recv() => {}
            }
            let _ = signalled.send(Said::Lift);
        });
    });
    // What Auri writes; its end lifts the curtain.
    let _ = std::thread::Builder::new().name("auri-curtain-pipe".into()).spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            let said = match serde_json::from_str::<serde_json::Value>(&line) {
                Ok(serde_json::Value::String(word)) if word == "release" => Said::Release,
                Ok(serde_json::Value::String(word)) if word == "lift" => Said::Lift,
                Ok(value) => match value.get("crtcs").map(ramps::from_json) {
                    Some(Ok(saved)) => Said::Ramps(saved),
                    _ => continue,
                },
                Err(_) => continue,
            };
            if tx.send(said).is_err() {
                return;
            }
        }
        let _ = tx.send(Said::Lift);
    });
    let mut saved = ramps::Saved::new();
    let mut ready = false;
    while let Ok(said) = rx.recv() {
        match said {
            Said::Ramps(new) => {
                saved = new;
                if !ready {
                    ready = true;
                    let mut out = std::io::stdout().lock();
                    let _ = out.write_all(b"ready\n").and_then(|()| out.flush());
                }
            }
            Said::Release => return 0,
            Said::Lift => break,
        }
    }
    if ramps::put_back(&mut *screens, &saved, true) {
        ramps::remove_record(record, token);
    }
    0
}
