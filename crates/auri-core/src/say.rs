//! Speaking: everything the core says goes through here to the speech queue
//! and the output log, and what the synthesizer reports comes back here.

use super::*;

impl<P: Provider> Core<P> {
    /// Speak the result of a command: it interrupts, and a newer result replaces it.
    /// Command results are not what the repeat command repeats.
    pub(super) fn say_result(&mut self, text: &str, at: Option<Instant>) {
        self.braille_result(text);
        let keep = self.last_said.take();
        self.say(Presentation::message(text), None, at, Some(COMMAND_GROUP), Priority::Interrupt, false);
        self.last_said = keep;
    }

    /// [`Self::say_result`] for a presentation: what it marks of the page's
    /// languages is spoken in them. It reads where a cursor is, which the
    /// display shows already: it is no message there.
    pub(super) fn say_presented_result(&mut self, presentation: Presentation, at: Option<Instant>) {
        let keep = self.last_said.take();
        self.say(presentation, None, at, Some(COMMAND_GROUP), Priority::Interrupt, false);
        self.last_said = keep;
    }

    pub(super) async fn notice_unresponsive(&mut self, node: &NodeId) {
        let recently = self.unresponsive_noticed.get(&node.app).is_some_and(|t| t.elapsed() < self.cfg.unresponsive_notice_interval);
        if recently {
            self.skip("application still not responding", Some(node.clone()));
            return;
        }
        self.unresponsive_noticed.insert(node.app.clone(), Tick::now());
        let name = self.provider.application_name(node).await.filter(|n| !n.trim().is_empty());
        let text = self.msg(Message::NotResponding { application: name.as_deref() });
        self.say(Presentation::message(text), Some(node.clone()), None, Some(FOCUS_GROUP), Priority::Normal, false);
    }

    /// One of Auri's own messages, in its language.
    pub(crate) fn msg(&self, message: Message<'_>) -> String {
        auri_i18n::text(self.cfg.language, &message)
    }

    pub(super) fn say_message(&mut self, text: &str, priority: Priority, must_finish: bool) {
        self.braille_message(text);
        self.say(Presentation::message(text), None, None, None, priority, must_finish);
    }

    /// Returns the utterance's identifier, or `None` when nothing was said.
    /// Its cues that can be heard are played, and not said.
    pub(super) fn say(
        &mut self,
        mut p: Presentation,
        node: Option<NodeId>,
        arrival: Option<Instant>,
        group: Option<Group>,
        priority: Priority,
        must_finish: bool,
    ) -> Option<u64> {
        if self.play_cues(&mut p, node.as_ref(), arrival) && p.is_empty() {
            return None;
        }
        let spoken = auri_rules::render_spoken(&p, &self.lexicon);
        self.say_spoken(spoken, Vec::new(), node, arrival, group, priority, must_finish)
    }

    /// A line of a reading, as it is spoken, and its sounds: they are played
    /// as speech reaches it, not now.
    pub(super) fn line_spoken(&self, mut p: Presentation) -> (auri_rules::Spoken, Vec<Cue>) {
        let mut cues = Vec::new();
        if self.sounds.is_some() {
            p.fragments.retain(|f| match f {
                auri_rules::Fragment::Cue(cue) => {
                    cues.push(*cue);
                    false
                }
                _ => true,
            });
        }
        (auri_rules::render_spoken(&p, &self.lexicon), cues)
    }

    /// The sounds of a line that speech reached.
    pub(super) fn play_line_cues(&mut self, cues: Vec<Cue>, node: Option<&NodeId>) {
        if !cues.is_empty() {
            let mut p = Presentation { fragments: cues.into_iter().map(auri_rules::Fragment::Cue).collect() };
            self.play_cues(&mut p, node, None);
        }
    }

    /// Lines of a reading joined, handed to speech (see [`Self::say_spoken`]); not what the repeat command repeats.
    pub(super) fn say_lines<T>(
        &mut self,
        ready: without_pauses::Ready<T>,
        node: Option<NodeId>,
        arrival: Option<Instant>,
        group: Option<Group>,
        priority: Priority,
    ) -> Option<(u64, without_pauses::Ready<T>)> {
        let keep = self.last_said.take();
        let id = self.say_spoken(ready.spoken.clone(), ready.marks.clone(), node, arrival, group, priority, false);
        self.last_said = keep;
        id.map(|id| (id, ready))
    }

