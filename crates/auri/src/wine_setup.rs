//! `auri wine setup` and `auri wine run`: programs written for NVDA speak
//! through Auri in prefixes Auri cannot find or reach by itself, such as a
//! game in Steam's container (Proton runs it in a mount namespace of its own).
//!
//! `setup` puts Auri's host in the prefix (`C:\Program Files\Auri`), and
//! its client library for programs written for NVDA in its system
//! directories (`wine_client.rs`), and has
//! Wine start it with the prefix (`RunServices`), with the prefix's own
//! Wine (`wine_launchers.rs`), and records the prefix (`wine_records.rs`):
//! while Auri runs, the file that names its bridge is copied into each
//! prefix recorded (`C:\ProgramData\Auri\wine.json`), where a host that
//! cannot see Auri's runtime directory reads it.
//!
//! `run` is for Steam's launch options, `auri wine run %command%`: before
//! the game's command it shows the directory of the bridge's file in the
//! container, read only (nothing else of Auri's runtime directory, where the
//! control socket and other bridges are), tells the host where that file
//! is, puts the host beside the prefix (Proton makes the prefix as the game
//! first starts) and has Proton start it beside the game. The prefix is
//! recorded as `setup` records one, so that the copy of the bridge's file in
//! it is Auri's current one, and taken away as Auri stops.

use std::ffi::OsString;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::{Path, PathBuf};

use auri_protocol::{WinePrefix, WINE_IN_USE, WINE_UNKNOWN};

use crate::wine_discovery::{host_for, is_win32, programs};
use crate::wine_launchers::Places;
use crate::wine_prefix_files as files;
use crate::wine_records::{keep_loader, loader_of, mirror_at, mirror_into, MIRRORED, NO_CLIENT, SET_UP};
use crate::wine_runner::{is_program, on_path, Runner};

const HOST_DIR: &str = "drive_c/Program Files/Auri";
const SERVICES_KEY: &str = r"HKLM\Software\Microsoft\Windows\CurrentVersion\RunServices";

#[derive(clap::Subcommand)]
pub enum WineAction {
    /// Put Auri's host in a Wine prefix, started with the prefix from now on.
    Setup {
        /// The prefix; else $STEAM_COMPAT_DATA_PATH/pfx, $WINEPREFIX, ~/.wine.
        prefix: Option<PathBuf>,
        /// The `wine` of the prefix; else the one its launcher (Bottles, Steam, Lutris, Heroic) runs it with, or the system's.
        #[arg(long)]
        loader: Option<PathBuf>,
        /// Leave out Auri's client library, by which programs written for NVDA that bring none find Auri.
        #[arg(long)]
        no_client: bool,
    },
    /// The Wine prefixes there are: those of Bottles, Steam, Lutris and Heroic, and Wine's own.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Take Auri's host out of a Wine prefix.
    Unsetup {
        prefix: Option<PathBuf>,
        #[arg(long)]
        loader: Option<PathBuf>,
    },
    /// Run a command (a game, from Steam's launch options: `auri wine run %command%`)
    /// so that what it runs under Wine finds Auri.
    Run {
        /// The prefix; else $STEAM_COMPAT_DATA_PATH/pfx, $WINEPREFIX.
        #[arg(long)]
        prefix: Option<PathBuf>,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)]
        command: Vec<OsString>,
    },
}

pub fn command(action: WineAction) -> u8 {
    match action {
        WineAction::Setup { prefix, loader, no_client } => setup(prefix, loader, Change::SetUp { client: !no_client }),
        WineAction::List { json } => list(json),
        WineAction::Unsetup { prefix, loader } => setup(prefix, loader, Change::TakeOut),
        WineAction::Run { prefix, command } => run(prefix, command),
    }
}

/// The prefix asked for, else Steam's of the game, Wine's, the default one.
fn prefix_of(given: Option<PathBuf>, default: bool) -> Option<PathBuf> {
    given
        .or_else(|| std::env::var_os("STEAM_COMPAT_DATA_PATH").map(|d| PathBuf::from(d).join("pfx")))
        .or_else(|| std::env::var_os("WINEPREFIX").map(PathBuf::from))
        .or_else(|| default.then(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".wine"))).flatten())
}

