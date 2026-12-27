//! Prefixes in use, found and served: every few seconds Auri looks for the
//! user's `wineserver` processes, and starts its host (`auri-wine-host*.exe`)
//! in the prefix of each it has not served yet, with the Wine of that
//! server and some of its environment, so that a program written for NVDA
//! finds a screen reader to speak through, whichever was started first. A
//! server is only a process that calls itself one, and its environment its
//! own word: the Wine is the system's beside a server of the system's, never
//! one the environment names, and of the environment only what says where
//! windows are shown is passed on (`PASSED_ON`). A Wine of the user's own
//! (unpacked in the home directory) is served once `auri wine setup` was run
//! for its prefix. A server in another mount namespace (a game in Steam's
//! container) is served from inside it (`wine_container.rs`).

use std::collections::HashMap;
use std::ffi::OsString;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How often the servers are looked for: a program that speaks as it
/// starts is not heard until its prefix is served. Only processes not seen
/// before are looked at, and a server once, so a look costs a reading of
/// `/proc` (and, while a server's prefix is not served, a look for a program
/// of the user's in it).
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// A Wine server of the user's, and what its prefix is served with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Server {
    pub pid: u32,
    pub prefix: PathBuf,
    /// The `wine` beside the server's program.
    pub loader: PathBuf,
    /// The server's environment, which its programs run in: its own word, of which only some is passed on.
    pub environment: Vec<(OsString, OsString)>,
    /// A prefix of 32 bits only, where a program of 64 bits cannot run.
    pub win32: bool,
    /// The server runs in another mount namespace (a container): its host is started inside (`wine_container.rs`).
    pub contained: bool,
}

/// Where Auri's programs for Wine are: `AURI_WINE_DIR` (empty: nowhere), else
/// beside Auri's program in a build (`target/wine`) or an installation (`lib/auri/wine`).
pub(crate) fn programs() -> Option<PathBuf> {
    let has = |d: &Path| d.join("auri-wine-host64.exe").is_file() || d.join("auri-wine-host32.exe").is_file();
    if let Some(dir) = std::env::var_os("AURI_WINE_DIR") {
        return Some(PathBuf::from(dir)).filter(|d| !d.as_os_str().is_empty() && has(d));
    }
    let exe = std::env::current_exe().ok()?;
    let here = exe.parent()?;
    [here.join("../wine"), here.join("../lib/auri/wine"), PathBuf::from("/usr/lib/auri/wine")].into_iter().find(|d| has(d))
}

