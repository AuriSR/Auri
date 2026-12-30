//! The Screen Curtain in an X11 session, and in GNOME: the gamma ramps of
//! every CRTC set to zero, through the X server or through GNOME's compositor.
//!
//! Windows' Magnification API makes the screen black for as long as NVDA
//! lives. Here the ramps are a setting of the display, which no window
//! can cover and which leaves the pointer and clicks alone, but which
//! nothing takes back when the process that set it dies. So the ramps found
//! are kept three ways: by the curtain's thread, which puts them back when
//! the curtain is lifted; by a guard process with a connection of its own,
//! which puts them back once Auri's end of its pipe closes; and in a record
//! under the runtime directory, which the next start of Auri reads should
//! both have been killed together.
//!
//! Programs that tint the screen at night rewrite the ramps on a timer,
//! which would lift the curtain without a sound: the thread checks them
//! every second and whenever the screens change, and sets them back to black.
//! What such a program set last is what is put back in the end. Every CRTC
//! with ramps is set, those that show nothing too, so that a monitor
//! plugged in later is black from its first frame.

use super::screen_curtain_ramps::{self as ramps, Crtc, Display, Problem, Saved};
use auri_core::HostNews;
use futures_util::future::BoxFuture;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;

/// How often the ramps are looked at.
const CHECK: Duration = Duration::from_secs(1);
/// How often changes of the screens are looked for.
const LOOK: Duration = Duration::from_millis(250);
/// How long the display, and the guard, may take to answer.
const ANSWER: Duration = Duration::from_secs(3);

/// The Screen Curtain of the display Auri runs on.
pub struct RampCurtain(Arc<Inner>);

struct Inner {
    display: String,
    record: PathBuf,
    news: UnboundedSender<HostNews>,
    kept: Mutex<Option<Keeper>>,
    /// A thread that did not answer in time, still waiting for the display.
    late: Mutex<Option<mpsc::Receiver<()>>>,
}

impl RampCurtain {
    /// The curtain of `display`, named as `DISPLAY` names it or [`super::mutter_ramps::NAME`]; `None` without a runtime directory to keep its record in.
    pub fn new(display: &str, news: UnboundedSender<HostNews>) -> Option<RampCurtain> {
        let record = ramps::record_path(display)?;
        let inner = Inner { display: display.into(), record, news, kept: Mutex::new(None), late: Mutex::new(None) };
        Some(RampCurtain(Arc::new(inner)))
    }
}

impl auri_core::Curtain for RampCurtain {
    fn raise(&self) -> BoxFuture<'static, bool> {
        let inner = self.0.clone();
        Box::pin(async move { tokio::task::spawn_blocking(move || inner.raise()).await.unwrap_or(false) })
    }

    fn lower(&self) -> BoxFuture<'static, ()> {
        let inner = self.0.clone();
        Box::pin(async move {
            let _ = tokio::task::spawn_blocking(move || inner.lower()).await;
        })
    }
}

impl Inner {
    fn raise(&self) -> bool {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        // Up, unless its thread ended since (the curtain was lost).
        if let Some(keeper) = kept.as_ref() {
            if matches!(keeper.done.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                return true;
            }
            *kept = None;
        }
        let mut late = self.late.lock().unwrap_or_else(PoisonError::into_inner);
        if late.as_ref().is_some_and(|done| matches!(done.try_recv(), Err(mpsc::TryRecvError::Empty))) {
            tracing::warn!("the display has not answered for the Screen Curtain asked for before");
            return false;
        }
        *late = None;
        let (ready_tx, ready) = mpsc::channel();
        let (stop, stopped) = mpsc::channel();
        let (done_tx, done) = mpsc::channel();
        let (display, record, news) = (self.display.clone(), self.record.clone(), self.news.clone());
        let spawned = std::thread::Builder::new().name("auri-curtain".into()).spawn(move || {
            keep(&display, record, ready_tx, &stopped, &news);
            let _ = done_tx.send(());
        });
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "the Screen Curtain's thread could not start");
            return false;
        }
        match ready.recv_timeout(ANSWER) {
            Ok(Ok(())) => {
                *kept = Some(Keeper { stop, done });
                true
            }
            Ok(Err(why)) => {
                tracing::warn!("the Screen Curtain could not be raised: {why}");
                false
            }
            Err(_) => {
                tracing::warn!("the display did not answer within {} s for the Screen Curtain", ANSWER.as_secs());
                drop(stop);
                *late = Some(done);
                false
            }
        }
    }

    fn lower(&self) {
        let Some(keeper) = self.kept.lock().unwrap_or_else(PoisonError::into_inner).take() else { return };
        let _ = keeper.stop.send(());
        if keeper.done.recv_timeout(ANSWER).is_err() {
            tracing::warn!("the display did not answer as the Screen Curtain was lifted; it is lifted once it answers, or by its guard");
            *self.late.lock().unwrap_or_else(PoisonError::into_inner) = Some(keeper.done);
        }
    }
}

