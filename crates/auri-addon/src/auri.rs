//! The add-on's way to Auri: what it tells Auri to do, and what it asks.

use crate::proto::{self, method, Message, SayPriority, WireError};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::Duration;

/// How long Auri may take to answer a question.
const ANSWER_WAIT: Duration = Duration::from_secs(5);

/// Why a question to Auri brought no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Auri refused: the manifest does not ask for the permission
    /// (`denied`), or it is not possible now (`unavailable`, `busy`).
    Refused(WireError),
    /// Auri is gone, or did not answer in time.
    Lost,
    /// The question was not asked: it is longer than one message may be
    /// ([`proto::MAX_LINE`] bytes, with all it holds).
    TooLong,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Refused(why) => write!(f, "Auri refused: {why}"),
            Error::Lost => f.write_str("Auri did not answer"),
            Error::TooLong => f.write_str("the question is longer than one message may be"),
        }
    }
}

impl std::error::Error for Error {}

/// Where the answers to the add-on's questions are waited for.
pub(crate) type Waiting = Arc<Mutex<HashMap<u64, mpsc::Sender<Result<Value, WireError>>>>>;

/// What reaches the add-on's loop.
pub(crate) enum Incoming {
    Message(Message),
    /// The add-on woke itself ([`Auri::wake`]).
    Wake(String),
    /// Auri closed its end: the add-on ends.
    Closed,
}

pub(crate) struct Shared {
    /// The way into the add-on's own loop.
    pub(crate) wake: Mutex<mpsc::Sender<Incoming>>,
    pub(crate) out: Mutex<Box<dyn Write + Send>>,
    pub(crate) waiting: Waiting,
    pub(crate) next: AtomicU64,
    pub(crate) settings: Mutex<BTreeMap<String, Value>>,
    /// What each setting is when the user has not changed it.
    pub(crate) defaults: BTreeMap<String, Value>,
    pub(crate) info: proto::Initialize,
}

