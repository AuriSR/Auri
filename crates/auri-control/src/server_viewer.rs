//! The requests of NVDA's speech viewer: what was said, waited for, and the
//! viewer turned on and off from Auri's interface.

use super::page::fit;
use super::{params, result, Shared, MAX_OUTPUT_WAIT};
use auri_protocol::{method, ErrorKind, OutputKind, RpcError, SpeechViewerGet, SpeechViewerPage, SpeechViewerSet};
use serde_json::Value;
use std::time::Duration;
use tokio::time::Instant;

/// Utterances in one answer at most; more come with the next.
const PAGE: usize = 200;

impl Shared {
    pub(super) async fn speech_viewer(&self, name: &str, given: &Value) -> Result<Value, RpcError> {
        let viewer = &self.cfg.speech_viewer;
        match name {
            method::SPEECH_VIEWER_GET => {
                let get: SpeechViewerGet = params(given)?;
                let deadline = Instant::now() + Duration::from_millis(get.wait_ms).min(MAX_OUTPUT_WAIT);
                let (mut news, mut state) = (self.output.watch(), viewer.watch());
                loop {
                    // Seen before reading, so that nothing that comes in between is missed.
                    news.borrow_and_update();
                    let now = *state.borrow_and_update();
                    // A window of an earlier time the viewer was on starts again from when it was turned
                    // on; what was said before a lock screen came is never shown again.
                    // Asked with a place and no time it was on (the menu, asking only whether it is on): from there.
                    let same = get.generation == Some(now.generation);
                    let since = match (same, get.generation, get.since) {
                        (true, _, since) => since.unwrap_or(now.from),
                        (false, None, Some(since)) => since,
                        _ => now.from,
                    }
                    .max(now.cleared);
                    let page = fit(self.output.page(since, PAGE, &[OutputKind::Speech]));
                    // Past what is left for the next answer, or past everything there is.
                    let last = match page.entries.last() {
                        Some(entry) if page.more => entry.seq,
                        _ => page.last.max(since),
                    };
                    let said = page.entries.into_iter().map(|e| e.text).collect();
                    let answer = SpeechViewerPage { shown: now.shown, locked: now.locked, generation: now.generation, said, last };
                    if !answer.shown || !same || answer.locked != get.locked || !answer.said.is_empty() || page.gap {
                        return result(answer);
                    }
                    tokio::select! {
                        changed = news.changed() => if changed.is_err() { return result(answer) },
                        changed = state.changed() => if changed.is_err() { return result(answer) },
                        _ = tokio::time::sleep_until(deadline) => return result(answer),
                    }
                }
            }
            method::SPEECH_VIEWER_SET => {
                let set: SpeechViewerSet = params(given)?;
                if set.shown {
                    let newest = *self.output.watch().borrow();
                    viewer.show(newest);
                } else {
                    viewer.hide();
                }
                Ok(Value::Null)
            }
            _ => Err(ErrorKind::MethodNotFound.error(format!("no method {name:?}"))),
        }
    }
}
