//! Starting Auri's interface: the menu, the settings window and the
//! shortcuts window are a program of their own, `auri-ui`.
//!
//! Auri starts it when a command asks for one of its windows, and knows it
//! afterwards by the process it started, never by a name. Only that process
//! is let change settings through the control socket (docs/developer/user-interface.md).

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Environment variable that names the interface program, for tests.
const PROGRAM_ENV: &str = "AURI_UI";
/// Environment variable that chooses how the toolkit draws.
const RENDERER_ENV: &str = "GSK_RENDERER";
/// What the toolkit of the interface may not use (GTK 4.16 and later).
const DISABLE_ENV: &str = "GDK_DISABLE";
/// Interface processes that may be alive at once. One stays; each further
/// request starts one that hands its request to the first and ends.
const MAX_PROCESSES: usize = 8;
/// A process that hands its request to the interface ends in a moment. One that
/// is still there after this long has found an interface that hangs.
const HANDED_OVER_WITHIN: Duration = Duration::from_secs(3);
/// Where the start time of a process is among the fields of its `stat`
/// file that follow its name: field 22 of the file, counted from the state,
/// which is field 3.
const START_TIME_AFTER_NAME: usize = 19;

/// The interface processes this Auri started.
#[derive(Clone)]
pub struct Interface(Arc<Inner>);

/// One interface process, named by its number and by when it began: a
/// number given again to a later process comes with a later start.
struct Started {
    child: Child,
    /// When it began, as the kernel recorded it the moment Auri started it.
    since: Option<u64>,
    /// When Auri started it.
    asked: Instant,
}

struct Inner {
    children: Mutex<Vec<Started>>,
    /// Where this Auri listens: the interface must talk to this Auri, not to another.
    socket: Option<PathBuf>,
    /// Tells the X server's time of the key pressed last.
    key_time: Box<dyn Fn() -> Option<u32> + Send + Sync>,
    started: AtomicU64,
    /// An interface process this Auri started ended in failure (it could
    /// not open the display, or the toolkit is missing), and none runs.
    failed: AtomicBool,
}

/// Where the interface program is: beside the running executable, or else
/// wherever the search path finds it.
fn program() -> PathBuf {
    if let Some(named) = std::env::var_os(PROGRAM_ENV).filter(|p| !p.is_empty()) {
        return PathBuf::from(named);
    }
    let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join("auri-ui")));
    match beside {
        Some(path) if path.is_file() => path,
        _ => PathBuf::from("auri-ui"),
    }
}

/// Whether there is a display a window can be shown on.
fn has_display() -> bool {
    ["DISPLAY", "WAYLAND_DISPLAY"].iter().any(|name| std::env::var_os(name).is_some_and(|v| !v.is_empty()))
}

/// When the process with this number began, in clock ticks since the
/// machine started, as its `stat` file in `/proc` says. `None` when there is
/// no such process.
fn start_time(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The name stands in parentheses and may hold spaces and parentheses
    // itself: the fields are counted from after its last one.
    let (_, after_name) = stat.rsplit_once(')')?;
    after_name.split_whitespace().nth(START_TIME_AFTER_NAME)?.parse().ok()
}

impl Interface {
    pub fn new(socket: Option<PathBuf>, key_time: impl Fn() -> Option<u32> + Send + Sync + 'static) -> Self {
        Interface(Arc::new(Inner {
            children: Mutex::new(Vec::new()),
            socket,
            key_time: Box::new(key_time),
            started: AtomicU64::new(0),
            failed: AtomicBool::new(false),
        }))
    }

