//! The files of the configuration profiles.
//!
//! Each profile is a file `profiles/<name>.toml` beside the configuration
//! file, in its format and with its keys, holding only the settings the
//! profile holds. Which profile each trigger activates is in
//! `profile-triggers.toml` beside it (see [`crate::load_triggers`]). As
//! with the configuration file, nothing here keeps Auri from starting: a
//! profile that cannot be read is reported, listed, never activated and
//! never written over.

use crate::load::{parse, read_text, NotRead, ParseError, Problem, ProblemKind};
use crate::profiles::{sort_names, Overlay, ProfileError, Profiles};
use crate::schema::{is_base_only, lookup, Kind, Value};
use crate::settings::Settings;
use std::path::{Path, PathBuf};

/// The longest name of a profile, in bytes: what leaves room in a file
/// name (255 bytes) for `.toml` and for the name of the file it is first
/// written to beside it (`.<name>.toml.<process>.partial`).
pub const MAX_PROFILE_NAME_BYTES: usize = 230;

/// The directory of the profiles, beside the configuration file `config`.
pub fn profiles_dir(config: &Path) -> PathBuf {
    config.with_file_name("profiles")
}

/// The file of the profile `name`, beside the configuration file `config`.
pub fn profile_path(config: &Path, name: &str) -> PathBuf {
    profiles_dir(config).join(format!("{name}.toml"))
}

/// The name a profile called `wanted` gets, as NVDA's `api.filterFileName`
/// makes it: each of `: ? * \ | < > / "`, and each control character,
/// becomes `_`. Nothing is trimmed. An empty name is refused before that,
/// and one too long for a file name after.
pub fn profile_name(wanted: &str) -> Result<String, ProfileError> {
    if wanted.is_empty() {
        return Err(ProfileError::EmptyName);
    }
    let name: String =
        wanted.chars().map(|c| if matches!(c, ':' | '?' | '*' | '\\' | '|' | '<' | '>' | '/' | '"') || c.is_control() { '_' } else { c }).collect();
    if name.len() > MAX_PROFILE_NAME_BYTES {
        return Err(ProfileError::BadName);
    }
    Ok(name)
}

/// The file of the profile `name`, which may be any name a file in the
/// directory has: one that would lead out of it, or is too long, is refused.
pub(crate) fn file_of(config: &Path, name: &str) -> Result<PathBuf, ProfileError> {
    if name.is_empty() {
        return Err(ProfileError::EmptyName);
    }
    if name.len() > MAX_PROFILE_NAME_BYTES || name.contains(['/', '\0']) {
        return Err(ProfileError::BadName);
    }
    Ok(profile_path(config, name))
}

/// The names of the profiles beside the configuration file `config`:
/// every `*.toml` file in their directory, without `.toml`, sorted without
/// regard to case, as they are now (NVDA lists them each time its dialog
/// opens). None when there is no directory; a directory that is there and
/// cannot be read is an error.
pub fn list_profiles(config: &Path) -> std::io::Result<Vec<String>> {
    let entries = match std::fs::read_dir(profiles_dir(config)) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| {
            let file = entry.file_name().into_string().ok()?;
            let name = file.strip_suffix(".toml")?;
            (!name.is_empty()).then(|| name.to_string())
        })
        .collect();
    sort_names(&mut names);
    Ok(names)
}

/// What was read from a profile's file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadedProfile {
    /// The settings the profile holds.
    pub overlay: Overlay,
    pub problems: Vec<Problem>,
}

/// Read the text of a profile's file, as [`parse`] reads a configuration
/// file: a value that is wrong is reported and left out. Unlike there, an
/// empty text for a setting that may be unset is the setting unset (a
/// profile may unset what a layer below sets), and a setting that applies
/// to the whole of Auri is reported and left out. Fails only when the text
/// is not TOML.
pub fn parse_profile(text: &str) -> Result<LoadedProfile, ParseError> {
    let loaded = parse(text)?;
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| ParseError(e.message().to_string()))?;
    let empty_here = |section: &str, name: &str| {
        table.get(section).and_then(toml::Value::as_table).and_then(|t| t.get(name)).and_then(toml::Value::as_str) == Some("")
    };
    let mut profile = LoadedProfile::default();
    for problem in loaded.problems {
        let unset = lookup(&problem.key).filter(|spec| matches!(spec.kind, Kind::Word | Kind::Name | Kind::Folder) && empty_here(spec.section(), spec.name()));
        match unset {
            Some(spec) if problem.kind == ProblemKind::Invalid => {
                profile.overlay.insert(spec.key, Value::Unset);
            }
            _ => profile.problems.push(problem),
        }
    }
    for key in loaded.from_file {
        profile.overlay.insert(key, loaded.settings.value(key));
    }
    let problems = &mut profile.problems;
    profile.overlay.retain(|key, _| {
        let kept = !is_base_only(key);
        if !kept {
            problems.push(Problem {
                key: key.to_string(),
                kind: ProblemKind::Invalid,
                message: "applies to the whole of Auri and is never taken from a profile; it is ignored".into(),
            });
        }
        kept
    });
    Ok(profile)
}

