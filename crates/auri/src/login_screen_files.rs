//! The files that make Auri the screen reader of the login screen, and the
//! settings it has there. LightDM's GTK greeter starts the program its
//! `reader` key names while its screen reader is on, which `a11y-states`
//! turns on as the greeter starts (`+reader`), and ends it as it ends. It
//! reads `lightdm/lightdm-gtk-greeter.conf.d/*.conf` and then
//! `lightdm/lightdm-gtk-greeter.conf` under each system data directory, each
//! system configuration directory and `/etc`, in that order, a key of a later
//! file over the same key of an earlier one. Auri's keys are a file of their
//! own in `/etc/lightdm/lightdm-gtk-greeter.conf.d`: over the distribution's,
//! under the administrator's `/etc/lightdm/lightdm-gtk-greeter.conf`.
//! Everything is under `root`: `/`, but in tests.

use std::io::Write as _;
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

/// Auri's own file of keys for the greeter.
pub const DROP_IN: &str = "etc/lightdm/lightdm-gtk-greeter.conf.d/50-auri.conf";
/// The settings Auri has on the login screen: a copy of a user's.
pub const SETTINGS_DIR: &str = "etc/auri/sign-in";
/// Where the greeter is, when it is installed.
const GREETERS: [&str; 2] = ["usr/bin/lightdm-gtk-greeter", "usr/sbin/lightdm-gtk-greeter"];
/// The greeter's directories in the order it reads them: the system data
/// directories (as GLib has them when nothing says otherwise), the system
/// configuration directory, and LightDM's own.
const DIRS: [&str; 4] = ["usr/local/share", "usr/share", "etc/xdg", "etc"];
/// A file of settings larger than this is none.
const MAX_SETTINGS_BYTES: u64 = 1 << 20;

/// Whether the greeter Auri can be the screen reader of is installed.
pub fn greeter_installed(root: &Path) -> bool {
    GREETERS.iter().any(|g| root.join(g).is_file())
}

/// The greeter's files of keys, in the order it reads them.
fn files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for dir in DIRS {
        let base = root.join(dir).join("lightdm");
        let listed = std::fs::read_dir(base.join("lightdm-gtk-greeter.conf.d")).into_iter().flatten().flatten();
        let mut drop_ins: Vec<PathBuf> = listed.map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "conf")).collect();
        drop_ins.sort();
        files.extend(drop_ins);
        files.push(base.join("lightdm-gtk-greeter.conf"));
    }
    files.retain(|p| p.is_file());
    files
}

/// The two keys of the `[greeter]` group that start a screen reader, as the
/// files leave them, each with the file that gave it.
#[derive(Debug, Default, PartialEq)]
struct Keys {
    reader: Option<(String, PathBuf)>,
    states: Option<(String, PathBuf)>,
}

/// The keys as the greeter merges `files`: a later file's key replaces an
/// earlier one's, `-key` removes a key and `[-group]` a group.
fn read_keys(files: &[PathBuf]) -> Keys {
    let mut keys = Keys::default();
    for file in files {
        let Ok(text) = std::fs::read_to_string(file) else { continue };
        let mut group = String::new();
        for line in text.lines().map(str::trim_start) {
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                if name == "-greeter" {
                    keys = Keys::default();
                }
                group = name.to_string();
                continue;
            }
            let Some((key, value)) = line.split_once('=').filter(|_| group == "greeter") else { continue };
            let (key, value) = (key.trim_end(), unescape(value.trim_start()));
            let slot = match key.trim_start_matches('-') {
                "reader" => &mut keys.reader,
                "a11y-states" => &mut keys.states,
                _ => continue,
            };
            *slot = if key.starts_with('-') { None } else { Some((value, file.clone())) };
        }
    }
    keys
}

/// A value of a key file as GLib reads it.
fn unescape(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

/// The words of a command line, as the greeter splits it (a shell's quotes).
fn words(line: &str) -> Vec<String> {
    let (mut words, mut word, mut quote, mut started) = (Vec::new(), String::new(), None, false);
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, ' ' | '\t') => {
                if started {
                    words.push(std::mem::take(&mut word));
                }
                started = false;
                continue;
            }
            (None, '\'' | '"') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None | Some('"'), '\\') => word.extend(chars.next()),
            _ => word.push(c),
        }
        started = true;
    }
    if started {
        words.push(word);
    }
    words
}

/// Whether a command line starts Auri.
fn runs_auri(line: &str) -> bool {
    words(line).first().is_some_and(|program| Path::new(program).file_name().is_some_and(|name| name == "auri"))
}

