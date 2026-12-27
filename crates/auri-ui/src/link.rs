//! The interface's connection to the running Auri.
//!
//! The windows never wait for Auri: a thread of its own holds the
//! connection, makes one request at a time, and hands each answer back to
//! the main loop, where the function that asked for it is run. A window
//! that froze while Auri was busy could not be read by Auri either.

use auri_protocol::{Client, ClientError, ErrorKind, Tier};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;

/// How long Auri may take over an ordinary request.
const ANSWER_WITHIN: Duration = Duration::from_secs(8);

/// Why a request has no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The connection is gone, or Auri did not answer: there is nothing more to ask.
    Lost(String),
    /// Auri understood and refused. The text is Auri's.
    Refused(String),
    /// Auri understood, and cannot do it in the state it is in. For a window
    /// of browse mode: Auri no longer waits for the window, and has said why
    /// where there was something to say. The text is Auri's.
    Unavailable(String),
}

/// One request, as the connection's thread makes it.
pub struct Job {
    id: u64,
    method: &'static str,
    params: Value,
    within: Duration,
}

type Waiting = Box<dyn FnOnce(Result<Value, Failure>)>;

thread_local! {
    /// The functions waiting for an answer, on the main loop's thread.
    static WAITING: RefCell<HashMap<u64, Waiting>> = RefCell::new(HashMap::new());
    static NEXT: Cell<u64> = const { Cell::new(1) };
}

/// Runs on the main loop: hand an answer to whoever waits for it.
fn deliver(id: u64, answer: Result<Value, Failure>) {
    let waiting = WAITING.with(|w| w.borrow_mut().remove(&id));
    if let Some(then) = waiting {
        then(answer);
    }
}

/// Hand over an answer that is known at once, on the main loop as every
/// other: whoever asked is not ready for it before the request returns.
/// At start, the interface keeps the link only once it has it, and a
/// failure said before then would be lost, and the interface left
/// running with nothing to show.
fn deliver_later(id: u64, answer: Result<Value, Failure>) {
    gtk::glib::idle_add_local_once(move || deliver(id, answer));
}

fn failure(e: ClientError) -> Failure {
    match e {
        ClientError::Rpc(e) if e.kind() == Some(ErrorKind::Unavailable) => Failure::Unavailable(e.message),
        ClientError::Rpc(e) => Failure::Refused(e.message),
        other => Failure::Lost(other.to_string()),
    }
}

/// The way to Auri. Cheap to clone.
#[derive(Clone)]
pub struct Link {
    jobs: Sender<Job>,
}

impl Link {
    /// Connect, on a thread of its own. `ready` is run on the main loop
    /// with the tiers Auri granted, or with why there is no connection.
    pub fn start(ready: impl FnOnce(Result<Vec<Tier>, Failure>) + 'static) -> Link {
        Link::start_with(|connection| std::thread::Builder::new().name("auri-ui-link".into()).spawn(connection).map(drop), ready)
    }

    /// As [`Link::start`], with the thread of the connection started by `spawn`.
    fn start_with(
        spawn: impl FnOnce(Box<dyn FnOnce() + Send>) -> std::io::Result<()>,
        ready: impl FnOnce(Result<Vec<Tier>, Failure>) + 'static,
    ) -> Link {
        let (jobs, work) = channel::<Job>();
        WAITING.with(|w| {
            w.borrow_mut().insert(0, Box::new(move |answer| ready(answer.map(|v| serde_json::from_value::<Vec<Tier>>(v).unwrap_or_default()))))
        });
        let spawned = spawn(Box::new(move || {
            let main = gtk::glib::MainContext::default();
            let connected = match auri_protocol::socket_path() {
                Some(path) => Client::connect(&path, "auri-ui", &[Tier::Configure]).map_err(failure),
                None => Err(Failure::Lost("Auri is not running".into())),
            };
            let mut client = match connected {
                Ok(client) => {
                    let granted = serde_json::to_value(&client.hello.granted).unwrap_or(Value::Null);
                    main.invoke(move || deliver(0, Ok(granted)));
                    Some(client)
                }
                Err(why) => {
                    main.invoke(move || deliver(0, Err(why)));
                    None
                }
            };
            for job in work {
                let answer = match client.as_mut() {
                    Some(c) => c.call_within::<Value>(job.method, job.params, job.within).map_err(failure),
                    None => Err(Failure::Lost("Auri is not running".into())),
                };
                // After a lost connection answers can no longer be matched to requests.
                if matches!(answer, Err(Failure::Lost(_))) {
                    client = None;
                }
                main.invoke(move || deliver(job.id, answer));
            }
        }));
        if spawned.is_err() {
            deliver_later(0, Err(Failure::Lost("no thread for the connection".into())));
        }
        Link { jobs }
    }

