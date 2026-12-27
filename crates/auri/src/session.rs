//! What kind of session Auri runs in: where its keys come from depends on it.
//!
//! In an X11 session the X server gives Auri its keys. In a Wayland session
//! no program is given the keys of another: they come from Auri's key
//! helper, below the compositor (docs/developer/keyboard-input.md). Told from the
//! environment and the file system alone, without connecting to anything: a
//! connection to an X server that is only there for old programs would
//! start it on some desktops, and would see the keys of those programs only.

use std::path::{Path, PathBuf};

/// The display server of the session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Display {
    /// An X server, named as `DISPLAY` names it.
    X11(String),
    Wayland,
    /// Neither: a console, a service.
    None,
}

/// The desktop, as far as Auri treats desktops differently: where the
/// keyboard layout in use is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Desktop {
    Gnome,
    Kde,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub display: Display,
    pub desktop: Desktop,
}

impl Session {
    /// The session Auri was started in.
    pub fn detect() -> Session {
        Session::of(&|name| std::env::var(name).ok().filter(|v| !v.is_empty()), &is_socket)
    }

    /// The session an environment describes. `variable` reads a variable
    /// that is set to something; `socket` says whether a path is a socket.
    pub fn of(variable: &dyn Fn(&str) -> Option<String>, socket: &dyn Fn(&Path) -> bool) -> Session {
        let x11 = variable("DISPLAY").map(Display::X11);
        let said = variable("XDG_SESSION_TYPE").map(|t| t.to_ascii_lowercase());
        let wayland_socket = variable("WAYLAND_DISPLAY").is_some_and(|name| {
            let path = PathBuf::from(&name);
            let path = if path.is_absolute() { Some(path) } else { variable("XDG_RUNTIME_DIR").map(|run| PathBuf::from(run).join(path)) };
            path.is_some_and(|p| socket(&p))
        });
        let display = match variable("AURI_SESSION_TYPE").map(|t| t.to_ascii_lowercase()).as_deref() {
            // Said outright, for a session that the rest would get wrong.
            Some("wayland") => Display::Wayland,
            Some("x11") => x11.unwrap_or(Display::None),
            _ => match (said.as_deref(), x11) {
                // An X11 session stays one with a compositor nested in it.
                (Some("x11"), Some(x11)) => x11,
                _ if wayland_socket => Display::Wayland,
                (Some("wayland"), _) => Display::Wayland,
                (_, Some(x11)) => x11,
                (_, None) => Display::None,
            },
        };
        let named = variable("XDG_CURRENT_DESKTOP").unwrap_or_default().to_ascii_lowercase();
        let is = |desktop: &str| named.split(':').any(|part| part == desktop);
        let desktop = if is("gnome") {
            Desktop::Gnome
        } else if is("kde") {
            Desktop::Kde
        } else {
            Desktop::Other
        };
        Session { display, desktop }
    }

    pub fn is_wayland(&self) -> bool {
        self.display == Display::Wayland
    }
}

fn is_socket(path: &Path) -> bool {
    use std::os::unix::fs::FileTypeExt;
    std::fs::metadata(path).is_ok_and(|m| m.file_type().is_socket())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(variables: &[(&str, &str)], sockets: &[&str]) -> Session {
        let variable = |name: &str| variables.iter().find(|(n, _)| *n == name).map(|(_, v)| v.to_string());
        let socket = |path: &Path| sockets.iter().any(|s| Path::new(s) == path);
        Session::of(&variable, &socket)
    }

    #[test]
    fn a_wayland_session_is_one_also_with_an_x_server_for_old_programs() {
        let run = ("XDG_RUNTIME_DIR", "/run/user/1000");
        let s = session(&[run, ("WAYLAND_DISPLAY", "wayland-0"), ("DISPLAY", ":0"), ("XDG_SESSION_TYPE", "wayland")], &["/run/user/1000/wayland-0"]);
        assert_eq!(s.display, Display::Wayland);
        // The name of a socket somewhere else.
        assert!(session(&[("WAYLAND_DISPLAY", "/tmp/w/wayland-1")], &["/tmp/w/wayland-1"]).is_wayland());
        // The session says so, also before the compositor's socket is there.
        assert!(session(&[("XDG_SESSION_TYPE", "wayland")], &[]).is_wayland());
    }

    #[test]
    fn an_x11_session_is_one_also_with_a_compositor_nested_in_it() {
        let nested = [("XDG_RUNTIME_DIR", "/run/user/1000"), ("WAYLAND_DISPLAY", "wayland-1"), ("DISPLAY", ":0"), ("XDG_SESSION_TYPE", "x11")];
        assert_eq!(session(&nested, &["/run/user/1000/wayland-1"]).display, Display::X11(":0".into()));
        assert_eq!(session(&[("DISPLAY", ":1")], &[]).display, Display::X11(":1".into()));
        // A name left behind by a session that is gone is no compositor.
        assert_eq!(
            session(&[("XDG_RUNTIME_DIR", "/run/user/1000"), ("WAYLAND_DISPLAY", "wayland-0"), ("DISPLAY", ":0")], &[]).display,
            Display::X11(":0".into())
        );
        assert_eq!(session(&[], &[]).display, Display::None);
    }

    #[test]
    fn what_is_said_outright_counts() {
        assert!(session(&[("AURI_SESSION_TYPE", "wayland"), ("DISPLAY", ":0"), ("XDG_SESSION_TYPE", "x11")], &[]).is_wayland());
        let x11 = [("AURI_SESSION_TYPE", "x11"), ("DISPLAY", ":0"), ("XDG_SESSION_TYPE", "wayland")];
        assert_eq!(session(&x11, &[]).display, Display::X11(":0".into()));
        assert_eq!(session(&[("AURI_SESSION_TYPE", "x11")], &[]).display, Display::None);
    }

    #[test]
    fn the_desktop_is_told_by_its_name() {
        assert_eq!(session(&[("XDG_CURRENT_DESKTOP", "ubuntu:GNOME")], &[]).desktop, Desktop::Gnome);
        assert_eq!(session(&[("XDG_CURRENT_DESKTOP", "KDE")], &[]).desktop, Desktop::Kde);
        assert_eq!(session(&[("XDG_CURRENT_DESKTOP", "sway")], &[]).desktop, Desktop::Other);
        assert_eq!(session(&[], &[]).desktop, Desktop::Other);
    }
}
