//! NVDA's speech viewer: a window of Auri's interface that shows what Auri
//! says, as it says it. Its command turns it on and off, as NVDA's does, and
//! says so; its window waits on [`auri_control::SpeechViewer`] for what is
//! said, and closes when it is turned off.

use super::*;

impl<P: Provider> Core<P> {
    pub(super) fn toggle_speech_viewer(&mut self, at: Instant) {
        if self.speech_viewer.hide() {
            self.say_result(&self.msg(Message::SpeechViewerDisabled), Some(at));
            return;
        }
        // On before the window asks; it shows what is said from now on: its
        // first line says that it is on, as NVDA's does.
        let from = self.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).last_seq();
        self.speech_viewer.show(from);
        let message = match &self.interface {
            Some(open) if open("speech-viewer") => Message::SpeechViewerEnabled,
            Some(_) => Message::InterfaceNotStarted,
            None => Message::MenuNotAvailable,
        };
        if message != Message::SpeechViewerEnabled {
            self.speech_viewer.hide();
        }
        self.say_result(&self.msg(message), Some(at));
    }
}
