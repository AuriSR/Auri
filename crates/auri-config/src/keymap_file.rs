//! The file of the user's keyboard shortcuts, `keymap.toml`.
//!
//! It holds what the user changed, never the defaults: shortcuts that were
//! added (`[[bind]]`) and default shortcuts that were taken away
//! (`[[unbind]]`). Each entry names a shortcut and a command, and may name
//! the keyboard layout it is for and the group of keys it belongs to:
//!
//! ```toml
//! [[bind]]
//! gesture = "auri+k"
//! command = "read.line"
//! layout = "laptop"
//!
//! [[unbind]]
//! gesture = "h"
//! command = "nav.heading.next"
//! layer = "letters"
//! ```
//!
//! This module knows the shape of the file only. Whether a shortcut can be
//! typed, a command exists or a group is known is decided by whoever uses
//! the entries. As with the configuration file, nothing in this file keeps
//! Auri from starting: an entry that is wrong is reported and left out.

use crate::load::{read_text, set_aside, NotRead, Problem, ProblemKind};
use crate::schema::SCHEMA_VERSION;
use crate::write::{existing, write_atomically, SaveError};
use std::path::{Path, PathBuf};
use toml_edit::{ArrayOfTables, DocumentMut, InlineTable, Item, Table};

/// Entries that are read from one file; a file is a few dozen at most.
const MAX_ENTRIES: usize = 2000;
/// Longest text of one field of an entry, in characters.
const MAX_FIELD: usize = 128;

/// One change the user made to the keyboard shortcuts.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeymapEntry {
    /// The shortcut in its text form, as `auri+shift+k`.
    pub gesture: String,
    /// The identifier of the command.
    pub command: String,
    /// The keyboard layout the entry is for; `None` is every layout.
    pub layout: Option<String>,
    /// The group of plain keys the shortcut belongs to; `None` is the
    /// shortcuts typed with the Auri key.
    pub layer: Option<String>,
    /// The entry takes a default shortcut away instead of adding one.
    pub unbind: bool,
}

/// What was read from a keymap file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadedKeymap {
    pub entries: Vec<KeymapEntry>,
    /// Where each of `entries` is in the file, in the same order: `bind 2`
    /// is the second `[[bind]]`, as a problem with it is placed.
    pub places: Vec<String>,
    pub problems: Vec<Problem>,
    /// Where a file that could not be parsed was moved to.
    pub set_aside: Option<PathBuf>,
}

/// Where the file is: `keymap.toml` beside the configuration file.
pub fn keymap_path() -> Option<PathBuf> {
    crate::load::config_path().map(|p| p.with_file_name("keymap.toml"))
}

fn unreadable(message: String) -> LoadedKeymap {
    LoadedKeymap { problems: vec![Problem { key: String::new(), kind: ProblemKind::Unreadable, message }], ..LoadedKeymap::default() }
}

/// Read the user's shortcuts at `path`. Never fails: a missing file gives
/// none; a file that cannot be parsed is moved aside, as a configuration
/// file is, and gives none with a report.
pub fn load_keymap(path: &Path) -> LoadedKeymap {
    read_keymap(path, true)
}

/// Read the user's shortcuts at `path` as [`load_keymap`] does, but only
/// look: a file that cannot be parsed is reported and stays where it is.
/// For commands that examine the file without starting Auri.
pub fn inspect_keymap(path: &Path) -> LoadedKeymap {
    read_keymap(path, false)
}

fn read_keymap(path: &Path, move_broken_aside: bool) -> LoadedKeymap {
    let text = match read_text(path) {
        Ok(Some(text)) => text,
        Ok(None) => return LoadedKeymap::default(),
        Err(NotRead::Io(e)) => return unreadable(format!("The shortcuts file could not be read ({e}). The default shortcuts are used.")),
        Err(NotRead::NotAFile | NotRead::TooLarge) => {
            return unreadable("The shortcuts file is not a file Auri can read. The default shortcuts are used.".into())
        }
        Err(NotRead::NotText) => return broken(path, "it is not text", move_broken_aside),
    };
    parse_keymap(&text).unwrap_or_else(|why| broken(path, &why, move_broken_aside))
}

