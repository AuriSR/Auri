//! How much a client may have done for it: so much at once, and so much in
//! a second over time.

use std::time::{Duration, Instant};

/// What is left of it.
#[derive(Debug)]
pub(super) struct Bucket {
    tokens: u64,
    per_second: u32,
    burst: u32,
    /// The time up to which the tokens are counted.
    at: Option<Instant>,
}

impl Bucket {
    /// A full one.
    pub(super) fn new(per_second: u32, burst: u32) -> Bucket {
        Bucket { tokens: u64::from(burst), per_second, burst, at: None }
    }

    /// Takes one, if there is one.
    pub(super) fn take(&mut self, now: Instant) -> bool {
        let at = *self.at.get_or_insert(now);
        let gained = now.saturating_duration_since(at).as_micros() * u128::from(self.per_second) / 1_000_000;
        if gained > 0 {
            let gained = u64::try_from(gained).unwrap_or(u64::MAX);
            self.tokens = self.tokens.saturating_add(gained).min(u64::from(self.burst));
            // Only the time that made whole tokens is used up, so that the
            // rest of it counts towards the next one.
            let used = Duration::from_micros(gained.saturating_mul(1_000_000) / u64::from(self.per_second));
            self.at = Some(if self.tokens == u64::from(self.burst) { now } else { (at + used).min(now) });
        }
        if self.tokens == 0 {
            return false;
        }
        self.tokens -= 1;
        true
    }
}
