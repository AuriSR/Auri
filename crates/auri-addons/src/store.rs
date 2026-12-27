//! The add-ons installed: a directory each in `addons/` beside the
//! configuration file (as NVDA keeps them in its configuration directory),
//! and `addons-state.toml`, which holds what the user decided about them:
//! which are disabled, and the values of their settings.
//!
//! Installing unpacks beside the others and moves the result into place, so
//! that an add-on is either there whole or not at all.
//!
//! Auri and `auri addon` may change the add-ons at the same time: whoever
//! changes them holds a lock on their directory meanwhile, so that one
//! reads what the other wrote and nothing of a half-done install is taken
//! away under it.

use crate::bundle::{self, BundleError};
use crate::manifest::{Compatibility, Manifest};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const ADDONS_DIR: &str = "addons";
const STATE_FILE: &str = "addons-state.toml";
const DATA_DIR: &str = "addons-data";
/// The settings one add-on may keep, and how long a text of them may be.
const MAX_SETTINGS: usize = 200;
const MAX_SETTING_TEXT: usize = 4000;

/// What the user decided about the add-ons.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
struct State {
    /// The add-ons that are installed and not run.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    disabled: Vec<String>,
    /// The settings of each add-on the user changed.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    settings: BTreeMap<String, BTreeMap<String, Value>>,
}

/// One add-on that is installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub manifest: Manifest,
    pub dir: PathBuf,
    /// The user has not disabled it.
    pub enabled: bool,
    pub compatibility: Compatibility,
    /// Which directory on the disk this is (its device and number there):
    /// another once the add-on was installed anew, were it the same version.
    pub place: Option<(u64, u64)>,
}

impl Installed {
    /// Its program for this computer.
    pub fn program(&self) -> PathBuf {
        bundle::program_in(&self.dir)
    }

    /// Whether Auri runs it: enabled, and able to run here.
    pub fn runs(&self) -> bool {
        self.enabled && self.compatibility.is_compatible()
    }

    /// Its documentation in `language`, else in English, else in whatever
    /// language it has one (NVDA's `getDocFilePath`).
    pub fn doc(&self, language: &str) -> Option<PathBuf> {
        let name = self.manifest.doc.as_deref()?;
        let docs = self.dir.join("doc");
        let of = |language: &str| Some(docs.join(language).join(name)).filter(|p| p.is_file());
        of(language).or_else(|| of("en")).or_else(|| {
            let mut others: Vec<PathBuf> = fs::read_dir(&docs).ok()?.flatten().map(|e| e.path().join(name)).filter(|p| p.is_file()).collect();
            others.sort();
            others.into_iter().next()
        })
    }
}

/// Why the add-ons could not be changed.
#[derive(Debug)]
pub enum StoreError {
    Bundle(BundleError),
    Io(io::Error),
    /// No add-on of that identifier is installed.
    NotInstalled(String),
    /// The add-on cannot run in this Auri: installing it would bring nothing.
    Incompatible(Compatibility),
    /// The file holds another add-on, or another version, than the one that was asked about.
    Another,
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::Bundle(e) => write!(f, "{e}"),
            StoreError::Io(e) => write!(f, "{e}"),
            StoreError::NotInstalled(id) => write!(f, "no add-on {id:?} is installed"),
            StoreError::Incompatible(why) => write!(f, "the add-on cannot run in this Auri: {why:?}"),
            StoreError::Another => f.write_str("the file holds another add-on, or another version, than the one that was asked about"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<BundleError> for StoreError {
    fn from(e: BundleError) -> Self {
        StoreError::Bundle(e)
    }
}

impl From<io::Error> for StoreError {
    fn from(e: io::Error) -> Self {
        StoreError::Io(e)
    }
}

/// The add-ons kept beside one configuration file.
#[derive(Clone, Debug)]
pub struct Store {
    root: PathBuf,
}

/// Write `text` to `path` whole: beside it first, under a name nothing
/// else has, then moved into place.
fn write_whole(path: &Path, text: &str) -> io::Result<()> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let beside = path.with_extension(format!("toml.new-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let written = (|| {
        let mut file = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&beside)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&beside, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&beside);
    }
    written
}

/// Why the file of the add-ons' state gave nothing.
enum Unread {
    /// It is there and could not be read.
    Io(io::Error),
    /// What it holds is not what Auri writes.
    Parse(String),
}

