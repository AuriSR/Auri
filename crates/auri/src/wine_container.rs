//! Prefixes whose Wine server runs in a container (a game in Steam's, which
//! Proton runs in a mount namespace of its own, and of its own user
//! namespace where the system lets users make them): served from outside
//! as those in Auri's namespace are, by starting the host inside.
//!
//! What the container sees is not what Auri sees, but the prefix is the
//! same files at the same place (Steam shows the user's home inside): the
//! host is copied into it (`C:\Program Files\Auri`, as `auri wine setup`
//! does) and the file that names the bridge with it
//! (`C:\ProgramData\Auri\wine.json`, taken away as Auri stops), never
//! through a link the container left there (`wine_prefix_files.rs`), and the
//! host is started in the server's namespaces by `nsenter`, with the `wine`
//! beside the server's (its path inside, looked at through the server's
//! root) and what of its environment is passed on (`wine_discovery.rs`).
//! Proton's places for its own libraries (`LD_LIBRARY_PATH`, `WINEDLLPATH`)
//! are given to that `wine` only, by the container's `env` once inside.
//! The bridge is a port on the loopback, which Steam's container shares.
//!
//! The host runs in Auri's network, process and IPC namespaces, with what
//! the container can write (the prefix, its `wine`): only a container shut
//! in no more than that is served so, one that shares those namespaces with
//! Auri and has no seccomp filter. One that may not gain privileges (any
//! made by `bwrap`) has its host started so too. A container shut in more
//! (a Flatpak's, with its own namespaces and seccomp filter), or one Auri
//! may not enter (made by a privileged helper, with no namespace of the
//! user's), is left to `auri wine run`, which starts the host inside it.
use std::ffi::{OsStr, OsString};
use std::os::fd::AsFd;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::wine_discovery::{is_win32, Server};

/// What a server in a container is found to be.
pub(crate) enum Found {
    Served(Server),
    /// Not to be served, for as long as it runs.
    Never,
    /// Its prefix is not made yet (a new one, before the server first saved it): looked at again.
    NotYet,
}

/// What serves a prefix whose server runs in another mount namespace: its program and its environment are
/// read as of any server, its prefix must be the same files seen from here at the same place, and its `wine`
/// is looked for through its root, beside its program (never the one its environment names).
pub(crate) fn server(pid: u32, exe: &Path, environ: &[u8]) -> Found {
    if shut_in_more(&shut_in(&process(pid)), &shut_in(Path::new("/proc/self"))) {
        tracing::debug!(pid, "a Wine server in a container shut in more than Auri: left to `auri wine run`");
        return Found::Never;
    }
    let environment = crate::wine_discovery::environment(environ);
    let Some(prefix) = crate::wine_discovery::prefix_of(&environment) else { return Found::Never };
    let root = process(pid).join("root");
    let within = |p: &Path| root.join(p.strip_prefix("/").unwrap_or(p));
    if !within(&prefix).join("system.reg").is_file() {
        return Found::NotYet;
    }
    if !same_files(&within(&prefix), &prefix) {
        // Another directory is shown inside at that place (a sandbox's own prefix where the user has one too).
        tracing::debug!(pid, prefix = %prefix.display(), "a Wine server in a container, whose prefix is not seen from here");
        return Found::Never;
    }
    let inside = |p: &Path| within(p).is_file();
    let Some(loader) = exe.parent().and_then(|d| ["wine", "wine64"].iter().map(|n| d.join(n)).find(|p| inside(p))) else { return Found::Never };
    let win32 = is_win32(&prefix);
    Found::Served(Server { pid, prefix, loader, environment, win32, contained: true })
}

/// Whether process `pid` is shut in more than a host Auri starts would be (see [`shut_in_more`]): a server
/// in Auri's own mount namespace too, as one in a sandbox that shares Auri's files (`unshare -rn`, a seccomp
/// filter), whose prefix chooses code its host would run outside the sandbox.
pub(crate) fn confined(pid: u32) -> bool {
    shut_in_more(&shut_in(&process(pid)), &shut_in(Path::new("/proc/self")))
}

fn process(pid: u32) -> PathBuf {
    PathBuf::from(format!("/proc/{pid}"))
}

/// How a process is shut in: its network, process and IPC namespaces, its seccomp mode, whether it may not gain
/// privileges (`/proc/<pid>/status`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct ShutIn {
    namespaces: [Option<PathBuf>; 3],
    seccomp: Option<String>,
    no_new_privs: Option<String>,
}

