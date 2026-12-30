//! Who is connected, and what the one client that is served asks for.
//!
//! A connection says `Hello`, is checked by the admission, and is welcomed
//! or sent away. One client is served at a time. A second is told so, unless
//! the first belongs to a session that is not in front any more and the
//! second to the one that is: then the first makes way, so that a session
//! left behind on another console cannot keep the helper from the user who
//! sits at the machine now.

use super::{send, Action, Answer, Client, ConnId, Core, Waiting, MAX_EARLY, MAX_WAITING, MAX_WAITING_PER_USER};
use auri_inputd_proto::{ClientMessage, Features, Goodbye, HelperMessage, Released, PROTOCOL_VERSION};
use std::time::{Duration, Instant};

/// A time in milliseconds, as `Welcome` carries it.
fn millis(time: Duration) -> u16 {
    u16::try_from(time.as_millis()).unwrap_or(u16::MAX)
}

impl Core {
    pub(super) fn connected(&mut self, conn: ConnId, uid: u32, front: bool, now: Instant, out: &mut Vec<Action>) {
        if self.stopping {
            return turn_away(out, conn, Goodbye::Shutdown, "the helper is stopping");
        }
        let of_user = self.waiting.values().filter(|w| w.uid == uid).count();
        let of_others = self.waiting.values().filter(|w| !w.front).count();
        if (!front && of_others >= MAX_WAITING) || of_user >= MAX_WAITING_PER_USER {
            return turn_away(out, conn, Goodbye::Busy, "too many connections are waiting");
        }
        self.waiting.insert(conn, Waiting { uid, front, greeted: false, features: Features::NONE, deadline: now + self.timing.hello, early: Vec::new() });
    }

    pub(super) fn message(&mut self, conn: ConnId, message: ClientMessage, now: Instant, out: &mut Vec<Action>) {
        if self.served() == Some(conn) {
            return self.asked(conn, message, now, out);
        }
        let Some(waiting) = self.waiting.get_mut(&conn) else { return };
        if waiting.greeted {
            // It may well ask for capture before it has read the welcome.
            // What it says is kept, and answered once it is welcome.
            if waiting.early.len() < MAX_EARLY {
                waiting.early.push(message);
            } else {
                self.dismiss(conn, Goodbye::Malformed, "too much was said before the welcome", out);
            }
            return;
        }
        match message {
            ClientMessage::Hello { version: PROTOCOL_VERSION, features } => {
                waiting.greeted = true;
                waiting.features = features.and(Features::ALL);
                waiting.deadline = now + self.timing.admission;
                out.push(Action::Admit { conn });
            }
            ClientMessage::Hello { .. } => {
                self.dismiss(conn, Goodbye::Version, &format!("this helper speaks version {PROTOCOL_VERSION} of the protocol"), out)
            }
            _ => self.dismiss(conn, Goodbye::Malformed, "the first message must be Hello", out),
        }
    }

    pub(super) fn malformed(&mut self, conn: ConnId, out: &mut Vec<Action>) {
        self.dismiss(conn, Goodbye::Malformed, "that was no message of the protocol", out);
    }

    pub(super) fn admission(&mut self, conn: ConnId, answer: Answer, now: Instant, out: &mut Vec<Action>) {
        if !self.waiting.get(&conn).is_some_and(|w| w.greeted) {
            return;
        }
        let front = match answer {
            Answer::Admitted { front } => front,
            Answer::Refused(why) => return self.dismiss(conn, Goodbye::Refused, &why, out),
            Answer::Failed(why) => return self.dismiss(conn, Goodbye::Failed, &why, out),
        };
        if let Some(served) = &self.client {
            if served.front || !front {
                return self.dismiss(conn, Goodbye::Busy, "another client is served", out);
            }
            let old = served.conn;
            self.dismiss(old, Goodbye::Replaced, "a client of the session in front took over", out);
        }
        let Some(waiting) = self.waiting.remove(&conn) else { return };
        self.capture.reset(waiting.features);
        self.client = Some(Client { conn, front, heard: now, since: now });
        let welcome = HelperMessage::Welcome {
            version: PROTOCOL_VERSION,
            verdict_ms: millis(self.timing.verdict),
            heartbeat_ms: millis(auri_inputd_proto::HEARTBEAT_INTERVAL),
            silence_ms: millis(self.timing.silence),
            features: waiting.features,
        };
        send(out, conn, welcome);
        for message in waiting.early {
            // One of them may have ended the connection.
            if self.served() == Some(conn) {
                self.asked(conn, message, now, out);
            }
        }
    }

    pub(super) fn disconnected(&mut self, conn: ConnId, out: &mut Vec<Action>) {
        if self.served() == Some(conn) {
            self.client = None;
            self.capture.end(out);
            out.push(Action::Close { conn });
        } else if self.waiting.remove(&conn).is_some() {
            out.push(Action::Close { conn });
        }
    }

