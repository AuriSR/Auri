//! The login screens Auri can be the screen reader of, taken together: the
//! GTK greeter of LightDM (`login_screen_files`) and GDM's (`login_gdm`).
//! What is asked for is done for each that is installed, as a computer may
//! have both and change between them. Turned off, Auri is taken out of each,
//! installed or not, so that none starts it when it is installed again.

use crate::login_gdm as gdm;
use crate::login_screen_files::{self as files, Use};
use std::path::Path;

pub const NOT_SUPPORTED: &str =
    "Auri can be the screen reader of the login screens of GDM and of LightDM with its GTK greeter, and neither is installed here";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Greeter {
    Gdm,
    LightDm,
}

const ALL: [Greeter; 2] = [Greeter::Gdm, Greeter::LightDm];

impl Greeter {
    fn name(self) -> &'static str {
        match self {
            Greeter::Gdm => "GDM's login screen",
            Greeter::LightDm => "LightDM's login screen",
        }
    }

    fn installed(self, root: &Path) -> bool {
        match self {
            Greeter::Gdm => gdm::installed(root),
            Greeter::LightDm => files::greeter_installed(root),
        }
    }

    fn used(self, root: &Path) -> Use {
        match self {
            Greeter::Gdm => gdm::used(root),
            Greeter::LightDm => files::used(root),
        }
    }

    /// Auri's own file, which another may be read after.
    fn own_file(self) -> &'static str {
        match self {
            Greeter::Gdm => gdm::WANTED,
            Greeter::LightDm => files::DROP_IN,
        }
    }
}

fn installed(root: &Path) -> impl Iterator<Item = Greeter> + use<'_> {
    ALL.into_iter().filter(|g| g.installed(root))
}

/// Whether there is a login screen here that Auri can read.
pub fn any_installed(root: &Path) -> bool {
    installed(root).next().is_some()
}

/// Whether every login screen here that Auri can read starts it.
pub fn all_start_auri(root: &Path) -> bool {
    any_installed(root) && installed(root).all(|g| matches!(g.used(root), Use::On(_)))
}

/// Whether one of them starts it.
pub fn one_starts_auri(root: &Path) -> bool {
    ALL.into_iter().any(|g| matches!(g.used(root), Use::On(_)))
}

/// Have each login screen here start `program`; what was done, a line for
/// each. One that cannot does not keep the others from it.
pub fn enable(root: &Path, program: &Path) -> Result<String, String> {
    if !any_installed(root) {
        return Err(NOT_SUPPORTED.into());
    }
    let done = installed(root).map(|g| {
        let enabled = match g {
            Greeter::Gdm => gdm::enable(root, program),
            Greeter::LightDm => files::enable(root, program),
        };
        enabled.map(|()| format!("{} starts Auri ({}), from the next time it is shown.", g.name(), program.display()))
    });
    told(done.collect())
}

/// Have no login screen start Auri any more.
pub fn disable(root: &Path) -> Result<String, String> {
    let done = vec![gdm::disable(root), files::disable(root)];
    told(done.into_iter().map(|done| done.map(|()| String::new())).collect())?;
    Ok("The login screen does not start Auri.".into())
}

/// What was done, or, where something went wrong, that alone: in one line,
/// as the settings window shows the last line of it.
fn told(done: Vec<Result<String, String>>) -> Result<String, String> {
    let wrong: Vec<String> = done.iter().filter_map(|d| d.as_ref().err().cloned()).collect();
    if !wrong.is_empty() {
        return Err(wrong.join("; "));
    }
    Ok(done.into_iter().flatten().collect::<Vec<_>>().join("\n"))
}

/// Whether each login screen here starts Auri, a line for each, and with which settings.
pub fn status(root: &Path) -> String {
    if !any_installed(root) {
        return format!("{NOT_SUPPORTED}.");
    }
    let mut lines: Vec<String> = installed(root)
        .map(|g| match g.used(root) {
            Use::On(file) => format!("{} starts Auri ({}).", g.name(), file.display()),
            Use::Off => format!("{} does not start Auri.", g.name()),
            Use::Overridden(file) => {
                format!("{} does not start Auri: {} says otherwise, after {}.", g.name(), file.display(), root.join(g.own_file()).display())
            }
        })
        .collect();
    if one_starts_auri(root) {
        let settings = root.join(files::SETTINGS_DIR).join("config.toml");
        lines.push(match settings.is_file() {
            true => format!("Auri has the settings in {} there.", settings.display()),
            false => "Auri has its default settings there.".into(),
        });
    }
    lines.join("\n")
}

#[cfg(test)]
#[path = "login_greeters_tests.rs"]
mod tests;
