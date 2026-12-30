//! Who may be served.
//!
//! The helper reads every key of the machine, so it serves only the user
//! who sits at it: the program at the other end of the socket must belong
//! to the session that is in front on the seat, and the policy of the
//! machine must allow it. Both are asked of the system, never of the
//! client: [`Login`] asks the login manager and the policy kit.
//!
//! The server sees the answer through [`Admission`], so that tests and the
//! bench can put [`Everyone`] in its place.

mod bus;
#[cfg(test)]
mod bus_of_a_test;
mod console;
mod login;
mod sandbox;
mod sleep;

use crate::core::{Answer, ConnId};
pub use login::Login;
use std::collections::VecDeque;
use std::task::{Context, Poll};

/// The program at the other end of a connection, as the kernel names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Peer {
    /// Its process, if the kernel says.
    pub pid: Option<i32>,
    /// The user it runs as.
    pub uid: u32,
}

/// Something that keeps the machine from sleeping until it is dropped: the
/// server drops it once the keyboards are given back.
pub struct SleepHold(Option<Box<dyn std::any::Any + Send>>);

impl SleepHold {
    /// Nothing is held.
    pub fn none() -> SleepHold {
        SleepHold(None)
    }

    /// Holds `lock` until it is dropped.
    pub fn of(lock: impl std::any::Any + Send) -> SleepHold {
        SleepHold(Some(Box::new(lock)))
    }
}

impl std::fmt::Debug for SleepHold {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "SleepHold(held)" } else { "SleepHold(none)" })
    }
}

/// What the admission tells the server.
#[derive(Debug)]
pub enum Notice {
    /// The answer to [`Admission::admit`].
    Answer {
        /// The connection.
        conn: ConnId,
        /// Whether it may be served.
        answer: Answer,
    },
    /// The session of an admitted connection came to the front, or left it.
    Session {
        /// The connection.
        conn: ConnId,
        /// It is in front.
        front: bool,
    },
    /// The machine is about to sleep, or has woken.
    Sleep {
        /// It is about to sleep.
        coming: bool,
        /// What keeps it awake until the server has let go.
        hold: SleepHold,
    },
}

/// Who may be served, and whether their session stays in front.
pub trait Admission {
    /// Starts finding out whether the program at the other end of `conn`
    /// may be served. The answer comes as [`Notice::Answer`]; after a yes,
    /// every change of its session comes as [`Notice::Session`].
    fn admit(&mut self, conn: ConnId, peer: Peer);

    /// The connection is over: nothing more is to be said about it.
    fn forget(&mut self, conn: ConnId);

    /// The next notice. Pending while there is none.
    fn poll_notice(&mut self, cx: &mut Context<'_>) -> Poll<Notice>;

    /// The user whose session is in front on the seat, when that can be
    /// told at once: their connections have room that no other user's fill.
    fn front_user(&self) -> Option<u32> {
        None
    }
}

/// Admits everyone, and has every session in front for ever. For tests and
/// for the bench: never for the helper that holds real keyboards.
#[derive(Debug, Default)]
pub struct Everyone {
    answers: VecDeque<ConnId>,
}

impl Admission for Everyone {
    fn admit(&mut self, conn: ConnId, _peer: Peer) {
        self.answers.push_back(conn);
    }

    fn forget(&mut self, conn: ConnId) {
        self.answers.retain(|waiting| *waiting != conn);
    }

    fn poll_notice(&mut self, _cx: &mut Context<'_>) -> Poll<Notice> {
        // No waker is kept: the server asks again after everything it does,
        // and an answer is only ever queued by something it did.
        match self.answers.pop_front() {
            Some(conn) => Poll::Ready(Notice::Answer { conn, answer: Answer::Admitted { front: true } }),
            None => Poll::Pending,
        }
    }
}

/// What the login manager says of a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionFacts {
    /// It is the one in front on its seat.
    pub active: bool,
    /// The seat it is on ("seat0"), or nothing.
    pub seat: String,
    /// What kind it is: "user", "greeter", "lock-screen", …
    pub class: String,
    /// It comes from another machine.
    pub remote: bool,
    /// The user it belongs to.
    pub uid: u32,
    /// The number of the console it is on; 0, when it is on none.
    pub console: u32,
}

