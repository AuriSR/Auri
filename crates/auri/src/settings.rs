//! The settings Auri starts with: the configuration file, with what was asked
//! for on the command line laid over it.

use crate::cli::emit;
use crate::RunArgs;
use auri_config::{Echo, Loaded, ProblemKind, Settings};
use auri_i18n::{Language, Message};
use std::path::{Path, PathBuf};

/// `auri config …`.
#[derive(clap::Subcommand)]
pub enum ConfigAction {
    /// Print where the configuration file is looked for.
    Path,
    /// Print a complete configuration file with every setting at its default, each with its description.
    Default,
    /// Say what is wrong with the configuration file. Exit code 1 when something is.
    Check {
        /// Check this file instead of the one in the configuration directory.
        #[arg(long, value_name = "FILE")]
        config: Option<PathBuf>,
    },
    /// Print every setting with its value and whether it comes from the file.
    Show {
        /// Read this file instead of the one in the configuration directory.
        #[arg(long, value_name = "FILE")]
        config: Option<PathBuf>,
    },
}

/// Run `auri config …`. Only looks: no file is changed or moved.
pub fn command(action: ConfigAction) -> u8 {
    match action {
        ConfigAction::Path => match auri_config::config_path() {
            Some(path) => emit(format_args!("{}", path.display())),
            None => {
                eprintln!("auri: neither XDG_CONFIG_HOME nor HOME says where configuration files are.");
                return 1;
            }
        },
        ConfigAction::Default => emit(format_args!("{}", auri_config::default_file().trim_end())),
        ConfigAction::Check { config } => {
            let Some(path) = config.or_else(auri_config::config_path) else { return no_place() };
            return check(&path);
        }
        ConfigAction::Show { config } => {
            let Some(path) = config.or_else(auri_config::config_path) else { return no_place() };
            let loaded = auri_config::inspect(&path);
            for spec in auri_config::specs() {
                let from = if loaded.from_file.contains(&spec.key) { "from the file" } else { "default" };
                match loaded.settings.value(spec.key) {
                    auri_config::Value::Unset => emit(format_args!("{} is not set ({from})", spec.key)),
                    value => emit(format_args!("{} = {} ({from})", spec.key, auri_config::show(&value))),
                }
            }
        }
    }
    0
}

/// Say what is wrong with the configuration file at `path`, and with the
/// shortcuts file and the translations beside it, which are checked also
/// when there is no configuration file. Returns 1 when something is.
fn check(path: &Path) -> u8 {
    let mut problems = 0;
    if path.exists() {
        let loaded = auri_config::inspect(path);
        for p in &loaded.problems {
            match p.key.as_str() {
                "" => emit(format_args!("{}", p.message)),
                key => emit(format_args!("{key}: {}", p.message)),
            }
        }
        match loaded.problems.len() {
            0 => emit(format_args!("No problems in {}.", path.display())),
            1 => emit(format_args!("1 problem in {}.", path.display())),
            n => emit(format_args!("{n} problems in {}.", path.display())),
        }
        problems += loaded.problems.len();
    } else {
        emit(format_args!("There is no configuration file at {}. Auri uses the default settings.", path.display()));
    }
    let keymap = path.with_file_name("keymap.toml");
    let shortcuts = crate::configure::load_user_keymap(&keymap, true).1;
    for problem in &shortcuts {
        emit(format_args!("{problem}"));
    }
    match shortcuts.len() {
        0 => {}
        1 => emit(format_args!("1 problem in {}.", keymap.display())),
        n => emit(format_args!("{n} problems in {}.", keymap.display())),
    }
    problems += shortcuts.len();
    for (file, faults) in auri_i18n::faults(&translations(path)) {
        for fault in &faults {
            emit(format_args!("{fault}"));
        }
        match faults.len() {
            0 => emit(format_args!("No problems in {}.", file.display())),
            1 => emit(format_args!("1 problem in {}.", file.display())),
            n => emit(format_args!("{n} problems in {}.", file.display())),
        }
        problems += faults.len();
    }
    u8::from(problems > 0)
}

