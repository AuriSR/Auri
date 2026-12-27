//! Writing the configuration file.
//!
//! The file holds only what differs from the defaults. A save changes only
//! the settings that were changed, in the file as it is when it is written:
//! what a person wrote into it stays, among it comments, the order of the
//! settings, settings this program does not know, and every other setting
//! as it is written there, also one written while Auri runs. The new
//! content is written beside the file and moved into its place, so that the
//! file is never half written. A file that cannot be read or understood is
//! never written over.

use crate::load::{read_text, NotRead};
use crate::profiles::Overlay;
use crate::schema::{is_base_only, specs, Value, SCHEMA_VERSION};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use toml_edit::{Array, Decor, DocumentMut, Item, Table};

/// Links followed from the path of a file to the file itself, as the
/// system follows them when it opens one.
const MAX_LINKS: usize = 40;

/// Why the settings were not written.
#[derive(Debug)]
pub enum SaveError {
    /// The file that is there is not a configuration file: it is left as it is.
    NotUnderstood(String),
    /// The file that is there is not one Auri reads (too large, not a
    /// file): it is left as it is.
    NotRead(String),
    Io(std::io::Error),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::NotUnderstood(why) => write!(f, "the file that is there could not be understood ({why}) and was left as it is"),
            SaveError::NotRead(why) => write!(f, "the file that is there was not read ({why}) and was left as it is"),
            SaveError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for SaveError {}

/// The text of the file at `path` as it is before it is written, taken as
/// it is when it is read: a file that would not be read is not written.
pub(crate) fn existing(path: &Path) -> Result<Option<String>, SaveError> {
    read_text(path).map_err(|why| match why {
        NotRead::Io(e) => SaveError::Io(e),
        NotRead::NotAFile => SaveError::NotRead("it is not a file".into()),
        NotRead::TooLarge => SaveError::NotRead("it is too large".into()),
        NotRead::NotText => SaveError::NotUnderstood("it is not text".into()),
    })
}

/// The text of a configuration file in which the settings of `changes`
/// have the values given there; a setting given its default leaves the
/// file. `existing` is the text of the file as it is now: everything else
/// in it stays as it is. A key the schema does not have changes nothing.
pub fn render(existing: Option<&str>, changes: &[(&str, Value)]) -> Result<String, SaveError> {
    render_with(existing, changes, false)
}

/// The text of a configuration profile's file that holds `content`, laid
/// over `existing` as [`render`] lays changes over a configuration file.
/// Unlike there, a value equal to its default is written (a profile may
/// hold one to undo what a profile below it holds), a setting that is unset
/// is written as an empty text, and a setting that applies to the whole of
/// Auri ([`crate::is_base_only`]) is never written.
pub fn render_profile(existing: Option<&str>, content: &Overlay) -> Result<String, SaveError> {
    let changes: Vec<(&str, Value)> = content.iter().filter(|(key, _)| !is_base_only(key)).map(|(key, value)| (*key, value.clone())).collect();
    render_with(existing, &changes, true)
}

/// The text of a configuration profile's file in which only the settings
/// `keys` are written, with the values `content` gives them, laid over
/// `existing` as [`render_profile`] lays them: every other setting stays as
/// the file has it, also one written into it by hand since it was read. A
/// key `content` does not hold is not written.
pub fn render_profile_keys(existing: Option<&str>, content: &Overlay, keys: &[&str]) -> Result<String, SaveError> {
    let only: Overlay = content.iter().filter(|(key, _)| keys.contains(key)).map(|(key, value)| (*key, value.clone())).collect();
    render_profile(existing, &only)
}

/// Write `content` to the file of the profile `name` beside the
/// configuration file `config`, as [`render_profile`] lays it over what
/// the file holds when it is written: every setting the profile holds. A
/// file that is there and cannot be read or understood is not written over.
pub fn save_profile(config: &Path, name: &str, content: &Overlay) -> Result<(), SaveError> {
    write_profile(config, name, |existing| render_profile(existing, content))
}

/// Write only the settings `keys` of `content` to the file of the profile
/// `name`, as [`render_profile_keys`] lays them over what the file holds
/// when it is written: what a change wrote ([`crate::Edit::profile_keys`]).
/// A file that is there and cannot be read or understood is not written over.
pub fn save_profile_keys(config: &Path, name: &str, content: &Overlay, keys: &[&str]) -> Result<(), SaveError> {
    write_profile(config, name, |existing| render_profile_keys(existing, content, keys))
}

fn write_profile(config: &Path, name: &str, render: impl FnOnce(Option<&str>) -> Result<String, SaveError>) -> Result<(), SaveError> {
    let path = crate::profile_files::file_of(config, name)
        .map_err(|e| SaveError::Io(std::io::Error::new(std::io::ErrorKind::InvalidInput, e.to_string())))?;
    let text = render(existing(&path)?.as_deref())?;
    write_atomically(&path, text.as_bytes()).map_err(SaveError::Io)
}

/// `profile`: the file is a profile's, which keeps values equal to the
/// defaults and writes an unset value as an empty text.
fn render_with(existing: Option<&str>, changes: &[(&str, Value)], profile: bool) -> Result<String, SaveError> {
    let mut document: DocumentMut =
        existing.unwrap_or("").parse().map_err(|e: toml_edit::TomlError| SaveError::NotUnderstood(e.message().to_string()))?;
    if !document.contains_key("schema_version") {
        document.insert("schema_version", toml_edit::value(SCHEMA_VERSION));
    }
    for spec in specs() {
        // When a setting is given twice, the last value counts.
        let Some((_, value)) = changes.iter().rev().find(|(key, _)| *key == spec.key) else { continue };
        let (section, name) = (spec.section(), spec.name());
        if !profile && *value == spec.default_value() {
            let emptied = match document.get_mut(section).and_then(Item::as_table_like_mut) {
                Some(table) => table.remove(name).is_some() && table.is_empty(),
                None => false,
            };
            // A section that was emptied goes too, unless something is written above it.
            if emptied && !annotated(&document, section) {
                document.remove(section);
            }
            continue;
        }
        let Some(mut written) = written(value, profile) else { continue };
        if !document.contains_key(section) {
            document.insert(section, Item::Table(Table::new()));
        }
        // Something else under the name of a section (a plain value) is not
        // Auri's to replace, and a save that leaves the value out is no save.
        let Some(table) = document.get_mut(section).and_then(Item::as_table_like_mut) else {
            return Err(SaveError::NotUnderstood(format!("{section} is not a section")));
        };
        // What is written around the old value (a comment after it) stays.
        if let Some(old) = table.get(name).and_then(Item::as_value) {
            *written.decor_mut() = old.decor().clone();
        }
        match table.get_mut(name) {
            Some(item) => *item = Item::Value(written),
            None => {
                table.insert(name, Item::Value(written));
            }
        }
    }
    // A setting Auri has no more goes, and its section with it when that is empty now.
    for key in crate::schema::REMOVED {
        let Some((section, name)) = key.split_once('.') else { continue };
        let emptied = match document.get_mut(section).and_then(Item::as_table_like_mut) {
            Some(table) => table.remove(name).is_some() && table.is_empty(),
            None => false,
        };
        if emptied && !annotated(&document, section) {
            document.remove(section);
        }
    }
    Ok(document.to_string())
}

/// Whether something is written above the section `name`: words of the
/// person who wrote the file.
fn annotated(document: &DocumentMut, name: &str) -> bool {
    let words = |decor: &Decor| decor.prefix().and_then(|p| p.as_str()).is_some_and(|p| !p.trim().is_empty());
    let above_header = document.get(name).and_then(Item::as_table).is_some_and(|t| words(t.decor()));
    // A section written on one line (`speech = { rate = 50 }`) has its words before its name.
    let above_line = document.as_table().key(name).is_some_and(|k| words(k.leaf_decor()));
    above_header || above_line
}

/// A value as it is written; `None` for one that is not written. TOML has
/// no "nothing": a profile writes an unset value as an empty text, which
/// [`crate::parse_profile`] reads back as unset.
fn written(value: &Value, profile: bool) -> Option<toml_edit::Value> {
    Some(match value {
        Value::Bool(b) => (*b).into(),
        Value::Integer(i) => (*i).into(),
        Value::Text(t) => t.as_str().into(),
        Value::List(l) => toml_edit::Value::Array(l.iter().map(String::as_str).collect::<Array>()),
        Value::Unset if profile => "".into(),
        Value::Unset => return None,
    })
}

/// Write the settings of `changes` to the configuration file at `path`, as
/// [`render`] lays them over what the file holds when it is written.
pub fn save(path: &Path, changes: &[(&str, Value)]) -> Result<(), SaveError> {
    let text = render(existing(path)?.as_deref(), changes)?;
    write_atomically(path, text.as_bytes()).map_err(SaveError::Io)
}

/// The file `path` names: where its links lead, when it is a link. A link
/// to a file that is not there yet names that file.
fn followed(path: &Path) -> std::io::Result<PathBuf> {
    let mut at = path.to_path_buf();
    for _ in 0..MAX_LINKS {
        match std::fs::symlink_metadata(&at) {
            Ok(meta) if meta.file_type().is_symlink() => {
                let to = std::fs::read_link(&at)?;
                // A relative link is relative to the directory it is in.
                at = match at.parent() {
                    Some(dir) => dir.join(to),
                    None => to,
                };
            }
            Ok(_) => return Ok(at),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(at),
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "the path is a chain of too many links"))
}

/// Put `content` at `path` so that whoever reads the file sees either all
/// of the old content or all of the new: it is written to a file beside it,
/// handed to the disk, and moved into place. A path that is a link (as
/// programs that manage a person's files make them) stays one: the file it
/// leads to is written. The file keeps who may read and write it; a new
/// one is its owner's alone, as it may hold the key of a Remote Access
/// session.
pub fn write_atomically(path: &Path, content: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
    let path = followed(path)?;
    let name = path.file_name().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "the path names no file"))?;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let permissions = std::fs::metadata(&path).ok().map_or_else(|| std::fs::Permissions::from_mode(0o600), |m| m.permissions());
    let partial = path.with_file_name(format!(".{}.{}.partial", name.to_string_lossy(), std::process::id()));
    let result = (|| {
        let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&partial)?;
        // Before anything is written into it: the content is never readable by more people than before.
        file.set_permissions(permissions)?;
        file.write_all(content)?;
        file.sync_all()?;
        std::fs::rename(&partial, &path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    result
}
