//! The releases on GitHub, asked over HTTPS.

use crate::{File, Release, Version};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

const RELEASES: &str = "https://github.com/whoknowsla/Auri/releases";
/// Names another place with the same files, for tests: `https`, or `http` on this computer.
const RELEASES_ENV: &str = "AURI_RELEASES";
/// How long the check may take in all (NVDA's `UPDATE_FETCH_TIMEOUT_S`).
const CHECK: Duration = Duration::from_secs(30);
/// How long the text that says what is new may take: the user waits for the answer of the check.
const CHANGES: Duration = Duration::from_secs(10);
/// How long a download may take in all, as NVDA's, and for how long nothing may come of it.
const DOWNLOAD: Duration = Duration::from_secs(30 * 60);
const STALLED: Duration = Duration::from_secs(60);
/// The longest list of checksums read, and the largest file.
const MOST_SUMS: u64 = 64 * 1024;
const MOST_FILE: u64 = 1024 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} is no address updates are taken from")]
    Address(String),
    /// The network, or GitHub.
    #[error("{0}")]
    Network(String),
    #[error("what GitHub answered is no release of Auri")]
    NoRelease,
    #[error("GitHub answered with status {0}")]
    Status(u16),
    #[error("there is no newer version")]
    NothingNewer,
    #[error("Auri {0} is out, but its release has no file for the way this Auri was installed. Download it by hand from https://github.com/whoknowsla/Auri/releases")]
    NoFile(Version),
    #[error("another update is being downloaded or installed now. Wait until it has ended")]
    Busy,
    #[error("{0} is not the file the release lists: the download may be damaged")]
    Changed(String),
    #[error("{0}")]
    File(#[from] std::io::Error),
}

impl From<ureq::Error> for Error {
    fn from(e: ureq::Error) -> Error {
        match e {
            ureq::Error::StatusCode(status) => Error::Status(status),
            e => Error::Network(e.to_string()),
        }
    }
}

/// Where releases are taken from.
pub struct Server {
    agent: ureq::Agent,
    base: String,
}

/// An address on this computer, by its number, so that no name leads elsewhere.
fn is_this_computer(address: &str) -> bool {
    address.strip_prefix("http://127.0.0.1:").is_some_and(|rest| rest.split('/').next().is_some_and(|port| port.parse::<u16>().is_ok()))
}

impl Server {
    /// GitHub, or what the variable for tests names.
    pub fn new() -> Result<Server, Error> {
        match std::env::var(RELEASES_ENV) {
            Ok(base) if !base.is_empty() => Server::at(&base),
            _ => Server::at(RELEASES),
        }
    }

    pub(crate) fn at(base: &str) -> Result<Server, Error> {
        let local = is_this_computer(base);
        if !local && !base.starts_with("https://") {
            return Err(Error::Address(base.into()));
        }
        let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
        // GitHub leads to where it keeps the files; that must be reached over HTTPS too.
        let mut config = ureq::Agent::config_builder().https_only(!local).tls_config(tls).user_agent("Auri").timeout_connect(Some(CHECK));
        if local {
            config = config.proxy(None).max_redirects(0);
        }
        Ok(Server { agent: config.build().into(), base: base.trim_end_matches('/').into() })
    }

    /// The newest release. A version to try (`1.2.0-rc.1`) is never it.
    pub fn newest(&self) -> Result<Release, Error> {
        let address = format!("{}/latest/download/SHA256SUMS", self.base);
        let mut answer = self.agent.get(&address).config().timeout_global(Some(CHECK)).build().call()?;
        let sums = answer.body_mut().with_config().limit(MOST_SUMS).read_to_string()?;
        Release::parse(&sums).ok_or(Error::NoRelease)
    }

    /// What a release says is new, for an Auri that calls itself `running`: nothing, when it cannot be had. That is no
    /// reason not to tell of the release.
    pub(crate) fn changes(&self, release: &Release, running: &str) -> String {
        let version = release.version;
        let read = |file: &File| -> Result<String, Error> {
            let address = format!("{}/download/v{version}/{}", self.base, file.name);
            let mut answer = self.agent.get(&address).config().timeout_global(Some(CHANGES)).build().call()?;
            let text = answer.body_mut().with_config().limit(crate::changes::MOST_FILE).read_to_string()?;
            if hex(&Sha256::digest(&text)) != file.sha256 {
                return Err(Error::Changed(file.name.clone()));
            }
            Ok(text)
        };
        let text = release.changelog().and_then(|file| read(file).ok()).unwrap_or_default();
        crate::changes::since(&text, running, version)
    }

    /// Download a file of the release `version` to `to`, where it stands only when it is what the release
    /// lists. `came` is told how many bytes came each time some did.
    pub(crate) fn download(&self, version: Version, file: &File, to: &Path, came: &mut dyn FnMut(u64)) -> Result<(), Error> {
        let address = format!("{}/download/v{version}/{}", self.base, file.name);
        let asked = self.agent.get(&address).config().timeout_global(Some(DOWNLOAD)).timeout_per_read(Some(STALLED)).build();
        let mut answer = asked.call()?;
        let partial = to.with_file_name(format!("{}.part", file.name));
        let mut kept = std::fs::File::create(&partial)?;
        let (mut hash, mut block) = (Sha256::new(), vec![0; 64 * 1024]);
        let mut from = answer.body_mut().with_config().limit(MOST_FILE).reader();
        loop {
            let read = match from.read(&mut block) {
                Ok(0) => break,
                Ok(read) => read,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(Error::Network(e.to_string())),
            };
            kept.write_all(&block[..read])?;
            hash.update(&block[..read]);
            came(read as u64);
        }
        kept.sync_all()?;
        if hex(&hash.finalize()) != file.sha256 {
            let _ = std::fs::remove_file(&partial);
            return Err(Error::Changed(file.name.clone()));
        }
        Ok(std::fs::rename(&partial, to)?)
    }

    /// How long a file of the release is, as the server says before it sends it.
    pub(crate) fn length(&self, version: Version, file: &File) -> Option<u64> {
        let address = format!("{}/download/v{version}/{}", self.base, file.name);
        let answer = self.agent.head(&address).config().timeout_global(Some(CHECK)).build().call().ok()?;
        answer.headers().get("content-length")?.to_str().ok()?.parse().ok()
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_are_taken_over_https_or_from_this_computer_only() {
        for yes in ["https://example.org/releases", "http://127.0.0.1:8080", "http://127.0.0.1:8080/releases"] {
            assert!(Server::at(yes).is_ok(), "{yes}");
        }
        for no in ["http://example.org", "http://127.0.0.1.example.org:80", "http://127.0.0.1:80@example.org", "http://localhost:80", "ftp://x", ""] {
            assert!(Server::at(no).is_err(), "{no}");
        }
    }
}
