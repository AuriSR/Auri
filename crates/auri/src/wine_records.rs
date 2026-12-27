//! What Auri keeps of the user's Wine prefixes between its runs, and the
//! bridge's file copied into those that cannot see Auri's runtime directory
//! (`wine_setup.rs`): lists of prefixes in the user's state directory, a
//! path a line.

use std::collections::BTreeMap;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::wine_prefix_files as files;

pub(crate) const MIRROR_DIR: &str = "drive_c/ProgramData/Auri";
const MIRROR_NAME: &str = "wine.json";

/// The prefixes the bridge's file is copied into: those `auri wine setup` or `auri wine run` was run for.
pub(crate) const MIRRORED: Prefixes = Prefixes("wine-prefixes");
/// Those set up: Wine starts Auri's host with them.
pub(crate) const SET_UP: Prefixes = Prefixes("wine-set-up");
/// Those that are not to have Auri's client library for programs written for NVDA.
pub(crate) const NO_CLIENT: Prefixes = Prefixes("wine-no-client");

/// The Wine the user named for a prefix (`--loader`, or shown in the window), which no launcher's file says: a map of
/// paths, by the prefix's.
const LOADERS: &str = "wine-loaders.json";

/// A file of Auri's in the user's state directory.
fn in_state(name: &str) -> Option<PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let state = set("XDG_STATE_HOME").or_else(|| set("HOME").map(|h| h.join(".local/state")))?;
    Some(state.join("auri").join(name))
}

/// The Wine named for the prefix when it was set up.
pub(crate) fn loader_of(prefix: &Path) -> Option<PathBuf> {
    loader_in(&in_state(LOADERS)?, prefix)
}

/// Keep the Wine named for the prefix, or forget it.
pub(crate) fn keep_loader(prefix: &Path, loader: Option<&Path>) -> std::io::Result<()> {
    in_state(LOADERS).map_or(Ok(()), |f| loader_kept(&f, prefix, loader))
}

fn loaders(file: &Path) -> BTreeMap<PathBuf, PathBuf> {
    std::fs::read(file).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
}

fn loader_in(file: &Path, prefix: &Path) -> Option<PathBuf> {
    loaders(file).into_iter().find(|(p, _)| same_place(p, prefix)).map(|(_, loader)| loader)
}

fn loader_kept(file: &Path, prefix: &Path, loader: Option<&Path>) -> std::io::Result<()> {
    let before = loaders(file);
    let mut now = before.clone();
    now.retain(|p, _| !same_place(p, prefix));
    now.extend(loader.map(|l| (prefix.to_path_buf(), l.to_path_buf())));
    if now == before {
        return Ok(());
    }
    put(file, &serde_json::to_string_pretty(&now)?)
}

/// `text` written whole and put in the place of `file`.
fn put(file: &Path, text: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(file.parent().unwrap_or(Path::new("/")))?;
    let new = file.with_extension(format!("new-{}", std::process::id()));
    std::fs::write(&new, text)?;
    std::fs::rename(&new, file)
}