/// The thread that keeps a curtain up: told to stop, or gone.
struct Keeper {
    stop: mpsc::Sender<()>,
    done: mpsc::Receiver<()>,
}

/// Raise the curtain, keep it up until told to stop, then lift it.
fn keep(display: &str, record: PathBuf, ready: mpsc::Sender<Result<(), String>>, stop: &mpsc::Receiver<()>, news: &UnboundedSender<HostNews>) {
    let mut curtain = match Curtain::open(display, record) {
        Ok(curtain) => curtain,
        Err(why) => {
            let _ = ready.send(Err(why));
            return;
        }
    };
    if let Err(why) = curtain.raise() {
        curtain.end();
        let _ = ready.send(Err(why));
        return;
    }
    if ready.send(Ok(())).is_err() {
        // Asked for too late: nobody holds it.
        return curtain.end();
    }
    let lost = curtain.watch(stop);
    curtain.end();
    if let Some(why) = lost {
        tracing::warn!("Screen Curtain lifted: {why}");
        let _ = news.send(HostNews::CurtainLost);
    }
}

/// A raised curtain: its display, the ramps found, and its guard.
struct Curtain {
    screens: Box<dyn Display>,
    display: String,
    record: PathBuf,
    token: String,
    saved: Saved,
    guard: Option<Guard>,
}

impl Curtain {
    fn open(display: &str, record: PathBuf) -> Result<Curtain, String> {
        let screens = ramps::connect(display)?;
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
        let token = format!("{:x}{nanos:x}", std::process::id());
        Ok(Curtain { screens, display: display.into(), record, token, saved: Saved::new(), guard: None })
    }

    /// Save the ramps, start the guard, and set every CRTC black. What was
    /// done is undone by `end`, should a step fail.
    fn raise(&mut self) -> Result<(), String> {
        let crtcs = self.look(false)?;
        for crtc in crtcs.iter().filter(|(_, c)| c.size > 0).map(|(crtc, _)| *crtc) {
            self.save(crtc).map_err(|e| words(crtc, e))?;
        }
        if self.saved.is_empty() {
            return Err("the display has no gamma ramps to set".into());
        }
        ramps::write_record(&self.record, &self.token, &self.display, &self.saved)
            .map_err(|e| format!("there is nowhere to keep the screen's gamma ramps: {e}"))?;
        self.guard = Some(Guard::start(self)?);
        for crtc in self.saved.keys() {
            self.screens.set(*crtc, &ramps::black(crtcs[crtc].size)).map_err(|e| words(*crtc, e))?;
        }
        for crtc in self.saved.keys() {
            if !self.screens.read(*crtc).is_ok_and(|r| ramps::is_black(&r)) {
                return Err(format!("the display did not keep the gamma ramps of CRTC {crtc} at zero"));
            }
        }
        self.screens.changed().map(|_| ())
    }

    /// The CRTCs as they are; refused where one that shows a picture has no ramps.
    fn look(&mut self, anew: bool) -> Result<BTreeMap<u32, Crtc>, String> {
        let crtcs = self.screens.crtcs(anew)?;
        match crtcs.iter().find(|(_, c)| c.lit && c.size == 0) {
            Some((crtc, _)) => Err(format!("CRTC {crtc} shows a picture and has no gamma ramps to set")),
            None => Ok(crtcs),
        }
    }

    fn save(&mut self, crtc: u32) -> Result<(), Problem> {
        let found = self.screens.read(crtc)?;
        let kept = if ramps::is_black(&found) { ramps::linear(found[0].len()) } else { found };
        self.saved.insert(crtc, kept);
        Ok(())
    }

    /// Keep the screen black until told to stop; why it could not be, when it was lost.
    fn watch(&mut self, stop: &mpsc::Receiver<()>) -> Option<String> {
        let mut next = Instant::now() + CHECK;
        loop {
            match stop.recv_timeout(LOOK) {
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                _ => return None,
            }
            let changed = match self.screens.changed() {
                Ok(changed) => changed,
                Err(why) => return Some(why),
            };
            let due = Instant::now() >= next;
            if changed || due {
                if let Err(why) = self.enforce(changed) {
                    return Some(why);
                }
            }
            if due {
                if let Err(why) = self.check_guard() {
                    return Some(why);
                }
                next = Instant::now() + CHECK;
            }
        }
    }