/// A value a setting can be kept as: on or off, a number, or a text.
fn keepable(value: &Value) -> bool {
    match value {
        Value::Bool(_) => true,
        Value::Number(n) => n.is_i64() || n.is_f64(),
        Value::String(s) => s.len() <= MAX_SETTING_TEXT,
        _ => false,
    }
}

impl Store {
    /// The add-ons kept in `root`, the directory the configuration file is in.
    pub fn new(root: impl Into<PathBuf>) -> Store {
        Store { root: root.into() }
    }

    /// Where the add-ons are installed.
    pub fn dir(&self) -> PathBuf {
        self.root.join(ADDONS_DIR)
    }

    /// Where the add-on `id` keeps files of its own: beside the add-ons,
    /// so that an update, which replaces the add-on's folder, leaves it.
    pub fn data_dir(&self, id: &str) -> PathBuf {
        self.root.join(DATA_DIR).join(id)
    }

    fn state_path(&self) -> PathBuf {
        self.root.join(STATE_FILE)
    }

    /// What the file of the state holds; nothing, while there is none.
    fn read_state(&self) -> Result<State, Unread> {
        let text = match fs::read_to_string(self.state_path()) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(State::default()),
            Err(e) => return Err(Unread::Io(e)),
        };
        toml::from_str(&text).map_err(|e| Unread::Parse(e.message().to_string()))
    }

    /// The state to work by. A file that cannot be read costs the
    /// decisions, not the add-ons: every one is enabled, with its default settings.
    fn state(&self) -> State {
        self.read_state().unwrap_or_else(|unread| {
            let error = match unread {
                Unread::Io(e) => e.to_string(),
                Unread::Parse(e) => e,
            };
            tracing::warn!(%error, "the file of the add-ons' state cannot be read: every add-on is enabled, with its default settings");
            State::default()
        })
    }

    /// The lock of whoever changes the add-ons, held until it is dropped.
    /// Another process, or another thread of this one, waits for it.
    fn lock(&self) -> io::Result<fs::File> {
        // Made by the user's own if it is not there; not changed when others can write to it.
        if !self.own() {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "the add-ons are kept where others than the user can write"));
        }
        let dir = fs::File::open(self.dir())?;
        dir.lock()?;
        Ok(dir)
    }

    /// Change the state and write it. The caller holds the lock. A file
    /// that could not be read is not written over; one that holds something
    /// else than Auri writes is set aside first, for whoever wrote it.
    fn change(&self, change: impl FnOnce(&mut State)) -> io::Result<()> {
        let mut state = match self.read_state() {
            Ok(state) => state,
            Err(Unread::Io(e)) => return Err(e),
            Err(Unread::Parse(error)) => {
                let aside = self.state_path().with_extension("toml.broken");
                tracing::warn!(%error, aside = %aside.display(), "the file of the add-ons' state cannot be read: it is set aside");
                fs::rename(self.state_path(), aside)?;
                State::default()
            }
        };
        change(&mut state);
        let text = toml::to_string(&state).map_err(|e| io::Error::other(e.to_string()))?;
        write_whole(&self.state_path(), &text)
    }

    fn describe(&self, dir: PathBuf, state: &State, auri: &str) -> Result<Installed, String> {
        let manifest = bundle::manifest_in(&dir).map_err(|e| e.to_string())?;
        // An add-on is found by its directory: one that names itself otherwise is not what was installed.
        if dir.file_name().and_then(|n| n.to_str()) != Some(manifest.id.as_str()) {
            return Err(format!("its manifest names it {:?}", manifest.id));
        }
        let compatibility = manifest.compatibility(auri, bundle::program_in(&dir).is_file());
        let place = fs::metadata(&dir).ok().map(|m| (m.dev(), m.ino()));
        Ok(Installed { enabled: !state.disabled.contains(&manifest.id), manifest, dir, compatibility, place })
    }

    /// Every add-on installed, by name, for the Auri of version `auri`; and
    /// what is in the directory that is no add-on, in words for the log.
    pub fn installed(&self, auri: &str) -> (Vec<Installed>, Vec<String>) {
        let (mut found, mut problems) = (Vec::new(), Vec::new());
        // None of what others could have put there is run.
        if !self.own() {
            tracing::warn!(dir = %self.dir().display(), "the add-ons are kept where others than the user can write: none is run");
            return (found, problems);
        }
        let state = self.state();
        let Ok(entries) = fs::read_dir(self.dir()) else { return (found, problems) };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            // Auri's own names while it installs and removes begin with a dot.
            if name.starts_with('.') || !entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            match self.describe(entry.path(), &state, auri) {
                Ok(installed) => found.push(installed),
                Err(why) => problems.push(format!("{name}: {why}")),
            }
        }
        found.sort_by(|a, b| a.manifest.name.to_lowercase().cmp(&b.manifest.name.to_lowercase()).then(a.manifest.id.cmp(&b.manifest.id)));
        (found, problems)
    }

    /// The identifiers add-ons are installed under, whatever state they are
    /// in; `None` when the directory cannot be read (none when there is no directory).
    pub fn ids(&self) -> Option<std::collections::BTreeSet<String>> {
        let entries = match fs::read_dir(self.dir()) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Some(Default::default()),
            Err(_) => return None,
        };
        let mut ids = std::collections::BTreeSet::new();
        for entry in entries {
            let entry = entry.ok()?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with('.') && entry.file_type().is_ok_and(|t| t.is_dir()) {
                ids.insert(name);
            }
        }
        Some(ids)
    }

    /// The add-on `id`, when it is installed.
    pub fn find(&self, id: &str, auri: &str) -> Option<Installed> {
        if !auri_addon::proto::is_identifier(id) {
            return None;
        }
        self.describe(self.dir().join(id), &self.state(), auri).ok()
    }

    /// A name in the add-ons' directory nothing else has.
    fn beside(&self, what: &str) -> PathBuf {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        self.dir().join(format!(".{what}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)))
    }

    /// What a bundle, or the directory of an add-on laid out, would install:
    /// its manifest, and whether it can run here.
    pub fn inspect(source: &Path, auri: &str) -> Result<(Manifest, Compatibility), BundleError> {
        let (manifest, has_program) = if source.is_dir() {
            (bundle::manifest_in(source)?, bundle::program_in(source).is_file())
        } else {
            bundle::inspect(source)?
        };
        let compatibility = manifest.compatibility(auri, has_program);
        Ok((manifest, compatibility))
    }

    /// Install the add-on of the bundle `source` (or of a directory laid out
    /// as one), in place of the version installed, if any. One that cannot
    /// run in this Auri is not installed. What the user decided about the
    /// add-on before stays.
    pub fn install(&self, source: &Path, auri: &str) -> Result<Installed, StoreError> {
        let (_, compatibility) = Store::inspect(source, auri)?;
        if !compatibility.is_compatible() {
            return Err(StoreError::Incompatible(compatibility));
        }
        let _lock = self.lock()?;
        let incoming = self.beside("incoming");
        let manifest = if source.is_dir() { copy_laid_out(source, &incoming)? } else { bundle::unpack(source, &incoming)? };
        let place = self.dir().join(&manifest.id);
        let old = self.beside("old");
        let had = match fs::rename(&place, &old) {
            Ok(()) => true,
            Err(e) if e.kind() == io::ErrorKind::NotFound => false,
            Err(e) => {
                let _ = fs::remove_dir_all(&incoming);
                return Err(e.into());
            }
        };
        if let Err(e) = fs::rename(&incoming, &place) {
            // The version that was installed is put back.
            if had {
                let _ = fs::rename(&old, &place);
            }
            let _ = fs::remove_dir_all(&incoming);
            return Err(e.into());
        }
        if had {
            let _ = fs::remove_dir_all(&old);
        }
        let installed = self.describe(place, &self.state(), auri).map_err(|why| StoreError::Io(io::Error::other(why)))?;
        crate::tasks::run(&installed.manifest, &installed.dir, &self.data_dir(&installed.manifest.id), "install");
        Ok(installed)
    }

    /// Remove the add-on `id`, and what the user decided about it.
    pub fn remove(&self, id: &str) -> Result<(), StoreError> {
        let place = self.dir().join(id);
        if !auri_addon::proto::is_identifier(id) || !place.is_dir() {
            return Err(StoreError::NotInstalled(id.to_string()));
        }
        let _lock = self.lock()?;
        // What the add-on does before it goes, while its files are still there.
        if let Ok(manifest) = bundle::manifest_in(&place) {
            crate::tasks::run(&manifest, &place, &self.data_dir(id), "uninstall");
        }
        let gone = self.beside("removed");
        match fs::rename(&place, &gone) {
            Ok(()) => {}
            // Another took it away while this one waited.
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(StoreError::NotInstalled(id.to_string())),
            Err(e) => return Err(e.into()),
        }
        let _ = fs::remove_dir_all(&gone);
        let _ = fs::remove_dir_all(self.data_dir(id));
        Ok(self.change(|state| {
            state.disabled.retain(|d| d != id);
            state.settings.remove(id);
        })?)
    }

    /// Disable the add-on `id`, or enable it again.
    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<(), StoreError> {
        if !auri_addon::proto::is_identifier(id) || !self.dir().join(id).is_dir() {
            return Err(StoreError::NotInstalled(id.to_string()));
        }
        let _lock = self.lock()?;
        Ok(self.change(|state| {
            state.disabled.retain(|d| d != id);
            if !enabled {
                state.disabled.push(id.to_string());
                state.disabled.sort();
            }
        })?)
    }

    /// The settings of the add-on `id` the user changed.
    pub fn settings(&self, id: &str) -> BTreeMap<String, Value> {
        self.state().settings.remove(id).unwrap_or_default()
    }

    /// Keep `values` as the settings of the add-on `id` the user changed,
    /// in place of those kept before. What cannot be kept is left out.
    /// Nothing is kept for an add-on that is not installed.
    pub fn set_settings(&self, id: &str, values: BTreeMap<String, Value>) -> Result<(), StoreError> {
        if !auri_addon::proto::is_identifier(id) {
            return Err(StoreError::NotInstalled(id.to_string()));
        }
        let _lock = self.lock()?;
        if !self.dir().join(id).is_dir() {
            return Err(StoreError::NotInstalled(id.to_string()));
        }
        let kept: BTreeMap<String, Value> = values.into_iter().filter(|(_, v)| keepable(v)).take(MAX_SETTINGS).collect();
        Ok(self.change(|state| {
            if kept.is_empty() {
                state.settings.remove(id);
            } else {
                state.settings.insert(id.to_string(), kept);
            }
        })?)
    }

    /// Take away what an install or a removal that was cut short left
    /// behind. The version an update had moved aside, when the new one
    /// never came into its place, is put back. While another changes the
    /// add-ons nothing is taken away: what is there may be its work.
    pub fn clean(&self) {
        let Ok(dir) = fs::File::open(self.dir()) else { return };
        if dir.try_lock().is_err() {
            return;
        }
        let Ok(entries) = fs::read_dir(self.dir()) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(".old-") {
                if let Ok(manifest) = bundle::manifest_in(&entry.path()) {
                    let place = self.dir().join(&manifest.id);
                    if !place.exists() && fs::rename(entry.path(), &place).is_ok() {
                        tracing::warn!(addon = %manifest.id, "an update of an add-on was cut short: the version installed before is back");
                        continue;
                    }
                }
            }
            if [".incoming-", ".old-", ".removed-"].iter().any(|start| name.starts_with(start)) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}

/// Copy the add-on laid out in `source` into the new directory `into`, as
/// a bundle of it would be unpacked: no links, nothing hidden, only the
/// programs in `bin/` executable.
fn copy_laid_out(source: &Path, into: &Path) -> Result<Manifest, BundleError> {
    let manifest = bundle::manifest_in(source)?;
    fs::create_dir(into)?;
    let copied = copy_tree(source, into, true);
    if let Err(e) = copied {
        let _ = fs::remove_dir_all(into);
        return Err(e);
    }
    Ok(manifest)
}

fn copy_tree(from: &Path, to: &Path, top: bool) -> Result<(), BundleError> {
    let mut left = bundle::MAX_FILES;
    let mut pending = vec![(from.to_path_buf(), to.to_path_buf(), top, false)];
    while let Some((from, to, top, programs)) = pending.pop() {
        for entry in fs::read_dir(&from)? {
            let entry = entry?;
            let name = entry.file_name();
            if top && name.to_string_lossy().starts_with('.') {
                continue;
            }
            let kind = entry.file_type()?;
            let target = to.join(&name);
            if kind.is_dir() {
                fs::create_dir(&target)?;
                pending.push((entry.path(), target, false, programs || (top && name == "bin")));
            } else if kind.is_file() {
                left = left.checked_sub(1).ok_or(BundleError::TooLarge)?;
                fs::copy(entry.path(), &target)?;
                fs::set_permissions(&target, fs::Permissions::from_mode(if programs { 0o755 } else { 0o644 }))?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