/// The one seat the helper serves: the keyboards it takes are this seat's.
pub const SEAT: &str = "seat0";

/// Whether the session with these facts is one whose programs may be
/// served, for a peer that runs as `uid`. If not, why not.
pub fn judge(facts: &SessionFacts, uid: u32) -> Result<(), &'static str> {
    if facts.uid != uid {
        return Err("the session belongs to another user");
    }
    if facts.remote {
        return Err("the session is not at this machine");
    }
    if facts.seat != SEAT {
        return Err("the session is not on the seat of the keyboards");
    }
    // The login screen and the lock screen are sessions too, and nobody's
    // screen reader types into them through this helper.
    if facts.class != "user" {
        return Err("the session is no user's own session");
    }
    if !facts.active {
        return Err("the session is not in front");
    }
    Ok(())
}

/// When a process was started, from the kernel's line about it
/// (`/proc/PID/stat`): the 22nd field. The second field is the name of the
/// program in parentheses, and may itself hold spaces and parentheses, so
/// the fields are counted from the last one that closes.
pub fn start_time(stat: &str) -> Option<u64> {
    let (_, after_name) = stat.rsplit_once(')')?;
    after_name.split_ascii_whitespace().nth(19)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> SessionFacts {
        SessionFacts { active: true, seat: SEAT.into(), class: "user".into(), remote: false, uid: 1000, console: 2 }
    }

    #[test]
    fn only_the_user_s_own_session_in_front_on_the_seat_is_served() {
        assert_eq!(judge(&session(), 1000), Ok(()));
        // (what is different, for whom)
        let cases = [
            (SessionFacts { active: false, ..session() }, 1000),
            (SessionFacts { seat: "seat1".into(), ..session() }, 1000),
            (SessionFacts { seat: String::new(), ..session() }, 1000),
            (SessionFacts { class: "greeter".into(), ..session() }, 1000),
            (SessionFacts { class: "lock-screen".into(), ..session() }, 1000),
            (SessionFacts { class: "background".into(), ..session() }, 1000),
            (SessionFacts { remote: true, ..session() }, 1000),
            (session(), 1001),
            (session(), 0),
        ];
        for (facts, uid) in cases {
            assert!(judge(&facts, uid).is_err(), "{facts:?} for {uid}");
        }
    }

    #[test]
    fn the_start_of_a_process_is_read_whatever_its_name() {
        let rest = "S 1 4242 4242 0 -1 4194560 1500 0 3 0 12 7 0 0 20 0 5 0 987654 123456789 2000 18446744073709551615 1 1";
        assert_eq!(start_time(&format!("4242 (auri) {rest}")), Some(987_654));
        assert_eq!(start_time(&format!("4242 (a b) c) d) {rest}")), Some(987_654), "a name with spaces and parentheses");
        assert_eq!(start_time(&format!("4242 (()) 1 2 3) {rest}")), Some(987_654));
        assert_eq!(start_time("4242 (auri) S 1 2"), None, "a line that ends too soon");
        assert_eq!(start_time("no line at all"), None);
        assert_eq!(start_time(""), None);
    }

    #[test]
    fn everyone_is_admitted_once_and_a_forgotten_connection_never() {
        let mut everyone = Everyone::default();
        let waker = std::task::Waker::noop();
        let mut cx = Context::from_waker(waker);
        assert!(everyone.poll_notice(&mut cx).is_pending());
        everyone.admit(1, Peer { pid: None, uid: 0 });
        everyone.admit(2, Peer { pid: Some(1), uid: 1000 });
        everyone.forget(1);
        match everyone.poll_notice(&mut cx) {
            Poll::Ready(Notice::Answer { conn: 2, answer: Answer::Admitted { front: true } }) => {}
            other => panic!("{other:?}"),
        }
        assert!(everyone.poll_notice(&mut cx).is_pending());
    }
}
