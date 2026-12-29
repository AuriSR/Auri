//! The tray icons of the older protocol: X11 windows that the panel puts into
//! windows of its own (the System Tray and XEmbed specifications). They say
//! nothing to other programs but their title, so one is pressed as the user
//! would: with the pointer on it.

use super::{program_of, sayable};
use auri_protocol::TrayPress;
use std::time::{Duration, Instant};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::res::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt as _, MapState, Window, MOTION_NOTIFY_EVENT};
use x11rb::protocol::xtest::{self, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;
use x11rb::CURRENT_TIME;

/// How long the window of the list may take to go from over the icon.
const UNCOVERED: Duration = Duration::from_secs(1);
const LOOK_EVERY: Duration = Duration::from_millis(50);
/// The most windows that are looked at, and the deepest.
const MOST_WINDOWS: usize = 10_000;
const DEEPEST: usize = 16;
/// Programs that pass icons on between the two protocols: theirs are listed as the others are.
const PROXIES: [&str; 2] = ["xembedsniproxy", "snixembed"];

pub(super) struct Icon {
    pub(super) window: Window,
    pub(super) name: String,
}

struct Server {
    conn: RustConnection,
    root: Window,
    /// The window that says it is the tray.
    tray: Window,
}

fn atom(conn: &RustConnection, name: &str) -> Option<Atom> {
    Some(conn.intern_atom(false, name.as_bytes()).ok()?.reply().ok()?.atom)
}

/// The X server, when there is a tray on it.
fn server(display: Option<&str>) -> Option<Server> {
    let (conn, screen) = x11rb::connect(display).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    let tray = conn.get_selection_owner(atom(&conn, &format!("_NET_SYSTEM_TRAY_S{screen}"))?).ok()?.reply().ok()?.owner;
    (tray != 0).then_some(Server { conn, root, tray })
}

pub(super) fn is_there(display: Option<&str>) -> bool {
    server(display).is_some()
}

impl Server {
    /// Which connection to the X server made a window.
    fn client(&self, window: Window) -> u32 {
        window & !self.conn.setup().resource_id_mask
    }

    /// The program that made a window, as the X server knows it.
    fn pid(&self, window: Window) -> Option<u32> {
        self.conn.extension_information(res::X11_EXTENSION_NAME).ok().flatten()?;
        let asked = res::ClientIdSpec { client: window, mask: res::ClientIdMask::LOCAL_CLIENT_PID };
        let answer = self.conn.res_query_client_ids(&[asked]).ok()?.reply().ok()?;
        answer.ids.first()?.value.first().copied().filter(|pid| *pid != 0)
    }

    fn property(&self, window: Window, name: Atom, kind: impl Into<Atom>) -> Option<Vec<u8>> {
        let answer = self.conn.get_property(false, window, name, kind, 0, 256).ok()?.reply().ok()?;
        (answer.type_ != u32::from(AtomEnum::NONE)).then_some(answer.value)
    }

    /// The windows a panel took in as icons: in a window of the tray's
    /// program lies one of another program that can be taken in.
    fn taken_in(&self) -> Vec<Window> {
        let Some(embedded) = atom(&self.conn, "_XEMBED_INFO") else { return Vec::new() };
        let tray = self.client(self.tray);
        let (mut level, mut found, mut looked_at) = (vec![self.root], Vec::new(), 0);
        for _ in 0..DEEPEST {
            // The questions about a whole level go together: there may be hundreds of windows.
            let asked: Vec<_> = level.iter().filter_map(|w| self.conn.query_tree(*w).ok()).collect();
            let children: Vec<(Window, Window)> = asked
                .into_iter()
                .filter_map(|asked| asked.reply().ok())
                .flat_map(|tree| tree.children.into_iter().map(move |child| (tree.parent, child)).collect::<Vec<_>>())
                .collect();
            looked_at += children.len();
            if children.is_empty() || looked_at > MOST_WINDOWS {
                break;
            }
            level = children.iter().map(|(_, child)| *child).collect();
            let candidates: Vec<Window> = level.iter().copied().filter(|w| self.client(*w) != tray).collect();
            let asked: Vec<_> =
                candidates.into_iter().filter_map(|w| Some((w, self.conn.get_property(false, w, embedded, AtomEnum::ANY, 0, 2).ok()?))).collect();
            for (window, asked) in asked {
                let is_embedded = asked.reply().is_ok_and(|info| info.type_ != u32::from(AtomEnum::NONE));
                if is_embedded && self.parent(window).is_some_and(|parent| self.client(parent) == tray) && self.on_screen(window) {
                    found.push(window);
                }
            }
        }
        found
    }

    fn parent(&self, window: Window) -> Option<Window> {
        Some(self.conn.query_tree(window).ok()?.reply().ok()?.parent)
    }

    fn on_screen(&self, window: Window) -> bool {
        self.conn.get_window_attributes(window).ok().and_then(|c| c.reply().ok()).is_some_and(|a| a.map_state == MapState::VIEWABLE)
    }

    fn name(&self, window: Window, pid: Option<u32>) -> Option<String> {
        let written = |bytes: Vec<u8>| sayable(&String::from_utf8_lossy(&bytes));
        let title = || {
            let name = self.property(window, atom(&self.conn, "_NET_WM_NAME")?, atom(&self.conn, "UTF8_STRING")?)?;
            written(name)
        };
        // Older programs write theirs in Latin-1.
        let plain = || sayable(&self.property(window, AtomEnum::WM_NAME.into(), AtomEnum::ANY)?.into_iter().map(char::from).collect::<String>());
        // The class is two texts: the instance, and the program.
        let class = || written(self.property(window, AtomEnum::WM_CLASS.into(), AtomEnum::STRING)?.split(|b| *b == 0).nth(1)?.to_vec());
        title().or_else(plain).or_else(class).or_else(|| program_of(pid?))
    }

    fn icons(&self) -> Vec<Icon> {
        let passes_on = |pid: Option<u32>| pid.and_then(program_of).is_some_and(|program| PROXIES.contains(&program.as_str()));
        if passes_on(self.pid(self.tray)) {
            return Vec::new();
        }
        let icons = self.taken_in().into_iter().filter_map(|window| {
            let pid = self.pid(window);
            if passes_on(pid) || pid.is_some_and(is_of_a_panel) {
                return None;
            }
            Some(Icon { window, name: self.name(window, pid)? })
        });
        icons.collect()
    }

    /// Whether `window` is what the pointer is on, all the way down from the root.
    fn under_pointer(&self, window: Window) -> bool {
        let mut at = self.root;
        for _ in 0..DEEPEST {
            match self.conn.query_pointer(at).ok().and_then(|c| c.reply().ok()).map(|p| p.child) {
                Some(child) if child == window => return true,
                Some(child) if child != 0 => at = child,
                _ => return false,
            }
        }
        false
    }

    fn move_pointer(&self, x: i16, y: i16) -> Option<()> {
        self.conn.xtest_fake_input(MOTION_NOTIFY_EVENT, 0, CURRENT_TIME, self.root, x, y, 0).ok()?;
        self.conn.get_input_focus().ok()?.reply().ok().map(|_| ())
    }

    /// `between` is the time from one click of a double one to the next.
    fn press(&self, window: Window, press: TrayPress, until: Instant, between: impl FnOnce()) -> Option<()> {
        self.conn.extension_information(xtest::X11_EXTENSION_NAME).ok().flatten()?;
        let size = self.conn.get_geometry(window).ok()?.reply().ok()?;
        let middle = |length: u16| i16::try_from(length / 2).unwrap_or(0);
        let at = self.conn.translate_coordinates(window, self.root, middle(size.width), middle(size.height)).ok()?.reply().ok()?;
        let before = self.conn.query_pointer(self.root).ok()?.reply().ok()?;
        let uncovered = until.min(Instant::now() + UNCOVERED);
        let mut moved = false;
        loop {
            if Instant::now() >= uncovered {
                // Something else is there: a click would be for that. Or nobody waits for it any more.
                if moved {
                    self.move_pointer(before.root_x, before.root_y)?;
                }
                return None;
            }
            self.move_pointer(at.dst_x, at.dst_y)?;
            moved = true;
            if self.under_pointer(window) && Instant::now() < until {
                break;
            }
            std::thread::sleep(LOOK_EVERY);
        }
        let click = || crate::agent_screen::press_at(&self.conn, self.root, (at.dst_x, at.dst_y), press == TrayPress::Right, false);
        click()?;
        if press == TrayPress::LeftDouble {
            between();
            // What the first click opened may lie over the icon by now, or the icon is gone: the second is not for that.
            if self.under_pointer(window) && Instant::now() < until {
                click()?;
            }
        }
        Some(())
    }
}

/// Whether a program is part of a desktop's panel: its clock or its menu may
/// be taken into the panel as the icons are.
fn is_of_a_panel(pid: u32) -> bool {
    let Ok(program) = std::fs::read_link(format!("/proc/{pid}/exe")) else { return false };
    is_a_panels(&program)
}

fn is_a_panels(program: &std::path::Path) -> bool {
    let folders = program.parent().into_iter().flat_map(|folder| folder.iter());
    folders.filter_map(|folder| folder.to_str()).any(|folder| folder.starts_with("mate-") || folder == "xfce4")
}

pub(super) fn icons(display: Option<&str>) -> Vec<Icon> {
    server(display).map(|server| server.icons()).unwrap_or_default()
}

/// Press an icon with the pointer, once no other window lies over it. False when it cannot be reached. It is not
/// pressed after `until`.
pub(super) fn press(display: Option<&str>, window: Window, press: TrayPress, until: Instant) -> bool {
    // The number of a window that is gone may be another's by now.
    let server = server(display).filter(|server| server.taken_in().contains(&window));
    server.and_then(|server| server.press(window, press, until, || std::thread::sleep(crate::agent_screen::BETWEEN_CLICKS))).is_some()
}

#[cfg(test)]
#[path = "tray_x11_tests.rs"]
mod tests;