fn broken(path: &Path, why: &str, move_aside: bool) -> LoadedKeymap {
    if !move_aside {
        return unreadable(format!("The shortcuts file could not be understood ({why}). Auri would start with the default shortcuts."));
    }
    let aside = set_aside(path);
    let message = match &aside {
        Some(to) => {
            format!("The shortcuts file could not be understood ({why}). It was kept as {} and the default shortcuts are used.", to.display())
        }
        None => format!("The shortcuts file could not be understood ({why}). The default shortcuts are used."),
    };
    LoadedKeymap { set_aside: aside, ..unreadable(message) }
}

/// Read the text of a keymap file. Fails only when the text is not TOML;
/// an entry that is wrong is reported in the result and left out.
pub fn parse_keymap(text: &str) -> Result<LoadedKeymap, String> {
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.message().to_string())?;
    let mut loaded = LoadedKeymap::default();
    for (name, value) in &table {
        let unbind = match name.as_str() {
            "bind" => false,
            "unbind" => true,
            "schema_version" => continue,
            _ => {
                loaded.problems.push(problem(name, ProblemKind::Unknown, "is not something Auri knows; it is ignored"));
                continue;
            }
        };
        let Some(list) = value.as_array() else {
            loaded.problems.push(problem(
                name,
                ProblemKind::Invalid,
                "must be a list of entries, each written under [[bind]] or [[unbind]]; it is ignored",
            ));
            continue;
        };
        for (i, item) in list.iter().enumerate() {
            let place = format!("{name} {}", i + 1);
            if loaded.entries.len() >= MAX_ENTRIES {
                loaded.problems.push(problem(&place, ProblemKind::Invalid, "is one entry too many; it and those after it are left out"));
                break;
            }
            let read = item.as_table().ok_or(NOT_AN_ENTRY).and_then(|t| entry(|field| t.get(field).map(toml::Value::as_str), unbind));
            match read {
                Ok(e) => {
                    loaded.entries.push(e);
                    loaded.places.push(place);
                }
                Err(why) => loaded.problems.push(problem(&place, ProblemKind::Invalid, why)),
            }
        }
    }
    Ok(loaded)
}

fn problem(key: &str, kind: ProblemKind, message: &str) -> Problem {
    Problem { key: key.to_string(), kind, message: message.to_string() }
}

const NOT_AN_ENTRY: &str = "must be an entry with a gesture and a command; it is left out";

/// One entry from its fields. `field(name)` is `None` when the entry has no
/// field of that name, and `Some(None)` when the field is not text.
fn entry<'a>(field: impl Fn(&str) -> Option<Option<&'a str>>, unbind: bool) -> Result<KeymapEntry, &'static str> {
    let text = |name: &str| -> Result<Option<String>, &'static str> {
        match field(name) {
            None => Ok(None),
            Some(v) => match v.map(str::trim) {
                Some(t) if !t.is_empty() && t.chars().count() <= MAX_FIELD && !t.chars().any(char::is_control) => Ok(Some(t.to_string())),
                _ => Err("has a field that is not a short text; it is left out"),
            },
        }
    };
    Ok(KeymapEntry {
        gesture: text("gesture")?.ok_or("names no gesture; it is left out")?,
        command: text("command")?.ok_or("names no command; it is left out")?,
        layout: text("layout")?,
        layer: text("layer")?,
        unbind,
    })
}

/// The fields of an entry as they are written.
fn fields(e: &KeymapEntry) -> impl Iterator<Item = (&'static str, &str)> {
    [("gesture", Some(e.gesture.as_str())), ("command", Some(e.command.as_str())), ("layout", e.layout.as_deref()), ("layer", e.layer.as_deref())]
        .into_iter()
        .filter_map(|(name, value)| value.map(|v| (name, v)))
}

