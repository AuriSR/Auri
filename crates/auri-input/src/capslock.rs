//! Making Caps Lock usable as the Auri modifier, and undoing it.
//!
//! Grabbing Caps Lock does not stop it from switching the lock, and neither
//! does remapping it through the core protocol. The lock action has to be
//! removed from the keyboard description itself. Because a description read
//! back after the change no longer contains the original, the original is
//! saved to a file *before* anything is modified, and that file is what every
//! restore uses — including a restore by a later Auri after a crash.
//!
//! Who modified the keyboard is recorded on the X server itself (a property
//! on the root window holding the process identifier). The record disappears
//! with the server, so a file left from another server is recognized as
//! stale, and a restore meant for one Auri never undoes the work of another.
//! Every operation holds a file lock.

use crate::InputError;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode};
use x11rb::wrapper::ConnectionExt as _;

const LOCK_ACTION: &str = "LockMods(modifiers=Lock)";
const NO_ACTION: &str = "NoAction()";
const TOOL: &str = "xkbcomp";
const TOOL_DEADLINE: Duration = Duration::from_secs(5);
const OWNER_PROPERTY: &[u8] = b"_AURI_KEYMAP_OWNER";

/// Whose modification a restore may undo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    /// Only the one made by this process.
    Owner(u32),
    /// Any whose owner no longer runs.
    IfOwnerGone,
}

/// What a restore did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restored {
    /// The original keyboard description is back.
    Done,
    /// There was nothing to restore (or only a stale file, now removed).
    Nothing,
    /// The modification belongs to someone else who is still running.
    InUse,
}

fn err(e: impl std::fmt::Display) -> InputError {
    InputError::CapsLock(e.to_string())
}

/// Where the original keyboard description of `display` is kept while it is modified.
pub fn state_path(display: &str) -> Result<PathBuf, InputError> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()).ok_or_else(|| err("XDG_RUNTIME_DIR is not set"))?;
    let safe: String = display.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    Ok(PathBuf::from(dir).join("auri").join(format!("keymap-{safe}.xkb")))
}

/// The description with Caps Lock's lock action removed, or `None` when it has none.
pub fn strip_lock_action(description: &str) -> Option<String> {
    description.contains(LOCK_ACTION).then(|| description.replace(LOCK_ACTION, NO_ACTION))
}

fn run_tool(args: &[&std::ffi::OsStr]) -> Result<(), InputError> {
    let mut child = Command::new(TOOL)
        .arg("-w")
        .arg("0")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| err(format!("cannot run {TOOL}: {e}")))?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => return Err(err(format!("{TOOL} failed: {status}"))),
            Ok(None) if start.elapsed() > TOOL_DEADLINE => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(err(format!("{TOOL} did not finish")));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(e) => return Err(err(format!("{TOOL}: {e}"))),
        }
    }
}

fn load(file: &Path, display: &str) -> Result<(), InputError> {
    run_tool(&[file.as_os_str(), display.as_ref()])
}

/// Read the server's current description into `file`.
fn dump(display: &str, file: &Path) -> Result<String, InputError> {
    run_tool(&[display.as_ref(), file.as_os_str()])?;
    let text = std::fs::read_to_string(file).map_err(err)?;
    if !text.contains("xkb_keymap") {
        let _ = std::fs::remove_file(file);
        return Err(err("the keyboard description could not be read"));
    }
    Ok(text)
}

/// Held for the duration of one operation; released when dropped.
fn lock(original: &Path) -> Result<File, InputError> {
    let dir = original.parent().ok_or_else(|| err("bad state path"))?;
    std::fs::create_dir_all(dir).map_err(err)?;
    let file = File::create(dir.join("keymap.lock")).map_err(err)?;
    file.lock().map_err(err)?;
    Ok(file)
}

/// The record, on the server, of who modified its keyboard.
enum Owner {
    Get,
    Set(u32),
    Clear,
}

fn owner(display: &str, op: Owner) -> Result<Option<u32>, InputError> {
    let (conn, screen) = x11rb::connect(Some(display)).map_err(err)?;
    let root = conn.setup().roots[screen].root;
    let atom = conn.intern_atom(false, OWNER_PROPERTY).map_err(err)?.reply().map_err(err)?.atom;
    match op {
        Owner::Get => {
            let reply = conn.get_property(false, root, atom, AtomEnum::CARDINAL, 0, 1).map_err(err)?.reply().map_err(err)?;
            Ok(reply.value32().and_then(|mut v| v.next()))
        }
        Owner::Set(pid) => {
            conn.change_property32(PropMode::REPLACE, root, atom, AtomEnum::CARDINAL, &[pid]).map_err(err)?.check().map_err(err)?;
            Ok(Some(pid))
        }
        Owner::Clear => {
            conn.delete_property(root, atom).map_err(err)?.check().map_err(err)?;
            Ok(None)
        }
    }
}

