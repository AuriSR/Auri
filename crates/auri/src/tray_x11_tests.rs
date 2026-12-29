//! Old icons on an X server of the test's own, with the test as the panel and as the programs.
use super::*;
use crate::own_display::OwnDisplay;
use x11rb::protocol::xproto::{CreateWindowAux, EventMask, PropMode, WindowClass};
use x11rb::protocol::Event;
use x11rb::wrapper::ConnectionExt as _;

struct Program {
    conn: RustConnection,
    root: Window,
}

impl Program {
    fn on(display: &OwnDisplay) -> Program {
        let (conn, screen) = x11rb::connect(Some(&display.name)).unwrap();
        let root = conn.setup().roots[screen].root;
        Program { conn, root }
    }

    /// A window in `parent`, shown.
    fn window(&self, parent: Window, (x, y, width, height): (i16, i16, u16, u16)) -> Window {
        let window = self.conn.generate_id().unwrap();
        let looks = CreateWindowAux::new().override_redirect(1).event_mask(EventMask::BUTTON_PRESS);
        self.conn.create_window(0, window, parent, x, y, width, height, 0, WindowClass::INPUT_OUTPUT, 0, &looks).unwrap();
        self.conn.map_window(window).unwrap();
        self.conn.sync().unwrap();
        window
    }

    /// A window as programs give them to a tray.
    fn icon(&self, parent: Window, x: i16, title: &str) -> Window {
        let window = self.window(parent, (x, 0, 20, 20));
        let info = atom(&self.conn, "_XEMBED_INFO").unwrap();
        self.conn.change_property32(PropMode::REPLACE, window, info, info, &[0, 1]).unwrap();
        self.conn.change_property8(PropMode::REPLACE, window, AtomEnum::WM_NAME, AtomEnum::STRING, title.as_bytes()).unwrap();
        self.conn.change_property8(PropMode::REPLACE, window, AtomEnum::WM_CLASS, AtomEnum::STRING, b"mail\0Mail Program\0").unwrap();
        self.conn.sync().unwrap();
        window
    }

    /// The buttons that were pressed on the windows of this program.
    fn pressed(&self) -> Vec<(Window, u8)> {
        self.conn.sync().unwrap();
        let mut pressed = Vec::new();
        while let Some(event) = self.conn.poll_for_event().unwrap() {
            if let Event::ButtonPress(press) = event {
                pressed.push((press.event, press.detail));
            }
        }
        pressed
    }
}

/// A panel with room for icons at the bottom of the screen, which says that it is the tray.
fn panel(display: &OwnDisplay) -> (Program, Window) {
    let panel = Program::on(display);
    let bar = panel.window(panel.root, (0, 440, 640, 40));
    let selection = atom(&panel.conn, "_NET_SYSTEM_TRAY_S0").unwrap();
    panel.conn.set_selection_owner(bar, selection, CURRENT_TIME).unwrap();
    panel.conn.sync().unwrap();
    (panel, bar)
}

fn listed(display: &OwnDisplay) -> Vec<(Window, String)> {
    icons(Some(&display.name)).into_iter().map(|icon| (icon.window, icon.name)).collect()
}

#[test]
fn the_icons_a_panel_took_in_are_found_and_nothing_else_that_lies_in_a_window() {
    let Some(display) = OwnDisplay::start() else { return };
    let (program, other) = (Program::on(&display), Program::on(&display));
    assert!(!is_there(Some(&display.name)) && listed(&display).is_empty(), "there is no tray");
    let (panel, bar) = panel(&display);
    assert!(is_there(Some(&display.name)));
    // Each icon lies in a window that the panel makes for it.
    let rooms = [0, 30, 60].map(|x| panel.window(bar, (x, 0, 20, 20)));
    let mail = program.icon(rooms[0], 0, "Mail, 3 new");
    let unnamed = program.icon(rooms[1], 0, "");
    let hidden = program.icon(rooms[2], 0, "Hidden");
    program.conn.unmap_window(hidden).unwrap();
    program.conn.sync().unwrap();
    // A part of another program that lies in a third one's window, and a plain window in the panel.
    program.icon(other.window(other.root, (0, 0, 100, 100)), 0, "Not in the tray");
    program.window(bar, (90, 0, 20, 20));
    assert_eq!(listed(&display), [(mail, "Mail, 3 new".into()), (unnamed, "Mail Program".into())]);
}