/// A prefix of 32 bits only: Wine says so at the start of its registry, which can be large. A registry that is a
/// link or no file (a pipe, which would never end) is not read.
pub(crate) fn is_win32(prefix: &Path) -> bool {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let mut start = Vec::new();
    let flags = (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32;
    let read = std::fs::OpenOptions::new().read(true).custom_flags(flags).open(prefix.join("system.reg")).and_then(|f| {
        if !f.metadata()?.is_file() {
            return Err(std::io::Error::other("not a file"));
        }
        f.take(4096).read_to_end(&mut start)
    });
    read.is_ok() && says_win32(&start)
}

/// Whether the start of a prefix's registry says it is of 32 bits only.
pub(crate) fn says_win32(start: &[u8]) -> bool {
    String::from_utf8_lossy(start).lines().take(10).any(|l| l.trim() == "#arch=win32")
}

/// The host for a prefix: of 32 bits in a prefix of 32 bits, else of 64 (which serves programs of both).
pub(crate) fn host_for(programs: &Path, win32: bool) -> PathBuf {
    programs.join(if win32 { "auri-wine-host32.exe" } else { "auri-wine-host64.exe" })
}

/// Look for servers, and start a host for each new one, until Auri stops.
pub fn watch(info: PathBuf) {
    let Some(programs) = programs() else {
        tracing::debug!("Auri's programs for Wine are not installed: programs written for NVDA under Wine will not speak");
        return;
    };
    tokio::spawn(async move {
        // Each prefix, by the server that last ran it.
        let mut served: HashMap<PathBuf, u32> = HashMap::new();
        let mut seen = Seen::default();
        let session = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
        loop {
            let already: Vec<(PathBuf, u32)> = served.iter().map(|(prefix, pid)| (prefix.clone(), *pid)).collect();
            let session = session.clone();
            let (found, kept) = tokio::task::spawn_blocking(move || {
                let mut found = servers(&mut seen);
                // Only programs of Auri's own session: another session's (another Auri's,
                // or a test's) speak through the Auri of theirs.
                found.retain(|s| in_session(&s.environment, session.as_deref()));
                // A host is started only while a program of the user's runs in the
                // prefix, which keeps its server running: started as the prefix shuts
                // down, it would start a server again, and be started again for it.
                found.retain(|s| already.contains(&(s.prefix.clone(), s.pid)) || users_program_runs(&s.prefix));
                (found, seen)
            })
            .await
            .unwrap_or_default();
            seen = kept;
            served.retain(|prefix, pid| found.iter().any(|s| &s.prefix == prefix && s.pid == *pid));
            for server in found {
                if served.get(&server.prefix) == Some(&server.pid) {
                    continue;
                }
                served.insert(server.prefix.clone(), server.pid);
                if server.contained {
                    crate::wine_container::start_host(&server, &info).await;
                } else if crate::wine_container::confined(server.pid) {
                    tracing::debug!(pid = server.pid, "a Wine server shut in more than Auri: not served");
                } else {
                    // Programs that bring no client library of NVDA's find Auri's.
                    let (prefix, from) = (server.prefix.clone(), programs.clone());
                    let _ = tokio::task::spawn_blocking(move || crate::wine_client::stage(&prefix, &from)).await;
                    start_host(&server, &host_for(&programs, server.win32), &info);
                }
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
    });
}

/// Start the host in the server's prefix. It ends with the prefix, and a second one ends at once.
pub(crate) fn start_host(server: &Server, host: &Path, info: &Path) {
    tracing::debug!(prefix = %server.prefix.display(), "serving programs written for NVDA in a Wine prefix");
    let mut command = tokio::process::Command::new(&server.loader);
    command.arg(host);
    give_environment(&mut command, server, info);
    match command.spawn() {
        Ok(mut child) => {
            tokio::spawn(async move { child.wait().await });
        }
        Err(e) => tracing::debug!(error = %e, loader = %server.loader.display(), "the host could not be started in a Wine prefix"),
    }
}

/// What of a server's environment its host is given (with the `LC_` ones): where its windows are shown (and the
/// file that lets it onto the X server, elsewhere than in the user's home under most display managers), its
/// language, the user's places, how its Wine was told to wait (a program told otherwise than its server is refused by
/// it), and that it is Proton's (`wine/host.c` tells a game from what Proton runs beside it by that). Never what chooses code to run (`LD_PRELOAD`, `GCONV_PATH`, `WINELOADER`, `WINEDLLOVERRIDES`,
/// `WINEDLLPATH`, `WINESERVER`): the environment is the server's own word, and what starts the host (`nsenter`, for
/// a server in a container) runs outside any container the server is in. (The `wine` of a server in a container is
/// given Proton's places for its libraries inside it only: `wine_container.rs`.)
const PASSED_ON: [&str; 10] =
    ["DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY", "XDG_RUNTIME_DIR", "HOME", "LANG", "WINEARCH", "WINEESYNC", "WINEFSYNC", "STEAM_COMPAT_DATA_PATH"];

/// The environment the host of a server's prefix is started in: what of the server's is passed on, and Auri's own.
pub(crate) fn give_environment(command: &mut tokio::process::Command, server: &Server, info: &Path) {
    let passed = server.environment.iter().filter(|(k, _)| k.to_str().is_some_and(|k| PASSED_ON.contains(&k) || k.starts_with("LC_")));
    command
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .envs(passed.map(|(k, v)| (k, v)))
        .env("WINEPREFIX", &server.prefix)
        .env("AURI_WINE_INFO", info)
        .env("WINEDEBUG", "-all")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0);
}

/// The processes looked at before: Wine servers (with what serves their
/// prefix, when they run in Auri's mount namespace), others, and others seen
/// once (a process that has just forked has its parent's name until it
/// starts its own program: it is set aside once seen twice, a look apart).
#[derive(Default)]
struct Seen {
    servers: HashMap<u32, Option<Server>>,
    others: std::collections::HashSet<u32>,
    once: std::collections::HashSet<u32>,
}

/// The user's Wine servers that run in Auri's mount namespace.
fn servers(seen: &mut Seen) -> Vec<Server> {
    let uid = std::fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(u32::MAX);
    let namespace = std::fs::read_link("/proc/self/ns/mnt").ok();
    let Ok(entries) = std::fs::read_dir("/proc") else { return Vec::new() };
    let running: std::collections::HashSet<u32> = entries.flatten().filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok()).collect();
    seen.servers.retain(|pid, _| running.contains(pid));
    seen.others.retain(|pid| running.contains(pid));
    seen.once.retain(|pid| running.contains(pid));
    for &pid in &running {
        if seen.servers.contains_key(&pid) || seen.others.contains(&pid) {
            continue;
        }
        let dir = PathBuf::from(format!("/proc/{pid}"));
        let ours = std::fs::metadata(&dir).is_ok_and(|m| m.uid() == uid);
        let Ok(name) = std::fs::read_to_string(dir.join("comm")) else { continue };
        let client = || std::fs::read(dir.join("cmdline")).is_ok_and(|line| asks_a_server(&line));
        if ours && name.trim() == "wineserver" && client() {
            // `wineserver -w` or `-k` (as scripts and winetricks run it): it waits for or ends the prefix's
            // server, and is none itself.
            seen.once.remove(&pid);
            seen.others.insert(pid);
        } else if ours && name.trim() == "wineserver" {
            seen.once.remove(&pid);
            // What a server runs with does not change: it is read once.
            let (exe, environ) = (std::fs::read_link(dir.join("exe")).ok(), std::fs::read(dir.join("environ")).ok());
            let served = if std::fs::read_link(dir.join("ns/mnt")).ok() != namespace {
                use crate::wine_container::Found;
                match exe.zip(environ).map(|(exe, env)| crate::wine_container::server(pid, &exe, &env)) {
                    Some(Found::Served(s)) => Some(s),
                    // A new prefix not saved yet: read again at the next look.
                    Some(Found::NotYet) => continue,
                    Some(Found::Never) | None => None,
                }
            } else {
                exe.zip(environ).and_then(|(exe, env)| server(pid, &exe, &env))
            };
            seen.servers.insert(pid, served);
        } else if seen.once.remove(&pid) {
            seen.others.insert(pid);
        } else {
            seen.once.insert(pid);
        }
    }
    seen.servers.values().flatten().cloned().collect()
}

/// Whether the command line of a process named `wineserver` is of one that asks the prefix's server to
/// end or waits for it to (`-k`, `--kill`, `-w`, `--wait`), rather than of the server.
fn asks_a_server(line: &[u8]) -> bool {
    line.split(|b| *b == 0).skip(1).any(|argument| {
        let argument = String::from_utf8_lossy(argument);
        let option = argument.split('=').next().unwrap_or_default();
        matches!(option, "-w" | "--wait" | "--kill") || (option.starts_with("-k") && option[2..].chars().all(|c| c.is_ascii_digit()))
    })
}

/// Wine's own programs, in every prefix, and Auri's host: not the user's.
const WINE_OWN: [&str; 11] = [
    "services.exe",
    "winedevice.exe",
    "plugplay.exe",
    "svchost.exe",
    "rpcss.exe",
    "explorer.exe",
    "conhost.exe",
    "wineboot.exe",
    "winemenubuilder.exe",
    "auri-wine-host64.exe",
    "auri-wine-host32.exe",
];

/// What runs beside a game in a prefix of Proton's, before it and after it: Proton's stand-in for Steam starts the
/// game and stays until the prefix shuts down. In another prefix these are programs of the user's (Steam itself, a
/// page of the control panel), or the first sign of one: `start.exe` starts a program named on the command line, and
/// the host that comes with it is there before the program's window.
const PROTON_OWN: [&str; 6] = ["start.exe", "steam.exe", "steamservice.exe", "steamwebhelper.exe", "rundll32.exe", "winedbg.exe"];

/// Whether a program of the user's runs in the prefix: a process of Wine's
/// (its program is Wine's loader) running something not Wine's own.
fn users_program_runs(prefix: &Path) -> bool {
    let uid = std::fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(u32::MAX);
    let Ok(entries) = std::fs::read_dir("/proc") else { return false };
    let mut proton = is_protons(prefix, &[]);
    let lines: Vec<Vec<u8>> = entries
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit())))
        .filter_map(|e| {
            let dir = e.path();
            let ours = std::fs::metadata(&dir).is_ok_and(|m| m.uid() == uid);
            if !ours || !std::fs::read_link(dir.join("exe")).is_ok_and(|exe| is_wine_process(&exe)) {
                return None;
            }
            let environment = environment(&std::fs::read(dir.join("environ")).ok()?);
            if prefix_of(&environment).as_deref() != Some(prefix) {
                return None;
            }
            proton |= is_protons(prefix, &environment);
            std::fs::read(dir.join("cmdline")).ok()
        })
        .collect();
    any_users_program(&lines, proton)
}

