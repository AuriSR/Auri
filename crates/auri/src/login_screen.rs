//! NVDA's "Use NVDA during sign-in" and its secure mode. The login screen
//! (LightDM's GTK greeter) starts Auri as its screen reader once the
//! administrator has said so (`auri login-screen enable`, which the setting
//! in General settings runs through `pkexec`), with the settings a user
//! saved, copied for it. There Auri is in secure mode, as it is wherever the
//! session is a greeter's (`XDG_SESSION_CLASS`) or it is started with
//! `--secure`: it reads that copy and saves nothing, takes no programs'
//! commands, joins no Remote Access session, and does none of what NVDA
//! blocks on a secure screen; it ends with the greeter that started it.

use crate::login_screen_files::{self as files, Use};
use auri_protocol::{Labelled, SettingInfo, SettingProblem};
use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The setting, beside those of the configuration.
pub const KEY: &str = "general.use_during_sign_in";
/// What the setting does, in English.
pub const DESCRIPTION: &str = "Whether the login screen starts Auri, with the settings you saved.";
/// NVDA's words for what is not done in secure mode.
pub const SECURE: &str = "Action unavailable in secure context";

#[derive(clap::Subcommand)]
pub enum LoginScreenAction {
    /// Say whether the login screen starts Auri.
    Status,
    /// Have the login screen start this Auri (as the administrator).
    Enable {
        /// Give it the settings saved in this configuration file too (a user's
        /// `~/.config/auri/config.toml`), and the shortcuts beside it.
        #[arg(long, value_name = "FILE")]
        settings: Option<PathBuf>,
    },
    /// Have the login screen start Auri no more (as the administrator).
    Disable,
    /// Give Auri on the login screen the settings saved in this configuration file, Remote Access
    /// left out, and the shortcuts beside it (as the administrator).
    CopySettings {
        #[arg(value_name = "FILE")]
        from: PathBuf,
    },
}

/// `auri login-screen …`.
pub fn command(action: LoginScreenAction) -> u8 {
    let root = Path::new("/");
    let done = match action {
        LoginScreenAction::Status => {
            println!("{}", status(root));
            return 0;
        }
        LoginScreenAction::Enable { settings } => as_administrator(|| {
            let program = this_program()?;
            if let Some(file) = settings {
                files::copy_settings(root, &file)?;
            }
            files::enable(root, &program).map(|()| format!("The login screen starts Auri ({}).", program.display()))
        }),
        LoginScreenAction::Disable => as_administrator(|| files::disable(root).map(|()| "The login screen does not start Auri.".to_string())),
        LoginScreenAction::CopySettings { from } => as_administrator(|| {
            files::copy_settings(root, &from).map(|()| format!("Auri on the login screen has the settings of {}.", from.display()))
        }),
    };
    match done {
        Ok(said) => {
            println!("{said}");
            0
        }
        Err(why) => {
            eprintln!("auri: {why}");
            1
        }
    }
}

fn as_administrator(change: impl FnOnce() -> Result<String, String>) -> Result<String, String> {
    if !rustix::process::geteuid().is_root() {
        return Err("only the administrator can change the login screen: run this with sudo or pkexec".into());
    }
    change()
}

/// Where Auri is installed for everyone.
const INSTALLED: [&str; 2] = ["/usr/bin/auri", "/usr/local/bin/auri"];

/// This Auri, where it really is, when the login screen may run it; and Auri's interface beside it.
fn this_program() -> Result<PathBuf, String> {
    let own = std::env::current_exe().map_err(|e| format!("Auri cannot tell where it was started from: {e}"))?;
    let program = files::fit_for_the_login_screen(&own)?;
    if let Some(interface) = program.parent().map(|dir| dir.join("auri-ui")).filter(|p| p.exists()) {
        files::fit_for_the_login_screen(&interface)?;
    }
    Ok(program)
}

fn status(root: &Path) -> String {
    if !files::greeter_installed(root) {
        return format!("{}.", files::NOT_SUPPORTED);
    }
    let settings = root.join(files::SETTINGS_DIR).join("config.toml");
    let with = if settings.is_file() { format!("with the settings in {}", settings.display()) } else { "with the default settings".into() };
    match files::used(root) {
        Use::On(file) => format!("The login screen starts Auri ({}), {with}.", file.display()),
        Use::Off => "The login screen does not start Auri.".into(),
        Use::Overridden(file) => {
            format!("The login screen does not start Auri: {} says otherwise, after {}.", file.display(), root.join(files::DROP_IN).display())
        }
    }
}