#[test]
fn an_icon_is_clicked_where_it_is_and_only_when_nothing_lies_over_it() {
    let Some(display) = OwnDisplay::start() else { return };
    let (panel, bar) = panel(&display);
    let (program, cover) = (Program::on(&display), Program::on(&display));
    let icon = program.icon(panel.window(bar, (300, 10, 20, 20)), 0, "Mail");
    let press_until = |how, until| press(Some(&display.name), icon, how, until);
    let press = |how| press_until(how, Instant::now() + Duration::from_secs(10));
    assert!(press(TrayPress::Left) && press(TrayPress::Right) && press(TrayPress::LeftDouble));
    assert_eq!(program.pressed(), [1, 3, 1, 1].map(|button| (icon, button)));
    // What the first click of two opens over the icon is not clicked.
    let mut opened = 0;
    let open = || opened = cover.window(cover.root, (200, 400, 300, 80));
    server(Some(&display.name)).unwrap().press(icon, TrayPress::LeftDouble, Instant::now() + Duration::from_secs(10), open).unwrap();
    assert_eq!(program.pressed(), [(icon, 1)]);
    assert!(cover.pressed().is_empty());
    cover.conn.destroy_window(opened).unwrap();
    cover.conn.sync().unwrap();
    // The window of the list goes only a moment after the user chose.
    let over = cover.window(cover.root, (200, 400, 300, 80));
    let pointer = || cover.conn.query_pointer(cover.root).unwrap().reply().map(|at| (at.root_x, at.root_y)).unwrap();
    let away = || {
        program.conn.warp_pointer(x11rb::NONE, program.root, 0, 0, 0, 0, 5, 7).unwrap();
        program.conn.sync().unwrap();
    };
    away();
    std::thread::scope(|both| {
        let pressed = both.spawn(|| press(TrayPress::Left));
        // It has tried by the time the pointer is there.
        let until = Instant::now() + Duration::from_secs(10);
        while pointer() != (310, 460) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        cover.conn.destroy_window(over).unwrap();
        cover.conn.sync().unwrap();
        assert!(pressed.join().unwrap());
    });
    assert_eq!(program.pressed(), [(icon, 1)]);
    // One that stays is not clicked in its place, and the pointer goes back to where it was.
    away();
    let lies_over = cover.window(cover.root, (200, 400, 300, 80));
    assert!(!press(TrayPress::Left));
    assert_eq!(pointer(), (5, 7));
    assert!(program.pressed().is_empty() && cover.pressed().is_empty());
    // Nor one that is asked for too late, though nothing lies over it.
    cover.conn.destroy_window(lies_over).unwrap();
    cover.conn.sync().unwrap();
    assert!(!press_until(TrayPress::Left, Instant::now()));
    assert!(program.pressed().is_empty());
    // The icon is gone, and so is its number.
    program.conn.destroy_window(icon).unwrap();
    program.conn.sync().unwrap();
    assert!(!press(TrayPress::Left));
}

#[test]
fn the_parts_of_a_panel_are_none_of_its_icons() {
    let of_a_panel = |program: &str| is_a_panels(std::path::Path::new(program));
    assert!(of_a_panel("/usr/lib/mate-panel/clock-applet") && of_a_panel("/usr/lib/x86_64-linux-gnu/xfce4/panel/wrapper-2.0"));
    assert!(!of_a_panel("/usr/bin/nm-applet") && !of_a_panel("/usr/bin/mate-volume-control-status-icon"));
}