fn shut_in(process: &Path) -> ShutIn {
    let namespace = |n: &str| std::fs::read_link(process.join("ns").join(n)).ok();
    let status = std::fs::read_to_string(process.join("status")).unwrap_or_default();
    let field = |name: &str| status.lines().find_map(|l| l.strip_prefix(name)).map(|v| v.trim().to_string());
    ShutIn { namespaces: [namespace("net"), namespace("pid"), namespace("ipc")], seccomp: field("Seccomp:"), no_new_privs: field("NoNewPrivs:") }
}

/// Whether a container's server is shut in more than its host would be, which runs in Auri's network, process and
/// IPC namespaces and with no seccomp filter. What cannot be read is taken to shut it in.
fn shut_in_more(theirs: &ShutIn, ours: &ShutIn) -> bool {
    theirs.namespaces.iter().any(Option::is_none) || theirs.namespaces != ours.namespaces || theirs.seccomp.as_deref() != Some("0")
}

/// Whether a container's server may not gain privileges where Auri may: its host is then started so too.
fn gains_none(theirs: &ShutIn, ours: &ShutIn) -> bool {
    theirs.no_new_privs.as_deref() != Some("0") && ours.no_new_privs.as_deref() == Some("0")
}

/// Whether two paths are one directory (a mount shows the same files at another place).
fn same_files(a: &Path, b: &Path) -> bool {
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}

/// A program as Auri's own path finds it: looked for before anything of the server's environment is given.
fn on_path(name: &str) -> PathBuf {
    std::env::var_os("PATH")
        .and_then(|paths| std::env::split_paths(&paths).map(|d| d.join(name)).find(|p| p.is_file()))
        .unwrap_or_else(|| PathBuf::from(name))
}

/// Whether a process runs in a user namespace other than Auri's: entered too, to be let into its mount namespace.
fn other_user_namespace(pid: u32) -> bool {
    std::fs::read_link(format!("/proc/{pid}/ns/user")).ok() != std::fs::read_link("/proc/self/ns/user").ok()
}

/// The command that runs `program` in the namespaces of process `pid`, unable to gain privileges when `gain_none`.
pub(crate) fn entering(pid: u32, user: bool, gain_none: bool, program: &Path) -> tokio::process::Command {
    let mut command = if gain_none {
        let mut command = tokio::process::Command::new(on_path("setpriv"));
        command.args(["--no-new-privs", "--"]).arg(on_path("nsenter"));
        command
    } else {
        tokio::process::Command::new(on_path("nsenter"))
    };
    command.arg(format!("--target={pid}")).arg("--mount");
    if user {
        command.args(["--user", "--preserve-credentials"]);
    }
    command.arg("--").arg(program);
    command
}

/// What of a contained server's environment its `wine` is given inside the container only: Proton's places for
/// its own libraries, without which its host does not start. They choose code, from what the container can
/// write anyway, run inside it; never given to the `nsenter` that runs in Auri's namespaces.
const INSIDE_ONLY: [&str; 2] = ["LD_LIBRARY_PATH", "WINEDLLPATH"];

/// The command that starts `host` for a contained server, in its namespaces (see [`entering`]), its
/// [`INSIDE_ONLY`] variables given by the container's own `/usr/bin/env` once inside.
fn host_command(server: &Server, user: bool, gain_none: bool, host: &Path, info: &Path) -> tokio::process::Command {
    let inside: Vec<OsString> = INSIDE_ONLY
        .iter()
        .filter_map(|name| server.environment.iter().find(|(k, _)| k.as_os_str() == OsStr::new(name)))
        .map(|(k, v)| {
            let mut word = k.clone();
            word.push("=");
            word.push(v);
            word
        })
        .collect();
    let mut command = if inside.is_empty() {
        entering(server.pid, user, gain_none, &server.loader)
    } else {
        let mut command = entering(server.pid, user, gain_none, Path::new("/usr/bin/env"));
        command.args(&inside).arg(&server.loader);
        command
    };
    command.arg(host);
    crate::wine_discovery::give_environment(&mut command, server, info);
    command
}

