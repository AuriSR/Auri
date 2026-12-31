use super::*;
use crate::fetch::hex;
use crate::Kind;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

type Files = Arc<Mutex<HashMap<String, Vec<u8>>>>;

/// What happens when a file is asked for.
type Meanwhile = Arc<Mutex<Option<(String, Box<dyn FnOnce() + Send>)>>>;

/// Releases on this computer, each file by its path; whatever is not there is a 404.
struct Releases {
    meanwhile: Meanwhile,
    files: Files,
    server: Server,
    dir: PathBuf,
}

impl Releases {
    fn new(name: &str) -> Releases {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Server::at(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let files = Files::default();
        let served = files.clone();
        let meanwhile = Meanwhile::default();
        let then = meanwhile.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut request = BufReader::new(stream.try_clone().unwrap()).lines().map_while(Result::ok).take_while(|l| !l.is_empty());
                let first = request.next().unwrap_or_default();
                request.for_each(drop);
                let mut words = first.split(' ');
                let (method, path) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
                if let Some((_, happens)) = then.lock().unwrap().take_if(|(when, _)| path.ends_with(when.as_str())) {
                    happens();
                }
                let found = served.lock().unwrap().get(path).cloned();
                let (status, body) = found.map_or(("404 Not Found", Vec::new()), |body| ("200 OK", body));
                let head = format!("HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(head.as_bytes());
                if method != "HEAD" {
                    let _ = stream.write_all(&body);
                }
            }
        });
        let dir = std::env::temp_dir().join(format!("auri-updater-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("prefix/bin")).unwrap();
        Releases { meanwhile, files, server, dir }
    }

    /// Publish `version`, whose installer puts it in place.
    fn publish(&self, version: &str) {
        let archive = format!("auri-{version}-linux-{}.tar.gz", std::env::consts::ARCH);
        let script = format!("printf '#!/bin/sh\\necho auri {version}\\n' >\"$4/bin/auri\"; chmod +x \"$4/bin/auri\"");
        let changelog = format!("## {version} - 2026-12-31\n\n- News of {version}. More of it.\n\n## 1.0.0\n\n- The first.\n");
        let release =
            [(archive, vec![7; 300_000]), ("install.sh".to_string(), script.into_bytes()), ("CHANGELOG.md".to_string(), changelog.into_bytes())];
        let mut files = self.files.lock().unwrap();
        let sums: String = release.iter().map(|(name, body)| format!("{}  {name}\n", hex(&Sha256::digest(body)))).collect();
        files.insert("/latest/download/SHA256SUMS".into(), sums.into_bytes());
        files.extend(release.map(|(name, body)| (format!("/download/v{version}/{name}"), body)));
    }

    fn updater(&self) -> Updater {
        let installation = Installation { kind: Kind::Installer, prefix: self.dir.join("prefix"), key_helper: false, foreign_helper: None };
        Updater { installation, store: Store::at(&self.dir.join("state")), running: "1.0.0" }
    }
}

impl Drop for Releases {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn status(version: Option<&str>, pending: Option<&str>, tell: bool) -> UpdateStatus {
    let changes = version.map(|version| format!("News of {version}.")).unwrap_or_default();
    UpdateStatus { version: version.map(Into::into), changes, pending: pending.map(Into::into), tell, by_hand: false }
}

#[test]
fn an_automatic_check_tells_of_a_version_until_the_user_dismisses_it() {
    let releases = Releases::new("remind");
    let updater = releases.updater();
    assert!(matches!(updater.check(&releases.server, true), Err(Error::Status(404))), "no release is there");
    assert_eq!(updater.last_check(), 0, "a check that failed is no check");
    releases.publish("1.0.0");
    assert_eq!(updater.check(&releases.server, true).unwrap(), status(None, None, false), "the version that runs");
    assert!(updater.last_check() > 0);
    releases.publish("1.1.0");
    assert_eq!(updater.check(&releases.server, true).unwrap(), status(Some("1.1.0"), None, true));
    assert!(updater.check(&releases.server, true).unwrap().tell, "nobody answered: the computer may have been turned off");
    updater.dismiss().unwrap();
    assert_eq!(updater.check(&releases.server, true).unwrap(), status(Some("1.1.0"), None, false), "the user knows");
    assert!(updater.check(&releases.server, false).unwrap().tell, "the user asked");
    updater.remind().unwrap();
    assert!(updater.check(&releases.server, true).unwrap().tell, "to be reminded");
    releases.publish("1.1.1");
    assert!(updater.check(&releases.server, true).unwrap().tell, "a version after it");
}

#[test]
fn what_the_user_answers_while_a_check_waits_for_the_server_is_kept() {
    let releases = Releases::new("meanwhile");
    let updater = releases.updater();
    releases.publish("1.1.0");
    updater.check(&releases.server, true).unwrap();
    releases.publish("1.2.0");
    let another = releases.updater();
    *releases.meanwhile.lock().unwrap() = Some(("/CHANGELOG.md".into(), Box::new(move || another.dismiss().unwrap())));
    updater.check(&releases.server, true).unwrap();
    assert_eq!(updater.store.load().dont_remind.as_deref(), Some("1.1.0"));
}

#[test]
fn an_update_is_downloaded_waits_and_is_installed() {
    let releases = Releases::new("whole");
    let updater = releases.updater();
    releases.publish("1.0.0");
    assert!(matches!(updater.download(&releases.server, &mut |_| {}), Err(Error::NothingNewer)));
    releases.publish("1.1.0");
    let mut told = Vec::new();
    assert_eq!(updater.download(&releases.server, &mut |percent| told.push(percent)).unwrap().to_string(), "1.1.0");
    assert!(told.is_sorted() && told.last() == Some(&100), "{told:?}");
    assert_eq!(updater.status(), status(Some("1.1.0"), Some("1.1.0"), false));
    // A later one takes its place.
    releases.publish("1.2.0");
    assert_eq!(updater.check(&releases.server, false).unwrap(), status(Some("1.2.0"), Some("1.1.0"), true));
    updater.download(&releases.server, &mut |_| {}).unwrap();
    assert!(!releases.dir.join("state/1.1.0").exists());
    assert_eq!(updater.install(false).unwrap(), (Version::parse("1.2.0").unwrap(), None));
    assert_eq!(std::fs::read_to_string(releases.dir.join("prefix/bin/auri")).unwrap(), "#!/bin/sh\necho auri 1.2.0\n");
    assert_eq!(updater.status(), status(None, None, false));
    assert!(updater.install(false).is_err(), "nothing waits any more");
}

#[test]
fn a_damaged_download_is_not_kept() {
    let releases = Releases::new("damaged");
    let updater = releases.updater();
    releases.publish("1.1.0");
    releases.files.lock().unwrap().insert("/download/v1.1.0/install.sh".into(), b"other".to_vec());
    assert!(matches!(updater.download(&releases.server, &mut |_| {}), Err(Error::Changed(name)) if name == "install.sh"));
    assert_eq!(updater.pending(), None);
    assert!(!releases.dir.join("state/1.1.0").exists());
    // One that is downloaded again and does not come leaves the one that waits.
    releases.publish("1.1.0");
    updater.download(&releases.server, &mut |_| {}).unwrap();
    releases.files.lock().unwrap().remove("/download/v1.1.0/install.sh");
    assert!(matches!(updater.download(&releases.server, &mut |_| {}), Err(Error::Status(404))));
    assert_eq!(updater.pending().map(|v| v.to_string()).as_deref(), Some("1.1.0"));
    updater.tidy();
    assert!(!releases.dir.join("state/1.1.0.part").exists() && releases.dir.join("state/1.1.0/install.sh").is_file());
}

#[test]
fn a_release_without_a_file_for_this_auri_is_told_of_and_not_taken_for_none() {
    let releases = Releases::new("by-hand");
    let updater = Updater { installation: Installation { kind: Kind::Deb, ..releases.updater().installation }, ..releases.updater() };
    releases.publish("1.1.0");
    let found = updater.check(&releases.server, true).unwrap();
    assert_eq!(found, UpdateStatus { by_hand: true, ..status(Some("1.1.0"), None, true) });
    assert_eq!(updater.status(), UpdateStatus { tell: false, ..found });
    assert!(matches!(updater.download(&releases.server, &mut |_| {}), Err(Error::NoFile(_))));
}

#[test]
fn a_second_update_waits_for_the_first() {
    let releases = Releases::new("busy");
    let updater = releases.updater();
    releases.publish("1.1.0");
    updater.download(&releases.server, &mut |_| {}).unwrap();
    let first = updater.store.locked().unwrap();
    assert!(matches!(updater.download(&releases.server, &mut |_| {}), Err(Error::Busy)));
    assert!(updater.install(false).is_err());
    drop(first);
    assert!(updater.install(false).is_ok());
}

/// Asks GitHub itself, so it runs only when it is asked for: `cargo test -p auri-update -- --ignored`.
#[test]
#[ignore = "needs the network"]
fn the_newest_release_on_github_is_found_and_downloaded() {
    let dir = std::env::temp_dir().join(format!("auri-update-github-{}", std::process::id()));
    let installation = Installation { kind: Kind::Installer, prefix: "/x".into(), key_helper: false, foreign_helper: None };
    let updater = Updater { installation, store: Store::at(&dir), running: "0.0.1" };
    let server = Server::new().unwrap();
    let found = updater.check(&server, true).unwrap();
    assert!(found.version.is_some() && found.tell, "{found:?}");
    let mut percentages = Vec::new();
    let version = updater.download(&server, &mut |percent| percentages.push(percent)).unwrap();
    assert_eq!(Some(version.to_string()), found.version);
    assert_eq!(percentages.last(), Some(&100), "how long the files are was known");
    assert_eq!(updater.pending(), Some(version));
    std::fs::remove_dir_all(dir).unwrap();
}
