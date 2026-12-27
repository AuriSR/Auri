//! The file that says which configuration profile each trigger activates,
//! `profile-triggers.toml` beside the configuration file (NVDA's
//! `profileTriggers.ini`):
//!
//! ```toml
//! schema_version = 1
//! [triggers]
//! "app:gedit" = "Gedit"
//! sayAll = "Say all"
//! ```
//!
//! A trigger is NVDA's: `app:<application>` or `sayAll`. The order of the
//! file is kept: the Profile Triggers dialog lists application triggers in
//! it. A file that cannot be read is reported and taken as empty, and is
//! only written over when the triggers are saved, after it was moved aside.

use crate::load::{read_text, set_aside, NotRead, ParseError, Problem, ProblemKind};
use crate::profile_files::MAX_PROFILE_NAME_BYTES;
use crate::schema::SCHEMA_VERSION;
use crate::write::{existing, write_atomically, SaveError};
use std::path::{Path, PathBuf};
use toml_edit::{DocumentMut, Item, Table, TableLike};

/// Triggers that are read from one file; a person has a few.
pub(crate) const MAX_TRIGGERS: usize = 2000;
/// Longest trigger, in characters: `app:` and the name of an application.
const MAX_SPEC: usize = 512;

/// The triggers file, beside the configuration file `config`.
pub fn triggers_path(config: &Path) -> PathBuf {
    config.with_file_name("profile-triggers.toml")
}

/// What was read from the triggers file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadedTriggers {
    /// Each trigger and the profile it activates, in the order of the file.
    pub triggers: Vec<(String, String)>,
    pub problems: Vec<Problem>,
}

fn problem(key: &str, kind: ProblemKind, message: &str) -> Problem {
    Problem { key: key.to_string(), kind, message: message.to_string() }
}

/// Read the text of a triggers file. Fails only when the text is not TOML;
/// an entry that is wrong is reported and left out.
pub fn parse_triggers(text: &str) -> Result<LoadedTriggers, ParseError> {
    let document: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| ParseError(e.message().to_string()))?;
    let mut loaded = LoadedTriggers::default();
    for (name, item) in document.as_table().iter() {
        match name {
            "schema_version" => match item.as_integer() {
                Some(v) if v > SCHEMA_VERSION => {
                    loaded.problems.push(problem(name, ProblemKind::Newer, "was written by a newer Auri; what this Auri does not know is ignored"))
                }
                Some(v) if v >= 1 => {}
                _ => loaded.problems.push(problem(name, ProblemKind::Invalid, "must be a whole number, 1 or more; it is ignored")),
            },
            "triggers" => match item.as_table_like() {
                Some(table) => {
                    let (triggers, problems) = read_entries(table);
                    loaded.triggers.extend(triggers);
                    loaded.problems.extend(problems);
                }
                None => loaded.problems.push(problem(name, ProblemKind::Invalid, "must be a section, written [like this]; it is ignored")),
            },
            _ => loaded.problems.push(problem(name, ProblemKind::Unknown, "is not something Auri knows; it is ignored")),
        }
    }
    Ok(loaded)
}

/// The entries of the `[triggers]` section that are read, in order, and
/// what is wrong with those that are not: the one rule for reading the
/// file and for knowing, when it is written, what was read from it.
fn read_entries(table: &dyn TableLike) -> (Vec<(String, String)>, Vec<Problem>) {
    let (mut triggers, mut problems) = (Vec::new(), Vec::new());
    for (spec, value) in table.iter() {
        if triggers.len() >= MAX_TRIGGERS {
            problems.push(problem(spec, ProblemKind::Invalid, "is one trigger too many; it and those after it are left out"));
            break;
        }
        match value.as_str() {
            Some(profile) if is_trigger(spec, profile) => triggers.push((spec.to_string(), profile.to_string())),
            _ => problems.push(problem(spec, ProblemKind::Invalid, "must be a trigger with the name of a profile; it is left out")),
        }
    }
    (triggers, problems)
}

/// Whether the trigger `spec` can activate the profile `profile` in the
/// triggers file: whether it would be read back from it. A trigger is at
/// most 512 characters without a control character; a profile is a name a
/// profile's file can have.
pub fn is_trigger(spec: &str, profile: &str) -> bool {
    let spec_ok = !spec.is_empty() && spec.chars().count() <= MAX_SPEC && !spec.chars().any(char::is_control);
    let profile_ok = !profile.is_empty() && profile.len() <= MAX_PROFILE_NAME_BYTES && !profile.contains(['/', '\0']);
    spec_ok && profile_ok
}