/// The host, copied into the prefix when it is not there as it is: its path there. Auri's client library for
/// programs written for NVDA goes into the prefix's system directories with it (`wine_client.rs`).
pub(crate) fn stage(prefix: &Path) -> std::io::Result<PathBuf> {
    stage_at(prefix, &files::open(prefix)?)
}

/// As [`stage`], into `prefix` opened as `base`: nothing is written past it (`wine_prefix_files.rs`).
pub(crate) fn stage_at(prefix: &Path, base: &OwnedFd) -> std::io::Result<PathBuf> {
    let win32 = files::read(base.as_fd(), "system.reg", 4096).ok().flatten().is_some_and(|start| crate::wine_discovery::says_win32(&start));
    let name = stage_in(base.as_fd(), HOST_DIR, win32)?;
    if let Some(programs) = programs().filter(|_| !NO_CLIENT.has(prefix)) {
        crate::wine_client::stage_at(base.as_fd(), win32, &programs);
    }
    Ok(prefix.join(HOST_DIR).join(name))
}

/// The host for a prefix of 32 bits only, or not, copied into the directory `dir` below `base` when it is not there
/// as it is, with the library it loads into programs to read their menus, where that was built: its name there. A
/// host of 64 bits has one of 32 beside it hook the programs of 32 (`wine/access_hooks.c`), with its library.
fn stage_in(base: BorrowedFd<'_>, dir: &str, win32: bool) -> std::io::Result<String> {
    let programs = programs().ok_or_else(|| std::io::Error::other("Auri's programs for Wine are not installed"))?;
    let from = host_for(&programs, win32);
    let dir = files::directory(base, dir, true)?;
    let name = from.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
    copy_if_changed(&from, dir.as_fd(), &name)?;
    let beside: &[&str] = if win32 { &["auri-wine-hook32.dll"] } else { &["auri-wine-hook64.dll", "auri-wine-host32.exe", "auri-wine-hook32.dll"] };
    for name in beside {
        let file = programs.join(name);
        if file.is_file() {
            copy_if_changed(&file, dir.as_fd(), name)?;
        }
    }
    Ok(name)
}

/// `from` copied into `dir` as `name`, unless what is there is the same. What is there is read no further than
/// shows it is not (a file far larger is not read whole), and replaced when it is no file.
fn copy_if_changed(from: &Path, dir: BorrowedFd<'_>, name: &str) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let ours = std::fs::read(from)?;
    if files::read(dir, name, ours.len() + 1).ok().flatten().as_deref() != Some(ours.as_slice()) {
        files::write(dir, name, &ours, std::fs::metadata(from)?.permissions().mode() & 0o777)?;
    }
    Ok(())
}

/// The Wine a prefix is set up with: the one given, now or when it was set up before, else its launcher's or
/// Proton's, else the system's when the prefix is its own. A prefix whose own Wine is not known is left: another would
/// make it over as its own.
fn runner_of(prefix: &Path, loader: Option<PathBuf>) -> Result<Runner, Problem> {
    let places = Places::of_the_user();
    let given = |wine: PathBuf| {
        let flatpak = std::fs::canonicalize(&wine).ok().and_then(|real| places.as_ref()?.flatpak_of(&real));
        Runner { wine, flatpak }
    };
    if let Some(loader) = loader {
        let named = loader.components().count() == 1 && !loader.is_absolute();
        let found = if named { loader.to_str().and_then(on_path) } else { std::path::absolute(&loader).ok().filter(|w| is_program(w)) };
        return Ok(given(found.ok_or_else(|| format!("{} is no program that can be run.", loader.display()))?));
    }
    if let Some(before) = loader_of(prefix).filter(|w| is_program(w)) {
        return Ok(given(before));
    }
    let unknown = |launcher: &str| Problem(WINE_UNKNOWN, format!("the Wine of {}{launcher} is not known: name it with --loader.", prefix.display()));
    let Some(places) = &places else { return Err(unknown("")) };
    if let Some(found) = crate::wine_launchers::at(places, prefix) {
        return found.runner.ok_or_else(|| unknown(&format!(" ({})", found.launcher)));
    }
    if on_path("wine").is_none() && !prefix.join("system.reg").exists() {
        return Err(Problem(1, "Wine is not installed.".into()));
    }
    crate::wine_launchers::untold(places, prefix).ok_or_else(|| unknown(""))
}

/// Why a prefix could not be set up, or Auri taken out of it, with the exit status that says so to a program.
struct Problem(u8, String);

