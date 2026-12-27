//! What Remote Access keeps between runs, in Auri's state directory: the
//! connection made last (what the Connect dialog starts with), the
//! fingerprints of the servers the user trusts, the messages of the day
//! already shown, and the certificate of a server hosted here. Also what it
//! reads of the session: the text of the clipboard, and what the keys of
//! the layout type.

use auri_protocol::RemoteConnect;
use auri_remote::Identity;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Stored {
    #[serde(default)]
    pub last: Option<RemoteConnect>,
    /// Fingerprint of each server by its address, as NVDA writes it.
    #[serde(default)]
    pub trusted: BTreeMap<String, String>,
    /// SHA-256 of each message of the day shown.
    #[serde(default)]
    pub seen_motds: Vec<String>,
}

/// The most messages of the day remembered as shown (NVDA remembers one for each server).
const SEEN_MOTDS: usize = 32;

/// The file, and what it holds. Without a directory (safe mode, no home), kept in memory only.
pub(crate) struct Store {
    dir: Option<PathBuf>,
    pub data: Stored,
}

impl Store {
    pub(crate) fn open(dir: Option<PathBuf>) -> Store {
        let data = dir
            .as_ref()
            .and_then(|d| std::fs::read(d.join("remote.json")).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Store { dir, data }
    }

    pub(crate) fn save(&self) {
        let Some(dir) = &self.dir else { return };
        let Ok(bytes) = serde_json::to_vec_pretty(&self.data) else { return };
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
        // Written beside, then put in place: a file half written is never read. It
        // holds the key of the last session, which lets one join it: its owner's alone.
        let path = dir.join("remote.json");
        let fresh = dir.join("remote.json.new");
        let _ = std::fs::remove_file(&fresh);
        if write_private(&fresh, &bytes).is_ok() {
            let _ = std::fs::rename(fresh, path);
        }
    }

    /// The certificate of a server hosted here: the one made before, or a new one, kept.
    pub(crate) fn identity(&self) -> Option<Identity> {
        let (cert, key) = match &self.dir {
            Some(d) => (d.join("relay-certificate.pem"), d.join("relay-key.pem")),
            None => return Identity::generate().ok(),
        };
        if let (Ok(certificate_pem), Ok(key_pem)) = (std::fs::read_to_string(&cert), std::fs::read_to_string(&key)) {
            let identity = Identity { certificate_pem, key_pem };
            if identity.server_config().is_ok() {
                return Some(identity);
            }
        }
        let identity = Identity::generate().ok()?;
        if let Some(d) = &self.dir {
            let _ = std::fs::create_dir_all(d);
            let _ = std::fs::write(&cert, &identity.certificate_pem);
            let _ = std::fs::remove_file(&key);
            let _ = write_private(&key, identity.key_pem.as_bytes());
        }
        Some(identity)
    }

    /// Whether a message of the day is new, which it is no longer once asked
    /// about. Only the last [`SEEN_MOTDS`] are remembered: a server that
    /// sends a new one again and again does not make the file grow.
    pub(crate) fn motd_is_new(&mut self, text: &str) -> bool {
        use sha2::Digest;
        let hash: String = sha2::Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        if self.data.seen_motds.contains(&hash) {
            return false;
        }
        self.data.seen_motds.push(hash);
        let over = self.data.seen_motds.len().saturating_sub(SEEN_MOTDS);
        self.data.seen_motds.drain(..over);
        self.save();
        true
    }
}

/// A private key is for its owner alone.
fn write_private(path: &std::path::Path, contents: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
    f.write_all(contents)
}

/// The name of this computer, for a link to a server hosted on it.
pub(crate) fn host_name() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname").map(|s| s.trim().to_string()).ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "localhost".into())
}