/// Whether Auri is in secure mode; if it is, what it was asked for that
/// secure mode does not do is left out, and it ends with what started it.
pub fn secure_mode(args: &mut crate::RunArgs) -> bool {
    let greeter = std::env::var_os("XDG_SESSION_CLASS").is_some_and(|class| class == "greeter");
    if !(args.secure || greeter) {
        return false;
    }
    args.automation = crate::Automation::Off;
    args.remote_link_file = None;
    // The greeter ends its screen reader as it ends; should it end otherwise, Auri ends with it.
    if let Err(e) = rustix::process::set_parent_process_death_signal(Some(rustix::process::Signal::TERM)) {
        tracing::warn!(error = %e, "Auri does not end with what started it");
    }
    true
}

/// The settings Auri has in secure mode: the copy for the login screen (or
/// the file named), only read, Remote Access left out; and where the
/// shortcuts beside them are.
pub fn read_settings(named: Option<&Path>) -> (auri_config::Loaded, PathBuf) {
    let path = named.map_or_else(|| Path::new("/").join(files::SETTINGS_DIR).join("config.toml"), Path::to_path_buf);
    let mut loaded = auri_config::inspect(&path);
    loaded.settings.remote = Default::default();
    // And no model is asked for whoever stands at the login screen.
    loaded.settings.agent = Default::default();
    // NVDA's speech viewer is not shown on a secure screen, from the start or later.
    loaded.settings.speech_viewer_at_startup = false;
    (loaded, path.with_file_name("keymap.toml"))
}

/// The settings of the settings window beside the configuration's: those
/// of signing in. In secure mode, none, nor what NVDA disables there: the
/// language of Auri and Remote Access. Nor are there exit options.
pub fn describe(secure: bool, language: auri_i18n::Language, settings: &mut Vec<SettingInfo>, categories: &mut Vec<Labelled>) {
    if secure {
        settings.retain(|s| s.category != "remote" && s.category != "agent" && !["general.language", "general.show_exit_options"].contains(&s.key.as_str()));
        categories.retain(|c| c.id != "remote" && c.id != "agent");
        return;
    }
    settings.push(crate::sign_in::info(language));
    if files::greeter_installed(Path::new("/")) {
        settings.push(SettingInfo {
            key: KEY.into(),
            category: "general".into(),
            kind: "bool".into(),
            default: Json::Bool(false),
            value: Json::Bool(matches!(files::used(Path::new("/")), Use::On(_))),
            label: auri_i18n::setting_label(language, KEY),
            description: auri_i18n::setting_description(language, DESCRIPTION),
            ..SettingInfo::default()
        });
    }
}

/// The requests of Auri's interface that secure mode refuses: what keeps
/// shortcuts, dictionaries, symbols and profiles, Remote Access's, and
/// what installs or changes an add-on (secure mode runs none).
pub fn refused_method(name: &str) -> bool {
    use auri_protocol::method::*;
    [
        KEYMAP_SET,
        KEYMAP_RESET,
        KEYMAP_CAPTURE,
        DICTIONARY_SET,
        SYMBOLS_SET,
        REMOTE_CONNECT,
        REMOTE_GENERATE_KEY,
        REMOTE_TRUST,
        REMOTE_FORGET,
        PROFILES_CREATE,
        PROFILES_RENAME,
        PROFILES_DELETE,
        PROFILES_SET_TRIGGERS,
        ADDONS_INSTALL,
        ADDONS_REMOVE,
        ADDONS_SET_ENABLED,
        ADDONS_SETTINGS_SET,
        ADDONS_OPEN,
    ]
    .contains(&name)
        // Auri Agent is not for the login screen.
        || name.starts_with("agent.")
        // Nor are the programs of a session that has not begun.
        || name.starts_with("tray.")
        || name.starts_with("windows.")
}

/// Take the setting out of what is to be set: what it was set to, when it
/// was. In secure mode none of the settings `describe` leaves out is set.
pub fn take(values: &mut BTreeMap<String, Json>, problems: &mut Vec<SettingProblem>, secure: bool) -> Option<bool> {
    if secure {
        let refused =
            |key: &str| [KEY, crate::sign_in::KEY, "general.language"].contains(&key) || key.starts_with("remote.") || key.starts_with("agent.");
        let keys: Vec<String> = values.keys().filter(|k| refused(k)).cloned().collect();
        for key in keys {
            values.remove(&key);
            problems.push(SettingProblem { key, message: SECURE.into() });
        }
        return None;
    }
    match values.remove(KEY)? {
        Json::Bool(on) => Some(on),
        _ => {
            problems.push(SettingProblem { key: KEY.into(), message: "is not true or false".into() });
            None
        }
    }
}

