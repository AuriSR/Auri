//! A device layer without devices, for tests on a machine whose keyboards
//! may not be touched: instead of a keyboard and a virtual keyboard there is
//! a socket, and a test script at the other end of it plays both.
//!
//! The script writes lines, and reads lines:
//!
//! * `key CODE 1|0|2` (in) — the key was pressed, released, repeated on the
//!   bench keyboard;
//! * `leds N` (in) — the lock lights: 1 for Num, 2 for Caps, 4 for Scroll,
//!   added up;
//! * `out CODE 1|0` (out) — the helper pressed, released the key on its
//!   virtual keyboard;
//! * `grabbed`, `ungrabbed` (out) — the helper took the bench keyboard, gave
//!   it back. A script is told which of the two holds when it connects.
//!
//! Several scripts may be connected at once (`MAX_SCRIPTS` at most): one
//! that stays and reads what is typed, say, and others that come, press a
//! few keys and go. Every script reads every line the bench writes from the
//! moment it connects, and the keys and lights of all of them are taken in
//! the order they arrive. There is one keyboard, whoever types on it: a key
//! that a script leaves down when it goes stays down until some script
//! releases it. A script that does not read what it is sent is dropped.
//!
//! This is not the helper: it reads no key of anybody, and what it "types"
//! goes nowhere but to the script.

use crate::core::{DeviceId, GrabOutcome, Kind};
use crate::devices::{DeviceEvent, Devices};
use auri_inputd_proto::KeyValue;
use std::collections::{BTreeSet, VecDeque};
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc;
use tokio::task::AbortHandle;
use tracing::{debug, warn};

/// The name of the bench keyboard, as the client is told it.
pub const KEYBOARD_NAME: &str = "Auri bench keyboard";
/// The lines that may wait for a script that does not read.
const LINES_WAITING: usize = 4096;
/// The most scripts that are written to at once.
pub const MAX_SCRIPTS: usize = 8;

/// What a script said.
#[derive(Debug, PartialEq, Eq)]
enum Said {
    Key(u16, KeyValue),
    Leds(u8),
}

/// A script that is written to.
struct Script {
    lines: mpsc::Sender<String>,
    task: AbortHandle,
}

/// The scripts that are connected, and what a new one is told first.
#[derive(Default)]
struct Scripts {
    grabbed: bool,
    connected: Vec<Script>,
}

/// One keyboard that a script types on, and a virtual keyboard that a
/// script reads.
pub struct Bench {
    said: mpsc::Receiver<Said>,
    scripts: Arc<Mutex<Scripts>>,
    watching: bool,
    /// The number of the bench keyboard since it was last watched.
    id: DeviceId,
    /// The keys that are down on the bench keyboard.
    down: BTreeSet<u16>,
    lights: u8,
    has_virtual: bool,
    ready: VecDeque<DeviceEvent>,
}

impl Bench {
    /// Listens for scripts at `path`. Must be called on the runtime the
    /// server runs on.
    pub fn bind(path: &Path) -> io::Result<Bench> {
        let _ = std::fs::remove_file(path);
        let listener = UnixListener::bind(path)?;
        let (tell, said) = mpsc::channel(LINES_WAITING);
        let scripts = Arc::new(Mutex::new(Scripts::default()));
        tokio::spawn(accept(listener, tell, scripts.clone()));
        Ok(Bench { said, scripts, watching: false, id: 0, down: BTreeSet::new(), lights: 0, has_virtual: false, ready: VecDeque::new() })
    }

    /// Writes a line to every script. One that does not read is dropped:
    /// the helper waits for no script.
    fn line(&self, line: String, grabbed: Option<bool>) {
        let mut scripts = self.scripts.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(grabbed) = grabbed {
            scripts.grabbed = grabbed;
        }
        scripts.connected.retain(|script| match script.lines.try_send(line.clone()) {
            Ok(()) => true,
            Err(mpsc::error::TrySendError::Full(_)) => {
                warn!("a bench script does not read: it is dropped");
                script.task.abort();
                false
            }
            // It left, or cannot be written to any more: there is nothing
            // to end, and it may still have keys on their way.
            Err(mpsc::error::TrySendError::Closed(_)) => false,
        });
    }