/// Whether a prefix is one of Proton's: Steam says so to what it runs, and keeps it in a directory of its own.
fn is_protons(prefix: &Path, environment: &[(OsString, OsString)]) -> bool {
    variable(environment, "STEAM_COMPAT_DATA_PATH").is_some() || prefix.components().any(|c| c.as_os_str() == "compatdata")
}

/// Whether one of the command lines of a prefix's processes is of a program of the user's. In a prefix of
/// Proton's only a Windows program is one (what starts the game names it before it runs, and waits for the
/// prefix to end after it), and none is while the prefix is still being made or brought up to date: a program
/// started from outside meanwhile can break the desktop Proton is setting up, and the game with it.
pub(crate) fn any_users_program(lines: &[Vec<u8>], proton: bool) -> bool {
    if !proton {
        return lines.iter().any(|line| is_users_program(line));
    }
    let names: Vec<String> = lines.iter().map(|line| program_name(line)).collect();
    !names.iter().any(|n| n == "wineboot.exe")
        && names.iter().any(|n| n.ends_with(".exe") && !WINE_OWN.contains(&n.as_str()) && !PROTON_OWN.contains(&n.as_str()))
}

/// Whether a server runs in Auri's session: its runtime directory is Auri's (one without is taken to be).
pub(crate) fn in_session(environment: &[(OsString, OsString)], session: Option<&Path>) -> bool {
    match (variable(environment, "XDG_RUNTIME_DIR"), session) {
        (Some(theirs), Some(ours)) => theirs == ours,
        _ => true,
    }
}

