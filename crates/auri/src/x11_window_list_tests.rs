//! The open windows of an X server of the test's own, with the test as the window manager.
use super::*;
use crate::own_display::OwnDisplay;
use x11rb::protocol::xproto::{ChangeWindowAttributesAux, CreateWindowAux, PropMode, WindowClass};
use x11rb::protocol::Event;
use x11rb::wrapper::ConnectionExt as _;

#[test]
fn the_windows_of_a_taskbar_are_listed_and_one_is_gone_to() {
    let Some(display) = OwnDisplay::start() else { return };
    let (conn, root) = connect(Some(&display.name)).unwrap();
    assert_eq!(windows(Some(&display.name)), None, "no window manager tells which windows are open");
    let named = |name: &str| atom(&conn, name).unwrap();
    let window = |title: &str, property: &str, value: &str| {
        let window = conn.generate_id().unwrap();
        conn.create_window(0, window, root, 0, 0, 50, 50, 0, WindowClass::INPUT_OUTPUT, 0, &CreateWindowAux::new()).unwrap();
        conn.change_property8(PropMode::REPLACE, window, named("_NET_WM_NAME"), named("UTF8_STRING"), title.as_bytes()).unwrap();
        conn.change_property8(PropMode::REPLACE, window, AtomEnum::WM_CLASS, AtomEnum::STRING, b"x\0Editor\0").unwrap();
        conn.change_property32(PropMode::REPLACE, window, named(property), AtomEnum::ATOM, &[named(value)]).unwrap();
        window
    };
    let normal = ("_NET_WM_WINDOW_TYPE", "_NET_WM_WINDOW_TYPE_NORMAL");
    let all = [
        window("Çiçek.txt", normal.0, normal.1),
        window("Panel", "_NET_WM_WINDOW_TYPE", "_NET_WM_WINDOW_TYPE_DOCK"),
        window("Desktop", "_NET_WM_WINDOW_TYPE", "_NET_WM_WINDOW_TYPE_DESKTOP"),
        window("Notes", "_NET_WM_STATE", "_NET_WM_STATE_SKIP_TASKBAR"),
        window("", normal.0, normal.1),
    ];
    let unlisted = window("Not managed", normal.0, normal.1);
    conn.change_property32(PropMode::REPLACE, root, named("_NET_CLIENT_LIST"), AtomEnum::WINDOW, &all).unwrap();
    let heard = ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY);
    conn.change_window_attributes(root, &heard).unwrap();
    conn.sync().unwrap();
    let listed = windows(Some(&display.name)).unwrap();
    assert_eq!(listed.iter().map(|w| (w.id, w.title.as_str())).collect::<Vec<_>>(), [(all[0], "Çiçek.txt"), (all[4], "Editor")]);
    std::thread::scope(|both| {
        let gone_to = both.spawn(|| activate(Some(&display.name), all[4]));
        let asked = loop {
            if let Event::ClientMessage(message) = conn.wait_for_event().unwrap() {
                break message;
            }
        };
        assert_eq!((asked.window, asked.type_, asked.data.as_data32()[0]), (all[4], named("_NET_ACTIVE_WINDOW"), FROM_A_PAGER));
        conn.change_property32(PropMode::REPLACE, root, named("_NET_ACTIVE_WINDOW"), AtomEnum::WINDOW, &[all[4]]).unwrap();
        conn.sync().unwrap();
        assert!(gone_to.join().unwrap());
    });
    assert!(!activate(Some(&display.name), unlisted), "only a window that is listed");
}
