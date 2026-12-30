//! What the control server asks of the state owner: status, running a
//! command, a barrier, and waiting until Auri is settled.
//!
//! All of it is answered between two pieces of the state owner's ordinary
//! work, never in the middle of one, so an answer always describes a state
//! the screen reader was really in.

use super::*;
use auri_control::{CoreRequest, CoreStatus, RunOutcome};
use auri_protocol::{SeqRange, Settled, SpeechSettled, Unmet};
use tokio::sync::oneshot;

/// Clients that may wait for a barrier or for Auri to settle at once.
const MAX_WAITING: usize = 64;
/// Utterances whose fate is still awaited that are remembered.
const MAX_TRACKED_SPEECH: usize = 512;

/// The last thing that happened, for explaining why Auri is not settled.
#[derive(Clone, Debug)]
pub(super) enum Activity {
    Start,
    Input,
    /// An event, from this object's application when it names one.
    Events(Option<NodeId>),
    Speech,
    Command,
}

/// A client waiting for Auri to be settled.
pub(super) struct Waiter {
    deadline: Tick,
    quiet: Duration,
    speech: SpeechSettled,
    reply: oneshot::Sender<Settled>,
}

/// Speech that has been generated and whose fate is not known yet.
#[derive(Default)]
pub(super) struct SpeechInFlight {
    /// Not yet handed to the speech server.
    unsent: std::collections::BTreeSet<u64>,
    /// Not yet finished (spoken, cancelled or replaced).
    unfinished: std::collections::BTreeSet<u64>,
}

impl SpeechInFlight {
    pub fn generated(&mut self, id: u64) {
        for set in [&mut self.unsent, &mut self.unfinished] {
            set.insert(id);
            // An utterance whose end was never reported must not count forever.
            while set.len() > MAX_TRACKED_SPEECH {
                set.pop_first();
            }
        }
    }

    /// Everything that is being said, or waits to be.
    pub fn unfinished(&self) -> Vec<u64> {
        self.unfinished.iter().copied().collect()
    }

    pub fn event(&mut self, ev: &SpeechEvent) {
        match *ev {
            SpeechEvent::Sent { id, .. } | SpeechEvent::Began { id, .. } => {
                self.unsent.remove(&id);
            }
            SpeechEvent::Finished { id, .. } => {
                self.unsent.remove(&id);
                self.unfinished.remove(&id);
            }
            SpeechEvent::Mark { .. } => {}
        }
    }
}

fn unmet(condition: &str, message: impl Into<String>) -> Unmet {
    Unmet { condition: condition.into(), message: message.into() }
}

/// The object an event is about.
pub(super) fn event_node(kind: &EventKind) -> Option<NodeId> {
    match kind {
        EventKind::FocusGained(n)
        | EventKind::FocusLost(n)
        | EventKind::WindowActivated(n)
        | EventKind::WindowDeactivated(n)
        | EventKind::SelectionChanged(n)
        | EventKind::TextElsewhere(n)
        | EventKind::Changed(n)
        | EventKind::SelectedChildrenChanged(n)
        | EventKind::ActiveDescendantChanged { node: n, .. }
        | EventKind::Announcement { node: n, .. }
        | EventKind::Appeared(n)
        | EventKind::Notified(n)
        | EventKind::StopSpeech(n)
        | EventKind::ProgressChanged(n)
        | EventKind::DocumentLoaded(n)
        | EventKind::Defunct(n)
        | EventKind::Toggled { node: n, .. }
        | EventKind::CaretMoved { node: n, .. }
        | EventKind::PageCaretMoved { node: n, .. }
        | EventKind::TextInserted { node: n, .. }
        | EventKind::TextDeleted { node: n, .. } => Some(n.clone()),
        EventKind::ApplicationGone(_) | EventKind::Disconnected | EventKind::Reconnected => None,
    }
}

