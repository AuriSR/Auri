//! `auri desktop register` and `auri desktop unregister`: the desktop's own
//! choice of screen reader. MATE keeps it in `org.mate.applications-at-visual`:
//! `exec` names it and `startup` says whether mate-session starts it as the
//! user signs in. mate-session reads `exec` as the name of an application's
//! desktop entry (its default, `orca`, is one), and starts that entry's
//! program; MATE's Preferred Applications write it the same way.
//!
//! Registering names Auri in `exec`, so that MATE knows Auri as its screen
//! reader, and has Auri start as the user signs in through its own autostart
//! entry (`sign_in`), which starts it before the rest of the desktop and
//! works on other desktops too; `startup` is left off, so that mate-session
//! never starts a second copy. When no application entry of Auri's is
//! installed, one is written for the user. Unregistering puts `exec` and
//! `startup` back to their defaults (Orca, off), turns Auri's autostart
//! entry off, and takes out the application entry it wrote. Only these two
//! commands, run by hand, write those keys: the choice is the user's, and a
//! copy of Auri that wrote it as it started would take it from Orca for
//! good. GNOME starts Orca by name: there is nothing to register there.

use crate::sign_in;
use std::path::PathBuf;
use std::process::Command;

const SCHEMA: &str = "org.mate.applications-at-visual";
const DESKTOP: &str = "MATE";
/// What `exec` names: the application entry `auri.desktop`.
const NAME: &str = "auri";
/// The mark of an application entry Auri wrote, which unregistering takes out.
const WRITTEN: &str = "X-Auri-Written=true";

#[derive(clap::Subcommand, Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopAction {
    /// Make Auri MATE's screen reader, and start it as you sign in.
    Register,
    /// Put MATE's choice of screen reader back to its default, and stop Auri starting as you sign in.
    Unregister,
}

/// Do what was asked and say what changed: 0 when something did, 1 when nothing did.
pub fn command(action: DesktopAction) -> u8 {
    let done = match action {
        DesktopAction::Register => register(),
        DesktopAction::Unregister => unregister(),
    };
    match done {
        Ok(changed) => {
            println!("{}", changed.iter().map(|c| format!("{c}.")).collect::<Vec<_>>().join(" "));
            0
        }
        Err(why) => {
            println!("Nothing was changed, because {why}.");
            1
        }
    }
}

