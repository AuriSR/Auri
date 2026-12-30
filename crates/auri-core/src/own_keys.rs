//! What the keys of Auri itself do to the application under them.
//!
//! On X11 a key of Auri's takes the keyboard for as long as it is held, and
//! toolkits report that as the window being left and come back to. What is
//! reported in that time says nothing of where the user is.

use super::*;

/// The longest hold of the Auri modifier that still explains window reports.
const MAX_MODIFIER_HOLD: Duration = Duration::from_secs(30);
/// Holds of the keyboard remembered: what an application reports of one may
/// be handled when the user has pressed the next keys already.
const MAX_MODIFIER_SPANS: usize = 8;

impl<P: Provider> Core<P> {
    /// The Auri modifier, or a plain key of Auri's, went down or up.
    pub(super) fn held_the_keyboard(&mut self, held: bool, at: Instant) {
        if let Some((_, up)) = self.modifier_spans.back_mut() {
            // One that goes down again was let go of before, though its end was lost.
            if !held || up.is_none() {
                *up = Some(at);
            }
        }
        if held {
            if self.modifier_spans.len() >= MAX_MODIFIER_SPANS {
                self.modifier_spans.pop_front();
            }
            self.modifier_spans.push_back((at, None));
        }
    }

    /// True when an application report that arrived at `arrival` falls in a
    /// time the Auri modifier held the keyboard (plus a short grace after it).
    pub(super) fn own_key_caused(&self, arrival: Instant) -> bool {
        self.modifier_spans.iter().any(|(down, up)| {
            // The key thread and the event thread stamp independently: allow for a little skew.
            let from = down.checked_sub(MODIFIER_SKEW).unwrap_or(*down);
            // A hold that never ended (its end was lost) must not suppress reports forever.
            let until = up.map_or(*down + MAX_MODIFIER_HOLD, |u| u + self.cfg.modifier_grace);
            arrival >= from && arrival <= until
        })
    }
}