impl From<String> for Problem {
    fn from(why: String) -> Problem {
        Problem(1, why)
    }
}

fn setup(prefix: Option<PathBuf>, loader: Option<PathBuf>, change: Change) -> u8 {
    let Some(prefix) = prefix_of(prefix, true).and_then(|p| std::path::absolute(p).ok()) else {
        eprintln!("auri: which Wine prefix? Give it, or set WINEPREFIX.");
        return 2;
    };
    // One that is a link itself (`~/.wine` kept on another disk) is the prefix it leads to: nothing is written through one.
    let prefix = if prefix.is_symlink() { std::fs::canonicalize(&prefix).unwrap_or(prefix) } else { prefix };
    let done = match change {
        Change::SetUp { client } => set_up(&prefix, loader, client),
        Change::TakeOut => take_out(&prefix, loader),
    };
    match done {
        Ok(said) => {
            println!("{said}");
            0
        }
        Err(Problem(status, why)) => {
            eprintln!("auri: {why}");
            status
        }
    }
}

enum Change {
    SetUp { client: bool },
    TakeOut,
}

/// Wine's own commands are run in a prefix only where the server that runs it is reached: a second one, in another
/// sandbox, would write the same registry.
fn not_run_elsewhere(prefix: &Path, runner: &Runner) -> Result<(), Problem> {
    if crate::wine_runner::runs_elsewhere(prefix, runner) {
        return Err(Problem(WINE_IN_USE, format!("programs run in {}: close them first.", prefix.display())));
    }
    Ok(())
}

fn take_out(prefix: &Path, loader: Option<PathBuf>) -> Result<String, Problem> {
    // Wine would make a prefix where there is none, to take nothing out of it.
    if !prefix.join("system.reg").is_file() {
        return Err(format!("{} is no Wine prefix.", prefix.display()).into());
    }
    let started = starts_host(prefix);
    if started || SET_UP.has(prefix) {
        // Nothing is taken out while Wine would still start it.
        let runner = runner_of(prefix, loader)?;
        not_run_elsewhere(prefix, &runner)?;
        let deleted = crate::wine_runner::run(&runner, prefix, &["reg", "delete", SERVICES_KEY, "/v", "AuriWineHost", "/f"]);
        // In a prefix made anew since it was set up, there is nothing to delete.
        if started && !deleted {
            return Err(Problem(1, format!("Wine could not be told to stop starting Auri's host with {}.", prefix.display())));
        }
    }
    let base = files::open(prefix).map_err(|e| format!("{} could not be opened: {e}", prefix.display()))?;
    // The host's directory, reached without a link: its contents taken away by `remove_dir_all`, which follows none.
    let (programs, host) = HOST_DIR.rsplit_once('/').unwrap_or_default();
    if let Ok(dir) = files::directory(base.as_fd(), programs, false) {
        let _ = std::fs::remove_dir_all(files::path_of(&dir).join(host));
    }
    crate::wine_client::unstage_at(base.as_fd(), is_win32(prefix));
    mirror_at(base.as_fd(), None);
    for list in [MIRRORED, SET_UP] {
        list.keep(prefix, false).map_err(|e| format!("the prefix is still recorded: {e}"))?;
    }
    keep_loader(prefix, None).map_err(|e| format!("the prefix's Wine is still recorded: {e}"))?;
    Ok(format!("Auri's host was taken out of {}.", prefix.display()))
}