/// Auri, as an add-on sees it. Every handler is given one; it can be cloned
/// and taken to another thread.
#[derive(Clone)]
pub struct Auri(pub(crate) Arc<Shared>);

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Auri {
    fn write_line(&self, line: &str) -> bool {
        let mut out = locked(&self.0.out);
        writeln!(out, "{line}").and_then(|()| out.flush()).is_ok()
    }

    pub(crate) fn write(&self, message: &Message) -> bool {
        message.line().is_some_and(|line| self.write_line(&line))
    }

    /// Tell Auri something no answer is waited for. A message longer than
    /// one may be ([`proto::MAX_LINE`] bytes) is not sent: Auri would end
    /// an add-on that sent one. A line in Auri's log says so.
    fn tell(&self, method: &str, params: Value) {
        match Message::notification(method, params).line() {
            Some(line) => {
                self.write_line(&line);
            }
            None => eprintln!("{method}: not sent, it is longer than one message may be ({} bytes)", proto::MAX_LINE),
        }
    }

    pub(crate) fn ask<T: serde::de::DeserializeOwned>(&self, method: &str, params: Value) -> Result<T, Error> {
        let id = self.0.next.fetch_add(1, Ordering::Relaxed);
        let Some(line) = Message::request(id, method, params).line() else { return Err(Error::TooLong) };
        let (answer, answered) = mpsc::channel();
        locked(&self.0.waiting).insert(id, answer);
        if !self.write_line(&line) {
            locked(&self.0.waiting).remove(&id);
            return Err(Error::Lost);
        }
        let got = answered.recv_timeout(ANSWER_WAIT);
        locked(&self.0.waiting).remove(&id);
        match got {
            Ok(Ok(value)) => serde_json::from_value(value).map_err(|_| Error::Lost),
            Ok(Err(refused)) => Err(Error::Refused(refused)),
            Err(_) => Err(Error::Lost),
        }
    }

    /// Say `text` after what Auri is saying now. As all that is sent to
    /// Auri, a text that does not fit one message ([`proto::MAX_LINE`]
    /// bytes) is not sent.
    pub fn say(&self, text: &str) {
        self.say_with(text, SayPriority::Queued);
    }

    /// Say `text` at once, cutting off what Auri is saying: for the answer
    /// to a key the user pressed.
    pub fn say_now(&self, text: &str) {
        self.say_with(text, SayPriority::Now);
    }

    /// Say `text` when you choose: see [`SayPriority`].
    pub fn say_with(&self, text: &str, priority: SayPriority) {
        self.tell(method::SAY, json!({ "text": text, "priority": priority }));
    }

    /// Stop what Auri is saying.
    pub fn stop_speech(&self) {
        self.tell(method::STOP_SPEECH, Value::Null);
    }

    /// Show `text` on the braille display for a moment, as Auri shows its own messages.
    pub fn braille(&self, text: &str) {
        self.tell(method::BRAILLE, json!({ "text": text }));
    }

    /// Play a tone of `hz` hertz for `ms` milliseconds.
    pub fn beep(&self, hz: f64, ms: u32) {
        self.tell(method::BEEP, json!({ "hz": hz, "ms": ms }));
    }

    /// [`Auri::beep`], as loud as `volume`: from 0 to 1, where 0.5 is as
    /// loud as Auri's own beeps.
    pub fn beep_at(&self, hz: f64, ms: u32, volume: f64) {
        self.tell(method::BEEP, json!({ "hz": hz, "ms": ms, "volume": volume }));
    }

    /// Have the handler given to `Addon::on_wake` called with `tag`, on the
    /// add-on's own loop, where it can change what the add-on remembers.
    /// For a thread of the add-on that has something to hand over (a
    /// download that ended, an answer that arrived). NVDA's `wx.CallAfter`.
    pub fn wake(&self, tag: &str) {
        let _ = locked(&self.0.wake).send(Incoming::Wake(tag.to_string()));
    }

    /// [`Auri::wake`], once `after` has passed: a timer. NVDA's `wx.CallLater`.
    pub fn wake_after(&self, after: Duration, tag: &str) {
        let (auri, tag) = (self.clone(), tag.to_string());
        let started = std::thread::Builder::new().name("auri-addon-timer".into()).spawn(move || {
            std::thread::sleep(after);
            auri.wake(&tag);
        });
        if started.is_err() {
            eprintln!("auri-addon: no timer could be started");
        }
    }

    /// Write a line into Auri's log (see it with `auri --log-level info`).
    pub fn log(&self, text: &str) {
        self.tell(method::LOG, json!({ "text": text }));
    }

    /// What has the focus. Needs the permission `screen`.
    pub fn focus(&self) -> Result<Option<proto::Object>, Error> {
        self.ask::<proto::FocusAnswer>(method::FOCUS, Value::Null).map(|answer| answer.object)
    }

    /// The text on the clipboard; `None` when it holds none. Needs the permission `clipboard`.
    pub fn clipboard(&self) -> Result<Option<String>, Error> {
        self.ask::<proto::ClipboardAnswer>(method::CLIPBOARD_GET, Value::Null).map(|answer| answer.text)
    }

    /// Put `text` on the clipboard. Needs the permission `clipboard`.
    pub fn set_clipboard(&self, text: &str) -> Result<bool, Error> {
        self.ask::<proto::Done>(method::CLIPBOARD_SET, json!({ "text": text })).map(|done| done.done)
    }

    /// Run one of Auri's own commands (`read.time`, `speech.stop`; `auri
    /// command list` names them all), as if its key were pressed. False
    /// when there is no such command. Needs the permission `commands`.
    pub fn run_command(&self, id: &str) -> Result<bool, Error> {
        self.ask::<proto::Done>(method::COMMAND_RUN, json!({ "id": id, "repeat": 1 })).map(|done| done.done)
    }

    /// Show `text` in a window of Auri's, to be read at leisure with the
    /// arrow keys; `title` is the window's.
    pub fn show_message(&self, title: &str, text: &str) -> Result<bool, Error> {
        self.ask::<proto::Done>(method::MESSAGE, json!({ "title": title, "text": text })).map(|done| done.done)
    }

    /// The language of Auri's own words: `en`, `tr`.
    pub fn language(&self) -> String {
        self.0.info.language.clone()
    }

    /// `english`, or the text given for Auri's language among `others`
    /// (each a language and its text): `auri.tr("Hello", &[("tr", "Merhaba")])`.
    pub fn tr<'a>(&self, english: &'a str, others: &[(&str, &'a str)]) -> &'a str {
        let language = self.language();
        others.iter().find(|(code, _)| *code == language).map_or(english, |(_, text)| text)
    }

    /// The add-on's identifier, as its manifest names it.
    pub fn id(&self) -> String {
        self.0.info.id.clone()
    }

    /// Where the add-on is installed: the files it came with are here.
    pub fn dir(&self) -> PathBuf {
        PathBuf::from(&self.0.info.dir)
    }

    /// Where the add-on keeps files of its own (a cache, what it learned,
    /// what the user made with it): a folder only the user can read, which
    /// stays when the add-on is updated and goes when it is removed.
    /// [`Auri::dir`] is replaced with every update. `None` from an Auri too
    /// old to have one.
    pub fn data_dir(&self) -> Option<PathBuf> {
        Some(&self.0.info.data).filter(|data| !data.is_empty()).map(PathBuf::from)
    }

    /// The version of the Auri that runs the add-on.
    pub fn auri_version(&self) -> String {
        self.0.info.auri.clone()
    }

    /// One of the add-on's settings, as it is now: the user's value, or its default.
    pub fn setting(&self, key: &str) -> Option<Value> {
        locked(&self.0.settings).get(key).or_else(|| self.0.defaults.get(key)).cloned()
    }

    /// A setting that is on or off; off when there is none of that name.
    pub fn setting_on(&self, key: &str) -> bool {
        self.setting(key).and_then(|v| v.as_bool()).unwrap_or(false)
    }

    /// A setting that is a number; 0 when there is none of that name.
    pub fn setting_number(&self, key: &str) -> i64 {
        self.setting(key).and_then(|v| v.as_i64()).unwrap_or(0)
    }

    /// A setting that is a number with digits after the point; 0 when there is none of that name.
    pub fn setting_decimal(&self, key: &str) -> f64 {
        self.setting(key).and_then(|v| v.as_f64()).unwrap_or(0.0)
    }

    /// A setting that is a text or one of several values; empty when there is none of that name.
    pub fn setting_text(&self, key: &str) -> String {
        self.setting(key).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
    }

    /// Change one of the add-on's settings: Auri keeps it and shows it in
    /// the add-on's settings from now on. False when Auri did not take it
    /// (no such setting, or not a value it can have).
    pub fn set_setting(&self, key: &str, value: impl Into<Value>) -> Result<bool, Error> {
        let value = value.into();
        let done = self.ask::<proto::Done>(method::SETTING_SET, json!({ "key": key, "value": value }))?.done;
        if done {
            locked(&self.0.settings).insert(key.to_string(), value);
        }
        Ok(done)
    }
}