/// A list of prefixes, by its file's name.
pub(crate) struct Prefixes(&'static str);

impl Prefixes {
    pub(crate) fn all(&self) -> Vec<PathBuf> {
        in_state(self.0).map(|f| listed(&f)).unwrap_or_default()
    }

    pub(crate) fn has(&self, prefix: &Path) -> bool {
        self.all().iter().any(|p| same_place(p, prefix))
    }

    /// Put the prefix in the list, or take it out of it.
    pub(crate) fn keep(&self, prefix: &Path, keep: bool) -> std::io::Result<()> {
        in_state(self.0).map_or(Ok(()), |f| kept(&f, prefix, keep))
    }
}

fn listed(file: &Path) -> Vec<PathBuf> {
    std::fs::read_to_string(file).map(|t| t.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect()).unwrap_or_default()
}

/// The list in `file` with `prefix` in it or not, written whole and put in its place. A path that would be two lines
/// is none a list can hold.
fn kept(file: &Path, prefix: &Path, keep: bool) -> std::io::Result<()> {
    let before = listed(file);
    let mut prefixes: Vec<PathBuf> = before.iter().filter(|p| !same_place(p, prefix)).cloned().collect();
    if keep {
        if prefix.to_str().is_none_or(|p| p.contains('\n')) {
            return Err(std::io::Error::other("its path cannot be written in a line"));
        }
        prefixes.push(prefix.to_path_buf());
    }
    if prefixes == before {
        return Ok(());
    }
    put(file, &prefixes.iter().map(|p| format!("{}\n", p.display())).collect::<String>())
}

/// Whether two paths name one directory.
pub(crate) fn same_place(a: &Path, b: &Path) -> bool {
    a == b || std::fs::canonicalize(a).ok().is_some_and(|a| std::fs::canonicalize(b).ok() == Some(a))
}

/// The prefixes of containers Auri served while it ran (`wine_container.rs`), the bridge's file copied into them:
/// each as it was opened then, so that taking the copy away later reaches no other directory.
static CONTAINERS: std::sync::Mutex<Vec<(PathBuf, Arc<OwnedFd>)>> = std::sync::Mutex::new(Vec::new());

/// Copy the bridge's file into every prefix recorded, and every container's served, readable by the user alone;
/// `None` takes the copies away.
pub fn mirror(info: Option<&Path>) {
    let containers = CONTAINERS.lock().map(|c| c.clone()).unwrap_or_default();
    for prefix in MIRRORED.all() {
        mirror_into(&prefix, info);
    }
    for (_, base) in containers {
        mirror_at(base.as_fd(), info);
    }
}

/// The bridge's file copied into a container's prefix, opened as `base`, until Auri stops: its path there.
pub(crate) fn mirror_for_container(prefix: &Path, base: OwnedFd, info: &Path) -> Option<PathBuf> {
    let written = mirror_at(base.as_fd(), Some(info));
    if let Ok(mut containers) = CONTAINERS.lock() {
        if !containers.iter().any(|(p, _)| p == prefix) {
            containers.push((prefix.to_path_buf(), Arc::new(base)));
        }
    }
    written.then(|| prefix.join(MIRROR_DIR).join(MIRROR_NAME))
}

pub(crate) fn mirror_into(prefix: &Path, info: Option<&Path>) {
    if let Ok(base) = files::open(prefix) {
        mirror_at(base.as_fd(), info);
    }
}

/// Copy the bridge's file into the prefix opened as `base`, or take it away (`None`): whether it was copied.
pub(crate) fn mirror_at(base: BorrowedFd<'_>, info: Option<&Path>) -> bool {
    let Some(info) = info else {
        if let Ok(dir) = files::directory(base, MIRROR_DIR, false) {
            let _ = files::remove(dir.as_fd(), MIRROR_NAME);
        }
        return false;
    };
    let Ok(text) = std::fs::read(info) else { return false };
    // Only into a prefix made: its drive is there.
    if files::directory(base, "drive_c", false).is_err() {
        return false;
    }
    files::directory(base, MIRROR_DIR, true).and_then(|dir| files::write(dir.as_fd(), MIRROR_NAME, &text, 0o600)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wine_named_for_a_prefix_is_kept_until_auri_is_taken_out_of_it() {
        let root = std::env::temp_dir().join(format!("auri-wine-loaders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (one, file) = (root.join("one"), root.join("state/loaders.json"));
        std::fs::create_dir_all(&one).unwrap();
        assert_eq!(loader_in(&file, &one), None);
        loader_kept(&file, &one, Some(Path::new("/old/wine"))).unwrap();
        loader_kept(&file, &root.join("one/../one"), Some(Path::new("/ge/bin/wine"))).unwrap();
        loader_kept(&file, Path::new("/two"), Some(Path::new("/two/wine"))).unwrap();
        assert_eq!(loader_in(&file, &one), Some("/ge/bin/wine".into()));
        loader_kept(&file, &one, None).unwrap();
        assert_eq!((loader_in(&file, &one), loader_in(&file, Path::new("/two"))), (None, Some("/two/wine".into())));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_prefix_is_in_a_list_once_however_its_path_is_written() {
        let root = std::env::temp_dir().join(format!("auri-wine-records-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (one, file) = (root.join("one"), root.join("state/list"));
        std::fs::create_dir_all(&one).unwrap();
        kept(&file, &one, true).unwrap();
        kept(&file, Path::new("/gone"), true).unwrap();
        kept(&file, &root.join("one/../one"), true).unwrap();
        assert_eq!(listed(&file), [PathBuf::from("/gone"), root.join("one/../one")]);
        // Its directory gone, a prefix is still taken out by its path.
        kept(&file, Path::new("/gone"), false).unwrap();
        kept(&file, &one, false).unwrap();
        assert!(listed(&file).is_empty());
        assert!(kept(&file, Path::new("/a\n/b"), true).is_err());
        assert_eq!(std::fs::read_dir(root.join("state")).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }
}
