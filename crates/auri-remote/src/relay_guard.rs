//! What keeps the key of a relay hosted here from being guessed, without
//! shutting out the computers that have it: a try to join from one place
//! waits longer than the last once a few from there were not let in, and
//! tries from everywhere together are answered no faster than one a second
//! once many came. The wait comes before the key is looked at, so a right
//! key is answered no sooner than a wrong one. A try whose wait would be
//! longer than [`LONGEST_TURN`] is closed at once and takes no turn: tries
//! that are never used cannot put the turns of others hours away, and no
//! connection waits long holding a place. Connections are counted too:
//! so many at all, and so many from one place that have not joined.
//!
//! A place is an address of v4, or the network (the first 64 bits) of a v6
//! address, as one computer is given many of those.

use std::collections::HashMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};

/// Tries from one place that are answered at once.
const FREE_TRIES: u32 = 3;
/// The wait after them, doubled with every further try...
const FIRST_WAIT: Duration = Duration::from_secs(1);
/// ...up to this.
const LONGEST_WAIT: Duration = Duration::from_secs(60);
/// A place that has not tried for this long after its last turn is forgotten.
const FORGET_AFTER: Duration = Duration::from_secs(15 * 60);
/// The most places remembered; those past it share one turn.
const MAX_PLACES: usize = 1024;
/// Tries from everywhere: one a second, after a run of this many.
const ALL_EVERY: Duration = Duration::from_secs(1);
const ALL_RUN: u32 = 10;
/// The longest a try waits for its turn; one that would wait longer is closed.
pub(super) const LONGEST_TURN: Duration = Duration::from_secs(10);
/// The host is told when this many keys were wrong...
const TELL_AFTER: u32 = 10;
/// ...at most this often.
const TELL_EVERY: Duration = Duration::from_secs(10 * 60);
/// The most connections at all, and the most from one place that have not joined.
pub(super) const MAX_CONNECTIONS: usize = 64;
pub(super) const MAX_UNJOINED_FROM_ONE_PLACE: usize = 8;

/// The place a connection comes from.
pub(super) fn place(address: IpAddr) -> IpAddr {
    match address {
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => IpAddr::V6((u128::from(v6) & !u128::from(u64::MAX)).into()),
        },
        v4 => v4,
    }
}

#[derive(Debug)]
struct Tries {
    /// Tries since this place was last let in.
    count: u32,
    /// When its next try may be answered.
    next: Instant,
}

#[derive(Debug, Default)]
pub(super) struct Guard {
    /// By place; `None` the turn the places past [`MAX_PLACES`] share.
    tries: HashMap<Option<IpAddr>, Tries>,
    /// When the run of tries from everywhere is spent (the rate's theoretical arrival time).
    all: Option<Instant>,
    wrong: u32,
    told: Option<Instant>,
    connections: usize,
    unjoined: HashMap<IpAddr, usize>,
}

fn wait_after(count: u32) -> Duration {
    match count.checked_sub(FREE_TRIES + 1) {
        None => Duration::ZERO,
        Some(doublings) => FIRST_WAIT.saturating_mul(1u32.checked_shl(doublings.min(31)).unwrap_or(u32::MAX)).min(LONGEST_WAIT),
    }
}

impl Guard {
    /// A try to join from `place`: how long it waits before its key is
    /// looked at, or `None` when that would be longer than [`LONGEST_TURN`];
    /// then it is to be closed, and nothing is counted.
    pub(super) fn wait(&mut self, place: IpAddr, now: Instant) -> Option<Duration> {
        self.tries.retain(|_, t| t.next + FORGET_AFTER > now);
        let key = if self.tries.contains_key(&Some(place)) || self.tries.len() < MAX_PLACES { Some(place) } else { None };
        let turn = self.tries.get(&key).map_or(now, |t| t.next.max(now));
        let all = self.all.map_or(now, |a| a.max(now));
        let all_wait = all.saturating_duration_since(now).saturating_sub(ALL_EVERY * ALL_RUN);
        let wait = turn.saturating_duration_since(now).max(all_wait);
        if wait > LONGEST_TURN {
            return None;
        }
        let tries = self.tries.entry(key).or_insert(Tries { count: 0, next: now });
        tries.count = tries.count.saturating_add(1);
        tries.next = turn + wait_after(tries.count);
        self.all = Some(all + ALL_EVERY);
        Some(wait)
    }

