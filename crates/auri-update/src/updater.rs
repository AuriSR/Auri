//! The steps of an update, as the windows and `auri update` take them.

use crate::store::{private_folder, Pending};
use crate::{Error, Failure, Installation, Release, Server, State, Store, Version};
use auri_protocol::UpdateStatus;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Updater {
    installation: Installation,
    store: Store,
    /// The version of this program.
    running: &'static str,
}

/// Now, in seconds since 1970.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

impl Updater {
    /// `None`: this Auri is not updated from here (see [`Installation::running`]).
    pub fn open(running: &'static str) -> Option<Updater> {
        Some(Updater { installation: Installation::running()?, store: Store::open()?, running })
    }

    /// The version of the update that waits to be installed.
    pub fn pending(&self) -> Option<Version> {
        self.store.pending(&self.store.load(), &self.installation, self.running).map(|(version, _)| version)
    }

    pub fn last_check(&self) -> u64 {
        self.store.load().last_check
    }

    /// Remove the downloads that are of no use any more, unless one is on its way.
    pub fn tidy(&self) {
        if let Ok(Some(_lock)) = self.store.locked() {
            self.store.tidy(&self.installation, self.running);
        }
    }

    /// See [`Installation::is_of_another_user`].
    pub fn is_of_another_user(&self) -> bool {
        self.installation.is_of_another_user()
    }

    /// What the last check found.
    pub fn status(&self) -> UpdateStatus {
        let state = self.store.load();
        let found = state.found.as_deref().and_then(Version::parse).filter(|v| v.is_newer_than(self.running));
        UpdateStatus {
            version: found.map(|v| v.to_string()),
            changes: if found.is_some() { state.changes } else { String::new() },
            by_hand: found.is_some() && state.by_hand,
            pending: self.pending().map(|v| v.to_string()),
            tell: false,
        }
    }

    /// Ask for the newest release. An automatic check does not tell of a version the user knows of ([`Self::dismiss`]).
    pub fn check(&self, server: &Server, automatic: bool) -> Result<UpdateStatus, Error> {
        let release = server.newest()?;
        let found = release.version.is_newer_than(self.running).then(|| release.version.to_string());
        let by_hand = found.is_some() && release.files_for(&self.installation).is_none();
        let changes = self.changes(server, &release);
        // Read only now: while the server was asked, a download may have ended or the user may have answered.
        let before = self.store.load();
        let tell = found.is_some() && !(automatic && before.dont_remind == found);
        self.store.save(&State { last_check: now(), found, changes, by_hand, ..before })?;
        Ok(UpdateStatus { tell, ..self.status() })
    }

    /// What is new in `release`: asked for once.
    fn changes(&self, server: &Server, release: &Release) -> String {
        if !release.version.is_newer_than(self.running) {
            return String::new();
        }
        let before = self.store.load();
        if before.found == Some(release.version.to_string()) && !before.changes.is_empty() {
            return before.changes;
        }
        server.changes(release, self.running)
    }

    /// The user knows of the version found, and does not want to be told again.
    pub fn dismiss(&self) -> Result<(), Error> {
        let state = self.store.load();
        Ok(self.store.save(&State { dont_remind: state.found.clone(), ..state })?)
    }

    /// The user is to be told again of the version found, also one that was dismissed before.
    pub fn remind(&self) -> Result<(), Error> {
        Ok(self.store.save(&State { dont_remind: None, ..self.store.load() })?)
    }

    /// Download the newest release for this Auri, and keep it as the update that waits. `progress` is told each new
    /// percentage. One that was downloaded before is kept until this is there.
    pub fn download(&self, server: &Server, progress: &mut dyn FnMut(u8)) -> Result<Version, Error> {
        let _lock = self.store.locked()?.ok_or(Error::Busy)?;
        let release = server.newest()?;
        let version = release.version;
        if !version.is_newer_than(self.running) {
            return Err(Error::NothingNewer);
        }
        let files = release.files_for(&self.installation).ok_or(Error::NoFile(version))?;
        // Before the files: once they are here nothing more is waited for.
        let changes = self.changes(server, &release);
        let coming = self.store.coming(version);
        let _ = std::fs::remove_dir_all(&coming);
        private_folder(&coming)?;
        let all: Option<u64> = files.iter().map(|f| server.length(version, f)).sum();
        // Told once also where nobody knows how much there is to come: then it has begun.
        let (mut came, mut told) = (0u64, None);
        for file in &files {
            server.download(version, file, &coming.join(&file.name), &mut |bytes| {
                came += bytes;
                let percent = all.filter(|all| *all > 0).map(|all| (came.min(all) * 100 / all) as u8);
                if told != Some(percent) {
                    told = Some(percent);
                    progress(percent.unwrap_or(0));
                }
            })?;
        }
        let folder = self.store.folder(version);
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::rename(&coming, &folder)?;
        let state = self.store.load();
        let pending = Pending { version: version.to_string(), kind: self.installation.kind, files };
        self.store.save(&State { found: Some(version.to_string()), changes, pending: Some(pending), ..state })?;
        // The one downloaded before it is of no use any more.
        self.store.tidy(&self.installation, self.running);
        Ok(version)
    }

    /// Install the update that waits. `attended`: from a terminal, where questions can be answered. With the version
    /// comes why the key helper stayed the one it was, when it did and still fits.
    pub fn install(&self, attended: bool) -> Result<(Version, Option<Failure>), Failure> {
        let lock = self.store.locked().map_err(|e| Failure::Failed(e.to_string()))?;
        let _lock = lock.ok_or_else(|| Failure::Failed(Error::Busy.to_string()))?;
        let state = self.store.load();
        let waiting = self.store.pending(&state, &self.installation, self.running);
        let (version, files) = waiting.ok_or_else(|| Failure::Failed("no update was downloaded".into()))?;
        let helper = crate::install(&self.installation, version, &files, attended)?;
        let _ = self.store.save(&State { pending: None, found: None, changes: String::new(), ..state });
        let _ = std::fs::remove_dir_all(self.store.folder(version));
        Ok((version, helper))
    }
}

#[cfg(test)]
#[path = "updater_tests.rs"]
mod tests;
