//! One add-on running: its program started, greeted, listened to, and ended.
//!
//! An add-on can do nothing to Auri but through what it writes, and what
//! it writes is bounded: a line no longer than a message may be, and no
//! more lines a second than [`RATE`]. One that does not answer the greeting
//! in time is ended. One that ends by itself is told of ([`FromAddon::Exited`]).

use auri_addon::proto::{self, method, Initialize, Message, Registration, WireError, MAX_LINE};
use serde_json::Value;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

/// How long an add-on may take to answer Auri's greeting.
pub const GREETING_WAIT: Duration = Duration::from_secs(5);
/// How long an add-on has to end once it is told to.
pub const STOP_GRACE: Duration = Duration::from_millis(500);
/// Messages of Auri's an add-on may leave unread before further ones are dropped.
const TO_ADDON: usize = 256;
/// Lines an add-on may write in a burst, and per second after it.
const RATE: f64 = 200.0;
/// The longest line of an add-on's that is put into the log.
const MAX_LOG_LINE: usize = 400;
/// Lines of an add-on's standard error put into the log in a burst, and per second after it.
const LOG_BURST: f64 = 200.0;
const LOG_RATE: f64 = 20.0;
/// How often a program that was just written is tried again when the system says it is still being written.
const SPAWN_TRIES: u32 = 5;

/// What an add-on did.
#[derive(Debug)]
pub enum FromAddon {
    /// It told Auri something.
    Tell { method: String, params: Value },
    /// It asked Auri something: answered with `answerer`.
    Ask { id: u64, method: String, params: Value, answerer: Answerer },
    /// It wrote a line that is no message (to standard error, or a stray line): for the log.
    Log(String),
    /// Its program ended. `asked`: because Auri ended it.
    Exited { asked: bool },
}

/// Which add-on did something: its identifier, and which start of it (one
/// started again is another, and what the one before still had to say is
/// not taken for its own).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub addon: String,
    pub instance: u64,
}

/// Something an add-on did, and which.
#[derive(Debug)]
pub struct Note {
    pub from: Source,
    pub what: FromAddon,
}

impl Source {
    fn note(&self, what: FromAddon) -> Note {
        Note { from: self.clone(), what }
    }
}

/// Why an add-on did not start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartError {
    /// Its program could not be started: the system's words.
    Spawn(String),
    /// It did not answer the greeting in time, or ended instead.
    NoAnswer,
    /// It answered the greeting with something that cannot be used: why.
    Refused(String),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::Spawn(why) => write!(f, "its program could not be started: {why}"),
            StartError::NoAnswer => f.write_str("its program did not answer Auri"),
            StartError::Refused(why) => write!(f, "what it declares cannot be used: {why}"),
        }
    }
}

/// How Auri asks an add-on something and waits for the answer: one
/// question at a time, and never for long.
#[derive(Debug)]
pub struct Asking {
    to: mpsc::Sender<Message>,
    /// The question that waits for its answer: its number, and where the answer goes.
    waiting: std::sync::Mutex<Option<(u64, std::sync::mpsc::SyncSender<Value>)>>,
    /// The number of the last question; the greeting was 0.
    last: std::sync::atomic::AtomicU64,
    /// Questions in a row that were not answered in time, and until when no more are asked.
    slow: std::sync::Mutex<(u32, Option<Instant>)>,
}

/// After this many questions in a row without an answer in time, an add-on is not asked for a while.
const SLOW_ANSWERS: u32 = 3;
const NOT_ASKED_FOR: Duration = Duration::from_secs(10);