    /// The right key came from `place`: its tries start again.
    pub(super) fn let_in(&mut self, place: IpAddr) {
        self.tries.remove(&Some(place));
    }

    /// A wrong key came. True when the host is to be told.
    pub(super) fn wrong(&mut self, now: Instant) -> bool {
        self.wrong = self.wrong.saturating_add(1);
        if self.wrong < TELL_AFTER || self.told.is_some_and(|t| now.duration_since(t) < TELL_EVERY) {
            return false;
        }
        self.wrong = 0;
        self.told = Some(now);
        true
    }

    /// A connection from `place`: false when it is one too many.
    pub(super) fn admit(&mut self, place: IpAddr) -> bool {
        let unjoined = self.unjoined.get(&place).copied().unwrap_or(0);
        if self.connections >= MAX_CONNECTIONS || unjoined >= MAX_UNJOINED_FROM_ONE_PLACE {
            return false;
        }
        self.connections += 1;
        self.unjoined.insert(place, unjoined + 1);
        true
    }

    /// A connection from `place` joined.
    pub(super) fn joined(&mut self, place: IpAddr) {
        self.not_unjoined(place);
    }

    /// A connection from `place` ended; `joined`: it had joined.
    pub(super) fn ended(&mut self, place: IpAddr, joined: bool) {
        self.connections = self.connections.saturating_sub(1);
        if !joined {
            self.not_unjoined(place);
        }
    }

