//! The accessibility doctor: which windows on screen expose no accessibility
//! information, and why.
//!
//! Chromium-family applications decide once, when they start, whether to join
//! the accessibility bus. One that started before any assistive technology
//! was running stays invisible until it is restarted. Auri cannot fix that
//! from outside; it can tell the user exactly what is wrong.

use auri_atspi::Platform;
use auri_i18n::{Language, Message};
use std::collections::HashSet;
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, Window};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub pid: u32,
    pub title: String,
    /// The process has the shape of a Chromium-family application.
    pub chromium_family: bool,
}

impl Finding {
    pub fn message(&self, language: Language) -> String {
        let unnamed = auri_i18n::unnamed_window(language);
        let application = Some(self.title.trim()).filter(|t| !t.is_empty()).unwrap_or(unnamed);
        let message = if self.chromium_family { Message::StartedBeforeAuri { application } } else { Message::NoAccessibility { application } };
        auri_i18n::text(language, &message)
    }
}

/// Top-level windows whose process is not on the accessibility bus.
///
/// In a Wayland session nobody tells which windows there are: the X server
/// there knows those of old programs only, and on some desktops is started by
/// the first that asks it anything. The programs of the Chromium family are
/// found by their processes, and are the ones the user can do something about.
pub async fn inaccessible_windows(platform: &Platform, session: &crate::session::Session) -> Vec<Finding> {
    let on_bus: HashSet<u32> = platform.application_pids().await.into_iter().collect();
    match session.display {
        crate::session::Display::X11(_) => {}
        crate::session::Display::Wayland => {
            let running = tokio::task::spawn_blocking(processes).await.unwrap_or_default();
            return chromium_unseen(&running, &on_bus);
        }
        crate::session::Display::None => return Vec::new(),
    }
    let windows = tokio::task::spawn_blocking(x11_client_windows).await.unwrap_or_default();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (pid, title) in windows {
        if pid == std::process::id() || on_bus.contains(&pid) || !seen.insert(pid) {
            continue;
        }
        // A browser's windows belong to its main process; helpers are its children.
        if on_bus.iter().any(|p| is_ancestor(pid, *p)) {
            continue;
        }
        out.push(Finding { pid, title, chromium_family: looks_like_chromium(pid) });
    }
    out
}

/// (process id, title) of every client window the window manager lists.
fn x11_client_windows() -> Vec<(u32, String)> {
    let Ok((conn, screen)) = x11rb::connect(None) else { return Vec::new() };
    let root = conn.setup().roots[screen].root;
    let atom = |name: &str| conn.intern_atom(false, name.as_bytes()).ok().and_then(|c| c.reply().ok()).map(|r| r.atom);
    let (Some(list), Some(pid_atom), Some(name_atom), Some(utf8)) =
        (atom("_NET_CLIENT_LIST"), atom("_NET_WM_PID"), atom("_NET_WM_NAME"), atom("UTF8_STRING"))
    else {
        return Vec::new();
    };
    let windows: Vec<Window> = conn
        .get_property(false, root, list, AtomEnum::WINDOW, 0, 4096)
        .ok()
        .and_then(|c| c.reply().ok())
        .and_then(|r| r.value32().map(|v| v.collect()))
        .unwrap_or_default();
    let mut out = Vec::new();
    for w in windows {
        let pid = conn
            .get_property(false, w, pid_atom, AtomEnum::CARDINAL, 0, 1)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| r.value32().and_then(|mut v| v.next()));
        let Some(pid) = pid else { continue };
        let title = conn
            .get_property(false, w, name_atom, utf8, 0, 256)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| String::from_utf8_lossy(&r.value).into_owned())
            .unwrap_or_default();
        out.push((pid, title));
    }
    out
}

pub(crate) fn parent_of(pid: u32) -> Option<u32> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The command name is in parentheses and may contain spaces: parse after the last ')'.
    stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
}

pub(crate) fn is_ancestor(ancestor: u32, mut pid: u32) -> bool {
    for _ in 0..32 {
        match parent_of(pid) {
            Some(p) if p == ancestor => return true,
            Some(p) if p > 1 => pid = p,
            _ => return false,
        }
    }
    false
}