/// Read the triggers beside the configuration file `config`. Never fails:
/// a missing file gives none; one that cannot be read or understood gives
/// none with a report, and stays as it is.
pub fn load_triggers(config: &Path) -> LoadedTriggers {
    let unreadable = |why: &str| LoadedTriggers {
        problems: vec![problem(
            "",
            ProblemKind::Unreadable,
            &format!("The profile triggers file could not be read ({why}). No profile is triggered."),
        )],
        ..LoadedTriggers::default()
    };
    let text = match read_text(&triggers_path(config)) {
        Ok(Some(text)) => text,
        Ok(None) => return LoadedTriggers::default(),
        Err(NotRead::Io(e)) => return unreadable(&e.to_string()),
        Err(NotRead::NotAFile) => return unreadable("it is not a file"),
        Err(NotRead::TooLarge) => return unreadable("it is too large"),
        Err(NotRead::NotText) => return unreadable("it is not text"),
    };
    parse_triggers(&text).unwrap_or_else(|e| unreadable(&e.0))
}

/// The text of a triggers file that holds `triggers`, laid over `existing`:
/// what else is written there stays, a trigger that is there keeps its
/// place and what is written beside it, a trigger that was read from it and
/// is not in `triggers` goes, and a new one comes last. An entry that is
/// not read from the file (not a trigger with the name of a profile, or one
/// too many) was never among the triggers, and stays as it is written; a
/// trigger that could not be read back ([`is_trigger`]) is not written.
pub fn render_triggers(existing: Option<&str>, triggers: &[(String, String)]) -> Result<String, SaveError> {
    const HEADER: &str = "# Which configuration profile each trigger activates: app:<application> or sayAll.\n";
    let mut document: DocumentMut =
        existing.unwrap_or("").parse().map_err(|e: toml_edit::TomlError| SaveError::NotUnderstood(e.message().to_string()))?;
    if !document.contains_key("schema_version") {
        document.insert("schema_version", toml_edit::value(SCHEMA_VERSION));
    }
    if !document.get("triggers").is_some_and(Item::is_table_like) {
        document.insert("triggers", Item::Table(Table::new()));
    }
    let Some(table) = document.get_mut("triggers").and_then(Item::as_table_like_mut) else {
        return Err(SaveError::NotUnderstood("triggers is not a section".into()));
    };
    let (read, _) = read_entries(table);
    for (spec, _) in read.iter().filter(|(spec, _)| !triggers.iter().any(|(s, _)| s == spec)) {
        table.remove(spec);
    }
    for (spec, profile) in triggers.iter().filter(|(spec, profile)| is_trigger(spec, profile)) {
        let mut written = toml_edit::Value::from(profile.as_str());
        // What is written around the old value (a comment after it, above its key) stays.
        if let Some(old) = table.get(spec).and_then(Item::as_value) {
            *written.decor_mut() = old.decor().clone();
        }
        match table.get_mut(spec) {
            Some(item) => *item = Item::Value(written),
            None => {
                table.insert(spec, Item::Value(written));
            }
        }
    }
    Ok(if existing.is_some() { document.to_string() } else { format!("{HEADER}{document}") })
}

/// Write `triggers` to the triggers file beside the configuration file
/// `config`, beside the file and moved into place. A file that is there
/// and cannot be understood was taken as empty: it is moved aside, never
/// deleted, and the triggers are written anew.
pub fn save_triggers(config: &Path, triggers: &[(String, String)]) -> Result<(), SaveError> {
    let path = triggers_path(config);
    let before = match existing(&path) {
        Ok(text) => text,
        Err(SaveError::NotUnderstood(why)) => {
            set_aside(&path).ok_or(SaveError::NotUnderstood(why))?;
            None
        }
        Err(e) => return Err(e),
    };
    let text = match render_triggers(before.as_deref(), triggers) {
        Err(SaveError::NotUnderstood(why)) if before.is_some() => {
            set_aside(&path).ok_or(SaveError::NotUnderstood(why))?;
            render_triggers(None, triggers)?
        }
        rendered => rendered?,
    };
    write_atomically(&path, text.as_bytes()).map_err(SaveError::Io)
}
