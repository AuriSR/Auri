//! The clipboard of an X11 session is read from the program that holds
//! it: a short text at once, a long one in pieces (the INCR transfer of the
//! ICCCM). The program is a stand-in on a connection of its own, on the
//! display of the test session; without one there is nothing to test.

use super::{wl_paste, x11_text};
use auri_core::ClipboardUnread;
use std::sync::mpsc;
use std::time::Duration;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConnectionExt as _, CreateWindowAux, EventMask, PropMode, Property, SelectionNotifyEvent, WindowClass,
    SELECTION_NOTIFY_EVENT,
};
use x11rb::protocol::Event;
use x11rb::wrapper::ConnectionExt as _;

/// Hold the clipboard of `display` with `text`, handed over in pieces of
/// `piece` bytes when one is given, for one request. Returns once it holds it.
fn hold(display: String, text: Vec<u8>, piece: Option<usize>) -> std::thread::JoinHandle<()> {
    let (ready, held) = mpsc::channel();
    let thread = std::thread::spawn(move || {
        let (conn, screen) = x11rb::connect(Some(&display)).unwrap();
        let root = conn.setup().roots[screen].root;
        let atom = |name: &[u8]| conn.intern_atom(false, name).unwrap().reply().unwrap().atom;
        let (clipboard, utf8, incr) = (atom(b"CLIPBOARD"), atom(b"UTF8_STRING"), atom(b"INCR"));
        let window = conn.generate_id().unwrap();
        conn.create_window(0, window, root, 0, 0, 1, 1, 0, WindowClass::INPUT_ONLY, 0, &CreateWindowAux::new()).unwrap();
        conn.set_selection_owner(window, clipboard, x11rb::CURRENT_TIME).unwrap();
        conn.sync().unwrap();
        ready.send(()).unwrap();
        let request = loop {
            if let Event::SelectionRequest(r) = conn.wait_for_event().unwrap() {
                break r;
            }
        };
        assert_eq!(request.target, utf8, "the text is asked for as UTF-8");
        let notify = |property| {
            let event = SelectionNotifyEvent {
                response_type: SELECTION_NOTIFY_EVENT,
                sequence: 0,
                time: request.time,
                requestor: request.requestor,
                selection: request.selection,
                target: request.target,
                property,
            };
            conn.send_event(false, request.requestor, EventMask::NO_EVENT, event).unwrap();
            // Done before the stand-in goes: the server may drop what a client that left still sent.
            conn.sync().unwrap();
        };
        let Some(piece) = piece else {
            conn.change_property8(PropMode::REPLACE, request.requestor, request.property, utf8, &text).unwrap();
            return notify(request.property);
        };
        conn.change_window_attributes(request.requestor, &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE)).unwrap();
        conn.change_property32(PropMode::REPLACE, request.requestor, request.property, incr, &[text.len() as u32]).unwrap();
        notify(request.property);
        // Each piece once the one before was taken; an empty one ends it.
        for chunk in text.chunks(piece).chain(std::iter::once(&[][..])) {
            loop {
                if let Event::PropertyNotify(p) = conn.wait_for_event().unwrap() {
                    if p.window == request.requestor && p.atom == request.property && p.state == Property::DELETE {
                        break;
                    }
                }
            }
            conn.change_property8(PropMode::REPLACE, request.requestor, request.property, utf8, chunk).unwrap();
            conn.sync().unwrap();
        }
    });
    held.recv_timeout(Duration::from_secs(5)).expect("the stand-in holds the clipboard");
    thread
}

/// The display of the isolated session alone: the clipboard of the user's own desktop is never taken.
fn display() -> Option<String> {
    std::env::var_os("AURI_E2E_ROOT")?;
    std::env::var("DISPLAY").ok().filter(|d| !d.is_empty())
}

/// One test: the clipboard of the display is one for every test.
#[test]
fn a_short_text_is_read_at_once_a_long_one_in_pieces_and_nobody_s_is_none() {
    let Some(display) = display() else {
        return eprintln!("not in the isolated session (e2e/harness/session.sh): the clipboard of X11 is not tested");
    };
    let holder = hold(display.clone(), "Merhaba, dünya".as_bytes().to_vec(), None);
    assert_eq!(x11_text(&display, Duration::from_secs(5)), Ok(Some("Merhaba, dünya".to_string())));
    holder.join().unwrap();

    let long: String = "çok uzun bir metin ".repeat(400);
    let holder = hold(display.clone(), long.as_bytes().to_vec(), Some(1000));
    assert_eq!(x11_text(&display, Duration::from_secs(5)), Ok(Some(long)));
    holder.join().unwrap();

    // The holder is gone: nobody holds the clipboard.
    assert_eq!(x11_text(&display, Duration::from_millis(300)), Ok(None));
}

#[tokio::test]
async fn that_there_is_no_text_is_told_from_a_clipboard_nobody_could_read() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("auri-paste-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // A stand-in that prints and ends as wl-paste does.
    let stands_in = |name: &str, does: &str| {
        let program = dir.join(name);
        std::fs::write(&program, format!("#!/bin/sh\n{does}\n")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        program
    };
    assert_eq!(wl_paste(stands_in("text", "printf 'a text'")).await, Ok(Some("a text".to_string())));
    assert_eq!(wl_paste(stands_in("nothing", "echo 'Nothing is copied' >&2; exit 1")).await, Ok(None));
    let picture = "echo 'Clipboard content is not available as requested type \"text\"' >&2; exit 1";
    assert_eq!(wl_paste(stands_in("picture", picture)).await, Ok(None));
    assert_eq!(wl_paste(stands_in("no-server", "echo 'Failed to connect to a Wayland server' >&2; exit 1")).await, Err(ClipboardUnread));
    assert_eq!(wl_paste(dir.join("not-installed")).await, Err(ClipboardUnread));
    std::fs::remove_dir_all(&dir).unwrap();
}
