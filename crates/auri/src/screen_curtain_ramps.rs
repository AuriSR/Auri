//! The gamma ramps the Screen Curtain sets, shared by Auri and the curtain's
//! guard: what a display with ramps does ([`Display`]: an X server in
//! `x11_ramps.rs`, GNOME's compositor in `mutter_ramps.rs`), the ramps put
//! back, and the record of the ramps found, kept under the runtime directory.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The red, green and blue ramps of a CRTC.
pub type Ramps = [Vec<u16>; 3];

/// The ramps found on each CRTC, by its number.
pub type Saved = BTreeMap<u32, Ramps>;

/// Why nothing was done with the ramps of a CRTC.
#[derive(Debug, PartialEq, Eq)]
pub enum Problem {
    /// The CRTC is gone, or does not take them.
    Refused,
    /// The display does not answer any more.
    Lost(String),
}

/// What there is of a CRTC: how many levels its ramps have, none when it
/// has no ramps, and whether it shows a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crtc {
    pub size: usize,
    pub lit: bool,
}

/// A display with gamma ramps: an X server, or GNOME's compositor.
pub trait Display {
    /// Its CRTCs by their numbers; the sizes known are asked again when `anew`.
    fn crtcs(&mut self, anew: bool) -> Result<BTreeMap<u32, Crtc>, String>;
    fn read(&mut self, crtc: u32) -> Result<Ramps, Problem>;
    /// Set the ramps of a CRTC, and learn whether they were taken.
    fn set(&mut self, crtc: u32, ramps: &Ramps) -> Result<(), Problem>;
    /// Whether its screens changed since this was asked last. The error is why the display is lost.
    fn changed(&mut self) -> Result<bool, String>;
}

/// The display `name` names: that of GNOME's compositor, or an X display.
pub fn connect(name: &str) -> Result<Box<dyn Display>, String> {
    if name == super::mutter_ramps::NAME {
        return Ok(Box::new(super::mutter_ramps::Mutter::connect()?));
    }
    Ok(Box::new(super::x11_ramps::X11::connect(name)?))
}

pub fn is_black(ramps: &Ramps) -> bool {
    ramps.iter().all(|channel| channel.iter().all(|level| *level == 0))
}

/// The ramp an X server starts a CRTC with, which shows every colour as it is.
pub fn linear(size: usize) -> Ramps {
    let ramp: Vec<u16> = (0..size).map(|index| ((index << 16) / size) as u16).collect();
    [ramp.clone(), ramp.clone(), ramp]
}

pub fn black(size: usize) -> Ramps {
    [vec![0; size], vec![0; size], vec![0; size]]
}

/// Set each CRTC's saved ramps; false when one could not be set, or the
/// connection failed. A CRTC gone since is left; one whose ramps are of
/// another size now is given plain ramps of that size.
/// `only_where_black`: leave alone a CRTC whose ramps are no longer black,
/// which someone has set since the curtain was raised.
pub fn put_back(display: &mut dyn Display, saved: &Saved, only_where_black: bool) -> bool {
    let Ok(crtcs) = display.crtcs(true) else { return false };
    for (crtc, ramps) in saved {
        let Some(size) = crtcs.get(crtc).map(|c| c.size).filter(|size| *size > 0) else { continue };
        if only_where_black {
            match display.read(*crtc) {
                Ok(now) if !is_black(&now) => continue,
                Ok(_) => {}
                Err(Problem::Refused) => continue,
                Err(Problem::Lost(_)) => return false,
            }
        }
        let plain;
        let ramps = if ramps[0].len() == size {
            ramps
        } else {
            plain = linear(size);
            &plain
        };
        if display.set(*crtc, ramps).is_err() {
            return false;
        }
    }
    true
}

pub fn to_json(saved: &Saved) -> Value {
    Value::Object(saved.iter().map(|(crtc, ramps)| (crtc.to_string(), json!(ramps))).collect())
}

pub fn from_json(value: &Value) -> Result<Saved, String> {
    let object = value.as_object().ok_or("the ramps are not an object")?;
    let mut saved = Saved::new();
    for (crtc, channels) in object {
        let crtc: u32 = crtc.parse().map_err(|_| format!("{crtc:?} is no CRTC"))?;
        let ramps: Ramps = serde_json::from_value(channels.clone()).map_err(|e| format!("the ramps of CRTC {crtc}: {e}"))?;
        if ramps[0].is_empty() || ramps.iter().any(|channel| channel.len() != ramps[0].len()) {
            return Err(format!("the ramps of CRTC {crtc} are not of one size"));
        }
        saved.insert(crtc, ramps);
    }
    Ok(saved)
}

/// Where the ramps found on `display` are kept while the curtain is up:
/// `$XDG_RUNTIME_DIR/auri/display<N>.curtain`.
pub fn record_path(display: &str) -> Option<PathBuf> {
    let run = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty())?;
    let name: String = display.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    Some(PathBuf::from(run).join("auri").join(format!("display{name}.curtain")))
}

/// Keep the record: written whole or not at all, readable by this user only.
pub fn write_record(path: &Path, token: &str, display: &str, saved: &Saved) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    if let Some(dir) = path.parent() {
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    }
    let record = json!({ "token": token, "display": display, "crtcs": to_json(saved) });
    let temporary = path.with_extension("curtain.new");
    let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&temporary)?;
    file.write_all(record.to_string().as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&temporary, path)
}

/// The record at `path`: its token, display and ramps.
pub fn read_record(path: &Path) -> Result<Option<(String, String, Saved)>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let record: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let field = |name: &str| record.get(name).and_then(Value::as_str).map(str::to_string).ok_or(format!("no {name}"));
    Ok(Some((field("token")?, field("display")?, from_json(record.get("crtcs").unwrap_or(&Value::Null))?)))
}

/// Remove the record at `path` if it is still the one `token` names.
pub fn remove_record(path: &Path, token: &str) {
    if read_record(path).ok().flatten().is_some_and(|(kept, _, _)| kept == token) {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramps_go_to_the_record_and_back() {
        let mut saved = Saved::new();
        saved.insert(59, linear(4));
        assert_eq!(linear(4)[0], vec![0, 16384, 32768, 49152]);
        assert_eq!(from_json(&to_json(&saved)), Ok(saved));
        assert!(from_json(&json!({ "59": [[1, 2], [3], [4, 5]] })).is_err(), "channels of different sizes");
        assert!(from_json(&json!({ "x": [[1], [2], [3]] })).is_err());
        assert!(is_black(&[vec![0; 3], vec![0; 3], vec![0; 3]]));
        assert!(!is_black(&linear(3)));
    }

    #[test]
    fn the_record_is_removed_only_by_the_one_who_wrote_it() {
        let dir = std::env::temp_dir().join(format!("auri-curtain-{}", std::process::id()));
        let path = dir.join("display_0.curtain");
        let saved: Saved = [(7, linear(2))].into_iter().collect();
        write_record(&path, "a1", ":0", &saved).unwrap();
        assert_eq!(read_record(&path), Ok(Some(("a1".into(), ":0".into(), saved))));
        remove_record(&path, "b2");
        assert!(path.exists());
        remove_record(&path, "a1");
        assert!(!path.exists());
        assert_eq!(read_record(&path), Ok(None));
        let _ = std::fs::remove_dir_all(dir);
    }
}
