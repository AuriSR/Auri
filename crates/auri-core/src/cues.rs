//! Sounds that tell what words would: the mode of a document, and a key
//! kept from the page. A mode that cannot be heard is said in its words;
//! the beep of a key kept from the page has none.
//!
//! The mode is told as NVDA's `reportPassThrough` tells it: with the mode
//! sounds on (the default), one sound for browse mode and another for focus
//! mode; with them off, the words. A key that types and is no command in
//! browse mode is kept from the page and beeps, as NVDA's
//! `script_trapNonCommandGesture` does (here a beep: 500 Hz, 30 ms); with
//! the trapping off, such keys reach the page and none comes here.

use super::*;
use auri_rules::Fragment;

impl<P: Provider> Core<P> {
    /// What tells that browse mode, or focus mode, is in force now.
    pub(super) fn mode_report(&self, focus_mode: bool) -> Presentation {
        if self.cfg.browse.mode_sounds {
            Presentation { fragments: vec![Fragment::Cue(if focus_mode { Cue::FocusMode } else { Cue::BrowseMode })] }
        } else {
            Presentation::message(self.msg(if focus_mode { Message::FocusMode } else { Message::BrowseMode }))
        }
    }

    /// True when `focus_mode` is to be told: NVDA's `reportPassThrough`
    /// tells a mode only when it is not the one it told last (browse mode
    /// at first), whatever document that was in; switching by hand tells it
    /// always (`forced`).
    pub(super) fn mode_to_tell(&mut self, focus_mode: bool, forced: bool) -> bool {
        let tell = forced || self.browse.told_focus_mode != focus_mode;
        if self.browse.told_focus_mode != focus_mode {
            self.addons_tell(auri_control::addon_wire::event::MODE, || Some(auri_control::addon_wire::Event::Mode { browse: !focus_mode }));
        }
        self.browse.told_focus_mode = focus_mode;
        tell
    }

    /// The mode was switched by a command: told as its result, when it is
    /// not the mode told last. As every mode report, it is not what the
    /// repeat command repeats.
    pub(super) fn report_mode_result(&mut self, focus_mode: bool, at: Instant) {
        if self.mode_to_tell(focus_mode, false) {
            let report = self.mode_report(focus_mode);
            self.present_result(report, at);
        }
    }

    /// The mode was switched by hand: told whatever was told last.
    pub(super) fn report_mode_toggled(&mut self, focus_mode: bool, at: Instant) {
        self.mode_to_tell(focus_mode, true);
        let report = self.mode_report(focus_mode);
        self.present_result(report, at);
    }

    /// A key that types reached Auri in browse mode and is no command there.
    pub(super) fn trap_key(&mut self, at: Instant) {
        if self.cfg.browse.trap_keys && (self.in_browse_mode() || self.office_browsing()) {
            // The beep alone: where it cannot be heard, nothing is said in its place.
            let mut beep = Presentation { fragments: vec![Fragment::Cue(Cue::KeyTrapped)] };
            self.play_cues(&mut beep, None, Some(at));
        } else {
            // Taken while the keys were changing hands.
            self.skip("a key that types is not kept from the page here", None);
        }
    }

    /// Present the result of a command, as `say_result` does with words.
    fn present_result(&mut self, p: Presentation, at: Instant) {
        let keep = self.last_said.take();
        self.say(p, None, Some(at), Some(COMMAND_GROUP), Priority::Interrupt, false);
        self.last_said = keep;
    }

    /// Play the cues of `p` that can be heard, and take them out of it; the
    /// others stay, to be said in their words. True when one was played.
    pub(super) fn play_cues(&mut self, p: &mut Presentation, node: Option<&NodeId>, arrival: Option<Instant>) -> bool {
        let Some(play) = self.sounds.as_ref().filter(|_| !self.login.away) else { return false };
        let log = &self.log;
        let mut played = false;
        p.fragments.retain(|f| match f {
            Fragment::Cue(cue) if play(*cue) => {
                log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).cue(cue.logged(), node.cloned(), arrival);
                played = true;
                false
            }
            _ => true,
        });
        played
    }
}