fn gsettings(args: &[&str]) -> Result<String, String> {
    let out = Command::new("gsettings").args(args).output().map_err(|e| format!("gsettings could not be run: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// A value as gsettings prints it: a string in quotes, or `true` or `false`.
fn get(key: &str) -> Result<String, String> {
    let value = gsettings(&["get", SCHEMA, key])?;
    Ok(value.trim_matches('\'').to_string())
}

fn set(key: &str, value: &str) -> Result<(), String> {
    gsettings(&["set", SCHEMA, key, value]).map(|_| ()).map_err(|e| format!("{SCHEMA} {key} could not be set: {e}"))
}

/// MATE's settings, when this is MATE, they are installed, and they may be
/// changed (an administrator may lock them): checked before anything is.
fn mate() -> Result<(), String> {
    let desktops = sign_in::desktops();
    if !desktops.iter().any(|d| d == DESKTOP) {
        let running = if desktops.is_empty() { "not named in XDG_CURRENT_DESKTOP".to_string() } else { desktops.join(", ") };
        return Err(format!("the running desktop is {running}, not {DESKTOP}, the only one whose choice of screen reader Auri knows how to set"));
    }
    gsettings(&["list-keys", SCHEMA])
        .map_err(|_| format!("{DESKTOP}'s setting for its screen reader, the GSettings schema {SCHEMA}, is not installed"))?;
    for key in ["exec", "startup"] {
        if gsettings(&["writable", SCHEMA, key]).as_deref() != Ok("true") {
            return Err(format!("{SCHEMA} {key} may not be changed here (it is locked)"));
        }
    }
    Ok(())
}

fn data_dirs() -> Vec<PathBuf> {
    let home = match std::env::var("XDG_DATA_HOME") {
        Ok(d) if d.starts_with('/') => PathBuf::from(d),
        _ => PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share"),
    };
    let system = std::env::var("XDG_DATA_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    std::iter::once(home).chain(system.split(':').filter(|d| d.starts_with('/')).map(PathBuf::from)).collect()
}

/// The user's application entry of Auri.
fn application_entry() -> PathBuf {
    data_dirs()[0].join("applications").join(sign_in::ENTRY)
}

fn register() -> Result<Vec<String>, String> {
    mate()?;
    let command = sign_in::lasting_command()?;
    let (former_exec, former_startup) = (get("exec")?, get("startup")? == "true");
    let was_starting = sign_in::starts_after_sign_in(&sign_in::desktops());
    let entry = sign_in::entry_path();
    let former_entry = std::fs::read_to_string(&entry).ok();
    // First, as it is what can fail: MATE's keys are then left as they were.
    sign_in::write_entry(&command, true).map_err(|e| format!("{} could not be written: {e}", entry.display()))?;
    let entry_changed = std::fs::read_to_string(&entry).ok() != former_entry;
    let mut changed = Vec::new();
    // What was written is taken back when what follows fails: nothing is changed then.
    let undo = |app: Option<&PathBuf>| {
        let _ = match &former_entry {
            Some(text) => std::fs::write(&entry, text),
            None => std::fs::remove_file(&entry),
        };
        if let Some(app) = app {
            let _ = std::fs::remove_file(app);
        }
    };
    let mut written = None;
    if !data_dirs().iter().any(|d| d.join("applications").join(sign_in::ENTRY).is_file()) {
        let app = application_entry();
        let text = format!(
            "[Desktop Entry]\nType=Application\nName=Auri\nComment=Screen reader\nExec={}\nCategories=Accessibility;Utility;\n{WRITTEN}\n",
            sign_in::exec_argument(&command.to_string_lossy())
        );
        let new = app.with_extension("desktop.new");
        let wrote =
            app.parent().map(std::fs::create_dir_all).transpose().and_then(|_| std::fs::write(&new, text)).and_then(|_| std::fs::rename(&new, &app));
        if let Err(e) = wrote {
            undo(None);
            return Err(format!("{} could not be written: {e}", app.display()));
        }
        changed.push(format!("{DESKTOP} finds Auri among the applications, from {}", app.display()));
        written = Some(app);
    }
    if let Err(e) = set("exec", NAME).and_then(|_| set("startup", "false")) {
        undo(written.as_ref());
        let _ = set("exec", &former_exec);
        return Err(e);
    }
    if former_exec != NAME {
        changed.push(format!("{DESKTOP}'s screen reader is now {NAME} in place of {former_exec}"));
    }
    if former_startup {
        changed.push(format!("{DESKTOP} no longer starts its screen reader itself when you sign in, so that only one copy of Auri starts"));
    }
    if !was_starting {
        changed.push(format!("Auri now starts when you sign in, before the rest of the desktop, from {}", entry.display()));
    } else if entry_changed {
        changed.push(format!("{} now starts {} when you sign in, before the rest of the desktop", entry.display(), command.display()));
    }
    if changed.is_empty() {
        return Err(format!("{DESKTOP}'s screen reader is already {NAME}, and Auri already starts when you sign in, from {}", entry.display()));
    }
    Ok(changed)
}

fn unregister() -> Result<Vec<String>, String> {
    mate()?;
    let (former_exec, former_startup) = (get("exec")?, get("startup")?);
    let was_starting = sign_in::starts_after_sign_in(&sign_in::desktops());
    // MATE's keys first: when they cannot be changed, Auri still starts as it did.
    gsettings(&["reset", SCHEMA, "exec"])?;
    gsettings(&["reset", SCHEMA, "startup"])?;
    if was_starting {
        sign_in::set(false)?;
    }
    let (default_exec, default_startup) = (get("exec")?, get("startup")?);
    let mut changed = Vec::new();
    if former_exec != default_exec {
        changed.push(format!("{DESKTOP}'s screen reader is back to its default, {default_exec}, in place of {former_exec}"));
    }
    if former_startup != default_startup {
        changed.push(format!("{DESKTOP} no longer starts its screen reader when you sign in"));
    }
    if was_starting {
        changed.push(format!("Auri no longer starts when you sign in, as {} is turned off", sign_in::entry_path().display()));
    }
    let app = application_entry();
    if std::fs::read_to_string(&app).is_ok_and(|t| t.lines().any(|l| l == WRITTEN)) && std::fs::remove_file(&app).is_ok() {
        changed.push(format!("{} is taken out", app.display()));
    }
    if changed.is_empty() {
        return Err(format!("{DESKTOP}'s screen reader is already its default, {default_exec}, and Auri does not start when you sign in"));
    }
    Ok(changed)
}