/// The text of a keymap file that holds `entries`. `existing` is the text
/// of the file as it is now, and what is in it stays where it is and as it
/// is written: everything that is not an entry, every entry that cannot be
/// one (no gesture, a field that is not text), and every entry `kept` says
/// so of. The other entries are taken out, and `entries` are added after
/// those that stay. Words written above the first entry of a list stay
/// above its first entry, or go to the end of the file when the list is
/// left without one.
pub fn render_keymap(existing: Option<&str>, entries: &[KeymapEntry], kept: impl Fn(&KeymapEntry) -> bool) -> Result<String, SaveError> {
    const HEADER: &str =
        "# Auri keyboard shortcuts: what differs from the defaults.\n# [[bind]] adds a shortcut to a command, [[unbind]] takes a default one away.\n";
    let mut document: DocumentMut =
        existing.unwrap_or("").parse().map_err(|e: toml_edit::TomlError| SaveError::NotUnderstood(e.message().to_string()))?;
    if !document.contains_key("schema_version") {
        document.insert("schema_version", toml_edit::value(SCHEMA_VERSION));
    }
    for (name, unbind) in [("bind", false), ("unbind", true)] {
        let new: Vec<&KeymapEntry> = entries.iter().filter(|e| e.unbind == unbind).collect();
        let stays = |e: Result<KeymapEntry, &str>| e.map_or(true, |e| kept(&e));
        let mut words = None;
        let emptied = match document.get_mut(name) {
            None => {
                let mut list = ArrayOfTables::new();
                list.extend(new.iter().map(|e| table(e)));
                if !list.is_empty() {
                    document.insert(name, Item::ArrayOfTables(list));
                }
                false
            }
            Some(Item::ArrayOfTables(list)) => {
                words = merge_tables(list, &new, |t| stays(entry(|field| t.get(field).map(Item::as_str), unbind)));
                list.is_empty()
            }
            // Entries written as a list on one line stay written so.
            Some(Item::Value(toml_edit::Value::Array(list))) => {
                list.retain(|v| stays(v.as_inline_table().ok_or(NOT_AN_ENTRY).and_then(|t| entry(|f| t.get(f).map(|v| v.as_str()), unbind))));
                for e in &new {
                    list.push(fields(e).collect::<InlineTable>());
                }
                list.is_empty()
            }
            // Anything else under that name would be lost to the new entries.
            Some(_) => return Err(SaveError::NotUnderstood(format!("{name} is not a list of entries"))),
        };
        if emptied {
            document.remove(name);
        }
        // Words that had no entry left to stay above go to the end of the file.
        if let Some(words) = words {
            let end = document.trailing().as_str().unwrap_or("").to_string();
            document.set_trailing(format!("{end}{words}"));
        }
    }
    // A new file says at its top what it is.
    Ok(if existing.is_some() { document.to_string() } else { format!("{HEADER}{document}") })
}

fn table(e: &KeymapEntry) -> Table {
    let mut table = Table::new();
    for (field, value) in fields(e) {
        table.insert(field, toml_edit::value(value));
    }
    table
}

/// Keep the tables of `list` that `stays` says so of and add `new` after
/// them. The words above the first table stay above the first one; they
/// are returned when no table is left to put them above.
fn merge_tables(list: &mut ArrayOfTables, new: &[&KeymapEntry], stays: impl Fn(&Table) -> bool) -> Option<String> {
    let prefix = |t: &Table| t.decor().prefix().and_then(|p| p.as_str()).unwrap_or("").to_string();
    let words = list.get(0).filter(|first| !stays(first)).map(prefix).filter(|p| !p.trim().is_empty());
    list.retain(|t| stays(t));
    list.extend(new.iter().map(|e| table(e)));
    let words = words?;
    match list.get_mut(0) {
        Some(first) => {
            let own = prefix(first);
            first.decor_mut().set_prefix(format!("{words}{}", own.trim_start()));
            None
        }
        None => Some(words),
    }
}

/// Write the user's shortcuts to `path`, laid over what the file holds
/// when it is written as [`render_keymap`] does, beside the file and moved
/// into place. A file that is there and cannot be read or understood is not
/// written over.
pub fn save_keymap(path: &Path, entries: &[KeymapEntry], kept: impl Fn(&KeymapEntry) -> bool) -> Result<(), SaveError> {
    let text = render_keymap(existing(path)?.as_deref(), entries, kept)?;
    write_atomically(path, text.as_bytes()).map_err(SaveError::Io)
}
