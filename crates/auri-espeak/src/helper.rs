//! Auri's programs that speak with the library of a synthesizer: where they
//! are, and what they write. Each speaks one message and ends; one that is
//! stopped is let go with all it had, and a library that crashes takes no
//! more than its message with it.

use crate::player::{Made, Spoken, Stopped};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A program that writes nothing for this long while a message is made hangs, and is stopped.
const HANGS_AFTER: Duration = Duration::from_secs(4);
/// One that wrote nothing for this long when its message was stopped counts as one that hangs too: whoever hears nothing presses the next key.
const SLOW_AFTER: Duration = Duration::from_secs(1);
/// How long a program may take to list its voices.
pub const LISTED_WITHIN: Duration = Duration::from_secs(5);
/// What a program is sure to be handed at once, whether it reads it or not.
const HANDED_AT_ONCE: usize = 32 * 1024;
/// How often it is looked whether the message was stopped while nothing comes of it.
const LOOKED_AT_EVERY: Duration = Duration::from_millis(10);
/// How long a program that wrote all it had may take to end before it is stopped.
const ENDS_WITHIN: Duration = Duration::from_millis(50);
/// Messages one after the other that came to nothing: what speaks them is broken.
const BROKEN_AFTER: u32 = 3;
/// The most a program that lists something may write.
const MOST_LISTED: u64 = 4 * 1024 * 1024;

/// Where Auri's program `name` is: beside Auri's own program, where an
/// installation keeps it (lib/auri), or where it was built (`built`; empty when it was not).
pub fn program(name: &str, built: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok();
    let beside = exe.as_deref().and_then(Path::parent).map(|dir| [dir.join(name), dir.join("../lib/auri").join(name)]);
    let built = Some(built).filter(|p| !p.is_empty()).map(PathBuf::from);
    beside.into_iter().flatten().chain(built).find(|p| runnable(p))
}

pub fn runnable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// How the messages of a synthesizer have been going: shared by what
/// speaks them and what has to speak otherwise when none can be spoken.
#[derive(Default)]
pub struct Health {
    failures: AtomicU32,
}

impl Health {
    /// A message of the synthesizer `who` was made whole.
    fn well(&self) {
        self.failures.store(0, Ordering::Relaxed);
    }

    /// A message was not made, or not all of it; said once, until one is again.
    fn ill(&self, who: &str, why: &str) {
        if self.failures.fetch_add(1, Ordering::Relaxed) == 0 {
            tracing::warn!("{who} did not speak a message: {why}");
        }
    }

    /// Messages that came to nothing, one after the other, until now.
    pub fn failures(&self) -> u32 {
        self.failures.load(Ordering::Relaxed)
    }

    /// Whether another synthesizer has to speak.
    pub fn broken(&self) -> bool {
        self.failures() >= BROKEN_AFTER
    }

    /// Nothing else can speak: it goes on being tried.
    pub fn forgive(&self) {
        self.failures.store(0, Ordering::Relaxed);
    }
}

/// `command` started, to be written to and read from. That the synthesizer
/// `who` does not start is said once (`said`), until it starts again.
pub fn started(mut command: Command, said: &AtomicBool, who: &str) -> Option<Child> {
    match command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
        Ok(child) => {
            said.store(false, Ordering::Relaxed);
            Some(child)
        }
        Err(e) => {
            if !said.swap(true, Ordering::Relaxed) {
                tracing::warn!(error = %e, "{who} did not start");
            }
            None
        }
    }
}

/// Write all of `message` to a program and close its input; false when it
/// takes none. One that does not read a long one holds nothing up.
pub fn hand(mut input: ChildStdin, message: Vec<u8>) -> bool {
    if message.len() <= HANDED_AT_ONCE {
        return input.write_all(&message).is_ok();
    }
    let write = move || {
        let _ = input.write_all(&message);
    };
    std::thread::Builder::new().name("auri-message".into()).spawn(write).is_ok()
}

/// What `command` writes when it is run to its end, `within` that time; why
/// it came to nothing. One that takes longer is stopped.
pub fn output(command: &mut Command, within: Duration) -> Result<Output, String> {
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let (out, err) = (whole(child.stdout.take()), whole(child.stderr.take()));
    let deadline = Instant::now() + within;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(2)),
            ended => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ended.err().map_or_else(|| format!("it did not end within {} seconds", within.as_secs()), |e| e.to_string()));
            }
        }
    };
    // Something it started may keep its output open: what is there by then is what counts.
    let taken = |from: Receiver<Vec<u8>>| from.recv_timeout(Duration::from_secs(1)).unwrap_or_default();
    Ok(Output { status, stdout: taken(out), stderr: taken(err) })
}

/// All that comes from `from`, read beside what waits for it.
fn whole(from: Option<impl Read + Send + 'static>) -> Receiver<Vec<u8>> {
    let (give, take) = std::sync::mpsc::channel();
    if let Some(from) = from {
        let read = move || {
            let mut all = Vec::new();
            let _ = from.take(MOST_LISTED).read_to_end(&mut all);
            let _ = give.send(all);
        };
        let _ = std::thread::Builder::new().name("auri-listed".into()).spawn(read);
    }
    take
}

