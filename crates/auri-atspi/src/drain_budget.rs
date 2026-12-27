//! What bounds the drain: a budget of questions it may ask per second about
//! what sent an event, and how often the value of a progress bar is passed on.

use std::time::{Duration, Instant};

/// Questions about the role of an event's source that may be asked per second.
pub(super) const ROLE_QUESTIONS_PER_SECOND: u32 = 20;
/// Objects remembered as progress bar or not; beyond this the table starts over.
pub(super) const MAX_VALUED: usize = 256;
/// Value changes of one progress bar are passed on at most this often.
pub(super) const PROGRESS_SPACING: Duration = Duration::from_millis(500);

/// What is known about an object whose value changes.
#[derive(Default)]
pub(super) struct Valued {
    pub(super) is_progress: bool,
    /// When a change of it was last passed on.
    pub(super) last: Option<Instant>,
    /// A change that came too soon is waiting to be passed on.
    pub(super) held_back: bool,
}

/// So many per second, and no more.
pub(super) struct Budget {
    per_second: u32,
    since: Instant,
    used: u32,
}

impl Budget {
    pub(super) fn new(per_second: u32) -> Self {
        Budget { per_second, since: Instant::now(), used: 0 }
    }

    pub(super) fn take(&mut self) -> bool {
        self.take_at(Instant::now())
    }

    fn take_at(&mut self, now: Instant) -> bool {
        if now.saturating_duration_since(self.since) >= Duration::from_secs(1) {
            (self.since, self.used) = (now, 0);
        }
        self.used += 1;
        self.used <= self.per_second
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_are_bounded_per_second() {
        let t = Instant::now();
        let mut b = Budget::new(3);
        assert!(b.take_at(t) && b.take_at(t) && b.take_at(t));
        assert!(!b.take_at(t + Duration::from_millis(900)), "a flood of events costs no more questions");
        assert!(b.take_at(t + Duration::from_millis(1100)), "the next second has its own");
    }
}