impl Asking {
    /// Ask the add-on `method`, and wait up to `wait` for what it
    /// answers. `None` when it does not answer in time, or is not asked
    /// because it did not several times over. This waits where it is
    /// called: not for a task that must keep the runtime going.
    pub fn ask(&self, method: &str, params: Value, wait: Duration) -> Option<Value> {
        if self.slow.lock().ok()?.1.is_some_and(|until| Instant::now() < until) {
            return None;
        }
        let id = self.last.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let (answer, answered) = std::sync::mpsc::sync_channel(1);
        *self.waiting.lock().ok()? = Some((id, answer));
        let got = match self.to.try_send(Message::request(id, method, params)) {
            Ok(()) => answered.recv_timeout(wait).ok(),
            Err(_) => None,
        };
        *self.waiting.lock().ok()? = None;
        let mut slow = self.slow.lock().ok()?;
        *slow = match (&got, slow.0 + 1) {
            (Some(_), _) => (0, None),
            (None, missed) if missed >= SLOW_ANSWERS => (0, Some(Instant::now() + NOT_ASKED_FOR)),
            (None, missed) => (missed, None),
        };
        got
    }

    /// The add-on answered the question numbered `id`.
    fn answered(&self, id: u64, result: Value) {
        if let Ok(waiting) = self.waiting.lock() {
            if let Some((_, answer)) = waiting.as_ref().filter(|(asked, _)| *asked == id) {
                let _ = answer.try_send(result);
            }
        }
    }
}

/// An add-on that runs. Dropped, its program is ended.
#[derive(Debug)]
pub struct Running {
    pub registration: Registration,
    pub instance: u64,
    /// The way to ask it something and wait for the answer.
    pub asking: std::sync::Arc<Asking>,
    /// Opened when whoever started the add-on is ready to hear of it.
    gate: watch::Sender<bool>,
    to: mpsc::Sender<Message>,
    stop: Option<oneshot::Sender<()>>,
    ended: Option<oneshot::Receiver<()>>,
    pub started: Instant,
}

impl Running {
    /// Whoever started the add-on knows it now: what it does is told from
    /// here on, what it did meanwhile first.
    pub fn listen(&self) {
        self.gate.send_replace(true);
    }

    /// Tell the add-on something. False when it has left too much unread, or is gone.
    pub fn tell(&self, method: &str, params: Value) -> bool {
        self.to.try_send(Message::notification(method, params)).is_ok()
    }

    /// End the add-on: it is told, given a moment, and then ended. Returns
    /// once its program is gone.
    pub async fn stop(mut self) {
        let _ = self.to.try_send(Message::notification(method::SHUTDOWN, Value::Null));
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(ended) = self.ended.take() {
            let _ = tokio::time::timeout(STOP_GRACE * 4, ended).await;
        }
    }
}

/// Answers one add-on's questions from wherever the answer is found.
#[derive(Clone, Debug)]
pub struct Answerer(mpsc::Sender<Message>);

impl Answerer {
    pub fn answer(&self, id: u64, result: Result<Value, WireError>) {
        let message = match result {
            Ok(value) => Message::answer(id, value),
            Err(refused) => Message::refusal(id, refused),
        };
        let _ = self.0.try_send(message);
    }
}

/// What an add-on wrote next.
enum Line {
    Text(String),
    /// A line longer than a message may be: it was read to its end and not kept.
    TooLong,
    /// It writes no more.
    End,
}

/// The next line, of at most [`MAX_LINE`] bytes. What is no UTF-8 in it is replaced.
async fn line_of<R: AsyncBufRead + Unpin>(reader: &mut R) -> Line {
    let mut line = Vec::new();
    match (&mut *reader).take(MAX_LINE as u64 + 1).read_until(b'\n', &mut line).await {
        Ok(n) if n > 0 && line.len() <= MAX_LINE => Line::Text(String::from_utf8_lossy(&line).into_owned()),
        Ok(n) if n > 0 => {
            while !line.ends_with(b"\n") {
                line.clear();
                match (&mut *reader).take(MAX_LINE as u64).read_until(b'\n', &mut line).await {
                    Ok(n) if n > 0 => {}
                    _ => return Line::End,
                }
            }
            Line::TooLong
        }
        _ => Line::End,
    }
}