/// Start the host in a container's prefix, from inside it. Its files are put there away from the runtime's workers.
pub(crate) async fn start_host(server: &Server, info: &Path) {
    let (prefix, info, pid) = (server.prefix.clone(), info.to_path_buf(), server.pid);
    let staged = tokio::task::spawn_blocking(move || {
        let base = crate::wine_prefix_files::open(&prefix).map_err(|e| e.to_string())?;
        // The prefix opened is the one the server sees, whatever links the container left above it.
        if !crate::wine_prefix_files::seen_by(base.as_fd(), pid, &prefix) {
            return Err("the prefix is not the one its server sees".to_string());
        }
        let host = crate::wine_setup::stage_at(&prefix, &base).map_err(|e| e.to_string())?;
        let info = crate::wine_records::mirror_for_container(&prefix, base, &info).ok_or("the bridge's file could not be put there")?;
        Ok::<_, String>((host, info))
    })
    .await;
    let (host, info) = match staged {
        Ok(Ok(staged)) => staged,
        Ok(Err(e)) => return tracing::debug!(error = %e, prefix = %server.prefix.display(), "the host could not be put in a container's prefix"),
        Err(_) => return,
    };
    let (theirs, ours) = (shut_in(&process(server.pid)), shut_in(Path::new("/proc/self")));
    if shut_in_more(&theirs, &ours) {
        return tracing::debug!(pid = server.pid, "a Wine server in a container shut in more than Auri: left to `auri wine run`");
    }
    tracing::debug!(prefix = %server.prefix.display(), pid = server.pid, "serving programs written for NVDA in a Wine prefix in a container");
    let mut command = host_command(server, other_user_namespace(server.pid), gains_none(&theirs, &ours), &host, &info);
    match command.spawn() {
        Ok(mut child) => {
            tokio::spawn(async move {
                if let Ok(status) = child.wait().await {
                    if !status.success() {
                        tracing::debug!(%status, "the host did not run in a container (one Auri may not enter)");
                    }
                }
            });
        }
        Err(e) => tracing::debug!(error = %e, "nsenter, which starts the host in a container, could not be run"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_is_run_in_the_servers_namespaces() {
        let command = entering(42, true, false, Path::new("/steam/proton/files/bin/wine"));
        let words: Vec<_> = command.as_std().get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        // Found on Auri's own path, before the server's environment is given.
        assert_eq!(Path::new(command.as_std().get_program()).file_name().and_then(|n| n.to_str()), Some("nsenter"));
        assert_eq!(words, ["--target=42", "--mount", "--user", "--preserve-credentials", "--", "/steam/proton/files/bin/wine"]);
        // In Auri's own user namespace, only the mount namespace is entered.
        let command = entering(42, false, false, Path::new("/usr/bin/wine"));
        assert_eq!(command.as_std().get_args().count(), 4);
        // For a server that may not gain privileges, nor may its host, from before it enters.
        let command = entering(42, false, true, Path::new("/usr/bin/wine"));
        let words: Vec<_> = command.as_std().get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(Path::new(command.as_std().get_program()).file_name().and_then(|n| n.to_str()), Some("setpriv"));
        assert_eq!(words[..2], ["--no-new-privs", "--"]);
        assert_eq!(Path::new(&words[2]).file_name().and_then(|n| n.to_str()), Some("nsenter"));
        assert_eq!(words[3..], ["--target=42", "--mount", "--", "/usr/bin/wine"]);
    }

    #[test]
    fn the_host_is_given_none_of_what_chooses_the_code_it_runs() {
        let environ = b"WINEPREFIX=/pfx\0DISPLAY=:1\0XAUTHORITY=/run/x\0LC_ALL=tr_TR.UTF-8\0WINEESYNC=1\0STEAM_COMPAT_DATA_PATH=/s/42\0LD_PRELOAD=/work/evil.so\0LD_LIBRARY_PATH=/work\0\
GCONV_PATH=/work\0WINELOADER=/work/loader\0WINEDLLOVERRIDES=x=n\0WINEDLLPATH=/work\0WINESERVER=/work/s\0PATH=/work\0";
        let environment = crate::wine_discovery::environment(environ);
        let server = Server { pid: 42, prefix: "/pfx".into(), loader: "/usr/bin/wine".into(), environment, win32: false, contained: true };
        let host = Path::new("/pfx/drive_c/Program Files/Auri/auri-wine-host.exe");
        let command = host_command(&server, false, false, host, Path::new("/pfx/drive_c/ProgramData/Auri/wine.json"));
        let given: std::collections::HashMap<String, String> =
            command.as_std().get_envs().filter_map(|(k, v)| Some((k.to_string_lossy().into_owned(), v?.to_string_lossy().into_owned()))).collect();
        for name in ["LD_PRELOAD", "LD_LIBRARY_PATH", "GCONV_PATH", "WINELOADER", "WINEDLLOVERRIDES", "WINEDLLPATH", "WINESERVER"] {
            assert!(!given.contains_key(name), "{name} was given");
        }
        assert_eq!(given["PATH"], "/usr/bin:/bin");
        assert_eq!((given["DISPLAY"].as_str(), given["LC_ALL"].as_str(), given["WINEESYNC"].as_str()), (":1", "tr_TR.UTF-8", "1"));
        assert_eq!((given["WINEPREFIX"].as_str(), given["XAUTHORITY"].as_str()), ("/pfx", "/run/x"));
        assert_eq!(given["STEAM_COMPAT_DATA_PATH"], "/s/42");
        // Started by Auri's own nsenter, not by a program the environment named.
        assert_eq!(Path::new(command.as_std().get_program()).file_name().and_then(|n| n.to_str()), Some("nsenter"));
        // Proton's places for its libraries reach its `wine` only, inside the container.
        let words: Vec<_> = command.as_std().get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(words, ["--target=42", "--mount", "--", "/usr/bin/env", "LD_LIBRARY_PATH=/work", "WINEDLLPATH=/work", "/usr/bin/wine", host.to_str().unwrap()]);
        // Without them, `wine` is started as it is.
        let environment = crate::wine_discovery::environment(b"WINEPREFIX=/pfx\0DISPLAY=:1\0");
        let server = Server { environment, ..server };
        let words: Vec<_> = host_command(&server, false, false, host, Path::new("/x")).as_std().get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(words, ["--target=42", "--mount", "--", "/usr/bin/wine", host.to_str().unwrap()]);
    }

    #[test]
    fn a_server_in_auris_namespace_is_never_given_protons_places() {
        let environment = crate::wine_discovery::environment(b"WINEPREFIX=/pfx\0LD_LIBRARY_PATH=/work\0WINEDLLPATH=/work\0");
        let server = Server { pid: 42, prefix: "/pfx".into(), loader: "/usr/bin/wine".into(), environment, win32: false, contained: false };
        let mut command = tokio::process::Command::new(&server.loader);
        command.arg("host.exe");
        crate::wine_discovery::give_environment(&mut command, &server, Path::new("/x"));
        assert!(command.as_std().get_envs().all(|(k, _)| k != "LD_LIBRARY_PATH" && k != "WINEDLLPATH"));
        assert_eq!(command.as_std().get_args().collect::<Vec<_>>(), ["host.exe"]);
    }

    #[test]
    fn a_server_shut_in_more_than_auri_is_not_served() {
        let ours = shut_in(Path::new("/proc/self"));
        assert!(!shut_in_more(&ours, &ours) || ours.seccomp.as_deref() != Some("0"));
        let mut theirs = ours.clone();
        theirs.namespaces[0] = Some("net:[1]".into());
        assert!(shut_in_more(&theirs, &ours));
        let mut theirs = ours.clone();
        theirs.seccomp = Some("2".into());
        assert!(shut_in_more(&theirs, &ours));
        let mut theirs = ours.clone();
        theirs.namespaces[2] = None;
        assert!(shut_in_more(&theirs, &ours));
        // One that may not gain privileges is served, its host started so too.
        let (mut theirs, mut ours) = (ours.clone(), ours);
        (theirs.no_new_privs, ours.no_new_privs) = (Some("1".into()), Some("0".into()));
        assert!(!shut_in_more(&theirs, &ours) || ours.seccomp.as_deref() != Some("0"));
        assert!(gains_none(&theirs, &ours) && !gains_none(&ours, &ours));
    }

    #[test]
    fn a_process_that_may_not_gain_privileges_is_seen_so() {
        let ours = shut_in(Path::new("/proc/self"));
        if ours.no_new_privs.as_deref() != Some("0") {
            return;
        }
        let Ok(mut child) = std::process::Command::new("setpriv").args(["--no-new-privs", "sleep", "5"]).spawn() else { return };
        std::thread::sleep(std::time::Duration::from_millis(200));
        let theirs = shut_in(&process(child.id()));
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(theirs.no_new_privs.as_deref(), Some("1"));
        assert!(gains_none(&theirs, &ours));
        assert_eq!(theirs.namespaces, ours.namespaces);
    }

    #[test]
    fn a_prefix_not_seen_from_here_is_not_served() {
        let own = shut_in(Path::new("/proc/self"));
        if shut_in_more(&own, &own) {
            eprintln!("the tests run with a seccomp filter themselves, as in Docker; not tried");
            return;
        }
        let environ = b"WINEPREFIX=/nowhere/at/all/pfx\0HOME=/nowhere\0";
        assert!(matches!(server(std::process::id(), Path::new("/usr/bin/wineserver"), environ), Found::NotYet));
    }

    #[test]
    fn a_prefix_is_served_only_where_the_container_shows_the_same_files() {
        let dir = std::env::temp_dir().join(format!("auri-container-{}", std::process::id()));
        let (one, other) = (dir.join("one"), dir.join("other"));
        std::fs::create_dir_all(&one).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        assert!(same_files(&one, &dir.join("one/../one")));
        assert!(!same_files(&one, &other));
        assert!(!same_files(&one, &dir.join("missing")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
