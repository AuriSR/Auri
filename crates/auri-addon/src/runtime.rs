//! Running an add-on: Auri's messages are read on a thread of their own,
//! answers go to whoever asked, and everything else is handled one at a
//! time, in the order it came.

use crate::auri::{Incoming, Shared, Waiting};
use crate::proto::{self, method, CommandCall, EventNote, Initialize, Message, Registration, SettingsChanged, WireError, API, MAX_LINE};
use crate::{Addon, Auri, Press, Speech};
use serde_json::Value;
use std::io::{BufRead, IsTerminal, Read, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::process::ExitCode;
use std::sync::atomic::AtomicU64;
use std::sync::{mpsc, Arc, Mutex, PoisonError};


/// Read Auri's lines until its end closes. An answer goes to whoever waits
/// for it; everything else to the add-on's loop.
fn read(mut input: impl BufRead, waiting: Waiting, incoming: mpsc::Sender<Incoming>) {
    loop {
        let mut line = Vec::new();
        let read = (&mut input).take(MAX_LINE as u64 + 1).read_until(b'\n', &mut line);
        match read {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        // A line longer than a message may be is no message of Auri's: the conversation is over.
        if line.len() > MAX_LINE {
            break;
        }
        let Some(message) = std::str::from_utf8(&line).ok().and_then(Message::parse) else { continue };
        if message.method.is_none() {
            let asker = message.id.and_then(|id| waiting.lock().unwrap_or_else(PoisonError::into_inner).remove(&id));
            if let Some(asker) = asker {
                let answer = match message.error {
                    Some(refused) => Err(refused),
                    None => Ok(message.result.unwrap_or(Value::Null)),
                };
                let _ = asker.send(answer);
            }
        } else if incoming.send(Incoming::Message(message)).is_err() {
            return;
        }
    }
    // Nobody is answered any more.
    waiting.lock().unwrap_or_else(PoisonError::into_inner).clear();
    let _ = incoming.send(Incoming::Closed);
}

/// Call a handler; one that panics is written down and does not end the add-on.
fn guarded(what: &str, call: impl FnOnce()) {
    if catch_unwind(AssertUnwindSafe(call)).is_err() {
        eprintln!("auri-addon: {what} failed (it panicked); the add-on goes on");
    }
}

impl<S> Addon<S> {
    /// Run the add-on until Auri ends it. Call it last in `main` and return
    /// what it gives.
    #[must_use = "return it from `main`: it tells whoever started the add-on how it ended"]
    pub fn run(mut self) -> ExitCode {
        // Run for what is done once when the add-on is installed or removed, and for nothing else.
        if let Ok(task) = std::env::var("AURI_ADDON_TASK") {
            let then = match task.as_str() {
                "install" => self.on_install.take(),
                "uninstall" => self.on_uninstall.take(),
                _ => None,
            };
            let place = crate::builder::Installing {
                dir: std::env::current_dir().unwrap_or_default(),
                data_dir: std::env::var_os("AURI_ADDON_DATA").filter(|data| !data.is_empty()).map(std::path::PathBuf::from),
            };
            let mut well = true;
            if let Some(then) = then {
                well = catch_unwind(AssertUnwindSafe(|| then(&mut self.state, &place))).is_ok();
            }
            return if well { ExitCode::SUCCESS } else { ExitCode::FAILURE };
        }
        if std::io::stdin().is_terminal() {
            eprintln!("This is an add-on for the Auri screen reader. Auri starts it itself: install it with `auri addon install`.");
            return ExitCode::from(2);
        }
        self.run_on(std::io::BufReader::new(std::io::stdin()), Box::new(std::io::stdout()))
    }

    fn registration(&self, language: &str) -> Registration {
        Registration {
            api: API,
            commands: self.commands.iter().map(|(command, _)| command.declared(language)).collect(),
            events: self.events.iter().map(|(sub, _)| sub.clone()).collect(),
            settings: self.settings.iter().map(|setting| setting.declared(language)).collect(),
            speech_filter: self.on_speech.is_some(),
        }
    }

    /// [`Addon::run`] over any two ends, for tests.
    pub(crate) fn run_on(mut self, input: impl BufRead + Send + 'static, output: Box<dyn Write + Send>) -> ExitCode {
        let waiting: Waiting = Arc::default();
        let (tx, incoming) = mpsc::channel();
        let (for_reader, to_loop) = (waiting.clone(), tx.clone());
        let reader = std::thread::Builder::new().name("auri-addon-reader".into()).spawn(move || read(input, for_reader, to_loop));
        if reader.is_err() {
            eprintln!("auri-addon: could not start reading what Auri says");
            return ExitCode::FAILURE;
        }
        // Auri speaks first.
        let (id, started) = loop {
            match incoming.recv() {
                Ok(Incoming::Message(Message { id: Some(id), method: Some(name), params, .. })) if name == method::INITIALIZE => {
                    match serde_json::from_value::<Initialize>(params) {
                        Ok(started) => break (id, started),
                        Err(e) => {
                            eprintln!("auri-addon: Auri's first message was not understood: {e}");
                            return ExitCode::FAILURE;
                        }
                    }
                }
                Ok(Incoming::Message(_) | Incoming::Wake(_)) => continue,
                Ok(Incoming::Closed) | Err(_) => return ExitCode::FAILURE,
            }
        };
        let registration = self.registration(&started.language);
        let shared = Shared {
            wake: Mutex::new(tx.clone()),
            out: Mutex::new(output),
            waiting,
            next: AtomicU64::new(1),
            settings: Mutex::new(started.settings.clone()),
            defaults: self.settings.iter().map(|s| (s.key.clone(), s.default.clone())).collect(),
            info: started,
        };
        let auri = Auri(Arc::new(shared));
        let answered = match serde_json::to_value(&registration) {
            Ok(value) => auri.write(&Message::answer(id, value)),
            Err(_) => false,
        };
        if !answered {
            // What the add-on brings does not fit a message: Auri is told why it does not start.
            auri.write(&Message::refusal(id, WireError::new("invalid", "the add-on declares more than fits one message")));
            return ExitCode::FAILURE;
        }
        if let Some(start) = self.on_start.as_mut() {
            guarded("on_start", || start(&mut self.state, &auri));
        }
        loop {
            let message = match incoming.recv() {
                Ok(Incoming::Message(message)) => message,
                // The add-on woke itself: handled here, as everything else, one at a time.
                Ok(Incoming::Wake(tag)) => {
                    if let Some(then) = self.on_wake.as_mut() {
                        guarded("on_wake", || then(&mut self.state, &auri, &tag));
                    }
                    continue;
                }
                Ok(Incoming::Closed) | Err(_) => break,
            };
            let Some(name) = message.method.as_deref() else { continue };
            match name {
                method::COMMAND => {
                    let Ok(call) = serde_json::from_value::<CommandCall>(message.params) else { continue };
                    if let Some((_, run)) = self.commands.iter_mut().find(|(command, _)| command.id == call.id) {
                        let press = Press { repeat: call.repeat.max(1) };
                        guarded(&format!("the command {}", call.id), || run(&mut self.state, &auri, press));
                    }
                }
                method::EVENT => {
                    let Ok(note) = serde_json::from_value::<EventNote>(message.params) else { continue };
                    let kind = note.event.kind();
                    for (sub, handle) in self.events.iter_mut().filter(|(sub, _)| sub.kind == kind) {
                        if proto::in_apps(&sub.apps, &note.application) {
                            guarded(&format!("the handler of {kind}"), || handle(&mut self.state, &auri, &note.event));
                        }
                    }
                }
                method::SETTINGS => {
                    let Ok(changed) = serde_json::from_value::<SettingsChanged>(message.params) else { continue };
                    *auri.0.settings.lock().unwrap_or_else(PoisonError::into_inner) = changed.settings;
                    if let Some(then) = self.on_settings.as_mut() {
                        guarded("on_settings", || then(&mut self.state, &auri));
                    }
                }
                method::ANSWER => {
                    let Ok(answer) = serde_json::from_value::<proto::DialogAnswer>(message.params) else { continue };
                    if let Some(then) = self.on_answer.as_mut() {
                        guarded("on_answer", || then(&mut self.state, &auri, &answer));
                    }
                }
                method::SPEECH_FILTER => {
                    let Some(id) = message.id else { continue };
                    let asked = serde_json::from_value::<proto::SpeechFilter>(message.params).ok();
                    let mut decided = Speech::Keep;
                    if let (Some(asked), Some(filter)) = (asked, self.on_speech.as_mut()) {
                        guarded("on_speech", || decided = filter(&mut self.state, &auri, &asked.text));
                    }
                    let text = match decided {
                        Speech::Keep => None,
                        Speech::Replace(text) => Some(text),
                        Speech::Silence => Some(String::new()),
                    };
                    // An answer that does not fit a message leaves the words as they are.
                    let answer = serde_json::to_value(proto::SpeechFiltered { text }).unwrap_or(Value::Null);
                    if !auri.write(&Message::answer(id, answer)) {
                        auri.write(&Message::answer(id, Value::Null));
                    }
                }
                method::SHUTDOWN => break,
                // A question of a newer Auri this add-on does not know: said so, never left waiting.
                other => {
                    if let Some(id) = message.id {
                        auri.write(&Message::refusal(id, WireError::new("invalid", format!("no method {other:?}"))));
                    }
                }
            }
        }
        if let Some(stop) = self.on_stop.as_mut() {
            guarded("on_stop", || stop(&mut self.state, &auri));
        }
        ExitCode::SUCCESS
    }
}
