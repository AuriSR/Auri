//! NVDA's "Start NVDA after I sign in", in General settings: whether the
//! desktop session starts Auri as the user signs in, through the user's own
//! autostart entry (`~/.config/autostart/auri.desktop`, the Desktop
//! Application Autostart Specification). What the setting shows is what the
//! session would do, not a value of the configuration: the entry is read
//! each time, and written when the setting is changed. MATE starts the entry
//! in its Initialization phase, before the window manager and the panel, as
//! a screen reader should be (Auri registers with its session manager,
//! `session_client`); other desktops ignore the key. Not starting is an
//! entry marked hidden, which overrides an entry of the same name in a
//! system directory.

use auri_protocol::{SettingInfo, SettingProblem};
use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The setting, beside those of the configuration.
pub const KEY: &str = "general.start_after_sign_in";
/// What the setting does, in English.
pub const DESCRIPTION: &str = "Whether the desktop starts Auri as you sign in.";
/// The entry's name, also the application Auri registers as with the session manager.
pub const ENTRY: &str = "auri.desktop";

/// Characters the Desktop Entry Specification reserves in an argument of `Exec`.
const RESERVED: &str = " \t\n\"'\\><~|&;$*?#()`";

fn base(variable: &str, default: &str) -> PathBuf {
    match std::env::var(variable) {
        Ok(v) if Path::new(&v).is_absolute() => PathBuf::from(v),
        _ => PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(default),
    }
}

/// The user's own autostart entry of Auri, which overrides a system directory's.
pub fn entry_path() -> PathBuf {
    base("XDG_CONFIG_HOME", ".config").join("autostart").join(ENTRY)
}

fn config_dirs() -> Vec<PathBuf> {
    let dirs = std::env::var("XDG_CONFIG_DIRS").unwrap_or_default();
    let listed: Vec<PathBuf> = dirs.split(':').filter(|d| Path::new(d).is_absolute()).map(PathBuf::from).collect();
    if listed.is_empty() {
        vec![PathBuf::from("/etc/xdg")]
    } else {
        listed
    }
}

/// The names of the running desktop, most specific first.
pub fn desktops() -> Vec<String> {
    std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().split(':').filter(|d| !d.is_empty()).map(str::to_string).collect()
}

/// The keys of the `[Desktop Entry]` group of `text`.
fn entry_keys(text: &str) -> BTreeMap<String, String> {
    let mut keys = BTreeMap::new();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
        } else if let Some((key, value)) = line.split_once('=').filter(|_| inside && !line.starts_with('#')) {
            keys.entry(key.trim().to_string()).or_insert_with(|| value.trim().to_string());
        }
    }
    keys
}

/// Whether the session starts Auri as the user signs in, as the Desktop
/// Application Autostart Specification decides it for `desktops`: the user's
/// entry hides a system directory's of the same name; an entry does not
/// start when it is hidden, not shown in the running desktop, names a
/// `TryExec` that is not installed, or is turned off by the desktop's own key.
pub fn starts_after_sign_in(desktops: &[String]) -> bool {
    let candidates: Vec<PathBuf> = std::iter::once(entry_path()).chain(config_dirs().into_iter().map(|d| d.join("autostart").join(ENTRY))).collect();
    starts(&candidates, desktops)
}

/// Whether the first of `candidates` that is there starts Auri in `desktops`.
fn starts(candidates: &[PathBuf], desktops: &[String]) -> bool {
    let found = candidates.iter().find(|p| p.is_file());
    let Some(text) = found.and_then(|p| std::fs::read_to_string(p).ok()) else { return false };
    let keys = entry_keys(&text);
    let key = |name: &str| keys.get(name).map(String::as_str).unwrap_or_default();
    let listed = |name: &str| key(name).split(';').filter(|d| !d.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let (only, not) = (listed("OnlyShowIn"), listed("NotShowIn"));
    if key("Hidden") == "true" || (!only.is_empty() && !only.iter().any(|d| desktops.contains(d))) || not.iter().any(|d| desktops.contains(d)) {
        return false;
    }
    if !key("TryExec").is_empty() && on_path(key("TryExec")).is_none() {
        return false;
    }
    !desktops.iter().any(|d| key(&format!("X-{d}-Autostart-enabled")) == "false")
}

/// `program` as the `PATH` finds it.
fn on_path(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        return Path::new(program).is_file().then(|| PathBuf::from(program));
    }
    std::env::var("PATH").unwrap_or_default().split(':').map(|d| Path::new(d).join(program)).find(|p| p.is_file())
}