    /// Set black what is not. What was there is what is put back: the ramps
    /// of a CRTC not seen before, and what another program set since.
    fn enforce(&mut self, anew: bool) -> Result<(), String> {
        let crtcs = self.look(anew)?;
        let mut rewritten = Vec::new();
        for (crtc, size) in crtcs.iter().map(|(crtc, c)| (*crtc, c.size)).filter(|(_, size)| *size > 0) {
            let known = self.saved.get(&crtc).is_some_and(|r| r[0].len() == size);
            match self.screens.read(crtc) {
                Ok(now) if known && ramps::is_black(&now) => {}
                Ok(now) => {
                    self.saved.insert(crtc, if ramps::is_black(&now) { ramps::linear(size) } else { now });
                    rewritten.push(crtc);
                }
                Err(Problem::Refused) => {}
                Err(Problem::Lost(why)) => return Err(why),
            }
        }
        self.saved.retain(|crtc, _| crtcs.contains_key(crtc));
        if rewritten.is_empty() {
            return Ok(());
        }
        // The ramps found are kept, by the record and by the guard, before it is made black.
        let _ = ramps::write_record(&self.record, &self.token, &self.display, &self.saved);
        if let Some(guard) = &mut self.guard {
            guard.send_ramps(&self.saved);
        }
        for crtc in &rewritten {
            if let Err(Problem::Lost(why)) = self.screens.set(*crtc, &ramps::black(crtcs[crtc].size)) {
                return Err(why);
            }
        }
        tracing::debug!(?rewritten, "gamma ramps that were set under the Screen Curtain were set back to black");
        Ok(())
    }

    /// A guard that ended is started anew.
    fn check_guard(&mut self) -> Result<(), String> {
        if self.guard.as_mut().is_some_and(|g| matches!(g.child.try_wait(), Ok(None))) {
            return Ok(());
        }
        tracing::warn!("the Screen Curtain's guard ended; another is started");
        self.guard = None;
        self.guard = Some(Guard::start(self)?);
        let _ = ramps::write_record(&self.record, &self.token, &self.display, &self.saved);
        Ok(())
    }

    /// Put back the ramps found; let the guard go, or have it put them back
    /// where this connection could not.
    fn end(&mut self) {
        let lifted = ramps::put_back(&mut *self.screens, &self.saved, false);
        if let Some(guard) = self.guard.take() {
            guard.stop(if lifted { "release" } else { "lift" });
        }
        if lifted {
            ramps::remove_record(&self.record, &self.token);
        }
    }
}

fn words(crtc: u32, problem: Problem) -> String {
    match problem {
        Problem::Refused => format!("the display does not let the gamma ramps of CRTC {crtc} be set"),
        Problem::Lost(why) => why,
    }
}

/// The guard process: it lifts the curtain when Auri's end of its pipe closes.
struct Guard {
    child: Child,
}

impl Guard {
    fn start(c: &Curtain) -> Result<Guard, String> {
        // This very program, also when a newer one was installed in its place while it runs (its
        // path then names nothing).
        let own = std::path::Path::new("/proc/self/exe");
        let exe = if own.exists() { own.to_path_buf() } else { std::env::current_exe().map_err(|e| e.to_string())? };
        let child = Command::new(exe)
            .arg("curtain-guard")
            .arg(&c.display)
            .arg(&c.record)
            .arg(&c.token)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            // Its own group: a signal sent to Auri's group must not take it along.
            .process_group(0)
            .spawn()
            .map_err(|e| format!("the guard that lifts the curtain should Auri end could not start: {e}"))?;
        let mut guard = Guard { child };
        guard.send_ramps(&c.saved);
        let (tx, rx) = mpsc::channel();
        if let Some(out) = guard.child.stdout.take() {
            std::thread::spawn(move || {
                let mut line = String::new();
                let _ = BufReader::new(out).read_line(&mut line);
                let _ = tx.send(line);
            });
        }
        match rx.recv_timeout(ANSWER) {
            Ok(line) if line == "ready\n" => Ok(guard),
            _ => {
                guard.stop("release");
                Err("the guard that lifts the curtain should Auri end did not start".into())
            }
        }
    }

    fn send(&mut self, message: &serde_json::Value) {
        if let Some(input) = &mut self.child.stdin {
            let _ = writeln!(input, "{message}").and_then(|()| input.flush());
        }
    }

    fn send_ramps(&mut self, saved: &Saved) {
        self.send(&serde_json::json!({ "crtcs": ramps::to_json(saved) }));
    }

    fn stop(mut self, word: &str) {
        self.send(&serde_json::Value::String(word.into()));
        drop(self.child.stdin.take());
        let until = Instant::now() + ANSWER;
        while Instant::now() < until {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Put back the ramps an Auri left black, if it ended with the curtain up
/// and its guard ended with it. Only CRTCs still black are touched, so that
/// a curtain lifted since, or an X server started afresh, keeps its ramps.
pub fn lift_stale(display: &str) {
    let Some(path) = ramps::record_path(display) else { return };
    let (token, kept_display, saved) = match ramps::read_record(&path) {
        Ok(Some(record)) => record,
        Ok(None) => return,
        Err(why) => {
            tracing::warn!("an unreadable Screen Curtain record was removed: {why}");
            let _ = std::fs::remove_file(&path);
            return;
        }
    };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let lifted = ramps::connect(&kept_display).is_ok_and(|mut display| ramps::put_back(&mut *display, &saved, true));
        if lifted {
            ramps::remove_record(&path, &token);
        }
        let _ = tx.send(lifted);
    });
    match rx.recv_timeout(Duration::from_secs(2)) {
        Ok(true) => tracing::warn!("a Screen Curtain left by an Auri that ended was lifted"),
        _ => tracing::warn!("a Screen Curtain left by an Auri that ended could not be lifted"),
    }
}
