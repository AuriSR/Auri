//! Debug mode: what Auri does goes into a file, for finding out why it did it.
//!
//! The file is written by a thread of its own, which also finds and opens it: a folder on a network that does not
//! answer must not keep Auri from reading. Lines wait for it in a queue that has a limit; how many were lost is
//! written in their place.
//!
//! No text of an application goes into the file, as into the log anywhere: it is made to be given to somebody else.
//! What add-ons write is left out for that reason ([`shared`]).

use auri_i18n::{Language, Message};
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::oneshot;
use tracing_subscriber::filter::{LevelFilter, Targets};

/// The file, and the one before it.
const FILE: &str = "auri-debug.log";
const BEFORE: &str = "auri-debug.old.log";
/// Lines that wait to be written at most.
const WAITING: usize = 20_000;
/// A file that has grown to this becomes the one before, and another is begun.
const LARGEST: u64 = 20 * 1024 * 1024;
/// How long Auri waits for the file: to be opened as it starts, to be complete as it ends.
const OPENED_WITHIN: Duration = Duration::from_secs(2);
const WRITTEN_WITHIN: Duration = Duration::from_secs(1);

enum Order {
    Line(Vec<u8>),
    /// Write to a file in the first of these folders that takes one.
    Open(Vec<PathBuf>, oneshot::Sender<Option<PathBuf>>),
    /// Say when all that came before is written.
    Written(oneshot::Sender<()>),
}

/// The log of debug mode. Lines are kept from the start; the file is opened when the settings say where.
#[derive(Clone)]
pub struct DebugLog {
    orders: SyncSender<Order>,
    lost: Arc<AtomicU64>,
}

impl DebugLog {
    pub fn start() -> std::io::Result<DebugLog> {
        let (orders, taken) = std::sync::mpsc::sync_channel(WAITING);
        let lost = Arc::new(AtomicU64::new(0));
        let told = lost.clone();
        std::thread::Builder::new().name("auri-debug-log".into()).spawn(move || write_all(&taken, &told))?;
        Ok(DebugLog { orders, lost })
    }

    /// Write to a file in `chosen`, or in Auri's own folder when that one takes none. Where the file is, or `None`.
    pub async fn open(&self, chosen: Option<PathBuf>) -> Option<PathBuf> {
        let own = auri_config::state_dir().inspect(|dir| drop(std::fs::create_dir_all(dir)));
        self.open_in(chosen.into_iter().chain(own).collect()).await
    }

    async fn open_in(&self, folders: Vec<PathBuf>) -> Option<PathBuf> {
        let (told, opened) = oneshot::channel();
        self.orders.try_send(Order::Open(folders, told)).ok()?;
        tokio::time::timeout(OPENED_WITHIN, opened).await.ok()?.ok()?
    }

    /// Wait until what was logged is in the file.
    pub async fn written(&self) {
        let (told, written) = oneshot::channel();
        if self.orders.try_send(Order::Written(told)).is_ok() {
            let _ = tokio::time::timeout(WRITTEN_WITHIN, written).await;
        }
    }
}

/// One line of the log on its way.
pub struct Line(DebugLog);