/// Read the profile `name` beside the configuration file `config`. A file
/// that is not there, cannot be read or cannot be understood is an error,
/// and the file stays as it is.
pub fn load_profile(config: &Path, name: &str) -> Result<LoadedProfile, ProfileError> {
    let text = match read_text(&file_of(config, name)?) {
        Ok(Some(text)) => text,
        Ok(None) => return Err(ProfileError::Missing),
        Err(NotRead::Io(e)) => return Err(ProfileError::Unreadable(e.to_string())),
        Err(NotRead::NotAFile) => return Err(ProfileError::Unreadable("it is not a file".into())),
        Err(NotRead::TooLarge) => return Err(ProfileError::Unreadable("it is too large".into())),
        Err(NotRead::NotText) => return Err(ProfileError::Unreadable("it is not text".into())),
    };
    parse_profile(&text).map_err(|e| ProfileError::Unreadable(e.0))
}

/// Make the file of a new, empty profile `name` (a name [`profile_name`]
/// gave) beside the configuration file `config`, as NVDA makes one to know
/// it can. A profile of that name that is there already is refused, and
/// never written over.
pub fn create_profile(config: &Path, name: &str) -> Result<(), ProfileError> {
    let path = file_of(config, name)?;
    std::fs::create_dir_all(profiles_dir(config)).map_err(ProfileError::Io)?;
    // Made only when no file of that name is there, in one step: nothing is ever written over.
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(ProfileError::Exists),
        Err(e) => Err(ProfileError::Io(e)),
    }
}

/// Move the file of the profile `old` to that of `new` (a name
/// [`profile_name`] gave). The same name changes nothing; a profile `new`
/// that is there already is refused. A name that differs only in case is
/// another file's name, as Linux has it.
pub fn rename_profile(config: &Path, old: &str, new: &str) -> Result<(), ProfileError> {
    if old == new {
        return Ok(());
    }
    let (from, to) = (file_of(config, old)?, file_of(config, new)?);
    if !from.is_file() {
        return Err(ProfileError::Missing);
    }
    if std::fs::symlink_metadata(&to).is_ok() {
        return Err(ProfileError::Exists);
    }
    std::fs::rename(&from, &to).map_err(ProfileError::Io)
}

/// Remove the file of the profile `name`. A file that is not there (taken
/// away by hand while Auri runs) is no error: what was asked for is so.
pub fn delete_profile(config: &Path, name: &str) -> Result<(), ProfileError> {
    match std::fs::remove_file(file_of(config, name)?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(ProfileError::Io(e)),
    }
}

/// The profiles as Auri starts with them, and what to log about them.
#[derive(Clone, Debug)]
pub struct OpenedProfiles {
    pub profiles: Profiles,
    /// One sentence for each thing that was wrong with a file.
    pub problems: Vec<String>,
}

/// Read every profile and the triggers beside the configuration file
/// `config`, with `normal` as the normal configuration: what Auri starts
/// with. A profile that cannot be read is listed and cannot be activated;
/// a profiles folder that cannot be read gives no profile, and says so.
pub fn open_profiles(config: &Path, normal: Settings) -> OpenedProfiles {
    let mut profiles = Profiles::new(normal);
    let mut problems = Vec::new();
    let listed = list_profiles(config).unwrap_or_else(|e| {
        problems.push(format!("The profiles folder could not be read ({e}); no profile can be activated."));
        Vec::new()
    });
    for name in listed {
        match load_profile(config, &name) {
            Ok(loaded) => {
                problems.extend(loaded.problems.iter().map(|p| format!("In the profile {name}, {}: {}.", p.key, p.message)));
                profiles.insert(&name, Some(loaded.overlay));
            }
            Err(e) => {
                problems.push(format!("The profile {name} could not be read ({e}); it cannot be activated."));
                profiles.insert(&name, None);
            }
        }
    }
    let triggers = crate::trigger_file::load_triggers(config);
    problems.extend(triggers.problems.iter().map(|p| {
        if p.key.is_empty() {
            p.message.clone()
        } else {
            format!("In the profile triggers, {}: {}.", p.key, p.message)
        }
    }));
    profiles.set_triggers(triggers.triggers.into_iter().map(|(spec, profile)| (spec, Some(profile))));
    OpenedProfiles { profiles, problems }
}