    fn tell_lights(&mut self) {
        let lights = self.lights;
        self.ready.push_back(DeviceEvent::Lights { num: lights & 1 != 0, caps: lights & 2 != 0, scroll: lights & 4 != 0 });
    }
}

impl Devices for Bench {
    fn poll_event(&mut self, cx: &mut Context<'_>) -> Poll<DeviceEvent> {
        loop {
            if let Some(event) = self.ready.pop_front() {
                return Poll::Ready(event);
            }
            match self.said.poll_recv(cx) {
                Poll::Ready(Some(Said::Key(code, value))) => {
                    match value {
                        KeyValue::Press => self.down.insert(code),
                        KeyValue::Release => self.down.remove(&code),
                        KeyValue::Repeat => false,
                    };
                    // A keyboard that nobody watches is typed on all the
                    // same: the helper just does not read it.
                    if self.watching {
                        self.ready.push_back(DeviceEvent::Key { device: self.id, code, value });
                    }
                }
                Poll::Ready(Some(Said::Leds(lights))) => {
                    self.lights = lights;
                    if self.watching {
                        self.tell_lights();
                    }
                }
                Poll::Ready(None) | Poll::Pending => return Poll::Pending,
            }
        }
    }

    fn watch(&mut self) {
        if !self.watching {
            self.watching = true;
            self.id += 1;
            self.ready.push_back(DeviceEvent::Appeared { device: self.id, name: KEYBOARD_NAME.into(), kind: Kind::Keyboard });
            self.tell_lights();
        }
    }

    fn unwatch(&mut self) {
        let held = self.id;
        self.ungrab(held);
        self.watching = false;
        self.ready.clear();
    }

    fn grab(&mut self, device: DeviceId) -> GrabOutcome {
        if !self.watching || device != self.id {
            return GrabOutcome::Gone;
        }
        if !self.down.is_empty() {
            return GrabOutcome::KeysDown;
        }
        if !self.scripts.lock().unwrap_or_else(PoisonError::into_inner).grabbed {
            self.line("grabbed".into(), Some(true));
        }
        GrabOutcome::Grabbed
    }

    fn ungrab(&mut self, device: DeviceId) {
        if device == self.id && self.scripts.lock().unwrap_or_else(PoisonError::into_inner).grabbed {
            self.line("ungrabbed".into(), Some(false));
        }
    }

    fn make_virtual(&mut self) -> io::Result<()> {
        self.has_virtual = true;
        Ok(())
    }

    fn drop_virtual(&mut self) {
        self.has_virtual = false;
    }

    fn write_key(&mut self, code: u16, pressed: bool) -> io::Result<()> {
        if !self.has_virtual {
            return Err(io::Error::new(io::ErrorKind::NotConnected, "there is no virtual keyboard"));
        }
        self.line(format!("out {code} {}", u8::from(pressed)), None);
        Ok(())
    }
}

async fn accept(listener: UnixListener, tell: mpsc::Sender<Said>, scripts: Arc<Mutex<Scripts>>) {
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                let mut scripts = scripts.lock().unwrap_or_else(PoisonError::into_inner);
                scripts.connected.retain(|script| !script.lines.is_closed());
                if scripts.connected.len() >= MAX_SCRIPTS {
                    warn!("a bench script is turned away: {MAX_SCRIPTS} are connected already");
                    continue;
                }
                // Told and added in one go, so that it misses no line and
                // reads none from before its time.
                let first = if scripts.grabbed { "grabbed" } else { "ungrabbed" };
                let (lines, waiting) = mpsc::channel(LINES_WAITING);
                let task = tokio::spawn(script(stream, first, tell.clone(), waiting)).abort_handle();
                scripts.connected.push(Script { lines, task });
            }
            Err(e) => {
                warn!("the bench socket: {e}");
                return;
            }
        }
    }
}