impl Write for Line {
    fn write(&mut self, line: &[u8]) -> std::io::Result<usize> {
        if self.0.orders.try_send(Order::Line(line.to_vec())).is_err() {
            self.0.lost.fetch_add(1, Ordering::Relaxed);
        }
        Ok(line.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for DebugLog {
    type Writer = Line;

    fn make_writer(&'a self) -> Line {
        Line(self.clone())
    }
}

/// The file being written, and how large it has grown.
struct Open {
    folder: PathBuf,
    file: BufWriter<File>,
    size: u64,
}

impl Open {
    /// A new file in `folder`; the one that is there becomes the one before. Never written through a link, and its
    /// owner's alone: the folder may be one that others use.
    fn new(folder: PathBuf) -> std::io::Result<Open> {
        use std::os::unix::fs::OpenOptionsExt as _;
        let path = folder.join(FILE);
        match std::fs::rename(&path, folder.join(BEFORE)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?;
        Ok(Open { folder, file: BufWriter::new(file), size: 0 })
    }

    fn write(&mut self, line: &[u8]) -> std::io::Result<()> {
        if self.size >= LARGEST {
            self.file.flush()?;
            *self = Open::new(self.folder.clone())?;
        }
        self.size += line.len() as u64;
        self.file.write_all(line)
    }
}

/// The thread that writes. It ends with the last [`DebugLog`].
fn write_all(orders: &Receiver<Order>, lost: &AtomicU64) {
    let mut open: Option<Open> = None;
    // What was logged before the file was to be opened.
    let mut kept: Option<Vec<Vec<u8>>> = Some(Vec::new());
    loop {
        let order = match orders.try_recv() {
            Ok(order) => order,
            Err(TryRecvError::Disconnected) => break,
            // Nothing waits: what was written is given to the system, where it outlives this process.
            Err(TryRecvError::Empty) => {
                let flushed = open.as_mut().is_none_or(|open| open.file.flush().is_ok());
                if !flushed {
                    open = None;
                }
                match orders.recv_timeout(Duration::from_secs(3600)) {
                    Ok(order) => order,
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        };
        match order {
            Order::Line(line) => {
                let missing = lost.swap(0, Ordering::Relaxed);
                let note = (missing > 0).then(|| format!("{missing} lines were lost here\n").into_bytes());
                for line in note.into_iter().chain([line]) {
                    match &mut kept {
                        Some(kept) if kept.len() < WAITING => kept.push(line),
                        Some(_) => {}
                        None if open.as_mut().is_some_and(|open| open.write(&line).is_err()) => open = None,
                        None => {}
                    }
                }
            }
            Order::Open(folders, told) => {
                open = folders.into_iter().find_map(|folder| Open::new(folder).ok());
                let _ = told.send(open.as_ref().map(|open| open.folder.join(FILE)));
                for line in kept.take().unwrap_or_default() {
                    if open.as_mut().is_some_and(|open| open.write(&line).is_err()) {
                        open = None;
                    }
                }
            }
            Order::Written(told) => {
                if let Some(open) = &mut open {
                    let _ = open.file.flush();
                }
                let _ = told.send(());
            }
        }
    }
}

/// What of the log goes into the file: not what add-ons write, which may hold what is on the screen.
pub fn shared(all: Targets) -> Targets {
    all.with_target(auri_addons::SAID_BY_ADD_ONS, LevelFilter::OFF)
}

/// What a fault leaves in the log: where it was, and how the program came there. The words of a fault are left out
/// unless they stand in the code: those that were put together may hold text of an application.
pub fn log_faults() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |fault| {
        let place = fault.location().map(ToString::to_string).unwrap_or_default();
        let words = fault.payload().downcast_ref::<&'static str>().copied().unwrap_or("");
        tracing::error!(place, words, "a fault in Auri\n{}", std::backtrace::Backtrace::force_capture());
        before(fault);
    }));
}

/// What is said of debug mode as Auri starts, so that nobody stays in it unaware.
pub fn notice(language: Language, file: Option<&Path>) -> String {
    match file {
        Some(file) => auri_i18n::text(language, &Message::DebugMode { file: &file.display().to_string() }),
        None => auri_i18n::text(language, &Message::DebugModeWithoutFile),
    }
}

/// What to know of this computer and of how Auri was started, at the top of the log. Of the settings only the names of
/// those changed: some hold an address, or the key of a Remote Access session.
pub fn log_surroundings(settings: &auri_config::Settings) {
    let variable = |name: &str| std::env::var(name).unwrap_or_default();
    let system = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let system = system.lines().find_map(|line| line.strip_prefix("PRETTY_NAME=")).unwrap_or("").trim_matches('"').to_string();
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        system,
        session = variable("XDG_SESSION_TYPE"),
        desktop = variable("XDG_CURRENT_DESKTOP"),
        language = variable("LANG"),
        "Auri in debug mode"
    );
    let changed = auri_config::specs().iter().filter(|spec| settings.value(spec.key) != spec.default_value()).map(|spec| spec.key);
    tracing::info!(settings = %changed.collect::<Vec<_>>().join(" "), "settings that are not as they come");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("auri-debug-log-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn what_add_ons_write_is_not_in_the_file() {
        let of_file = shared(Targets::new().with_default(tracing::Level::DEBUG));
        assert!(of_file.would_enable("auri_core::log", &tracing::Level::DEBUG));
        assert!(!of_file.would_enable(auri_addons::SAID_BY_ADD_ONS, &tracing::Level::ERROR));
    }

    #[tokio::test]
    async fn what_was_logged_before_the_file_was_open_is_in_it_and_the_file_before_is_kept() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = folder("kept");
        std::fs::write(folder.join(FILE), "the last time").unwrap();
        let log = DebugLog::start().unwrap();
        Line(log.clone()).write_all(b"early\n").unwrap();
        let file = log.open_in(vec![folder.join("no such folder"), folder.clone()]).await;
        assert_eq!(file.as_deref(), Some(folder.join(FILE).as_path()), "a folder that takes no file is passed over");
        Line(log.clone()).write_all(b"late\n").unwrap();
        log.written().await;
        assert_eq!(std::fs::read_to_string(folder.join(FILE)).unwrap(), "early\nlate\n");
        assert_eq!(std::fs::read_to_string(folder.join(BEFORE)).unwrap(), "the last time");
        assert_eq!(std::fs::metadata(folder.join(FILE)).unwrap().permissions().mode() & 0o777, 0o600);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[tokio::test]
    async fn without_a_folder_that_takes_it_there_is_no_file_and_auri_goes_on() {
        let log = DebugLog::start().unwrap();
        assert_eq!(log.open_in(vec![PathBuf::from("/proc/auri")]).await, None);
        Line(log.clone()).write_all(b"nowhere\n").unwrap();
        log.written().await;
    }

    #[test]
    fn a_file_that_has_grown_too_large_becomes_the_one_before() {
        let folder = folder("large");
        let mut open = Open::new(folder.clone()).unwrap();
        open.write(b"first\n").unwrap();
        open.size = LARGEST;
        open.write(b"second\n").unwrap();
        open.file.flush().unwrap();
        assert_eq!(std::fs::read_to_string(folder.join(BEFORE)).unwrap(), "first\n");
        assert_eq!(std::fs::read_to_string(folder.join(FILE)).unwrap(), "second\n");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_link_in_the_place_of_the_file_is_not_written_through() {
        let folder = folder("link");
        let target = folder.join("target");
        std::fs::write(&target, "mine").unwrap();
        std::os::unix::fs::symlink(&target, folder.join(FILE)).unwrap();
        let mut open = Open::new(folder.clone()).unwrap();
        open.write(b"log\n").unwrap();
        open.file.flush().unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "mine");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