fn no_place() -> u8 {
    eprintln!("auri: neither XDG_CONFIG_HOME nor HOME says where the configuration file is. Name one with --config.");
    1
}

/// Where the user's shortcuts are kept: beside the configuration file.
/// `None` when no configuration file is used at all.
pub fn keymap_path(config: Option<&Path>, named_on_the_command_line: bool) -> Option<PathBuf> {
    let config = config?;
    if named_on_the_command_line {
        return Some(config.with_file_name("keymap.toml"));
    }
    auri_config::keymap_path()
}

/// Where a translator's own files are kept: beside the configuration file
/// (docs/developer/translating.md).
pub fn translations(config: &Path) -> PathBuf {
    config.with_file_name("translations")
}

/// Read the configuration Auri starts with. A file that was read without a
/// problem is also kept as the last good one.
pub fn read(config: Option<&Path>, safe_mode: bool) -> Loaded {
    if safe_mode {
        return auri_config::safe_mode();
    }
    let Some(path) = config.map(Path::to_path_buf).or_else(auri_config::config_path) else { return auri_config::load(Path::new("")) };
    let loaded = auri_config::load(&path);
    if loaded.problems.is_empty() && path.is_file() {
        if let Some(state) = auri_config::state_dir() {
            if let Err(e) = auri_config::keep_last_good(&path, &state) {
                tracing::debug!(error = %e, "the configuration was not kept as the last good one");
            }
        }
    }
    loaded
}

impl Overrides {
    pub fn of(args: &RunArgs) -> Self {
        Overrides {
            speech_module: args.speech_module.clone(),
            speech_language: args.speech_language.clone(),
            speech_rate: args.speech_rate,
            no_keyboard: args.no_keyboard,
            auri_keys: args.auri_keys.clone(),
            layout: args.layout.clone(),
            echo: args.echo.map(|e| match e {
                crate::Echo::Characters => Echo::Characters,
                crate::Echo::Words => Echo::Words,
                crate::Echo::Both => Echo::Both,
                crate::Echo::None => Echo::None,
            }),
            quiet_lifecycle: args.quiet_lifecycle,
        }
    }
}

/// What the command line asked for. Whatever is absent here is taken from the
/// configuration file, and from the defaults after that.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overrides {
    pub speech_module: Option<String>,
    pub speech_language: Option<String>,
    pub speech_rate: Option<i8>,
    /// `--no-keyboard`.
    pub no_keyboard: bool,
    /// `--auri-key`, as often as it was given.
    pub auri_keys: Vec<String>,
    pub layout: Option<String>,
    pub echo: Option<Echo>,
    /// `--quiet-lifecycle`.
    pub quiet_lifecycle: bool,
}

/// Lay the command line over the configuration.
pub fn effective(file: Settings, line: Overrides) -> Settings {
    Settings {
        speech_module: line.speech_module.or(file.speech_module),
        speech_language: line.speech_language.or(file.speech_language),
        speech_rate: line.speech_rate.unwrap_or(file.speech_rate),
        keyboard_enabled: file.keyboard_enabled && !line.no_keyboard,
        auri_keys: if line.auri_keys.is_empty() { file.auri_keys } else { line.auri_keys },
        layout: line.layout.unwrap_or(file.layout),
        echo: line.echo.unwrap_or(file.echo),
        announce_start_and_exit: file.announce_start_and_exit && !line.quiet_lifecycle,
        ..file
    }
}

/// The language of Auri's own messages that the settings ask for: without one, that of the session.
pub fn language(settings: &Settings) -> Language {
    // The tests hear English on whatever system they run.
    let otherwise = if cfg!(test) { Language::default } else { Language::of_the_session };
    settings.language.unwrap_or_else(otherwise)
}