/// A Chromium-family application has helper processes started with a
/// `--type=` argument (zygote, renderer, utility, …).
fn looks_like_chromium(pid: u32) -> bool {
    let Ok(dir) = std::fs::read_dir("/proc") else { return false };
    for entry in dir.flatten() {
        let Some(child) = entry.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        if parent_of(child) != Some(pid) {
            continue;
        }
        if let Ok(cmd) = std::fs::read(format!("/proc/{child}/cmdline")) {
            // These processes rewrite their command line, so arguments may be
            // separated by spaces instead of NUL bytes: search the raw bytes.
            let has_type = cmd.windows(7).any(|w| w == b"--type=");
            if has_type {
                return true;
            }
        }
    }
    false
}

/// A process of this user.
#[derive(Clone, Debug)]
struct Process {
    pid: u32,
    parent: u32,
    /// Its name, as the kernel has it.
    name: String,
    /// What a helper process of a Chromium says it is: `renderer`, `zygote`.
    kind: Option<String>,
    /// Whether it was started in another session of the user's, which has
    /// another accessibility bus; `None` when it does not say.
    elsewhere: Option<bool>,
}

/// Whether a process with this environment was started in another session than
/// the one whose directory is `ours`. Snap gives its programs a directory
/// inside that of the session. `None` when nothing says it.
fn is_elsewhere(environment: &[u8], ours: Option<&[u8]>) -> Option<bool> {
    let (ours, theirs) = (ours?, crate::java_attach::session_of(environment)?);
    Some(!theirs.strip_prefix(ours).is_some_and(|rest| rest.is_empty() || rest.starts_with(b"/")))
}

/// The processes of this user.
fn processes() -> Vec<Process> {
    use std::os::unix::{ffi::OsStrExt as _, fs::MetadataExt};
    let session = std::env::var_os("XDG_RUNTIME_DIR").filter(|dir| !dir.is_empty());
    let owner = |path: &std::path::Path| std::fs::metadata(path).ok().map(|m| m.uid());
    let me = owner("/proc/self".as_ref());
    let Ok(dir) = std::fs::read_dir("/proc") else { return Vec::new() };
    let of_mine = dir.flatten().filter(|entry| owner(&entry.path()) == me).filter_map(|entry| {
        let pid = entry.file_name().to_str()?.parse::<u32>().ok()?;
        let command = String::from_utf8_lossy(&std::fs::read(entry.path().join("cmdline")).ok()?).replace('\0', " ");
        let kind = command.split_once(" --type=").and_then(|(_, rest)| rest.split_whitespace().next()).map(str::to_string);
        let name = std::fs::read_to_string(entry.path().join("comm")).ok()?.trim().to_string();
        let environment = std::fs::read(entry.path().join("environ")).unwrap_or_default();
        let elsewhere = is_elsewhere(&environment, session.as_ref().map(|dir| dir.as_bytes()));
        Some(Process { pid, parent: parent_of(pid)?, name, kind, elsewhere })
    });
    of_mine.collect()
}