/// `argument` as one argument of `Exec`, quoted and escaped as the Desktop
/// Entry Specification says: inside the quotes, then again as a string value.
pub fn exec_argument(argument: &str) -> String {
    let argument = argument.replace('%', "%%");
    let argument = if argument.chars().any(|c| RESERVED.contains(c)) {
        let quoted: String = argument.chars().map(|c| if "\"`$\\".contains(c) { format!("\\{c}") } else { c.to_string() }).collect();
        format!("\"{quoted}\"")
    } else {
        argument
    };
    argument.replace('\\', "\\\\")
}

/// The command that starts this copy of Auri, and will after an update: the
/// `auri` the `PATH` finds when that is this copy, or this copy's own path.
pub fn lasting_command() -> Result<PathBuf, String> {
    let own = std::env::current_exe().map_err(|e| format!("Auri cannot tell where it was started from: {e}"))?;
    let real = |p: &Path| std::fs::canonicalize(p).ok();
    Ok(match on_path("auri") {
        Some(found) if real(&found) == real(&own) => found,
        _ => own,
    })
}

/// Write the user's entry, starting `command` as the user signs in, or (not
/// `enable`) starting nothing. Replaced whole, so that nothing an older one
/// held keeps it from doing what is asked.
pub fn write_entry(command: &Path, enable: bool) -> std::io::Result<()> {
    write_entry_at(&entry_path(), command, enable)
}

fn write_entry_at(path: &Path, command: &Path, enable: bool) -> std::io::Result<()> {
    let mut lines = vec!["[Desktop Entry]".to_string(), "Type=Application".into(), "Name=Auri".into()];
    lines.push(format!("Exec={}", exec_argument(&command.to_string_lossy())));
    lines.push(if enable { "X-MATE-Autostart-Phase=Initialization".into() } else { "Hidden=true".into() });
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let new = path.with_extension("desktop.new");
    std::fs::write(&new, lines.iter().map(|l| format!("{l}\n")).collect::<String>())?;
    std::fs::rename(&new, path)
}

/// Start Auri as the user signs in, or stop doing so. A hidden entry starts
/// nothing, so the command it names matters only when it is not.
pub fn set(enable: bool) -> Result<(), String> {
    let command = if enable { lasting_command()? } else { PathBuf::from("auri") };
    write_entry(&command, enable).map_err(|e| format!("{} could not be written: {e}", entry_path().display()))
}

/// The setting, as the settings window shows it.
pub fn info(language: auri_i18n::Language) -> SettingInfo {
    SettingInfo {
        key: KEY.into(),
        category: "general".into(),
        kind: "bool".into(),
        default: Json::Bool(false),
        value: Json::Bool(starts_after_sign_in(&desktops())),
        label: auri_i18n::setting_label(language, KEY),
        description: auri_i18n::setting_description(language, DESCRIPTION),
        ..SettingInfo::default()
    }
}

/// Take the setting out of what is to be set, as it is no value of the
/// configuration: what it was set to, when it was; a value it cannot have is
/// a problem with it.
pub fn take(values: &mut BTreeMap<String, Json>, problems: &mut Vec<SettingProblem>) -> Option<bool> {
    match values.remove(KEY)? {
        Json::Bool(on) => Some(on),
        _ => {
            problems.push(SettingProblem { key: KEY.into(), message: "is not true or false".into() });
            None
        }
    }
}

/// Bring the session in line with the setting; what was wrong, if something was.
pub fn apply(on: bool) -> Option<SettingProblem> {
    if on == starts_after_sign_in(&desktops()) {
        return None;
    }
    set(on).err().map(|message| SettingProblem { key: KEY.into(), message })
}

#[cfg(test)]
#[path = "sign_in_tests.rs"]
mod tests;