/// What to say at start about the configuration: nothing when it was fine,
/// otherwise one sentence, however much was wrong. The details are what
/// `auri config check` is for.
pub fn start_notice(loaded: &Loaded, language: Language) -> Option<String> {
    if loaded.safe_mode {
        return Some(auri_i18n::text(language, &Message::SafeMode));
    }
    // A file that could not be read at all says so in full: it was moved, and the user must know where.
    if let Some(p) = loaded.problems.iter().find(|p| p.kind == ProblemKind::Unreadable) {
        return Some(p.message.clone());
    }
    match loaded.problems.len() {
        0 => None,
        count => Some(auri_i18n::text(language, &Message::ConfigurationProblems { count })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file() -> Settings {
        auri_config::parse(
            "[keyboard]\nlayout = \"laptop\"\necho = \"words\"\nauri_keys = [\"capslock\"]\n[speech]\nrate = 30\nmodule = \"espeak-ng\"\n[presentation]\nposition = false\n",
        )
        .unwrap()
        .settings
    }

    #[test]
    fn the_file_is_used_where_the_command_line_says_nothing() {
        assert_eq!(effective(file(), Overrides::default()), file());
    }

    #[test]
    fn the_command_line_wins_over_the_file() {
        let line = Overrides {
            speech_module: Some("piper".into()),
            speech_language: Some("tr".into()),
            speech_rate: Some(-20),
            no_keyboard: true,
            auri_keys: vec!["insert".into()],
            layout: Some("desktop".into()),
            echo: Some(Echo::None),
            quiet_lifecycle: true,
        };
        let s = effective(file(), line);
        assert_eq!((s.speech_module.as_deref(), s.speech_language.as_deref(), s.speech_rate), (Some("piper"), Some("tr"), -20));
        assert_eq!((s.layout.as_str(), s.echo, s.auri_keys.as_slice()), ("desktop", Echo::None, &["insert".to_string()][..]));
        assert!(!s.keyboard_enabled && !s.announce_start_and_exit);
        // What the command line has no option for stays as the file says.
        assert!(!s.position);
    }

    #[test]
    fn the_command_line_cannot_switch_on_what_the_file_switched_off() {
        let off = auri_config::parse("[keyboard]\nenabled = false\n[general]\nannounce_start_and_exit = false\n").unwrap().settings;
        let s = effective(off, Overrides::default());
        assert!(!s.keyboard_enabled && !s.announce_start_and_exit);
    }

    #[test]
    fn a_good_configuration_is_not_mentioned_at_start() {
        assert_eq!(start_notice(&auri_config::parse("[keyboard]\nlayout = \"laptop\"\n").unwrap(), Language::English), None);
    }

    #[test]
    fn problems_are_counted_in_one_sentence() {
        let one = auri_config::parse("[keyboard]\nlayout = \"sideways\"\n").unwrap();
        assert_eq!(start_notice(&one, Language::English).unwrap(), "The configuration file has 1 problem. Run auri config check to hear it");
        let three = auri_config::parse("[keyboard]\nlayout = \"sideways\"\nsticky = 1\n[speech]\nrate = 900\n").unwrap();
        assert_eq!(start_notice(&three, Language::English).unwrap(), "The configuration file has 3 problems. Run auri config check to hear them");
    }

    #[test]
    fn the_shortcuts_file_is_checked_also_when_there_is_no_configuration_file() {
        let dir = std::env::temp_dir().join(format!("auri-settings-{}-check", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("config.toml");
        assert_eq!(check(&config), 0, "neither file: nothing is wrong");
        std::fs::write(dir.join("keymap.toml"), "[[bind]]\ngesture = \"auri+j\"\ncommand = \"no.such\"\n").unwrap();
        assert_eq!(check(&config), 1, "the shortcuts file has a problem");
        std::fs::write(dir.join("keymap.toml"), "[[bind]]\ngesture = \"auri+j\"\ncommand = \"read.line\"\n").unwrap();
        assert_eq!(check(&config), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn safe_mode_is_announced() {
        assert!(start_notice(&auri_config::safe_mode(), Language::Turkish).unwrap().contains("güvenli kip"));
    }
}