    pub(super) fn session(&mut self, conn: ConnId, front: bool, now: Instant, out: &mut Vec<Action>) {
        let sleeping = self.sleeping;
        let Some(client) = self.client.as_mut().filter(|c| c.conn == conn && c.front != front) else { return };
        client.front = front;
        if !front {
            self.capture.pause(conn, Released::Background, out);
        } else {
            // The desktop has only now got its input devices back.
            client.since = now;
            if !sleeping {
                self.capture.resume(client.since, now, &self.timing, out);
            }
        }
    }

    pub(super) fn sleep(&mut self, coming: bool, now: Instant, out: &mut Vec<Action>) {
        if self.sleeping == coming {
            return;
        }
        self.sleeping = coming;
        if coming {
            if let Some(conn) = self.served() {
                self.capture.pause(conn, Released::Sleep, out);
            }
            return;
        }
        // The programs of the user were stopped before the machine slept and
        // are started after the helper: their silence over that time is not
        // theirs.
        for waiting in self.waiting.values_mut() {
            waiting.deadline = now + if waiting.greeted { self.timing.admission } else { self.timing.hello };
        }
        if let Some(client) = &mut self.client {
            client.heard = now;
            client.since = now;
            if client.front {
                self.capture.resume(client.since, now, &self.timing, out);
            }
        }
    }

    pub(super) fn shutdown(&mut self, out: &mut Vec<Action>) {
        self.stopping = true;
        let everyone: Vec<ConnId> = self.served().into_iter().chain(self.waiting.keys().copied()).collect();
        for conn in everyone {
            self.dismiss(conn, Goodbye::Shutdown, "the helper is stopping", out);
        }
    }

    pub(super) fn tick(&mut self, now: Instant, out: &mut Vec<Action>) {
        let late: Vec<(ConnId, bool)> = self.waiting.iter().filter(|(_, w)| w.deadline <= now).map(|(conn, w)| (*conn, w.greeted)).collect();
        for (conn, greeted) in late {
            if greeted {
                self.dismiss(conn, Goodbye::Failed, "the admission took too long", out);
            } else {
                self.dismiss(conn, Goodbye::Silent, "no Hello came", out);
            }
        }
        let Some(client) = &self.client else { return };
        let conn = client.conn;
        if !self.sleeping && client.heard + self.timing.silence <= now {
            return self.dismiss(conn, Goodbye::Silent, "nothing was heard from the client", out);
        }
        if self.capture.tick(conn, now, &self.timing, out) {
            self.dismiss(conn, Goodbye::Unanswered, "presses were left unanswered", out);
        }
    }

    /// The served client said something.
    fn asked(&mut self, conn: ConnId, message: ClientMessage, now: Instant, out: &mut Vec<Action>) {
        let Some(client) = &mut self.client else { return };
        client.heard = now;
        match message {
            ClientMessage::Hello { .. } => self.dismiss(conn, Goodbye::Malformed, "Hello is said once", out),
            ClientMessage::Start => {
                let may = match (self.sleeping, client.front) {
                    (true, _) => Err(Released::Sleep),
                    (false, false) => Err(Released::Background),
                    (false, true) => Ok(()),
                };
                self.capture.start(conn, may, client.since, now, &self.timing, out);
            }
            ClientMessage::Stop => self.capture.stop(conn, out),
            ClientMessage::Verdict { seq, keep } => self.capture.verdict(seq, keep, out),
            ClientMessage::Heartbeat { count } => send(out, conn, HelperMessage::Heartbeat { count }),
            ClientMessage::Emit { tag, code, pressed } => {
                let outcome = self.capture.emit(code, pressed, now, out);
                send(out, conn, HelperMessage::Emitted { tag, outcome });
            }
            ClientMessage::Point { tag, act } => {
                let outcome = self.capture.point(act, now, &self.timing, out);
                send(out, conn, HelperMessage::Pointed { tag, outcome });
            }
        }
    }

    /// Ends a connection, served or waiting, and says why. If it was served,
    /// everything is let go of first.
    fn dismiss(&mut self, conn: ConnId, reason: Goodbye, text: &str, out: &mut Vec<Action>) {
        if self.served() == Some(conn) {
            self.client = None;
            self.capture.end(out);
        } else if self.waiting.remove(&conn).is_none() {
            return;
        }
        turn_away(out, conn, reason, text);
    }
}

/// Says goodbye to a connection the helper keeps no account of.
fn turn_away(out: &mut Vec<Action>, conn: ConnId, reason: Goodbye, text: &str) {
    send(out, conn, HelperMessage::Goodbye { reason, text: text.to_owned() });
    out.push(Action::Close { conn });
}