fn busy() -> WireError {
    WireError::new("busy", "Auri has too much to do")
}

fn for_log(line: &str) -> String {
    let plain: String = line.trim_end().chars().map(|c| if c.is_control() { ' ' } else { c }).take(MAX_LOG_LINE).collect();
    plain
}

/// What an add-on declares, checked: `Err` says what cannot be used.
pub fn check(registration: &Registration) -> Result<(), String> {
    if registration.api > proto::API || registration.api < proto::API_BACK_COMPAT_TO {
        return Err(format!("it speaks version {} of the add-on interface, this Auri version {}", registration.api, proto::API));
    }
    if registration.commands.len() > 100 || registration.settings.len() > 50 || registration.events.len() > 50 {
        return Err("it declares too much".into());
    }
    let short = |text: &str, max: usize| text.chars().count() <= max && !text.chars().any(char::is_control);
    for (i, command) in registration.commands.iter().enumerate() {
        if !proto::is_identifier(&command.id) {
            return Err(format!("{:?} cannot name a command", command.id));
        }
        if registration.commands[..i].iter().any(|c| c.id == command.id) {
            return Err(format!("the command {:?} is declared twice", command.id));
        }
        if command.name.trim().is_empty() || !short(&command.name, 100) || !short(&command.description, 400) {
            return Err(format!("the command {:?} has no name, or too long a one", command.id));
        }
        if command.gestures.len() > 4 || command.apps.len() > 20 || !command.gestures.iter().chain(&command.apps).all(|g| short(g, 100)) {
            return Err(format!("the command {:?} names too many keys or applications", command.id));
        }
    }
    for sub in &registration.events {
        if !proto::event::ALL.iter().any(|(kind, _)| *kind == sub.kind) {
            return Err(format!("{:?} is no kind of event", sub.kind));
        }
        if sub.apps.len() > 20 || !sub.apps.iter().all(|a| short(a, 100)) {
            return Err("an event names too many applications".into());
        }
    }
    for (i, setting) in registration.settings.iter().enumerate() {
        let key_ok = !setting.key.is_empty()
            && setting.key.len() <= 48
            && setting.key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
        if !key_ok || registration.settings[..i].iter().any(|s| s.key == setting.key) {
            return Err(format!("{:?} cannot name a setting, or names two", setting.key));
        }
        if setting.label.trim().is_empty() || !short(&setting.label, 100) || !short(&setting.description, 400) {
            return Err(format!("the setting {:?} has no label, or too long a one", setting.key));
        }
        if let proto::SettingKind::Choice { choices } = &setting.kind {
            if choices.is_empty() || choices.len() > 50 || !choices.iter().all(|c| short(&c.value, 100) && short(&c.label, 100) && !c.label.is_empty()) {
                return Err(format!("the setting {:?} has no choices, or too many", setting.key));
            }
        }
        if !crate::settings::fits(setting, &setting.default) {
            return Err(format!("the default of the setting {:?} is not a value it can have", setting.key));
        }
    }
    Ok(())
}

/// Write Auri's messages to the add-on, one a line, until either end is gone.
async fn write(mut stdin: ChildStdin, mut from: mpsc::Receiver<Message>) {
    while let Some(message) = from.recv().await {
        let Some(mut line) = message.line() else { continue };
        line.push('\n');
        if stdin.write_all(line.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
            break;
        }
    }
}