/// What the keys of the letter block type on their first level, by evdev
/// code: asked of the X server once. A Wayland session, or one that does
/// not answer, has none, and the keys are named as on a US layout.
pub(crate) fn layout_letters(display: Option<&str>) -> HashMap<u16, char> {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::ConnectionExt as _;
    let mut letters = HashMap::new();
    let Some(display) = display else { return letters };
    let Ok((conn, _)) = x11rb::connect(Some(display)) else { return letters };
    let setup = conn.setup();
    let (min, max) = (setup.min_keycode, setup.max_keycode);
    let Some(map) = conn.get_keyboard_mapping(min, max - min + 1).ok().and_then(|c| c.reply().ok()) else { return letters };
    let per = usize::from(map.keysyms_per_keycode);
    if per == 0 {
        return letters;
    }
    for (i, syms) in map.keysyms.chunks(per).enumerate() {
        let code = u16::from(min) + i as u16;
        if let Some(c) = syms.first().and_then(|s| char::from_u32(*s)).filter(|c| c.is_ascii_alphanumeric()) {
            letters.insert(code.saturating_sub(8), c);
        }
    }
    letters
}

/// The keys of a layout, as the protocol names them.
pub(crate) struct Letters(pub HashMap<u16, char>);

impl auri_remote::keys::Layout for Letters {
    fn first_level(&self, evdev: u16) -> Option<char> {
        self.0.get(&evdev).copied()
    }
}

/// The layout of one key, as the key thread saw it.
pub(crate) struct OneKey(pub u16, pub Option<char>);

impl auri_remote::keys::Layout for OneKey {
    fn first_level(&self, evdev: u16) -> Option<char> {
        (evdev == self.0).then_some(self.1).flatten()
    }
}

/// The text on the clipboard: through the X server, or `wl-paste` in a
/// Wayland session. `None` when there is none, or it is not text.
pub(crate) fn clipboard_text(display: Option<&str>) -> Option<String> {
    match display {
        Some(display) => x11_clipboard(display),
        None => {
            let out = std::process::Command::new("wl-paste").arg("--no-newline").output().ok()?;
            out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
        }
    }
}

fn x11_clipboard(display: &str) -> Option<String> {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, WindowClass};
    use x11rb::protocol::Event;
    let (conn, screen) = x11rb::connect(Some(display)).ok()?;
    let root = conn.setup().roots[screen].root;
    let window = conn.generate_id().ok()?;
    conn.create_window(0, window, root, 0, 0, 1, 1, 0, WindowClass::INPUT_ONLY, 0, &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE)).ok()?;
    let atom = |name: &[u8]| conn.intern_atom(false, name).ok()?.reply().ok().map(|r| r.atom);
    let (clipboard, utf8, property) = (atom(b"CLIPBOARD")?, atom(b"UTF8_STRING")?, atom(b"AURI_CLIPBOARD")?);
    conn.convert_selection(window, clipboard, utf8, property, x11rb::CURRENT_TIME).ok()?;
    conn.flush().ok()?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while std::time::Instant::now() < deadline {
        match conn.poll_for_event().ok()? {
            Some(Event::SelectionNotify(e)) if e.requestor == window => {
                if e.property == x11rb::NONE {
                    return None;
                }
                let reply = conn.get_property(true, window, property, AtomEnum::ANY, 0, 1 << 24).ok()?.reply().ok()?;
                return Some(String::from_utf8_lossy(&reply.value).into_owned());
            }
            Some(_) => {}
            None => std::thread::sleep(std::time::Duration::from_millis(10)),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn what_is_kept_holds_the_key_of_the_last_session_and_is_its_owner_s_alone() {
        let dir = std::env::temp_dir().join(format!("auri-remote-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut store = Store::open(Some(dir.clone()));
        store.data.last = Some(RemoteConnect { key: "4711".into(), ..Default::default() });
        store.save();
        let mode = std::fs::metadata(dir.join("remote.json")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(Store::open(Some(dir.clone())).data.last.map(|l| l.key).as_deref(), Some("4711"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn messages_of_the_day_are_said_once_and_only_the_last_few_are_remembered() {
        let dir = std::env::temp_dir().join(format!("auri-remote-motds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut store = Store::open(Some(dir.clone()));
        assert!(store.motd_is_new("Welcome"));
        assert!(!store.motd_is_new("Welcome"));
        for i in 0..500 {
            assert!(store.motd_is_new(&format!("m{i}")));
        }
        assert_eq!(store.data.seen_motds.len(), SEEN_MOTDS);
        let size = std::fs::metadata(dir.join("remote.json")).unwrap().len();
        assert!(size < 4096, "{size} bytes");
        assert!(!store.motd_is_new("m499"), "the newest are remembered");
        assert!(store.motd_is_new("Welcome"), "the oldest are not");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