    fn children(&self) -> std::sync::MutexGuard<'_, Vec<Started>> {
        let mut children = self.0.children.lock().unwrap_or_else(PoisonError::into_inner);
        // Those that have ended are forgotten: their numbers may be given to
        // other programs. One that ended in failure is remembered as such.
        children.retain_mut(|c| match c.child.try_wait() {
            Ok(None) => true,
            Ok(Some(status)) => {
                if !status.success() {
                    self.0.failed.store(true, Ordering::Relaxed);
                }
                false
            }
            Err(_) => false,
        });
        children
    }

    /// Ask for a window: "menu", "settings" or "shortcuts"; NVDA's speech
    /// viewer, "speech-viewer", which comes up without the keyboard; the windows of
    /// browse mode, "elements" (the list of elements), "find" and
    /// "not-found" (the message that a text was not found); Orca's list of
    /// notifications, "notifications"; NVDA's exit dialog, "exit"; or, with
    /// "idle", only start the interface so that its first window comes up
    /// at once. Returns false when no window can be shown: there is no
    /// display to show it on, the interface could not be started, or the
    /// one started last ended in failure and none runs (then one is started
    /// again, unseen, for the next time). Does not wait for the window.
    pub fn open(&self, what: &str) -> bool {
        if !matches!(
            what,
            "menu"
                | "settings"
                | "settings-general"
                | "settings-speech"
                | "settings-braille"
                | "settings-keyboard"
                | "settings-mouse"
                | "settings-presentation"
                | "settings-browse"
                | "settings-formatting"
                | "synthesizer"
                | "shortcuts"
                | "elements"
                | "find"
                | "not-found"
                | "remote-connect"
                | "remote-trust"
                | "remote-confirm"
                | "dictionary-default"
                | "dictionary-voice"
                | "dictionary-temporary"
                | "dictionary-application"
                | "symbols"
                | "profiles"
                | "addons"
                | "addon-install"
                | "addon-dialog"
                | "message"
                | "notifications"
                | "agent-chat"
                | "agent-ask"
                | "settings-agent"
                | "curtain-warning"
                | "speech-viewer"
                | "update-found"
                | "exit"
                | "idle"
        ) {
            return false;
        }
        if !has_display() {
            tracing::debug!(what, "no display: the window of the interface cannot be shown");
            return false;
        }
        let mut children = self.children();
        if children.len() >= MAX_PROCESSES {
            tracing::warn!("too many interface processes are running; not starting another");
            return false;
        }
        // Whoever quits Auri does not wait for an interface that hangs: without the window Auri ends at once.
        if what == "exit" && children.iter().skip(1).any(|c| c.asked.elapsed() > HANDED_OVER_WITHIN) {
            tracing::warn!("the interface does not answer: the exit options are not shown");
            return false;
        }
        if children.is_empty() && self.0.failed.swap(false, Ordering::Relaxed) && what != "idle" {
            tracing::warn!(what, "the interface ended in failure before: the window is not shown");
            self.spawn("idle", &mut children);
            return false;
        }
        self.spawn(what, &mut children)
    }

    /// Start the interface asking for `what`.
    fn spawn(&self, what: &str, children: &mut Vec<Started>) -> bool {
        let mut command = Command::new(program());
        command.arg(format!("--{what}")).stdin(Stdio::null()).stdout(Stdio::null());
        if let Some(socket) = &self.0.socket {
            command.env(auri_protocol::SOCKET_ENV, socket);
        }
        match auri_i18n::translations() {
            Some(folder) => command.env(auri_i18n::TRANSLATIONS_ENV, folder),
            None => command.env_remove(auri_i18n::TRANSLATIONS_ENV),
        };
        // Its windows are small: drawn by the toolkit's own renderer, the
        // first one does not keep the interface from answering Auri while
        // the graphics are set up, which takes a second where the processor
        // draws them. Unless the user chose a renderer.
        if std::env::var_os(RENDERER_ENV).is_none() {
            command.env(RENDERER_ENV, "cairo");
            // And no graphics driver at all: with the renderer of the
            // processor alone the toolkit still opens one at its start (on
            // X11 and with a GPU, a hundred megabytes of driver code and
            // some fifty threads in a process that is mostly hidden).
            // Unless the user chose what the toolkit may not use.
            if std::env::var_os(DISABLE_ENV).is_none() {
                command.env(DISABLE_ENV, "gl,vulkan");
            }
        }
        // The time of the key that asked for the window lets the window
        // manager put it in front (the start-up notification convention).
        let n = self.0.started.fetch_add(1, Ordering::Relaxed);
        match (self.0.key_time)() {
            Some(time) => command.env("DESKTOP_STARTUP_ID", format!("auri-{}-{n}_TIME{time}", std::process::id())),
            None => command.env_remove("DESKTOP_STARTUP_ID"),
        };
        match command.spawn() {
            Ok(child) => {
                // Read before anything waits for it: until then its number is not given to another.
                let since = start_time(child.id());
                children.push(Started { child, since, asked: Instant::now() });
                true
            }
            Err(e) => {
                tracing::warn!(error = %e, "the interface could not be started");
                false
            }
        }
    }

    /// Whether the process with this identifier is an interface this Auri
    /// started and that is still running: the same number, and the same
    /// start as when Auri started it.
    pub fn is_ours(&self, pid: u32) -> bool {
        self.children().iter().any(|c| c.child.id() == pid && c.since.is_some() && start_time(pid) == c.since)
    }

    /// End the interface: it has nothing to show without Auri.
    pub fn stop(&self) {
        end(&mut self.0.children.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

/// How long an interface asked to end has before it is killed.
const ENDING: Duration = Duration::from_secs(1);

/// End these interface processes, and wait for them to end: asked first
/// (SIGTERM), so that what is kept as a window closes is kept (the speech
/// viewer's place); killed when one has not ended within `ENDING`.
fn end(children: &mut Vec<Started>) {
    use rustix::process::{kill_process, Pid, Signal};
    for started in children.iter() {
        if let Some(pid) = Pid::from_raw(started.child.id() as i32) {
            let _ = kill_process(pid, Signal::TERM);
        }
    }
    let until = Instant::now() + ENDING;
    for mut started in children.drain(..) {
        while matches!(started.child.try_wait(), Ok(None)) && Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let _ = started.child.kill();
        let _ = started.child.wait();
    }
}

impl Drop for Inner {
    /// Also when it was not stopped (Auri ends early, a test fails): the
    /// interface does not outlive the last handle to it.
    fn drop(&mut self) {
        end(self.children.get_mut().unwrap_or_else(PoisonError::into_inner));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in for the interface that stays, whatever it is asked for,
    /// and does nothing: it sleeps, and ends by itself if it is left behind.
    fn sleeper(dir: &std::path::Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(dir).unwrap();
        let path = dir.join("auri-ui");
        std::fs::write(&path, "#!/bin/sh\nexec sleep 60\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// One test: the variables that name the program and the display belong to the whole process.
    #[test]
    fn only_a_process_auri_started_and_that_still_runs_is_its_interface() {
        std::env::set_var(PROGRAM_ENV, "/bin/sleep");
        let display = std::env::var_os("DISPLAY");
        let wayland = std::env::var_os("WAYLAND_DISPLAY");
        // Without a display no window can be shown, and nothing is started.
        std::env::remove_var("DISPLAY");
        std::env::remove_var("WAYLAND_DISPLAY");
        assert!(!Interface::new(None, || None).open("elements"), "no display, no window");
        std::env::set_var("DISPLAY", ":99");
        let interface = Interface::new(None, || Some(42));
        assert!(!interface.is_ours(std::process::id()), "not Auri itself");
        assert!(!interface.open("--menu") && !interface.open("anything"), "only the windows that exist are asked for");
        // "sleep --menu" ends at once with an error: it was started, and is soon no longer ours.
        assert!(interface.open("menu"));
        let (pid, since) = {
            let started = &interface.0.children.lock().unwrap()[0];
            (started.child.id(), started.since)
        };
        assert!(since.is_some() && since == start_time(pid), "when it began is recorded as it is started");
        let gone = (0..200).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            !interface.is_ours(pid)
        });
        assert!(gone, "a process that ended is forgotten");
        assert!(!interface.is_ours(1));
        // It ended in failure, and none runs: no window is shown, and the
        // interface is started again, unseen, for the next time.
        assert!(!interface.open("elements"), "no window from an interface that ended in failure");
        let ended = (0..200).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            interface.children().is_empty()
        });
        assert!(ended, "started again, and ended in failure again");
        // A program that stays: the next window is refused, the one after it is shown.
        let dir = std::env::temp_dir().join(format!("auri-interface-test-{}", std::process::id()));
        std::env::set_var(PROGRAM_ENV, sleeper(&dir));
        assert!(!interface.open("find"));
        assert!(interface.open("elements") && interface.open("not-found"), "the interface runs: the windows of browse mode are shown");
        let staying: Vec<u32> = interface.children().iter().map(|c| c.child.id()).collect();
        // Quitting Auri does not wait for windows that never come: the requests before were not taken.
        assert!(interface.open("exit"), "they may still be");
        interface.0.children.lock().unwrap()[1].asked -= 2 * HANDED_OVER_WITHIN;
        assert!(!interface.open("exit") && interface.open("find"));
        let staying: Vec<u32> = staying.into_iter().chain(interface.children().iter().skip(3).map(|c| c.child.id())).collect();
        // A program that cannot be started is reported, not waited for.
        std::env::set_var(PROGRAM_ENV, "/nonexistent/auri-ui");
        assert!(!interface.open("menu"));
        std::env::remove_var(PROGRAM_ENV);
        let _ = std::fs::remove_dir_all(dir);
        match display {
            Some(d) => std::env::set_var("DISPLAY", d),
            None => std::env::remove_var("DISPLAY"),
        }
        if let Some(w) = wayland {
            std::env::set_var("WAYLAND_DISPLAY", w);
        }
        // The last handle gone, the processes it started are gone too, stopped or not.
        assert_eq!(staying.len(), 5);
        drop(interface);
        assert!(staying.iter().all(|pid| start_time(*pid).is_none()), "no interface outlives the last handle to it");
    }

    #[test]
    fn a_process_is_known_by_when_it_began_and_not_only_by_its_number() {
        let me = std::process::id();
        let mine = start_time(me).expect("this process has a start time");
        assert_eq!(start_time(me), Some(mine), "it does not change");
        assert_eq!(start_time(u32::MAX), None, "no process has that number");
        let interface = Interface::new(None, || None);
        let child = Command::new("sleep").arg("30").stdin(Stdio::null()).spawn().expect("sleep starts");
        let pid = child.id();
        let since = start_time(pid);
        assert!(since.is_some_and(|s| s >= mine), "a later process begins later");
        // The same number with another start is another process: not Auri's interface.
        interface.0.children.lock().unwrap().push(Started { child, since: since.map(|s| s + 1), asked: Instant::now() });
        assert!(!interface.is_ours(pid));
        // A process whose start could not be read is never taken for it either.
        interface.0.children.lock().unwrap()[0].since = None;
        assert!(!interface.is_ours(pid));
        interface.0.children.lock().unwrap()[0].since = since;
        assert!(interface.is_ours(pid), "the number and the start it had when it was started");
        interface.stop();
        assert!(!interface.is_ours(pid), "an interface that was ended is no longer one");
    }
}
