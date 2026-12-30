//! What is remembered of updates, and the update that waits to be installed.

use crate::{File, Installation, Kind, Version};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Where root keeps it: under sudo the home may be the user's, whose files are to stay the user's.
const OF_ROOT: &str = "/var/cache/auri";
const STATE: &str = "state.json";
const LOCK: &str = "lock";

/// NVDA's `updateCheckState`, without its identifier of the user.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// When the last check was answered, in seconds since 1970.
    pub last_check: u64,
    /// The newer version that check found.
    pub found: Option<String>,
    /// What that release says is new.
    pub changes: String,
    /// That release has no file for this Auri.
    pub by_hand: bool,
    /// The user does not want to be told of this version again by an automatic check.
    pub dont_remind: Option<String>,
    pub(crate) pending: Option<Pending>,
}

/// An update downloaded and checked, not installed yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Pending {
    pub version: String,
    /// What it was downloaded for: an Auri installed another way since cannot use it.
    pub kind: Kind,
    pub files: Vec<File>,
}

/// The right to change the downloads, until it is dropped.
pub(crate) struct Lock(std::fs::File);

impl Drop for Lock {
    fn drop(&mut self) {
        // Closing the file is not enough: a program that is just being started still has it, and the lock with it.
        let _ = rustix::fs::flock(&self.0, rustix::fs::FlockOperation::Unlock);
    }
}

/// The folder of all this. The files of an update are in a folder named after its version.
#[derive(Clone, Debug)]
pub struct Store(PathBuf);

impl Store {
    /// The user's; `None` when there is no home for it.
    pub fn open() -> Option<Store> {
        if rustix::process::geteuid().is_root() {
            return Some(Store(OF_ROOT.into()));
        }
        auri_config::state_dir().map(|dir| Store(dir.join("update")))
    }

    #[cfg(test)]
    pub(crate) fn at(dir: &Path) -> Store {
        Store(dir.into())
    }

    /// What is remembered; nothing, where the file is missing or damaged.
    pub fn load(&self) -> State {
        std::fs::read(self.0.join(STATE)).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
    }

    pub fn save(&self, state: &State) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.0)?;
        auri_config::write_atomically(&self.0.join(STATE), &serde_json::to_vec_pretty(state)?)
    }

    /// Held while downloads are written, used or removed; `None`: another program does so now.
    pub(crate) fn locked(&self) -> std::io::Result<Option<Lock>> {
        use rustix::fs::{flock, FlockOperation};
        std::fs::create_dir_all(&self.0)?;
        let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(self.0.join(LOCK))?;
        match flock(&file, FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => Ok(Some(Lock(file))),
            Err(rustix::io::Errno::WOULDBLOCK) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub(crate) fn folder(&self, version: Version) -> PathBuf {
        self.0.join(version.to_string())
    }

    /// Where the files of a version are while they come.
    pub(crate) fn coming(&self, version: Version) -> PathBuf {
        self.0.join(format!("{version}.part"))
    }

    /// The update that waits, when it is newer than `running` and all of it is there.
    pub(crate) fn pending(&self, state: &State, installation: &Installation, running: &str) -> Option<(Version, Vec<(PathBuf, File)>)> {
        let pending = state.pending.as_ref().filter(|p| p.kind == installation.kind)?;
        let version = Version::parse(&pending.version).filter(|v| v.is_newer_than(running))?;
        let files: Vec<_> = pending.files.iter().map(|f| (self.folder(version).join(&f.name), f.clone())).collect();
        let there = files.iter().all(|(path, file)| crate::release::is_plain(&file.name) && path.is_file());
        (there && !files.is_empty()).then_some((version, files))
    }

    /// Remove every download but the one that waits, as NVDA does at its start. The caller has the lock.
    pub fn tidy(&self, installation: &Installation, running: &str) {
        let state = self.load();
        let kept = self.pending(&state, installation, running).map(|(version, _)| self.folder(version));
        for entry in std::fs::read_dir(&self.0).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) && Some(entry.path()) != kept {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
        if kept.is_none() && state.pending.is_some() {
            let _ = self.save(&State { pending: None, ..state });
        }
    }
}

/// A folder only its owner may look into, made when it is not there.
pub(crate) fn private_folder(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_download_that_is_of_no_use_any_more_is_removed_and_one_that_waits_is_kept() {
        let dir = std::env::temp_dir().join(format!("auri-update-store-{}", std::process::id()));
        let store = Store::at(&dir);
        let installation = Installation { kind: Kind::Installer, prefix: "/x".into(), key_helper: false, foreign_helper: None };
        assert_eq!(store.load(), State::default(), "nothing there yet");
        let held = store.locked().unwrap();
        assert!(held.is_some() && store.locked().unwrap().is_none(), "one at a time");
        // A program that is just being started has every open file of this one until it runs.
        let of_a_child = held.as_ref().unwrap().0.try_clone().unwrap();
        drop(held);
        assert!(store.locked().unwrap().is_some(), "let go, whoever still has the file");
        drop(of_a_child);
        let file = File { name: "install.sh".into(), sha256: "0".repeat(64) };
        for version in ["1.1.0", "1.2.0"] {
            private_folder(&dir.join(version)).unwrap();
            std::fs::write(dir.join(version).join("install.sh"), "x").unwrap();
        }
        let pending = Pending { version: "1.2.0".into(), kind: Kind::Installer, files: vec![file] };
        let state = State { last_check: 7, pending: Some(pending), ..State::default() };
        store.save(&state).unwrap();
        store.tidy(&installation, "1.0.0");
        assert_eq!(store.load(), state);
        assert!(dir.join("1.2.0/install.sh").is_file() && !dir.join("1.1.0").exists());
        assert!(store.pending(&state, &installation, "1.2.0").is_none(), "it is the one that runs");
        let packaged = Installation { kind: Kind::Deb, ..installation.clone() };
        assert!(store.pending(&state, &packaged, "1.0.0").is_none(), "Auri was installed another way since");
        // Installed meanwhile: the download goes, and with it what was remembered of it; the rest stays.
        store.tidy(&installation, "1.2.0");
        assert_eq!(store.load(), State { last_check: 7, ..State::default() });
        assert!(!dir.join("1.2.0").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
