//! The rules, each tested with a clock that the test moves.

mod capturing;
mod emitting;
mod greeting;
mod letting_go;
mod ordering;
mod pointing;

use super::{Action, Answer, ConnId, Core, DeviceId, GrabOutcome, Input, Kind, Timing};
use auri_inputd_proto::{ClientMessage, Features, HelperMessage, KeyValue, PROTOCOL_VERSION};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// The connection of the client in most tests.
const CLIENT: ConnId = 1;
/// The keyboard in most tests.
const KEYBOARD: DeviceId = 1;

/// A core, a clock, and the answers the server would give: making the
/// virtual keyboard and taking a keyboard are answered at once, as the
/// server answers them.
struct Rig {
    core: Core,
    now: Instant,
    /// Whether the virtual keyboard can be made.
    virtual_works: bool,
    /// Whether the virtual pointing device can be made.
    pointer_works: bool,
    /// What the clients ask for in their greeting.
    features: Features,
    /// What taking a keyboard comes to, where it is not `Grabbed`.
    grabs: BTreeMap<DeviceId, GrabOutcome>,
}

impl Rig {
    fn new() -> Rig {
        Rig {
            core: Core::new(Timing::default()),
            now: Instant::now(),
            virtual_works: true,
            pointer_works: true,
            features: Features::NONE,
            grabs: BTreeMap::new(),
        }
    }

    /// A rig whose client is welcome, its session in front.
    fn served() -> Rig {
        let mut rig = Rig::new();
        rig.welcome(CLIENT, 1000, true);
        rig
    }

    /// A rig that holds one keyboard for its client.
    fn capturing() -> Rig {
        Rig::capturing_with(Features::NONE)
    }

    /// The same for a client that asked for `features`.
    fn capturing_with(features: Features) -> Rig {
        let mut rig = Rig::new();
        rig.features = features;
        rig.welcome(CLIENT, 1000, true);
        rig.say(ClientMessage::Start);
        rig.give(Input::Appeared { device: KEYBOARD, name: "keyboard".into(), kind: Kind::Keyboard });
        rig.pass(Timing::default().settle);
        assert!(rig.core.holds_keyboards(), "the keyboard is taken once the desktop had its time");
        rig
    }

    /// Connects `conn`, has it say `Hello`, and admits it.
    fn welcome(&mut self, conn: ConnId, uid: u32, front: bool) -> Vec<Action> {
        self.give(Input::Connected { conn, uid, front: false });
        self.give(Input::Message { conn, message: ClientMessage::Hello { version: PROTOCOL_VERSION, features: self.features } });
        self.give(Input::Admission { conn, answer: Answer::Admitted { front } })
    }

    /// Takes in `input` now, and whatever the server would answer to the
    /// actions it brings. All the actions come back, in order.
    fn give(&mut self, input: Input) -> Vec<Action> {
        let mut done = Vec::new();
        let mut inputs = vec![input];
        while !inputs.is_empty() {
            let mut next = Vec::new();
            for input in inputs {
                for action in self.core.handle(input, self.now) {
                    match action {
                        Action::MakeVirtual => next.push(Input::Virtual { ready: self.virtual_works }),
                        Action::MakePointer => next.push(Input::Pointer { ready: self.pointer_works }),
                        Action::Grab { device } => {
                            let outcome = self.grabs.get(&device).copied().unwrap_or(GrabOutcome::Grabbed);
                            next.push(Input::Grab { device, outcome });
                        }
                        _ => {}
                    }
                    done.push(action);
                }
            }
            inputs = next;
        }
        done
    }

    /// The client says something.
    fn say(&mut self, message: ClientMessage) -> Vec<Action> {
        self.give(Input::Message { conn: CLIENT, message })
    }

    /// A key changes on the keyboard.
    fn key(&mut self, code: u16, value: KeyValue) -> Vec<Action> {
        self.give(Input::Key { device: KEYBOARD, code, value })
    }

    fn press(&mut self, code: u16) -> Vec<Action> {
        self.key(code, KeyValue::Press)
    }

    fn release(&mut self, code: u16) -> Vec<Action> {
        self.key(code, KeyValue::Release)
    }

    /// The client answers a press.
    fn verdict(&mut self, seq: u32, keep: bool) -> Vec<Action> {
        self.say(ClientMessage::Verdict { seq, keep })
    }

    /// Lets time pass, the way the server does: it ticks at every deadline
    /// on the way, and once at the end.
    fn pass(&mut self, time: Duration) -> Vec<Action> {
        let end = self.now + time;
        let mut done = Vec::new();
        while let Some(deadline) = self.core.deadline().filter(|d| *d <= end) {
            self.now = self.now.max(deadline);
            let before = done.len();
            done.extend(self.give(Input::Tick));
            // A deadline that a tick does not move would never let go.
            assert!(done.len() > before || self.core.deadline() != Some(deadline), "a tick at the deadline does something");
        }
        self.now = end;
        done.extend(self.give(Input::Tick));
        done
    }

    /// Lets time pass while the client keeps saying that it is alive.
    fn pass_alive(&mut self, time: Duration) -> Vec<Action> {
        let step = Duration::from_millis(250);
        let mut left = time;
        let mut done = Vec::new();
        while left > Duration::ZERO {
            let now = left.min(step);
            done.extend(self.pass(now));
            self.say(ClientMessage::Heartbeat { count: 0 });
            left -= now;
        }
        done
    }
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// The messages sent to `conn`.
fn said_to(actions: &[Action], conn: ConnId) -> Vec<HelperMessage> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Send { conn: to, message } if *to == conn => Some(message.clone()),
            _ => None,
        })
        .collect()
}

/// The messages sent to the client.
fn said(actions: &[Action]) -> Vec<HelperMessage> {
    said_to(actions, CLIENT)
}

/// What was written to the virtual keyboard: the key, and down or up.
fn typed(actions: &[Action]) -> Vec<(u16, bool)> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Write { code, pressed } => Some((*code, *pressed)),
            _ => None,
        })
        .collect()
}

/// Everything but the messages.
fn done(actions: &[Action]) -> Vec<Action> {
    actions.iter().filter(|action| !matches!(action, Action::Send { .. })).cloned().collect()
}

fn key_message(seq: u32, code: u16, value: KeyValue) -> HelperMessage {
    HelperMessage::Key { seq, device: KEYBOARD, code, value, asks: value == KeyValue::Press }
}