/// The screen reader's state among `a11y-states`, with its name.
fn is_reader_state(state: &str) -> bool {
    state.trim_start_matches(['+', '-', '~']) == "reader"
}

/// Whether the login screen starts Auri, and where that is said.
#[derive(Debug, PartialEq)]
pub enum Use {
    /// It does: the file that names Auri.
    On(PathBuf),
    /// It does not.
    Off,
    /// Auri's file is there, but this one, read after it, starts something else, or nothing.
    Overridden(PathBuf),
}

/// Whether the login screen starts Auri.
pub fn used(root: &Path) -> Use {
    let keys = read_keys(&files(root));
    let started = keys.states.as_ref().is_some_and(|(states, _)| states.split(';').any(|s| s.trim() == "+reader"));
    match keys.reader {
        Some((line, file)) if started && runs_auri(&line) => return Use::On(file),
        _ => {}
    }
    let ours = root.join(DROP_IN);
    if !ours.is_file() {
        return Use::Off;
    }
    let overriding = [keys.reader.map(|(_, f)| f), keys.states.map(|(_, f)| f)].into_iter().flatten().find(|f| *f != ours);
    Use::Overridden(overriding.unwrap_or(ours))
}

/// `word` as one word of a command line, quoted when it must be.
fn quoted(word: &str) -> String {
    if !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+,:@".contains(c)) {
        return word.to_string();
    }
    format!("'{}'", word.replace('\'', "'\\''"))
}

/// Auri's file of keys: `program` is the screen reader, in secure mode, and
/// it is on from the start; the other states stay as the files before it say.
fn drop_in_text(program: &Path, states_before: Option<&str>) -> String {
    let mut states: Vec<&str> =
        states_before.unwrap_or_default().split(';').map(str::trim).filter(|s| !s.is_empty() && !is_reader_state(s)).collect();
    states.push("+reader");
    let reader = format!("{} --secure", quoted(&program.to_string_lossy())).replace('\\', "\\\\");
    format!(
        "# Written by `auri login-screen enable`, removed by `auri login-screen disable`:\n\
         # the login screen starts Auri as its screen reader.\n[greeter]\nreader={reader}\na11y-states={}\n",
        states.join(";")
    )
}

/// Have the login screen start `program` (fit for it, [`fit_for_the_login_screen`]).
pub fn enable(root: &Path, program: &Path) -> Result<(), String> {
    if !greeter_installed(root) {
        return Err(NOT_SUPPORTED.into());
    }
    let ours = root.join(DROP_IN);
    let others: Vec<PathBuf> = files(root).into_iter().filter(|f| *f != ours).collect();
    let before = read_keys(&others).states.map(|(states, _)| states);
    install(root, &ours, &drop_in_text(program, before.as_deref()))?;
    match used(root) {
        Use::On(_) => Ok(()),
        Use::Overridden(file) => {
            Err(format!("{} has the login screen start another screen reader, or none: Auri's keys are under it", file.display()))
        }
        Use::Off => Err(format!("{} was written, and the login screen still does not start Auri", ours.display())),
    }
}

/// Have the login screen start Auri no more.
pub fn disable(root: &Path) -> Result<(), String> {
    let ours = root.join(DROP_IN);
    match std::fs::remove_file(&ours) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{} could not be removed: {e}", ours.display())),
    }
    match used(root) {
        Use::On(file) => Err(format!("{} still has the login screen start Auri", file.display())),
        _ => Ok(()),
    }
}

pub const NOT_SUPPORTED: &str = "Auri can be the screen reader of LightDM's GTK greeter only, which is not installed here";

/// Why the login screen must not run `program`, if it must not; else where
/// it really is. It runs there before anyone signs in and hears every
/// password typed there, so only the administrator may change it: the file
/// and every directory above it are the administrator's, and no one else
/// may write to them. The greeter's user must be able to reach and run it.
pub fn fit_for_the_login_screen(program: &Path) -> Result<PathBuf, String> {
    let real = std::fs::canonicalize(program).map_err(|e| format!("{} cannot be found: {e}", program.display()))?;
    let file = std::fs::metadata(&real).map_err(|e| format!("{} cannot be read: {e}", real.display()))?;
    if file.mode() & 0o001 == 0 {
        return Err(format!("{} cannot be run by the login screen, which is not your own user", real.display()));
    }
    let places = real.ancestors().map(|place| std::fs::metadata(place).map(|meta| (place, meta)));
    let places = places.collect::<Result<Vec<_>, _>>().map_err(|e| format!("{} cannot be read: {e}", real.display()))?;
    if let Some((place, _)) = places.iter().find(|(_, meta)| meta.is_dir() && meta.mode() & 0o001 == 0) {
        return Err(format!("{} cannot be entered by the login screen, which is not your own user", place.display()));
    }
    for (place, meta) in places {
        if meta.uid() != 0 || meta.mode() & 0o022 != 0 {
            return Err(format!(
                "{} can be changed by someone other than the administrator, and the login screen hears every password: \
                 install Auri where only the administrator can change it, as /usr/local/bin",
                place.display()
            ));
        }
    }
    Ok(real)
}