/// Read what the add-on writes until its end closes, and hand it on.
/// `_closed` is let go of then: whoever watches the program hears of it.
async fn read(
    mut stdout: BufReader<ChildStdout>,
    from: Source,
    events: mpsc::Sender<Note>,
    mut gate: watch::Receiver<bool>,
    answerer: Answerer,
    asking: std::sync::Arc<Asking>,
    _closed: oneshot::Sender<()>,
) {
    let _ = gate.wait_for(|open| *open).await;
    let (mut allowance, mut last, mut dropped) = (RATE, Instant::now(), 0u64);
    loop {
        let line = match line_of(&mut stdout).await {
            Line::Text(line) => line,
            Line::TooLong => {
                tracing::warn!(addon = %from.addon, "an add-on wrote a line longer than a message may be: it is passed over");
                continue;
            }
            Line::End => return,
        };
        let now = Instant::now();
        allowance = (allowance + now.duration_since(last).as_secs_f64() * RATE).min(RATE);
        last = now;
        if allowance < 1.0 {
            dropped += 1;
            if dropped == 1 || dropped.is_multiple_of(1000) {
                tracing::warn!(addon = %from.addon, dropped, "an add-on writes faster than Auri reads it: what is too much is dropped");
            }
            // A question is answered all the same, so that the add-on does not wait for nothing.
            if let Some(Message { id: Some(id), method: Some(_), .. }) = Message::parse(&line) {
                answerer.answer(id, Err(busy()));
            }
            continue;
        }
        allowance -= 1.0;
        let event = match Message::parse(&line) {
            Some(Message { id: Some(id), method: Some(method), params, .. }) => FromAddon::Ask { id, method, params, answerer: answerer.clone() },
            Some(Message { id: None, method: Some(method), params, .. }) => FromAddon::Tell { method, params },
            // An answer: to what Auri asked and still waits for, or to nothing.
            Some(Message { id: Some(id), method: None, result, .. }) => {
                asking.answered(id, result.unwrap_or(Value::Null));
                continue;
            }
            Some(_) => continue,
            None if line.trim().is_empty() => continue,
            None => FromAddon::Log(for_log(&line)),
        };
        if events.send(from.note(event)).await.is_err() {
            return;
        }
    }
}

/// Put what the add-on writes to standard error into the log's way. It
/// is read for as long as the add-on writes, so that writing never fails
/// the add-on; of what comes faster than a log is read, only so much is kept.
async fn read_errors(stderr: tokio::process::ChildStderr, from: Source, events: mpsc::Sender<Note>) {
    let mut stderr = BufReader::new(stderr);
    let (mut allowance, mut last, mut full) = (LOG_BURST, Instant::now(), false);
    loop {
        let line = match line_of(&mut stderr).await {
            Line::Text(line) => line,
            Line::TooLong => continue,
            Line::End => return,
        };
        let now = Instant::now();
        allowance = (allowance + now.duration_since(last).as_secs_f64() * LOG_RATE).min(LOG_BURST);
        last = now;
        if line.trim().is_empty() {
            continue;
        }
        if allowance < 1.0 {
            if !std::mem::replace(&mut full, true) {
                tracing::warn!(addon = %from.addon, "an add-on writes more to its log than Auri keeps: some of it is left out");
            }
            continue;
        }
        (allowance, full) = (allowance - 1.0, false);
        // With nobody left to keep a log, it is read on all the same.
        let _ = events.send(from.note(FromAddon::Log(for_log(&line)))).await;
    }
}

/// Wait until the program ends, or end it once Auri says so.
async fn supervise(
    mut child: Child,
    stop: oneshot::Receiver<()>,
    ended: oneshot::Sender<()>,
    from: Source,
    events: mpsc::Sender<Note>,
    mut gate: watch::Receiver<bool>,
    mut closed: oneshot::Receiver<()>,
) {
    let mut heard_out = false;
    let asked = tokio::select! {
        _ = child.wait() => false,
        // Told to stop, or nobody holds the add-on any more.
        _ = stop => {
            if tokio::time::timeout(STOP_GRACE, child.wait()).await.is_err() {
                let _ = child.kill().await;
            }
            true
        }
        // It closed what it speaks to Auri through: it can tell Auri nothing
        // any more, and one that still ran would be listed as working.
        _ = &mut closed => {
            heard_out = true;
            if tokio::time::timeout(STOP_GRACE, child.wait()).await.is_err() {
                tracing::warn!(addon = %from.addon, "an add-on closed its output and went on running: it is ended");
                let _ = child.kill().await;
            }
            false
        }
    };
    let _ = ended.send(());
    let _ = gate.wait_for(|open| *open).await;
    // What it wrote before it ended is heard before its end is.
    if !heard_out {
        let _ = tokio::time::timeout(STOP_GRACE, closed).await;
    }
    let _ = events.send(from.note(FromAddon::Exited { asked })).await;
}