/// One script: its lines in, the helper's lines out.
async fn script(stream: UnixStream, first: &'static str, tell: mpsc::Sender<Said>, mut waiting: mpsc::Receiver<String>) {
    let (read, mut write) = stream.into_split();
    let mut read = BufReader::new(read).lines();
    // A script that came only to press a few keys may have gone before it
    // is written to. Its keys are in the socket all the same, and are read:
    // only the writing stops.
    let mut writing = write.write_all(format!("{first}\n").as_bytes()).await.is_ok();
    if !writing {
        waiting.close();
    }
    loop {
        tokio::select! {
            line = read.next_line() => match line {
                Ok(Some(line)) => match parse(&line) {
                    Some(said) => {
                        if tell.send(said).await.is_err() {
                            return;
                        }
                    }
                    None => warn!("the bench does not know this line: {line:?}"),
                },
                Ok(None) | Err(_) => {
                    debug!("a bench script left");
                    return;
                }
            },
            line = waiting.recv(), if writing => match line {
                Some(line) => {
                    if write.write_all(format!("{line}\n").as_bytes()).await.is_err() {
                        writing = false;
                        waiting.close();
                    }
                }
                None => return,
            },
        }
    }
}

fn parse(line: &str) -> Option<Said> {
    let mut words = line.split_ascii_whitespace();
    let said = match (words.next()?, words.next()?) {
        ("key", code) => {
            let value = match words.next()? {
                "0" => KeyValue::Release,
                "1" => KeyValue::Press,
                "2" => KeyValue::Repeat,
                _ => return None,
            };
            Said::Key(code.parse().ok()?, value)
        }
        ("leds", lights) => Said::Leds(lights.parse::<u8>().ok().filter(|n| *n <= 7)?),
        _ => return None,
    };
    words.next().is_none().then_some(said)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::Duration;
    use tokio::io::Lines;
    use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};

    const PATIENCE: Duration = Duration::from_secs(10);

    /// A bench on a socket of its own, with the keyboard watched.
    struct Rig {
        bench: Bench,
        path: PathBuf,
    }

    impl Rig {
        fn new(name: &str) -> Rig {
            let path = std::env::temp_dir().join(format!("aib-{}-{name}", std::process::id()));
            let mut bench = Bench::bind(&path).unwrap();
            bench.watch();
            bench.make_virtual().unwrap();
            Rig { bench, path }
        }

        /// A script that has connected, and not yet read anything.
        async fn script(&self) -> (Lines<BufReader<OwnedReadHalf>>, OwnedWriteHalf) {
            let (read, write) = UnixStream::connect(&self.path).await.unwrap().into_split();
            (BufReader::new(read).lines(), write)
        }

        /// The next key that the bench says was typed on its keyboard.
        async fn key(&mut self) -> (u16, KeyValue) {
            let next = async {
                loop {
                    if let DeviceEvent::Key { code, value, .. } = std::future::poll_fn(|cx| self.bench.poll_event(cx)).await {
                        return (code, value);
                    }
                }
            };
            tokio::time::timeout(PATIENCE, next).await.expect("a key is typed")
        }

        fn connected(&self) -> usize {
            self.bench.scripts.lock().unwrap().connected.len()
        }
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    async fn line(script: &mut Lines<BufReader<OwnedReadHalf>>) -> Option<String> {
        tokio::time::timeout(PATIENCE, script.next_line()).await.expect("a line, or the end").unwrap_or(None)
    }

    #[tokio::test]
    async fn every_script_reads_everything_and_the_keys_of_all_are_one_keyboard() {
        let mut rig = Rig::new("many");
        let (mut reader, _reader_writes) = rig.script().await;
        assert_eq!(line(&mut reader).await.as_deref(), Some("ungrabbed"));
        // A second script comes, presses a key and goes, without reading.
        let (_, mut writer) = rig.script().await;
        writer.write_all(b"key 30 1\n").await.unwrap();
        drop(writer);
        assert_eq!(rig.key().await, (30, KeyValue::Press));
        // The key it left down is down: the keyboard cannot be taken.
        let keyboard = rig.bench.id;
        assert_eq!(rig.bench.grab(keyboard), GrabOutcome::KeysDown);
        // A third releases it, and presses another; the reader types too:
        // all of it is one keyboard, in the order it arrives.
        let (mut third, mut third_writes) = rig.script().await;
        assert_eq!(line(&mut third).await.as_deref(), Some("ungrabbed"));
        third_writes.write_all(b"key 30 0\n").await.unwrap();
        assert_eq!(rig.key().await, (30, KeyValue::Release));
        assert_eq!(rig.bench.grab(keyboard), GrabOutcome::Grabbed);
        // What the bench writes, every script reads.
        rig.bench.write_key(30, true).unwrap();
        rig.bench.write_key(30, false).unwrap();
        for script in [&mut reader, &mut third] {
            for expected in ["grabbed", "out 30 1", "out 30 0"] {
                assert_eq!(line(script).await.as_deref(), Some(expected));
            }
        }
        // A script that comes now is told where things stand, and reads on
        // from there. One that goes changes nothing for the others.
        let (mut late, _late_writes) = rig.script().await;
        assert_eq!(line(&mut late).await.as_deref(), Some("grabbed"));
        drop((third, third_writes));
        rig.bench.write_key(31, true).unwrap();
        rig.bench.ungrab(keyboard);
        for script in [&mut reader, &mut late] {
            assert_eq!(line(script).await.as_deref(), Some("out 31 1"));
            assert_eq!(line(script).await.as_deref(), Some("ungrabbed"));
        }
    }

    #[tokio::test]
    async fn only_so_many_scripts_are_served_at_once() {
        let rig = Rig::new("bound");
        let mut scripts = Vec::new();
        for _ in 0..MAX_SCRIPTS {
            let mut script = rig.script().await;
            assert_eq!(line(&mut script.0).await.as_deref(), Some("ungrabbed"));
            scripts.push(script);
        }
        let (mut one_more, _writes) = rig.script().await;
        assert_eq!(line(&mut one_more).await, None, "turned away: the connection is closed");
        // One goes, and there is room again (once the bench has seen it go).
        scripts.pop();
        let begun = std::time::Instant::now();
        loop {
            let (mut next, _writes) = rig.script().await;
            match line(&mut next).await.as_deref() {
                Some("ungrabbed") => break,
                None if begun.elapsed() < PATIENCE => tokio::time::sleep(Duration::from_millis(5)).await,
                other => panic!("{other:?}"),
            }
        }
    }

    #[tokio::test]
    async fn a_script_that_does_not_read_is_dropped_and_holds_nobody_up() {
        let mut rig = Rig::new("deaf");
        let (mut reader, _reader_writes) = rig.script().await;
        let (mut deaf, _deaf_writes) = rig.script().await;
        assert_eq!(line(&mut reader).await.as_deref(), Some("ungrabbed"));
        // Lines without end. The reader reads them all, the other none:
        // its socket fills, then the queue kept for it, and it is dropped.
        let mut written = 0u32;
        while rig.connected() == 2 {
            assert!(written < 2_000_000, "the script that does not read is dropped in the end");
            for _ in 0..100 {
                rig.bench.write_key(30, written.is_multiple_of(2)).unwrap();
                written += 1;
            }
            for nth in written - 100..written {
                assert_eq!(line(&mut reader).await, Some(format!("out 30 {}", u8::from(nth.is_multiple_of(2)))), "the reader misses no line");
            }
        }
        assert_eq!(rig.connected(), 1, "the reader is still served");
        // What the dropped script gets when it reads at last: some of the
        // lines, and then the end of its connection.
        let mut got = 0;
        while line(&mut deaf).await.is_some() {
            got += 1;
        }
        assert!(got > 0 && got < written, "{got} of {written}");
    }

    #[test]
    fn the_lines_of_a_script_are_read_and_what_is_no_line_is_not() {
        assert_eq!(parse("key 30 1"), Some(Said::Key(30, KeyValue::Press)));
        assert_eq!(parse("  key   42   0  "), Some(Said::Key(42, KeyValue::Release)));
        assert_eq!(parse("key 30 2"), Some(Said::Key(30, KeyValue::Repeat)));
        assert_eq!(parse("leds 5"), Some(Said::Leds(5)));
        for wrong in ["", "key", "key 30", "key 30 3", "key a 1", "key 30 1 1", "key 70000 1", "leds", "leds 8", "leds 1 2", "out 30 1", "grabbed"] {
            assert_eq!(parse(wrong), None, "{wrong:?}");
        }
    }
}
