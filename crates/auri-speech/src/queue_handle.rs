//! What the handle to the queue task does: hands it utterances and
//! commands, mirrors what is spoken, and never blocks the caller.

use super::*;

impl SpeechHandle {
    /// Queue an utterance. Returns false when the queue is saturated and the
    /// utterance was dropped (the caller records it; nothing blocks).
    pub fn speak(&self, mut u: Utterance) -> bool {
        // Mirrored as it was given (a part set apart is an item of its own): the other end pronounces
        // it as it does. Said at a symbol level of its own, it is mirrored as pronounced here, as
        // NVDA mirrors speech already processed: the other end's level is not the one asked for.
        let mirror = |u: &Utterance| {
            self.mirrored(|| {
                let parts = crate::languages::parts(&u.text, &u.languages, &u.breaks).into_iter().map(|p| (p.text, p.language)).collect();
                Mirrored::Speak { parts, interrupt: u.priority == Priority::Interrupt }
            })
        };
        let own_level = u.symbol_level.is_some() && self.pronouncer.is_some();
        if !own_level {
            mirror(&u);
        }
        if let Some(pronouncer) = &self.pronouncer {
            let p = pronouncer.read().unwrap_or_else(std::sync::PoisonError::into_inner);
            // What the dictionaries and the symbol level leave nothing of is not said, as in NVDA.
            (u.text, u.languages, u.breaks, u.marks, u.pitches) =
                crate::languages::pronounced(&u.text, &u.languages, &u.breaks, &u.marks, &u.pitches, |part, language| p.process_at(part, language, u.symbol_level));
        }
        if own_level {
            mirror(&u);
        }
        self.tx.try_send(Command::Speak(u)).is_ok()
    }

    /// What is spoken goes through `pronouncer` from now on.
    pub fn with_pronouncer(mut self, pronouncer: Pronouncing) -> Self {
        self.pronouncer = Some(pronouncer);
        self
    }

    /// The pronouncer what is spoken goes through.
    pub fn pronouncer(&self) -> Option<Pronouncing> {
        self.pronouncer.clone()
    }

    /// Whether something is being spoken, or waits to be (NVDA's `isSpeaking`).
    pub fn is_speaking(&self) -> bool {
        self.speaking.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Whether something is being spoken, or waits to be, as it changes
    /// (what NVDA's audio ducking follows).
    pub fn speaking_changes(&self) -> tokio::sync::watch::Receiver<bool> {
        self.speaking_changes.clone()
    }

    /// Stop current speech and drop everything queued, except must-finish utterances.
    pub fn cancel_all(&self) {
        self.mirrored(|| Mirrored::Stop);
        self.cancels.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let _ = self.tx.try_send(Command::CancelAll);
    }

    /// Hand everything spoken and stopped from now on to `to` as well; `None`: to nobody.
    pub fn mirror(&self, to: Option<std::sync::Arc<dyn Fn(Mirrored) + Send + Sync>>) {
        *self.mirror.write().unwrap_or_else(std::sync::PoisonError::into_inner) = to;
    }

    fn mirrored(&self, what: impl FnOnce() -> Mirrored) {
        let to = self.mirror.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        if let Some(to) = to {
            to(what());
        }
    }

    /// How many times everything was cancelled so far. Someone who queues a
    /// series of utterances compares this before each one, to notice a
    /// cancellation that happened while it was busy.
    pub fn cancel_epoch(&self) -> u64 {
        self.cancels.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Stop and drop these utterances, wherever they are in the queue. Others are untouched.
    pub fn cancel(&self, ids: Vec<u64>) {
        if !ids.is_empty() {
            let _ = self.tx.try_send(Command::Cancel(ids));
        }
    }

    /// Speak as `settings` say from the next utterance on. What is being
    /// spoken is not stopped, and the settings reach the backend only once
    /// it has ended. Returns false when the queue is saturated and the
    /// change was dropped.
    pub fn configure(&self, settings: SpeechSettings) -> bool {
        // The voice's dictionary. The language of the symbols is the owner's to set (NVDA's "Trust voice's language").
        if let Some(pronouncer) = &self.pronouncer {
            pronouncer.write().unwrap_or_else(std::sync::PoisonError::into_inner).set_voice(Some(voice_key(&settings)));
        }
        self.tx.try_send(Command::Configure(settings)).is_ok()
    }

    /// The voices of the synthesizer `module` (`None`: of the one the engine
    /// uses by default), in every variant it lists them in. Asked by the
    /// queue, between its utterances (see [`LIST_QUIET`]). None when the
    /// engine lists none, does not answer, or the queue is saturated.
    pub async fn voices(&self, module: Option<String>) -> Vec<VoiceInfo> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        if self.tx.try_send(Command::Voices(module, tx)).is_err() {
            return Vec::new();
        }
        rx.await.unwrap_or_default()
    }

    /// Let must-finish utterances complete (bounded), then close the backend.
    pub async fn shutdown(&self, grace: Duration) {
        let (tx, rx) = tokio::sync::oneshot::channel();
        if self.tx.send(Command::Shutdown(tx)).await.is_ok() {
            let _ = tokio::time::timeout(grace, rx).await;
        }
    }
}