    /// Ask Auri; `then` is run on the main loop with the answer.
    pub fn call<T: DeserializeOwned + 'static>(&self, method: &'static str, params: Value, then: impl FnOnce(Result<T, Failure>) + 'static) {
        self.call_within(method, params, ANSWER_WITHIN, then);
    }

    /// As [`Link::call`], for a request that may take long by its nature.
    pub fn call_within<T: DeserializeOwned + 'static>(
        &self,
        method: &'static str,
        params: Value,
        within: Duration,
        then: impl FnOnce(Result<T, Failure>) + 'static,
    ) {
        let id = NEXT.with(|n| n.replace(n.get() + 1));
        let typed = move |answer: Result<Value, Failure>| {
            then(answer.and_then(|v| serde_json::from_value::<T>(v).map_err(|e| Failure::Lost(format!("unexpected answer from Auri: {e}")))))
        };
        WAITING.with(|w| w.borrow_mut().insert(id, Box::new(typed)));
        if self.jobs.send(Job { id, method, params, within }).is_err() {
            deliver_later(id, Err(Failure::Lost("the connection thread is gone".into())));
        }
    }
}

#[cfg(test)]
impl Link {
    /// A link that sends nothing: each request comes out of the receiver instead.
    pub fn recording() -> (Link, std::sync::mpsc::Receiver<Job>) {
        let (jobs, asked) = channel();
        (Link { jobs }, asked)
    }
}

#[cfg(test)]
impl Job {
    /// The method asked for.
    pub fn method(&self) -> &'static str {
        self.method
    }

    /// What it was asked with.
    pub fn params(&self) -> &Value {
        &self.params
    }

    /// Answer it as Auri would: whoever asked is given the answer at once.
    pub fn answer(self, answer: Result<Value, Failure>) {
        deliver(self.id, answer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    /// Run the main loop until `done`, or until it has nothing more to do.
    fn run_until(done: impl Fn() -> bool) {
        let main = gtk::glib::MainContext::default();
        while !done() && main.iteration(false) {}
    }

    #[test]
    fn a_connection_that_cannot_be_started_is_said_on_the_main_loop_and_not_lost() {
        crate::testing::on_main_loop(|| {
            let told: Rc<Cell<Option<bool>>> = Rc::default();
            let heard = told.clone();
            let link = Link::start_with(|_| Err(std::io::Error::other("no thread")), move |granted| heard.set(Some(granted.is_err())));
            // Whoever started the connection keeps the link before it can hear of it.
            assert_eq!(told.get(), None, "said while the link was being made");
            run_until(|| told.get().is_some());
            assert_eq!(told.get(), Some(true), "the failure is said");
            // A request without a connection fails on the main loop as well.
            let failed: Rc<Cell<bool>> = Rc::default();
            let heard = failed.clone();
            link.call("session.info", Value::Null, move |answer: Result<Value, Failure>| heard.set(matches!(answer, Err(Failure::Lost(_)))));
            assert!(!failed.get(), "answered while the request was being made");
            run_until(|| failed.get());
            assert!(failed.get());
        });
    }

    #[test]
    fn what_auri_cannot_do_in_its_state_is_told_apart_from_a_refusal() {
        let rpc = |kind: ErrorKind| failure(ClientError::Rpc(kind.error("why")));
        assert_eq!(rpc(ErrorKind::Unavailable), Failure::Unavailable("why".into()));
        assert_eq!(rpc(ErrorKind::InvalidParams), Failure::Refused("why".into()));
        assert!(matches!(failure(ClientError::Protocol("answer too long".into())), Failure::Lost(_)));
    }
}