/// What a program that speaks a message writes, read as it comes. The end
/// comes also when the message is stopped, or when the program hangs: it
/// never holds up what is said next. Let go, the program is stopped.
pub struct Written {
    who: &'static str,
    child: Child,
    blocks: Receiver<Vec<u8>>,
    /// The block being read, and how far.
    block: Vec<u8>,
    at: usize,
    stopped: Stopped,
    health: Arc<Health>,
    /// All it had to write was read.
    ended: bool,
    /// It wrote what was expected of it, as far as it was read.
    whole: bool,
}

impl Written {
    pub fn by(who: &'static str, mut child: Child, stopped: Stopped, health: Arc<Health>) -> Option<Written> {
        let mut output = child.stdout.take()?;
        // A few blocks at a time: what is not taken is not made.
        let (give, blocks) = std::sync::mpsc::sync_channel(4);
        let written = Written { who, child, blocks, block: Vec::new(), at: 0, stopped, health, ended: false, whole: true };
        let read = move || loop {
            let mut block = vec![0; 8192];
            match ChildStdout::read(&mut output, &mut block) {
                Ok(got @ 1..) => block.truncate(got),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                _ => return,
            }
            if give.send(block).is_err() {
                return;
            }
        };
        std::thread::Builder::new().name("auri-voice".into()).spawn(read).ok()?;
        Some(written)
    }

    /// It ended before what was expected of it came.
    pub fn cut_off(&mut self) {
        self.whole = false;
    }

    /// The next block, waited for. False at the end.
    fn more(&mut self) -> bool {
        let since = Instant::now();
        while !self.ended {
            match self.blocks.recv_timeout(LOOKED_AT_EVERY) {
                Ok(block) => {
                    (self.block, self.at) = (block, 0);
                    return true;
                }
                Err(RecvTimeoutError::Disconnected) => self.ended = true,
                Err(RecvTimeoutError::Timeout) if self.stopped.now() => {
                    if since.elapsed() >= SLOW_AFTER {
                        self.health.ill(self.who, "it wrote nothing until it was stopped");
                    }
                    return false;
                }
                Err(RecvTimeoutError::Timeout) if since.elapsed() >= HANGS_AFTER => {
                    self.health.ill(self.who, "it hangs, and is stopped");
                    self.stopped = Stopped::already();
                    return false;
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
        false
    }
}

impl Read for Written {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        if self.at >= self.block.len() && !self.more() {
            return Ok(0);
        }
        let from = &self.block[self.at..];
        let count = from.len().min(to.len());
        to[..count].copy_from_slice(&from[..count]);
        self.at += count;
        Ok(count)
    }
}

impl Drop for Written {
    fn drop(&mut self) {
        // Read to its end: whether that was the end of the message is told by how the program ended.
        if self.ended && !self.stopped.now() {
            let since = Instant::now();
            let mut status = self.child.try_wait();
            while matches!(status, Ok(None)) && since.elapsed() < ENDS_WITHIN {
                std::thread::sleep(Duration::from_millis(1));
                status = self.child.try_wait();
            }
            match status {
                Ok(Some(status)) if !status.success() => self.health.ill(self.who, &format!("its program ended with {status}")),
                _ if !self.whole => self.health.ill(self.who, "its program wrote no sound"),
                _ => self.health.well(),
            }
        }
        // Ended already, or stopped now; either way waited for, so that none is left behind.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The sound one of Auri's programs writes: its rate first ('R'), then what
/// it is made of. `None`: it wrote none. Let go, the program is stopped.
pub fn spoken(who: &'static str, child: Child, stopped: &Stopped, health: &Arc<Health>) -> Option<Spoken> {
    let written = Written::by(who, child, stopped.clone(), health.clone())?;
    let mut frames = Frames { written, left: 0 };
    match frames.byte() {
        Some(b'R') => {
            let rate = frames.word()?.clamp(8000, 96000);
            Some(Spoken { rate, samples: Box::new(frames) })
        }
        _ => {
            frames.written.cut_off();
            None
        }
    }
}

/// What such a program writes: sound ('A', a count, the samples) and marks ('M', the mark).
struct Frames {
    written: Written,
    /// Samples of the sound being read that are still to come.
    left: u32,
}

impl Frames {
    fn byte(&mut self) -> Option<u8> {
        let mut b = [0u8; 1];
        self.written.read_exact(&mut b).ok().map(|_| b[0])
    }

    fn word(&mut self) -> Option<u32> {
        let mut b = [0u8; 4];
        self.written.read_exact(&mut b).ok().map(|_| u32::from_le_bytes(b))
    }
}

impl Iterator for Frames {
    type Item = Made;

    fn next(&mut self) -> Option<Made> {
        loop {
            if self.left > 0 {
                self.left -= 1;
                let mut sample = [0u8; 2];
                return self.written.read_exact(&mut sample).ok().map(|_| Made::Sample(i16::from_le_bytes(sample)));
            }
            match self.byte()? {
                b'A' => self.left = self.word()?,
                b'M' => return self.word().map(Made::Mark),
                _ => return None,
            }
        }
    }
}

#[cfg(test)]
#[path = "helper_tests.rs"]
mod tests;