/// Start the add-on whose program is `program`, in its directory `dir`, and
/// greet it with `hello`. What it does from then on comes on `events`,
/// as of this `instance` of the add-on.
pub async fn start(program: &Path, dir: &Path, hello: Initialize, instance: u64, events: mpsc::Sender<Note>) -> Result<Running, StartError> {
    let from = Source { addon: hello.id.clone(), instance };
    let mut tries = 0;
    let mut child = loop {
        let spawned = Command::new(program)
            .current_dir(dir)
            .env("AURI_ADDON", &from.addon)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn();
        match spawned {
            Ok(child) => break child,
            // A program installed this moment: another program that was being started
            // while it was written may still hold it open for a moment.
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < SPAWN_TRIES => {
                tries += 1;
                tokio::time::sleep(Duration::from_millis(20 * u64::from(tries))).await;
            }
            Err(e) => return Err(StartError::Spawn(e.to_string())),
        }
    };
    let (Some(mut stdin), Some(stdout), Some(stderr)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else {
        return Err(StartError::Spawn("its input and output could not be taken".into()));
    };
    tokio::spawn(read_errors(stderr, from.clone(), events.clone()));
    let mut stdout = BufReader::new(stdout);
    let greeted = async {
        let greeting = Message::request(0, method::INITIALIZE, serde_json::to_value(&hello).unwrap_or(Value::Null));
        let mut line = greeting.line().ok_or(StartError::Refused("Auri's greeting is too long".into()))?;
        line.push('\n');
        stdin.write_all(line.as_bytes()).await.map_err(|_| StartError::NoAnswer)?;
        stdin.flush().await.map_err(|_| StartError::NoAnswer)?;
        loop {
            let line = match line_of(&mut stdout).await {
                Line::Text(line) => line,
                Line::TooLong => continue,
                Line::End => return Err(StartError::NoAnswer),
            };
            match Message::parse(&line) {
                Some(Message { id: Some(0), method: None, result: Some(result), .. }) => {
                    return serde_json::from_value::<Registration>(result).map_err(|e| StartError::Refused(e.to_string()));
                }
                Some(Message { id: Some(0), method: None, error, .. }) => {
                    return Err(StartError::Refused(error.map_or_else(|| "no answer".to_string(), |e| e.message)));
                }
                // What it says before it answers is not listened to yet.
                _ => continue,
            }
        }
    };
    // The program is ended with `child` when this returns early.
    let registration = tokio::time::timeout(GREETING_WAIT, greeted).await.map_err(|_| StartError::NoAnswer)??;
    check(&registration).map_err(StartError::Refused)?;
    let (to, outgoing) = mpsc::channel(TO_ADDON);
    let (stop, stopped) = oneshot::channel();
    let (ended, has_ended) = oneshot::channel();
    tokio::spawn(write(stdin, outgoing));
    let (gate, gated) = watch::channel(false);
    let (closing, closed) = oneshot::channel();
    let asking = std::sync::Arc::new(Asking {
        to: to.clone(),
        waiting: std::sync::Mutex::new(None),
        last: std::sync::atomic::AtomicU64::new(0),
        slow: std::sync::Mutex::new((0, None)),
    });
    tokio::spawn(read(stdout, from.clone(), events.clone(), gated.clone(), Answerer(to.clone()), asking.clone(), closing));
    tokio::spawn(supervise(child, stopped, ended, from, events, gated, closed));
    Ok(Running { registration, instance, asking, gate, to, stop: Some(stop), ended: Some(has_ended), started: Instant::now() })
}
