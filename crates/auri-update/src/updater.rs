//! The steps of an update, as the windows and `auri update` take them.

use crate::store::{private_folder, Pending};
use crate::{Error, Failure, Installation, Server, State, Store, Version};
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

    /// Remove the downloads that are of no use any more.
    pub fn tidy(&self) {
        self.store.tidy(&self.installation, self.running);
    }

    /// What the last check found.
    pub fn status(&self) -> UpdateStatus {
        let state = self.store.load();
        let found = state.found.as_deref().and_then(Version::parse).filter(|v| v.is_newer_than(self.running));
        UpdateStatus { version: found.map(|v| v.to_string()), pending: self.pending().map(|v| v.to_string()), tell: false }
    }

    /// Ask for the newest release. Once an automatic check has told the user of a version, the next ones do not.
    pub fn check(&self, server: &Server, automatic: bool) -> Result<UpdateStatus, Error> {
        let release = server.newest()?;
        let found =
            (release.version.is_newer_than(self.running) && release.files_for(&self.installation).is_some()).then(|| release.version.to_string());
        let before = self.store.load();
        let tell = found.is_some() && !(automatic && before.dont_remind == found);
        let dont_remind = found.clone().or(before.dont_remind);
        self.store.save(&State { last_check: now(), found, dont_remind, pending: before.pending })?;
        Ok(UpdateStatus { tell, ..self.status() })
    }

    /// The user is to be told again of the version found: chosen in the window, or an update was postponed.
    pub fn remind(&self) -> Result<(), Error> {
        Ok(self.store.save(&State { dont_remind: None, ..self.store.load() })?)
    }

    /// Download the newest release for this Auri, and keep it as the update that waits. `progress` is told each new
    /// percentage.
    pub fn download(&self, server: &Server, progress: &mut dyn FnMut(u8)) -> Result<Version, Error> {
        let release = server.newest()?;
        let version = release.version;
        let files = release.files_for(&self.installation).filter(|_| version.is_newer_than(self.running)).ok_or(Error::NothingNewer)?;
        let folder = self.store.folder(version);
        let _ = std::fs::remove_dir_all(&folder);
        private_folder(&folder)?;
        let all: Option<u64> = files.iter().map(|f| server.length(version, f)).sum();
        // Told once also where nobody knows how much there is to come: then it has begun.
        let (mut came, mut told) = (0u64, None);
        for file in &files {
            server.download(version, file, &folder.join(&file.name), &mut |bytes| {
                came += bytes;
                let percent = all.filter(|all| *all > 0).map(|all| (came.min(all) * 100 / all) as u8);
                if told != Some(percent) {
                    told = Some(percent);
                    progress(percent.unwrap_or(0));
                }
            })?;
        }
        let state = self.store.load();
        let pending = Pending { version: version.to_string(), kind: self.installation.kind, files };
        self.store.save(&State { found: Some(version.to_string()), pending: Some(pending), ..state })?;
        // The one downloaded before it is of no use any more.
        self.tidy();
        Ok(version)
    }

    /// Install the update that waits. `attended`: from a terminal, where questions can be answered.
    pub fn install(&self, attended: bool) -> Result<Version, Failure> {
        let state = self.store.load();
        let waiting = self.store.pending(&state, &self.installation, self.running);
        let (version, files) = waiting.ok_or_else(|| Failure::Failed("no update was downloaded".into()))?;
        crate::install(&self.installation, version, &files, attended)?;
        let _ = self.store.save(&State { pending: None, found: None, ..state });
        let _ = std::fs::remove_dir_all(self.store.folder(version));
        Ok(version)
    }
}

#[cfg(test)]
#[path = "updater_tests.rs"]
mod tests;