/// A process Wine runs a Windows program in: its program is Wine's loader.
pub(crate) fn is_wine_process(exe: &Path) -> bool {
    exe.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("wine") && n != "wineserver")
}

/// The program a Wine process runs, by its command line: its file's name, in small letters.
fn program_name(cmdline: &[u8]) -> String {
    let first = cmdline.split(|b| *b == 0).next().unwrap_or_default();
    String::from_utf8_lossy(first).rsplit(['/', '\\']).next().unwrap_or_default().to_lowercase()
}

/// The program a Wine process runs, from its command line, is the user's.
pub(crate) fn is_users_program(cmdline: &[u8]) -> bool {
    let name = program_name(cmdline);
    !name.is_empty() && !WINE_OWN.contains(&name.as_str())
}

/// A process's environment, from `/proc/<pid>/environ`.
pub(crate) fn environment(environ: &[u8]) -> Vec<(OsString, OsString)> {
    environ
        .split(|b| *b == 0)
        .filter_map(|pair| {
            let at = pair.iter().position(|b| *b == b'=')?;
            Some((OsString::from(std::ffi::OsStr::from_bytes(&pair[..at])), OsString::from(std::ffi::OsStr::from_bytes(&pair[at + 1..]))))
        })
        .collect()
}

fn variable(environment: &[(OsString, OsString)], name: &str) -> Option<PathBuf> {
    environment.iter().find(|(k, _)| k == name).map(|(_, v)| PathBuf::from(v)).filter(|v| !v.as_os_str().is_empty())
}

/// The prefix of a process that runs a Windows program; none for any other process.
pub(crate) fn wine_prefix_of(pid: u32) -> Option<PathBuf> {
    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    if !is_wine_process(&exe) {
        return None;
    }
    prefix_of(&environment(&std::fs::read(format!("/proc/{pid}/environ")).ok()?))
}

/// The prefix a process of Wine's runs in: `WINEPREFIX`, else the user's `~/.wine`.
pub(crate) fn prefix_of(environment: &[(OsString, OsString)]) -> Option<PathBuf> {
    variable(environment, "WINEPREFIX").or_else(|| variable(environment, "HOME").map(|h| h.join(".wine")))
}

/// What serves the prefix of a server in Auri's mount namespace, from its program and its environment: a server of
/// the system's only.
pub(crate) fn server(pid: u32, exe: &Path, environ: &[u8]) -> Option<Server> {
    served_here(pid, exe, environ, of_the_system)
}

/// What serves the prefix of a server in Auri's own mount namespace: none when the server is shut in more
/// than its host would be (as a container's is, `wine_container.rs`).
fn served_here(pid: u32, exe: &Path, environ: &[u8], trusted: impl Fn(&Path) -> bool) -> Option<Server> {
    let server = server_trusting(pid, exe, environ, trusted)?;
    if crate::wine_container::confined(pid) {
        tracing::debug!(pid, "a Wine server shut in more than Auri (its own network, or a seccomp filter): not served");
        return None;
    }
    Some(server)
}

/// Whether a file or directory is root's, and no other may change it: the system's, not the user's or a program's.
pub(crate) fn of_the_system(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.uid() == 0 && m.mode() & 0o022 == 0)
}