    /// [`Self::say`], of what is rendered already, with its index marks (byte offsets in its text).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn say_spoken(
        &mut self,
        spoken: auri_rules::Spoken,
        marks: Vec<auri_speech::Mark>,
        node: Option<NodeId>,
        arrival: Option<Instant>,
        group: Option<Group>,
        priority: Priority,
        must_finish: bool,
    ) -> Option<u64> {
        // The marks of how its words are spoken (a capital that is spelled) become what they
        // stand for; what points into the text points to the same words without them.
        let (spoken, taken) = spoken.unmarked();
        let marks: Vec<auri_speech::Mark> = marks.into_iter().map(|(at, mark)| (taken.at(at), mark)).collect();
        let auri_rules::Spoken { text, languages, breaks, pitches, beeps } = spoken;
        // Anything said takes the place of a description that waited; the one of this, if it is a letter moved onto, waits from here.
        let description = self.described.next();
        if text.trim().is_empty() {
            self.skip("nothing to present for the focused object", node);
            return None;
        }
        if self.login.away {
            self.skip("another session is in front", node);
            return None;
        }
        // The speech mode: off and on-demand say nothing (but for what
        // reports, on demand); beeps beep instead, as NVDA's do.
        if !self.speaks() {
            if self.beeps_instead() {
                let mut beep = Presentation { fragments: vec![auri_rules::Fragment::Cue(Cue::SpeechBeep)] };
                self.play_cues(&mut beep, node.as_ref(), arrival);
            }
            self.skip("not spoken in the speech mode in force", node);
            return None;
        }
        // After the name of the key pressed, what the key itself brings is
        // said after it, as NVDA queues it, and does not cut it off.
        let priority = match priority {
            Priority::Interrupt if self.key_named.said() => Priority::Normal,
            other => other,
        };
        // An add-on that is asked before anything is said has it said
        // otherwise, or not at all. What is read on and on is never left
        // out, or the reading would stop there; of other words than Auri's
        // own it is not known any more where they are in which language,
        // and the reading is told it got on when all of them were spoken.
        let (text, languages, breaks, marks, pitches, beeps) = match self.addons_filtered(&text) {
            Some(other) if other.trim().is_empty() && marks.is_empty() => {
                self.skip("left out by an add-on", node);
                return None;
            }
            Some(other) if !other.trim().is_empty() => {
                let end = other.len();
                let languages = match languages.as_slice() {
                    [(_, language)] => vec![(0..end, language.clone())],
                    _ => Vec::new(),
                };
                (other, languages, Vec::new(), marks.into_iter().map(|(_, mark)| (end, mark)).collect(), Vec::new(), Vec::new())
            }
            _ => (text, languages, breaks, marks, pitches, beeps),
        };
        // A beep for a capital is played as speech comes to it: now for one in what is said
        // first, at an index mark for one in what is said after (each character spelled is an
        // utterance of its own). What is read on and on has marks of its own, and spells nothing.
        let first_part = breaks.iter().copied().min().unwrap_or(usize::MAX);
        let (now, later): (Vec<usize>, Vec<usize>) = beeps.into_iter().partition(|at| *at < first_part);
        let marks = if marks.is_empty() { later.iter().enumerate().map(|(i, at)| (*at, spelling::BEEP_MARKS + i as u32)).collect() } else { marks };
        self.cut_in_without_keys(group);
        let id = self.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).say(text.clone(), node, arrival);
        self.last_said = Some(text.clone());
        self.announcements += 1;
        let symbol_level = self.symbol_level.take();
        let spoken = auri_rules::Spoken { text, languages, breaks, pitches, beeps: Vec::new() };
        self.said.heard(&spoken, symbol_level, self.cfg.said.kept);
        self.braille_spoken(&spoken.text);
        let auri_rules::Spoken { text, languages, breaks, pitches, .. } = spoken;
        if !self.speech.speak(Utterance { id, text, priority, group, must_finish, languages, breaks, symbol_level, marks, pitches }) {
            tracing::warn!("speech queue saturated; announcement dropped");
            self.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).finished(id, Fate::Failed);
            return None;
        }
        self.capital_beeps = (!later.is_empty()).then_some(id);
        self.described.after(id, description);
        if !now.is_empty() {
            self.capital_beep();
        }
        self.speech_in_flight.generated(id);
        self.addons_spoken();
        Some(id)
    }

    /// What a command asked for could not be read (it went away, or the
    /// application gave no sense). Nothing is said: Auri does not talk
    /// about what it cannot read.
    pub(super) fn unread(&mut self, node: Option<NodeId>) {
        self.skip("what was asked for could not be read", node);
    }

    pub(super) fn skip(&mut self, reason: &'static str, node: Option<NodeId>) {
        tracing::debug!(reason, ?node, "not presented");
        self.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).skip(reason, node);
    }

    /// NVDA's beep for a capital that is spelled.
    fn capital_beep(&mut self) {
        let mut beep = Presentation { fragments: vec![auri_rules::Fragment::Cue(spelling::CAPITAL_BEEP)] };
        self.play_cues(&mut beep, None, None);
    }

    pub(super) fn on_speech_event(&mut self, ev: SpeechEvent) {
        // Speech came to a capital of what is spelled: its beep.
        if matches!(ev, SpeechEvent::Mark { id, mark, .. } if self.capital_beeps == Some(id) && mark >= spelling::BEEP_MARKS) {
            self.capital_beep();
        }
        if let SpeechEvent::Finished { id, fate, .. } = ev {
            self.described.finished(id, fate == Fate::Spoken);
        }
        self.speech_in_flight.event(&ev);
        self.marks_on(&ev);
        let mut log = self.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match ev {
            SpeechEvent::Sent { id, at } => log.sent(id, at),
            SpeechEvent::Began { .. } | SpeechEvent::Mark { .. } => {}
            SpeechEvent::Finished { id, fate, .. } => log.finished(id, fate),
        }
    }
}