fn set_up(prefix: &Path, loader: Option<PathBuf>, client: bool) -> Result<String, Problem> {
    let named = loader.is_some();
    let runner = runner_of(prefix, loader)?;
    not_run_elsewhere(prefix, &runner)?;
    let wine = |arguments: &[&str]| crate::wine_runner::run(&runner, prefix, arguments);
    // A prefix not made yet is made, as Wine makes one.
    if !prefix.join("system.reg").is_file() && !wine(&["wineboot", "--init"]) {
        return Err(Problem(1, format!("the Wine prefix {} could not be made.", prefix.display())));
    }
    NO_CLIENT.keep(prefix, !client).map_err(|e| format!("the prefix could not be recorded: {e}"))?;
    if !client {
        if let Ok(base) = files::open(prefix) {
            crate::wine_client::unstage_at(base.as_fd(), is_win32(prefix));
        }
    }
    let host = stage(prefix).map_err(|e| format!("Auri's host could not be put in {}: {e}", prefix.display()))?;
    let name = host.file_name().unwrap_or_default().to_string_lossy();
    let started = format!(r#""C:\Program Files\Auri\{name}""#);
    if !wine(&["reg", "add", SERVICES_KEY, "/v", "AuriWineHost", "/d", &started, "/f"]) {
        return Err(Problem(1, format!("Wine could not be told to start Auri's host with {}.", prefix.display())));
    }
    for list in [MIRRORED, SET_UP] {
        list.keep(prefix, true).map_err(|e| format!("the prefix could not be recorded: {e}"))?;
    }
    if named {
        keep_loader(prefix, Some(&runner.wine)).map_err(|e| format!("the prefix's Wine could not be recorded: {e}"))?;
    }
    if let Some(info) = crate::wine::info_path().filter(|p| p.is_file()) {
        mirror_into(prefix, Some(&info));
    }
    Ok(format!("Programs written for NVDA in {} speak through Auri.", prefix.display()))
}

/// Whether the prefix's registry, as it was saved last, has Wine start Auri's host.
fn starts_host(prefix: &Path) -> bool {
    /// Far more than a registry is.
    const MOST: u64 = 256 * 1024 * 1024;
    let registry = crate::wine_launchers::read_up_to(&prefix.join("system.reg"), MOST).unwrap_or_default();
    registry.split(|b| *b == b'\n').any(|line| line.starts_with(b"\"AuriWineHost\"="))
}

/// Whether a prefix is set up: Auri's host is there, and Wine starts it.
fn is_set_up(prefix: &Path) -> bool {
    let host = |name: &str| prefix.join(HOST_DIR).join(name).is_file();
    // The registry is saved a while after it was changed: what `setup` recorded says it before.
    (host("auri-wine-host64.exe") || host("auri-wine-host32.exe")) && (SET_UP.has(prefix) || starts_host(prefix))
}

/// The prefixes there are: for a person to read, or as the window of Auri's menu reads them.
fn list(json: bool) -> u8 {
    let Some(places) = Places::of_the_user() else {
        eprintln!("auri: the user's home directory is not known.");
        return 1;
    };
    let more: Vec<PathBuf> = std::env::var_os("WINEPREFIX").map(PathBuf::from).into_iter().chain(MIRRORED.all()).collect();
    let prefixes: Vec<WinePrefix> = crate::wine_launchers::prefixes(&places, &more)
        .into_iter()
        .map(|found| WinePrefix {
            set_up: is_set_up(&found.path),
            client: !NO_CLIENT.has(&found.path),
            bits: if is_win32(&found.path) { 32 } else { 64 },
            wine: loader_of(&found.path).filter(|w| is_program(w)).or(found.runner.map(|r| r.wine)).map(|w| w.display().to_string()),
            path: found.path.display().to_string(),
            name: found.name,
            launcher: found.launcher.to_string(),
        })
        .collect();
    if json {
        println!("{}", serde_json::to_string(&prefixes).unwrap_or_default());
        return 0;
    }
    for p in &prefixes {
        println!("{} ({}, {} bits{}): {}", p.name, p.launcher, p.bits, if p.set_up { ", set up" } else { "" }, p.path);
    }
    if prefixes.is_empty() {
        println!("No Wine prefix was found.");
    }
    0
}

/// The environment `auri wine run` adds: (name, value).
pub(crate) fn run_environment(runtime: Option<&Path>, staged: Option<&Path>, existing: impl Fn(&str) -> Option<OsString>) -> Vec<(String, OsString)> {
    let mut set = Vec::new();
    if let Some(run) = runtime {
        let dir = run.join("auri").join("wine");
        // Steam's container sees the bridge's directory of Auri's runtime directory, read only, and nothing else of it.
        let mut shared = existing("PRESSURE_VESSEL_FILESYSTEMS_RO").unwrap_or_default();
        if !shared.is_empty() {
            shared.push(":");
        }
        shared.push(&dir);
        set.push(("PRESSURE_VESSEL_FILESYSTEMS_RO".into(), shared));
        set.push(("AURI_WINE_INFO".into(), dir.join("wine.json").into_os_string()));
    }
    // Proton starts this beside the game, with its own Wine, in the container.
    if let Some(host) = staged.filter(|_| existing("PROTON_REMOTE_DEBUG_CMD").is_none()) {
        set.push(("PROTON_REMOTE_DEBUG_CMD".into(), OsString::from(format!("'{}'", host.display().to_string().replace('\'', r"'\''")))));
    }
    set
}

fn run(given: Option<PathBuf>, command: Vec<OsString>) -> u8 {
    use std::os::unix::process::CommandExt;
    // Steam's directory of the game is there as it first starts, its prefix not yet: the host is put beside it.
    let steam = std::env::var_os("STEAM_COMPAT_DATA_PATH").map(PathBuf::from).filter(|d| given.is_none() && d.is_dir());
    let prefix = prefix_of(given, false);
    let staged = match (&steam, &prefix) {
        (Some(steam), Some(prefix)) => {
            files::open(steam).and_then(|base| stage_in(base.as_fd(), "auri", is_win32(prefix))).map(|n| steam.join("auri").join(n)).ok()
        }
        (None, Some(prefix)) if prefix.join("drive_c").is_dir() => stage(prefix).ok(),
        _ => None,
    };
    if let Some(prefix) = &prefix {
        if let Err(e) = MIRRORED.keep(prefix, true) {
            tracing::debug!(error = %e, "the prefix could not be recorded");
        }
        if let Some(info) = crate::wine::info_path().filter(|p| p.is_file()) {
            mirror_into(prefix, Some(&info));
        }
    }
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()).map(PathBuf::from);
    let environment = run_environment(runtime.as_deref(), staged.as_deref(), |name| std::env::var_os(name));
    let Some((program, arguments)) = command.split_first() else { return 2 };
    let error = std::process::Command::new(program).args(arguments).envs(environment).exec();
    eprintln!("auri: {} could not be run: {error}", program.to_string_lossy());
    127
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_into_a_prefix_follow_no_link_and_wait_for_no_pipe() {
        let root = std::env::temp_dir().join(format!("auri-setup-links-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (prefix, elsewhere) = (root.join("pfx"), root.join("elsewhere"));
        std::fs::create_dir_all(prefix.join("drive_c/Program Files/Auri")).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::write(elsewhere.join("precious"), "the user's").unwrap();
        std::fs::write(elsewhere.join("wine.json"), "the user's").unwrap();
        std::fs::write(root.join("bridge.json"), "{\"port\": 1}").unwrap();
        std::fs::write(root.join("host.exe"), "MZ host").unwrap();
        // The bridge's directory a link out of the prefix: nothing is written there, nor taken away.
        std::os::unix::fs::symlink(&elsewhere, prefix.join("drive_c/ProgramData")).unwrap();
        mirror_into(&prefix, Some(&root.join("bridge.json")));
        mirror_into(&prefix, None);
        assert_eq!(std::fs::read(elsewhere.join("wine.json")).unwrap(), b"the user's");
        assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 2);
        // A real one, with a link where the file was once written before it was put in place.
        std::fs::remove_file(prefix.join("drive_c/ProgramData")).unwrap();
        std::fs::create_dir_all(prefix.join("drive_c/ProgramData/Auri")).unwrap();
        std::os::unix::fs::symlink(elsewhere.join("precious"), prefix.join("drive_c/ProgramData/Auri/.wine.json.new")).unwrap();
        mirror_into(&prefix, Some(&root.join("bridge.json")));
        assert_eq!(std::fs::read(prefix.join("drive_c/ProgramData/Auri/wine.json")).unwrap(), b"{\"port\": 1}");
        // The host: a link where it was once written first, and a pipe where it goes, which is not waited on.
        let base = files::open(&prefix).unwrap();
        let dir = files::directory(base.as_fd(), HOST_DIR, false).unwrap();
        std::os::unix::fs::symlink(elsewhere.join("precious"), prefix.join(HOST_DIR).join(".auri-wine.new")).unwrap();
        assert!(std::process::Command::new("mkfifo").arg(prefix.join(HOST_DIR).join("auri-wine-host64.exe")).status().unwrap().success());
        let started = std::time::Instant::now();
        copy_if_changed(&root.join("host.exe"), dir.as_fd(), "auri-wine-host64.exe").unwrap();
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
        assert_eq!(std::fs::read(prefix.join(HOST_DIR).join("auri-wine-host64.exe")).unwrap(), b"MZ host");
        assert_eq!(std::fs::read(elsewhere.join("precious")).unwrap(), b"the user's");
        let _ = std::fs::remove_dir_all(&root);
    }
}