/// What serves a server's prefix, when `trusted` takes the server's program, its directory and the `wine` beside it.
/// The `wine` is never the one its environment names (`WINELOADER`): that is the server's own word.
pub(crate) fn server_trusting(pid: u32, exe: &Path, environ: &[u8], trusted: impl Fn(&Path) -> bool) -> Option<Server> {
    let environment = environment(environ);
    let prefix = prefix_of(&environment)?;
    let beside = exe.parent()?;
    if !trusted(exe) || !trusted(beside) {
        tracing::debug!(pid, exe = %exe.display(), "a Wine server not of the system's: its prefix is served once `auri wine setup` was run for it");
        return None;
    }
    let loader = ["wine", "wine64"].iter().map(|n| beside.join(n)).find(|p| p.is_file() && trusted(p))?;
    let win32 = is_win32(&prefix);
    Some(Server { pid, prefix, loader, environment, win32, contained: false })
}

#[cfg(test)]
mod tests {
    use super::{any_users_program, asks_a_server, is_protons, served_here};
    use std::path::Path;

    #[test]
    fn a_server_in_auris_files_but_shut_in_more_is_not_served() {
        let dir = std::env::temp_dir().join(format!("auri-served-here-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["wineserver", "wine"] {
            std::fs::write(dir.join(name), b"").unwrap();
        }
        let environ = format!("WINEPREFIX={}/pfx\0", dir.display());
        let served = |pid: u32| served_here(pid, &dir.join("wineserver"), environ.as_bytes(), |_: &Path| true);
        // A process as the user's own, and one in a network of its own (`unshare -rn`) that sees the same files.
        let mut free = std::process::Command::new("sleep").arg("5").spawn().unwrap();
        let mut shut = std::process::Command::new("unshare").args(["-rn", "sleep", "5"]).spawn();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let free_served = served(free.id());
        let shut_served = shut.as_ref().ok().map(|c| served(c.id()));
        for child in std::iter::once(&mut free).chain(shut.as_mut().ok()) {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_dir_all(&dir);
        if crate::wine_container::confined(std::process::id()) {
            // Tests that run shut in themselves (a seccomp filter) serve nothing, which is all that can be seen.
            assert!(free_served.is_none());
        } else {
            assert!(free_served.is_some_and(|s| !s.contained && s.loader == dir.join("wine")));
        }
        assert_eq!(shut_served.flatten(), None, "shut in more: not served");
    }

    #[test]
    fn beside_a_game_of_steams_only_the_game_is_a_program_of_the_users() {
        let lines = |all: &[&str]| all.iter().map(|l| l.replace('|', "\0").into_bytes()).collect::<Vec<_>>();
        let steam = "c:\\windows\\system32\\steam.exe|Z:\\games\\game.exe|";
        let loader = "/proton/files/bin/wine64|c:\\windows\\system32\\steam.exe|Z:\\games\\game.exe|";
        let own = "C:\\windows\\system32\\services.exe|";
        // Before the game: what starts it names it already.
        assert!(!any_users_program(&lines(&[loader, own]), true));
        assert!(!any_users_program(&lines(&[steam, own, "start.exe|/exec|game.exe|"]), true));
        // The game, though not while the prefix is still being made.
        let game = "Z:\\games\\Game.exe|-windowed|";
        assert!(any_users_program(&lines(&[steam, own, game]), true));
        assert!(!any_users_program(&lines(&[steam, "C:\\windows\\system32\\wineboot.exe|--init|", game]), true));
        // In a prefix of the user's own, Steam is a program of the user's.
        assert!(any_users_program(&lines(&["C:\\Program Files (x86)\\Steam\\steam.exe|", own]), false));
        assert!(any_users_program(&lines(&[own, "C:\\windows\\system32\\start.exe|/exec|a.exe|"]), false));
        assert!(is_protons(Path::new("/s/steamapps/compatdata/42/pfx"), &[]));
        assert!(is_protons(Path::new("/pfx"), &[("STEAM_COMPAT_DATA_PATH".into(), "/s/42".into())]));
        assert!(!is_protons(Path::new("/home/u/.wine"), &[]));
    }

    #[test]
    fn a_wineserver_that_waits_for_or_ends_the_server_is_not_one() {
        assert!(asks_a_server(b"wineserver\0-w\0"));
        assert!(asks_a_server(b"/usr/bin/wineserver\0--wait\0"));
        assert!(asks_a_server(b"wineserver\0-k\0"));
        assert!(asks_a_server(b"wineserver\0-k9\0"));
        assert!(asks_a_server(b"wineserver\0--kill=15\0"));
        assert!(!asks_a_server(b"/usr/bin/wineserver\0"));
        assert!(!asks_a_server(b"wineserver\0-p\0"));
        assert!(!asks_a_server(b"wineserver\0--persistent=10\0-d1\0"));
        assert!(!asks_a_server(b"wineserver\0-kx\0"));
    }
}