/// The programs of the Chromium family that show pages in this session and are
/// not on the accessibility bus with any of their processes.
fn chromium_unseen(running: &[Process], on_bus: &HashSet<u32>) -> Vec<Finding> {
    let process = |pid: u32| running.iter().find(|p| p.pid == pid);
    // The program a helper process belongs to: the first above it that is none.
    let program = |helper: &Process| {
        let above = std::iter::successors(process(helper.parent), |p| process(p.parent)).take(32);
        above.into_iter().find(|p| p.kind.is_none())
    };
    // A Chromium wipes its environment, so what started it is asked. Where nothing says it, it is of this session.
    let elsewhere = |p: &Process| std::iter::successors(Some(p), |p| process(p.parent)).take(32).find_map(|p| p.elsewhere) == Some(true);
    let mut seen: HashSet<u32> = running.iter().filter(|p| on_bus.contains(&p.pid)).filter_map(|p| if p.kind.is_some() { program(p) } else { Some(p) }).map(|p| p.pid).collect();
    let pages = running.iter().filter(|p| p.kind.as_deref() == Some("renderer"));
    let unseen = pages.filter_map(program).filter(|p| !elsewhere(p) && seen.insert(p.pid));
    unseen.map(|p| Finding { pid: p.pid, title: p.name.clone(), chromium_family: true }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_of_the_chromium_family_that_is_not_on_the_bus_is_found_by_its_processes() {
        let process = |pid, parent, name: &str, kind: Option<&str>| Process { pid, parent, name: name.into(), kind: kind.map(str::to_string), elsewhere: None };
        let running = [
            process(10, 1, "chromium", None),
            process(11, 10, "chromium", Some("zygote")),
            process(12, 11, "chromium", Some("renderer")),
            process(13, 11, "chromium", Some("renderer")),
            // Its program waits without a page: nothing is there to read.
            process(20, 1, "slack", None),
            process(21, 20, "slack", Some("zygote")),
            process(30, 1, "code", None),
            process(31, 30, "code", Some("renderer")),
            process(40, 1, "bash", None),
            // In another session of the user's, where another Auri may read it. Only what started it says so.
            Process { elsewhere: Some(true), ..process(50, 1, "sway", None) },
            process(51, 50, "brave", None),
            process(52, 51, "brave", Some("renderer")),
            Process { elsewhere: Some(false), ..process(60, 1, "gnome-shell", None) },
            process(61, 60, "vivaldi", None),
            process(62, 61, "vivaldi", Some("renderer")),
        ];
        let named = |on_bus: &[u32]| chromium_unseen(&running, &on_bus.iter().copied().collect()).into_iter().map(|f| (f.pid, f.title)).collect::<Vec<_>>();
        assert_eq!(named(&[61]), [(10, "chromium".to_string()), (30, "code".to_string())], "each once");
        assert_eq!(named(&[10, 40, 61]), [(30, "code".to_string())]);
        assert_eq!(named(&[10, 31]), [(61, "vivaldi".to_string())], "a helper process of the other is on the bus");
        assert!(processes().iter().any(|p| p.pid == std::process::id()));
    }

    #[test]
    fn a_program_is_of_the_session_whose_directory_it_was_started_with() {
        let elsewhere = |environment: &[u8]| is_elsewhere(environment, Some(b"/run/user/1000"));
        assert_eq!(elsewhere(b"HOME=/home/x\0XDG_RUNTIME_DIR=/run/user/1000\0"), Some(false));
        assert_eq!(elsewhere(b"XDG_RUNTIME_DIR=/run/user/1000/snap.chromium\0"), Some(false));
        assert_eq!(elsewhere(b"XDG_RUNTIME_DIR=/run/user/10001\0"), Some(true));
        assert_eq!(elsewhere(b"XDG_RUNTIME_DIR=/tmp/another/run\0"), Some(true));
        assert_eq!(elsewhere(b"HOME=/home/x\0"), None);
        assert_eq!(elsewhere(&[0; 64]), None, "a Chromium wipes its own");
        assert_eq!(is_elsewhere(b"XDG_RUNTIME_DIR=/run/user/1000\0", None), None);
    }

    #[test]
    fn messages_say_what_to_do() {
        let f = Finding { pid: 1, title: "Inbox - Chromium".into(), chromium_family: true };
        assert_eq!(
            f.message(Language::English),
            "Inbox - Chromium is not accessible because it was started before Auri. Close it and start it again."
        );
        let g = Finding { pid: 2, title: " ".into(), chromium_family: false };
        assert_eq!(g.message(Language::English), "A window does not provide accessibility information.");
        assert_eq!(g.message(Language::Turkish), "Bir pencere erişilebilirlik bilgisi sağlamıyor.");
    }

    #[test]
    fn own_process_ancestry() {
        let me = std::process::id();
        let parent = parent_of(me).expect("parent of the test process");
        assert!(is_ancestor(parent, me));
        assert!(!is_ancestor(me, parent));
    }
}