    fn not_unjoined(&mut self, place: IpAddr) {
        if let Some(n) = self.unjoined.get_mut(&place) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                self.unjoined.remove(&place);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    const A: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20));
    const B: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 21));

    #[test]
    fn tries_from_one_place_wait_longer_and_longer_up_to_a_minute() {
        let mut guard = Guard::default();
        let now = Instant::now();
        // The first few at once, then a second, two, four... as they come, however many at a time.
        let waits: Vec<Option<u64>> = (0..8).map(|_| guard.wait(A, now).map(|w| w.as_secs())).collect();
        assert_eq!(waits, [Some(0), Some(0), Some(0), Some(0), Some(1), Some(3), Some(7), None]);
        // Another place is not held up by it.
        assert_eq!(guard.wait(B, now), Some(Duration::ZERO));
        // The right key starts its tries again.
        guard.let_in(A);
        assert_eq!(guard.wait(A, now + Duration::from_secs(1)), Some(Duration::ZERO));
        let mut guard = Guard::default();
        let waits: Vec<Option<Duration>> = (0..12).map(|i| guard.wait(A, now + Duration::from_secs(i * 200))).collect();
        assert_eq!(waits, [Some(Duration::ZERO); 12], "tries far enough apart never wait");
        let waits: Vec<Option<Duration>> = (0..20).map(|_| guard.wait(A, now + Duration::from_secs(2400))).collect();
        assert!(waits.iter().flatten().all(|w| *w <= LONGEST_TURN), "{waits:?}");
    }

    #[test]
    fn tries_from_everywhere_come_no_faster_than_one_a_second() {
        let mut guard = Guard::default();
        let now = Instant::now();
        let waits: Vec<u64> = (0..14u8).map(|i| guard.wait(IpAddr::V4(Ipv4Addr::new(10, 0, 0, i)), now).unwrap().as_secs()).collect();
        assert_eq!(waits, [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3]);
        // Once they stop, the run is there again.
        assert_eq!(guard.wait(A, now + Duration::from_secs(60)), Some(Duration::ZERO));
    }

    #[test]
    fn a_place_is_forgotten_after_a_quiet_while_and_places_are_not_kept_without_end() {
        let mut guard = Guard::default();
        let now = Instant::now();
        for _ in 0..6 {
            guard.wait(A, now);
        }
        assert!(guard.wait(A, now).unwrap() > Duration::ZERO);
        assert_eq!(guard.wait(A, now + Duration::from_secs(3600)), Some(Duration::ZERO));
        for i in 0..(MAX_PLACES as u32 + 50) {
            guard.wait(IpAddr::V4(Ipv4Addr::from(0x0a00_0000 + i)), now + Duration::from_secs(7200));
        }
        assert!(guard.tries.len() <= MAX_PLACES + 1);
    }

    #[test]
    fn a_try_that_would_wait_too_long_is_closed_and_takes_no_turn() {
        let mut guard = Guard::default();
        let now = Instant::now();
        // Thousands of tries from everywhere at once, none of which waits for its turn.
        let places = |i: u32| IpAddr::V4(Ipv4Addr::from(0x0a00_0000 + i % 1000));
        let answered = (0..5000).filter_map(|i| guard.wait(places(i), now)).collect::<Vec<_>>();
        assert!(answered.iter().all(|w| *w <= LONGEST_TURN), "{answered:?}");
        assert_eq!(answered.len(), (ALL_RUN + 1 + LONGEST_TURN.as_secs() as u32) as usize, "only the turns that are near are taken");
        // Two seconds later, the computer with the key waits no longer than the longest turn.
        let wait = guard.wait(B, now + Duration::from_secs(2)).expect("a turn");
        assert!(wait <= LONGEST_TURN, "{wait:?}");
        // Tries closed at once do not make the rate faster: from everywhere, one a second.
        let mut guard = Guard::default();
        let answered = (0..10_000u32).filter(|i| guard.wait(places(*i), now + Duration::from_millis(u64::from(*i) * 10)).is_some()).count();
        assert!(answered <= (ALL_RUN + 100 + LONGEST_TURN.as_secs() as u32 + 1) as usize, "{answered} in 100 seconds");
        // From one place, slower and slower.
        let mut guard = Guard::default();
        let answered = (0..6000u64).filter(|i| guard.wait(A, now + Duration::from_millis(i * 100)).is_some()).count();
        assert!(answered <= 25, "{answered} in 10 minutes");
    }

    #[test]
    fn the_addresses_of_one_v6_network_are_one_place() {
        let one: IpAddr = "2001:db8:1:2::5".parse().unwrap();
        let other: IpAddr = "2001:db8:1:2:ffff::9".parse().unwrap();
        assert_eq!(place(one), place(other));
        assert_ne!(place(one), place("2001:db8:1:3::5".parse().unwrap()));
        assert_eq!(place(IpAddr::V6(Ipv4Addr::new(10, 1, 2, 3).to_ipv6_mapped())), IpAddr::V4(Ipv4Addr::new(10, 1, 2, 3)));
        assert_eq!(place(IpAddr::V6(Ipv6Addr::LOCALHOST)), IpAddr::V6(Ipv6Addr::UNSPECIFIED));
    }

    #[test]
    fn the_host_is_told_of_wrong_keys_now_and_then() {
        let mut guard = Guard::default();
        let now = Instant::now();
        let told: Vec<bool> = (0..25).map(|_| guard.wrong(now)).collect();
        assert_eq!(told.iter().filter(|t| **t).count(), 1);
        assert!(told[9]);
        assert!(guard.wrong(now + TELL_EVERY), "ten more after a while");
    }

    #[test]
    fn connections_are_counted_at_all_and_from_one_place_until_they_join() {
        let mut guard = Guard::default();
        for _ in 0..MAX_UNJOINED_FROM_ONE_PLACE {
            assert!(guard.admit(A));
        }
        assert!(!guard.admit(A), "too many from one place that have not joined");
        guard.joined(A);
        assert!(guard.admit(A));
        guard.ended(A, false);
        assert!(guard.admit(A));
        let mut n = guard.connections;
        let mut i = 0u32;
        while n < MAX_CONNECTIONS {
            assert!(guard.admit(IpAddr::V4(Ipv4Addr::from(0x0a00_0000 + i))));
            i += 1;
            n += 1;
        }
        assert!(!guard.admit(B), "too many at all");
        guard.ended(A, true);
        assert!(guard.admit(B));
    }
}