fn alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

/// Remove Caps Lock's lock action on `display`, saving the original first.
pub fn neutralize(display: &str) -> Result<(), InputError> {
    let original = state_path(display)?;
    let _lock = lock(&original)?;
    if restore_locked(display, &original, Who::IfOwnerGone)? == Restored::InUse {
        return Err(err("another Auri is using Caps Lock on this display"));
    }
    let tmp = original.with_extension("tmp");
    let text = dump(display, &tmp)?;
    let Some(modified) = strip_lock_action(&text) else {
        let _ = std::fs::remove_file(&tmp);
        return Err(err("the keyboard description has no Caps Lock action to remove"));
    };
    // Rename so that a half-written file is never taken for the original.
    std::fs::rename(&tmp, &original).map_err(err)?;
    apply(display, &original, &modified)
}

/// Load `modified` and record this process as its owner; on failure put the original back.
fn apply(display: &str, original: &Path, modified: &str) -> Result<(), InputError> {
    let modified_path = original.with_extension("mod");
    let result = std::fs::write(&modified_path, modified)
        .map_err(err)
        .and_then(|()| owner(display, Owner::Set(std::process::id())).map(|_| ()))
        .and_then(|()| load(&modified_path, display));
    let _ = std::fs::remove_file(&modified_path);
    if result.is_err() {
        let _ = load(original, display);
        let _ = std::fs::remove_file(original);
        let _ = owner(display, Owner::Clear);
    }
    result
}

/// The keyboard description changed under a running Auri (the user switched
/// layouts, for example): take the new one as the original and neutralize it
/// again. Does nothing when the current description is already neutralized —
/// which is also what Auri's own change looks like.
pub fn refresh(display: &str) -> Result<(), InputError> {
    let original = state_path(display)?;
    let _lock = lock(&original)?;
    if owner(display, Owner::Get)? != Some(std::process::id()) {
        return Ok(());
    }
    let tmp = original.with_extension("tmp");
    let text = dump(display, &tmp)?;
    match strip_lock_action(&text) {
        Some(modified) => {
            std::fs::rename(&tmp, &original).map_err(err)?;
            apply(display, &original, &modified)
        }
        None => {
            let _ = std::fs::remove_file(&tmp);
            Ok(())
        }
    }
}

/// Put back the original keyboard description of `display`, if `who` may.
pub fn restore(display: &str, who: Who) -> Result<Restored, InputError> {
    let original = state_path(display)?;
    let _lock = lock(&original)?;
    restore_locked(display, &original, who)
}

fn restore_locked(display: &str, original: &Path, who: Who) -> Result<Restored, InputError> {
    let recorded = owner(display, Owner::Get)?;
    if !original.exists() {
        return Ok(Restored::Nothing);
    }
    let Some(pid) = recorded else {
        // This server's keyboard was never modified: the file is from another server.
        let _ = std::fs::remove_file(original);
        return Ok(Restored::Nothing);
    };
    match who {
        Who::Owner(me) if me != pid => return Ok(Restored::InUse),
        Who::IfOwnerGone if pid != std::process::id() && alive(pid) => return Ok(Restored::InUse),
        _ => {}
    }
    load(original, display)?;
    std::fs::remove_file(original).map_err(err)?;
    owner(display, Owner::Clear)?;
    Ok(Restored::Done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_action_is_replaced_everywhere_and_only_it() {
        let d = "key <CAPS> { [ Caps_Lock ], actions[Group1]=[ LockMods(modifiers=Lock) ] };\n\
                 key <NMLK> { actions=[ LockMods(modifiers=NumLock) ] };\n\
                 interpret Caps_Lock { action= LockMods(modifiers=Lock); };";
        let m = strip_lock_action(d).unwrap();
        assert!(!m.contains(LOCK_ACTION));
        assert_eq!(m.matches(NO_ACTION).count(), 2);
        assert!(m.contains("LockMods(modifiers=NumLock)"));
        assert_eq!(strip_lock_action("xkb_keymap { }"), None);
    }
}