/// The settings of the user whose configuration file is `config` given to
/// Auri on the login screen (NVDA's "Use currently saved settings during
/// sign-in"): the configuration without Remote Access, and the shortcuts
/// beside it, as Auri keeps them. What the user does not have is not there
/// either, and the defaults are used.
pub fn copy_settings(root: &Path, config: &Path) -> Result<(), String> {
    let target = root.join(SETTINGS_DIR);
    let keymap = config.with_file_name("keymap.toml");
    let config = match read_small(config)? {
        Some(text) => Some(auri_config::without_remote_access(&text).map_err(|e| format!("the configuration file could not be understood ({e})"))?),
        None => None,
    };
    let keymap = read_small(&keymap)?;
    if let Some(Err(e)) = keymap.as_deref().map(auri_config::parse_keymap) {
        return Err(format!("the shortcuts file could not be understood ({e})"));
    }
    for (name, text) in [("config.toml", config), ("keymap.toml", keymap)] {
        let path = target.join(name);
        match text {
            Some(text) => install(root, &path, &text)?,
            None => match std::fs::remove_file(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("{} could not be removed: {e}", path.display())),
                _ => {}
            },
        }
    }
    Ok(())
}

/// The text of a file of settings; `None` when there is none. This runs as the
/// administrator for a user: a link is not followed, and a file not the user's
/// own is not read, so that no file only the administrator may read is copied
/// where everyone can.
fn read_small(path: &Path) -> Result<Option<String>, String> {
    use rustix::fs::{Mode, OFlags};
    use std::io::Read as _;
    let file = match rustix::fs::open(path, OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK, Mode::empty()) {
        Ok(fd) => std::fs::File::from(fd),
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Err(rustix::io::Errno::LOOP) => return Err(format!("{} is a link, not a file of settings", path.display())),
        Err(e) => return Err(format!("{} cannot be read: {e}", path.display())),
    };
    let meta = file.metadata().map_err(|e| format!("{} cannot be read: {e}", path.display()))?;
    if !meta.is_file() || meta.len() > MAX_SETTINGS_BYTES {
        return Err(format!("{} is not a file of settings", path.display()));
    }
    let user = invoking_user();
    if user != 0 && meta.uid() != user {
        return Err(format!("{} is not the user's own", path.display()));
    }
    let mut text = String::new();
    file.take(MAX_SETTINGS_BYTES + 1).read_to_string(&mut text).map_err(|e| format!("{} cannot be read: {e}", path.display()))?;
    if text.len() as u64 > MAX_SETTINGS_BYTES {
        return Err(format!("{} is not a file of settings", path.display()));
    }
    Ok(Some(text))
}

/// The user this runs for: the one pkexec or sudo says asked, else who runs it.
fn invoking_user() -> u32 {
    ["PKEXEC_UID", "SUDO_UID"]
        .into_iter()
        .find_map(|name| std::env::var(name).ok()?.parse().ok())
        .unwrap_or_else(|| rustix::process::getuid().as_raw())
}

/// Write `text` as `path`, readable by everyone, writable by its owner, and
/// so the directories made for it: the greeter's user reads them.
fn install(root: &Path, path: &Path, text: &str) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("{} could not be written: {e}", path.display());
    let dir = path.parent().ok_or_else(|| failed(std::io::ErrorKind::InvalidInput.into()))?;
    let missing: Vec<&Path> = dir.ancestors().take_while(|d| *d != root && !d.exists()).collect();
    for made in missing.into_iter().rev() {
        std::fs::create_dir(made).and_then(|()| std::fs::set_permissions(made, std::fs::Permissions::from_mode(0o755))).map_err(failed)?;
    }
    let partial = path.with_extension("partial");
    let written = (|| {
        let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o644).open(&partial)?;
        file.set_permissions(std::fs::Permissions::from_mode(0o644))?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&partial, path)
    })();
    written
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&partial);
        })
        .map_err(failed)
}

#[cfg(test)]
#[path = "login_screen_files_tests.rs"]
mod tests;