/// Bring the login screen in line with the setting, as the administrator:
/// `pkexec` asks for the password. Turned on, it gets the settings saved in
/// `config` and the shortcuts beside it. What was wrong, if something was.
pub async fn apply(on: bool, config: Option<&Path>) -> Option<SettingProblem> {
    if on == matches!(files::used(Path::new("/")), Use::On(_)) {
        return None;
    }
    let problem = |message: String| Some(SettingProblem { key: KEY.into(), message });
    // Refused before the password is asked for: the administrator runs only an Auri no user can
    // change. Turned off from one that is not, the one installed for everyone does it.
    let program = match this_program() {
        Ok(p) => p,
        Err(why) if on => return problem(why),
        Err(why) => match INSTALLED.iter().find_map(|p| files::fit_for_the_login_screen(Path::new(p)).ok()) {
            Some(p) => p,
            None => return problem(why),
        },
    };
    let mut command = tokio::process::Command::new("pkexec");
    command.arg(&program).arg("login-screen").arg(if on { "enable" } else { "disable" });
    // Where it is from here: pkexec runs the program elsewhere.
    if let Some(config) = config.filter(|_| on) {
        match std::path::absolute(config) {
            Ok(file) => command.arg("--settings").arg(file),
            Err(e) => return problem(format!("{} cannot be found: {e}", config.display())),
        };
    }
    command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).kill_on_drop(true);
    let out = match command.output().await {
        Ok(out) => out,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return problem("pkexec is not installed: run `sudo auri login-screen enable` (or disable) instead".into());
        }
        Err(e) => return problem(format!("pkexec could not be run: {e}")),
    };
    match out.status.code() {
        Some(0) => None,
        // pkexec's own: the password was not given, or the user may not.
        Some(126 | 127) => problem("the administrator did not allow it: nothing was changed".into()),
        _ => {
            let said = String::from_utf8_lossy(&out.stderr);
            problem(said.lines().last().unwrap_or("the login screen could not be changed").trim_start_matches("auri: ").to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_programs_of_a_session_are_not_reached_from_the_login_screen() {
        for method in ["tray.describe", "tray.press", "tray.menu", "tray.choose", "tray.menu-closed", "windows.describe", "windows.activate", "agent.open"] {
            assert!(refused_method(method), "{method}");
        }
        assert!(!refused_method("config.describe"));
    }

    #[test]
    fn in_secure_mode_neither_signing_in_nor_the_language_nor_remote_access_is_set() {
        let mut values: BTreeMap<String, Json> = [
            (KEY, Json::Bool(true)),
            (crate::sign_in::KEY, Json::Bool(true)),
            ("general.language", Json::from("tr")),
            ("remote.key", Json::from("k")),
            ("speech.rate", Json::from(30)),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        let mut problems = Vec::new();
        assert_eq!(take(&mut values, &mut problems, true), None);
        assert_eq!(values.keys().collect::<Vec<_>>(), ["speech.rate"]);
        assert_eq!(problems.len(), 4);
        assert!(problems.iter().all(|p| p.message == SECURE));
        // Outside it, the setting is taken out, and the others are left.
        let mut values: BTreeMap<String, Json> = [(KEY.to_string(), Json::Bool(false)), ("speech.rate".into(), Json::from(30))].into();
        assert_eq!(take(&mut values, &mut Vec::new(), false), Some(false));
        assert_eq!(values.len(), 1);
    }

    #[test]
    fn in_secure_mode_the_settings_window_shows_no_language_no_exit_options_and_no_remote_access() {
        let setting = |key: &str, category: &str| SettingInfo { key: key.into(), category: category.into(), ..SettingInfo::default() };
        let mut settings: Vec<SettingInfo> =
            [("general.language", "general"), ("general.show_exit_options", "general"), ("speech.rate", "speech"), ("remote.key", "remote")].map(|(key, category)| setting(key, category)).into();
        let mut categories = vec![Labelled { id: "speech".into(), label: String::new() }, Labelled { id: "remote".into(), label: String::new() }];
        describe(true, auri_i18n::Language::English, &mut settings, &mut categories);
        assert_eq!(settings.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(), ["speech.rate"]);
        assert_eq!(categories.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["speech"]);
    }

    #[test]
    fn in_secure_mode_the_settings_named_are_only_read_and_have_no_remote_access() {
        let dir = std::env::temp_dir().join(format!("auri-secure-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "[speech]\nrate = 40\n\n[remote]\nautoconnect = true\n\n[speech_viewer]\nshow_at_startup = true\n").unwrap();
        let (loaded, keymap) = read_settings(Some(&path));
        let s = &loaded.settings;
        assert_eq!((s.speech_rate, s.remote.autoconnect, s.speech_viewer_at_startup), (40, false, false));
        assert_eq!(keymap, dir.join("keymap.toml"));
        // A file that cannot be understood is left where it is.
        std::fs::write(&path, "not = [toml").unwrap();
        let _ = read_settings(Some(&path));
        assert!(path.is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
