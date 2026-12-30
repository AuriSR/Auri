//! GDM's login screen, a session of GNOME on Wayland that belongs to a user
//! made for it. It has no key that names a screen reader but a switch for
//! Orca. What starts there are units of systemd: GDM's session is the
//! target `gnome-session@gnome-login.target` of the service manager that
//! user has, and only there is that target ever started. So Auri is a
//! service beside it, `auri-login-screen.service`, which a file of Auri's
//! own has the target want.
//!
//! Both are in `/etc/systemd/user`, where every user's service manager looks,
//! wherever Auri is installed. To anyone's own session the service means
//! nothing: nobody can start it by hand, nothing there wants it, and Auri
//! ends by itself where logind says that the session is a user's
//! (`login_front`). Everything is under `root`: `/`, but in tests.

use crate::login_screen_files::{install, Use};
use std::path::{Path, PathBuf};

/// The service that is Auri on GDM's login screen.
pub const UNIT: &str = "etc/systemd/user/auri-login-screen.service";
/// What has GDM's session start it.
pub const WANTED: &str = "etc/systemd/user/gnome-session@gnome-login.target.d/50-auri.conf";
/// Where GDM is, when it is installed; Debian has the name of version 3.
const PROGRAMS: [&str; 4] = ["usr/bin/gdm", "usr/sbin/gdm", "usr/bin/gdm3", "usr/sbin/gdm3"];
/// The target GDM's session is an instance of. Before GNOME had it, nothing of systemd told of that session.
const TARGETS: [&str; 2] = ["usr/lib/systemd/user/gnome-session@.target", "lib/systemd/user/gnome-session@.target"];

/// Whether GDM is installed, with a session Auri can be started in.
pub fn installed(root: &Path) -> bool {
    let any = |places: &[&str]| places.iter().any(|p| root.join(p).is_file());
    any(&PROGRAMS) && any(&TARGETS)
}

/// The service that runs `program`.
fn unit_text(program: &Path) -> Result<String, String> {
    let path = program.to_str().filter(|p| p.starts_with('/') && !p.chars().any(|c| c.is_control() || "%$\"\\'".contains(c)));
    let path = path.ok_or_else(|| format!("{} has a character in its path that a unit of systemd cannot name", program.display()))?;
    let codes = crate::run::NOT_STARTED_AGAIN.map(|code| code.to_string()).join(" ");
    Ok(format!(
        "\
# Written by `auri login-screen enable`, removed by `auri login-screen disable`:
# Auri, the screen reader of GDM's login screen. Nothing else starts it.
[Unit]
Description=Auri on the login screen
After=gnome-session-initialized.target at-spi-dbus-bus.service
PartOf=gnome-session@gnome-login.target
Wants=at-spi-dbus-bus.service
RefuseManualStart=yes
# Never in the session of somebody who signed in, nor once Auri is uninstalled.
ConditionEnvironment=!XDG_SESSION_CLASS=user
ConditionFileIsExecutable={path}
# Tried again however often it fails: nobody there can start it by hand.
StartLimitIntervalSec=0

[Service]
Type=exec
ExecStart=\"{path}\" --secure
Environment=XDG_SESSION_CLASS=greeter
# Nothing of these is there: Orca's service for other programs, Wine, Java.
Environment=AURI_ORCA_SERVICE=off AURI_WINE=off AURI_JAVA=off
# Not after it ended by itself, nor where another screen reader runs.
Restart=on-failure
RestartPreventExitStatus={codes}
RestartSec=1
RestartSteps=5
RestartMaxDelaySec=30
# Auri says that it is alive once it reads; one that hangs is started again.
NotifyAccess=main
WatchdogSec=60
TimeoutStopSec=5
Slice=session.slice
NoNewPrivileges=yes
LimitCORE=0
"
    ))
}

/// What has GDM's session want the service.
const WANTED_TEXT: &str = "\
# Written by `auri login-screen enable`, removed by `auri login-screen disable`:
# GDM's login screen starts Auri as its screen reader.
[Unit]
Wants=auri-login-screen.service
";

/// Whether GDM's login screen starts Auri. A file emptied, or a link to
/// nothing, is how an administrator turns a unit off: then it does not.
pub fn used(root: &Path) -> Use {
    let holds = |file: &str, line: &str| std::fs::read_to_string(root.join(file)).is_ok_and(|text| text.lines().any(|l| l.trim().starts_with(line)));
    let there = |file: &str| root.join(file).symlink_metadata().is_ok();
    match (holds(UNIT, "ExecStart="), holds(WANTED, "Wants=auri-login-screen.service")) {
        (true, true) => Use::On(root.join(UNIT)),
        (false, true) if there(UNIT) => Use::Overridden(root.join(UNIT)),
        (true, false) if there(WANTED) => Use::Overridden(root.join(WANTED)),
        _ => Use::Off,
    }
}

/// Have GDM's login screen start `program` (fit for it, `fit_for_the_login_screen`).
pub fn enable(root: &Path, program: &Path) -> Result<(), String> {
    let unit = unit_text(program)?;
    install(root, &root.join(UNIT), &unit)?;
    install(root, &root.join(WANTED), WANTED_TEXT)
}

/// Have GDM's login screen start Auri no more.
pub fn disable(root: &Path) -> Result<(), String> {
    // First what wants it: the service alone is never started.
    let ours: [PathBuf; 2] = [root.join(WANTED), root.join(UNIT)];
    for file in &ours {
        match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("{} could not be removed: {e}", file.display())),
            _ => {}
        }
    }
    // The folder was made for Auri's file; one that holds another's stays.
    let _ = ours[0].parent().map(std::fs::remove_dir);
    Ok(())
}

#[cfg(test)]
#[path = "login_gdm_tests.rs"]
mod tests;