impl<P: Provider> Core<P> {
    fn last_seq(&self) -> u64 {
        self.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).last_seq()
    }

    /// Answer one request. Returns false when it made Auri stop.
    pub(super) async fn on_control(&mut self, request: CoreRequest) -> bool {
        match request {
            CoreRequest::Status(reply) => {
                let active_application = match self.tracker.focus.clone() {
                    Some(focus) => self.provider.application_name(&focus).await.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()),
                    None => None,
                };
                let _ = reply.send(CoreStatus {
                    uptime: self.started.elapsed(),
                    keyboard: self.keyboard,
                    active_application,
                    events_received: self.queue.received(),
                    announcements: self.announcements,
                    commands_run: self.commands_run,
                    last_output: self.last_seq(),
                });
            }
            CoreRequest::Run { id, repeat, reply } => {
                // A command of an add-on is asked of whoever runs the add-ons.
                if crate::lookup_command(&id).is_none() && auri_control::addon_command_parts(&id).is_none() {
                    let _ = reply.send(RunOutcome::Unknown);
                    return true;
                }
                if let Some((outcome, go_on)) = self.ended_by_a_program(&id) {
                    let _ = reply.send(outcome);
                    return go_on;
                }
                let before = self.last_seq();
                // As when its key is pressed: older keys explain nothing after it.
                self.last_key = None;
                let go_on = self.run_command(&id, repeat, Instant::now()).await;
                let after = self.last_seq();
                self.last_activity = (Tick::now(), Activity::Command);
                let _ = reply.send(RunOutcome::Done((after > before).then_some(SeqRange { first: before + 1, last: after })));
                return go_on;
            }
            CoreRequest::Configure { settings, reply } => {
                let curtain = self.cfg.screen_curtain.enabled;
                self.configure(*settings);
                let _ = reply.send(());
                self.curtain_configured(curtain).await;
            }
            CoreRequest::Voices(voices) => self.ring.set_voices(voices),
            CoreRequest::SayProfile(news) => self.say_profile(news, None),
            CoreRequest::DialogPending => {
                self.exit_asked = None;
                self.say_result(&self.msg(Message::DialogRequiresResponse), None);
            }
            CoreRequest::WindowBehind => self.say_result(&self.msg(Message::WindowBehind), None),
            CoreRequest::ExitShown => self.exit_asked = None,
            CoreRequest::SynthesizerFailed(which) => {
                let name = auri_i18n::choice_label(self.cfg.language, "speech.synthesizer", &which);
                self.say_result(&self.msg(Message::SynthesizerNotLoaded { name: &name }), None);
            }
            CoreRequest::NotRestarted => self.not_restarted(),
            CoreRequest::CurtainAnswer(yes) => self.curtain_answered(yes).await,
            CoreRequest::Barrier(reply) => {
                if self.barriers.len() < MAX_WAITING {
                    // Everything the platform has handed over up to now.
                    self.barriers.push((self.queue.received(), reply));
                }
            }
            request @ (CoreRequest::ElementsList { .. }
            | CoreRequest::ElementsAct { .. }
            | CoreRequest::FindDescribe(_)
            | CoreRequest::FindRun { .. }) => {
                self.on_window_request(request).await;
                self.last_activity = (Tick::now(), Activity::Command);
            }
            request @ (CoreRequest::MessageDescribe(_) | CoreRequest::MessageCopy { .. }) => {
                self.on_message_request(request);
                self.last_activity = (Tick::now(), Activity::Command);
            }
            request @ (CoreRequest::NotificationsDescribe(_) | CoreRequest::NotificationsClear(_)) => {
                self.on_notifications_request(request);
                self.last_activity = (Tick::now(), Activity::Command);
            }
            CoreRequest::Settled { timeout, quiet, speech, reply } => {
                if self.waiters.len() >= MAX_WAITING {
                    let _ = reply.send(Settled { settled: false, seq: self.last_seq(), unmet: Some(unmet("busy", "too many clients are waiting")) });
                } else {
                    self.waiters.push(Waiter { deadline: Tick::now() + timeout, quiet, speech, reply });
                }
            }
        }
        true
    }

    /// Answer the barriers the state owner has reached.
    pub(super) fn answer_barriers(&mut self) {
        if self.barriers.is_empty() {
            return;
        }
        let seq = self.last_seq();
        let mut i = 0;
        while i < self.barriers.len() {
            if !self.queue.waiting_up_to(self.barriers[i].0) || self.barriers[i].1.is_closed() {
                let _ = self.barriers.swap_remove(i).1.send(seq);
            } else {
                i += 1;
            }
        }
    }

    /// What keeps Auri from being settled right now, quiet period aside.
    fn unsettled(&self, speech: SpeechSettled) -> Option<Unmet> {
        if self.input.as_ref().is_some_and(|i| !i.is_empty()) {
            return Some(unmet("input", "keys or commands are waiting to be handled"));
        }
        if !self.queue.is_empty() {
            return Some(unmet("events", "events from applications are waiting to be handled"));
        }
        if self.terminal_look_due() {
            return Some(unmet("terminal", "a terminal is about to be looked at for what it wrote"));
        }
        if self.pending_window.is_some() || self.pending_alert.is_some() {
            return Some(unmet("window", "a change of window is being worked out"));
        }
        if self.page_deadline().is_some() {
            return Some(unmet(
                "page",
                "a page still loading is about to say so, a page that has loaded to be read, or the reading to follow the browser's caret",
            ));
        }
        if self.say_all.is_some() {
            return Some(unmet("reading", "continuous reading is in progress"));
        }
        if !self.speech_in_flight.unsent.is_empty() {
            return Some(unmet("speech-unsent", "speech has not reached the speech server yet"));
        }
        if speech == SpeechSettled::Finished && !self.speech_in_flight.unfinished.is_empty() {
            return Some(unmet("speaking", "Auri is still speaking"));
        }
        None
    }

    /// The earliest moment at which a waiting client could get its answer.
    pub(super) fn settle_deadline(&self) -> Option<Tick> {
        self.waiters
            .iter()
            .map(|w| if self.unsettled(w.speech).is_none() { w.deadline.min(self.last_activity.0 + w.quiet) } else { w.deadline })
            .min()
    }

    /// Answer the clients for which Auri is settled, or whose time is up.
    pub(super) async fn answer_waiters(&mut self) {
        if self.waiters.is_empty() {
            return;
        }
        let (now, seq) = (Tick::now(), self.last_seq());
        let mut i = 0;
        while i < self.waiters.len() {
            let w = &self.waiters[i];
            let blocker = self.unsettled(w.speech);
            let quiet_for = now.saturating_duration_since(self.last_activity.0);
            let verdict = if w.reply.is_closed() {
                Some(None)
            } else if blocker.is_none() && quiet_for >= w.quiet {
                Some(Some(Settled { settled: true, seq, unmet: None }))
            } else if now >= w.deadline {
                let why = match blocker {
                    Some(b) => b,
                    None => self.recent_activity().await,
                };
                Some(Some(Settled { settled: false, seq, unmet: Some(why) }))
            } else {
                None
            };
            match verdict {
                Some(answer) => {
                    let w = self.waiters.swap_remove(i);
                    if let Some(answer) = answer {
                        let _ = w.reply.send(answer);
                    }
                }
                None => i += 1,
            }
        }
    }

    /// Why the quiet period has not passed.
    async fn recent_activity(&self) -> Unmet {
        let message = match &self.last_activity.1 {
            Activity::Start => "Auri has only just started".to_string(),
            Activity::Input => "keys or commands were still arriving".to_string(),
            Activity::Speech => "speech was still being handed over".to_string(),
            Activity::Command => "a command had only just run".to_string(),
            Activity::Events(node) => {
                let name = match node {
                    Some(n) => self.provider.application_name(n).await.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()),
                    None => None,
                };
                match name {
                    Some(n) => format!("events were still arriving from {n}"),
                    None => "events were still arriving from applications".to_string(),
                }
            }
        };
        unmet("activity", message)
    }
}
