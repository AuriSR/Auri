//! The active window followed on the display of the isolated session, with
//! the test as the window manager: it makes the windows and says which is
//! active. Not where another window manager runs, which would say so itself.
use super::*;
use std::sync::{Arc, Mutex};
use x11rb::protocol::xproto::{CreateWindowAux, PropMode, WindowClass};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

/// The display of the isolated session, when it has no window manager.
fn display() -> Option<(RustConnection, Window)> {
    std::env::var_os("AURI_E2E_ROOT")?;
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots[screen].root;
    let check = conn.intern_atom(false, b"_NET_SUPPORTING_WM_CHECK").ok()?.reply().ok()?.atom;
    let managed = conn.get_property(false, root, check, AtomEnum::WINDOW, 0, 1).ok()?.reply().ok()?.value_len > 0;
    (!managed).then_some((conn, root))
}

fn atom(conn: &RustConnection, name: &str) -> Atom {
    conn.intern_atom(false, name.as_bytes()).unwrap().reply().unwrap().atom
}

/// A window of an application, mapped, titled, of process `pid`.
fn window(conn: &RustConnection, root: Window, title: &str, pid: Option<u32>) -> Window {
    let w = conn.generate_id().unwrap();
    conn.create_window(0, w, root, 0, 0, 200, 100, 0, WindowClass::INPUT_OUTPUT, 0, &CreateWindowAux::new()).unwrap();
    retitle(conn, w, title);
    if let Some(pid) = pid {
        conn.change_property32(PropMode::REPLACE, w, atom(conn, "_NET_WM_PID"), AtomEnum::CARDINAL, &[pid]).unwrap();
    }
    conn.map_window(w).unwrap();
    conn.sync().unwrap();
    w
}

fn retitle(conn: &RustConnection, w: Window, title: &str) {
    conn.change_property8(PropMode::REPLACE, w, atom(conn, "_NET_WM_NAME"), atom(conn, "UTF8_STRING"), title.as_bytes()).unwrap();
    conn.sync().unwrap();
}

fn activate(conn: &RustConnection, root: Window, w: Window) {
    conn.change_property32(PropMode::REPLACE, root, atom(conn, "_NET_ACTIVE_WINDOW"), AtomEnum::WINDOW, &[w]).unwrap();
    conn.sync().unwrap();
}

async fn heard(rx: &mut UnboundedReceiver<XNews>) -> XNews {
    tokio::time::timeout(Duration::from_secs(5), rx.recv()).await.expect("the watcher tells").expect("the watcher runs")
}

fn active(news: XNews) -> Option<Active> {
    match news {
        XNews::Active(window, _) => window,
        other => panic!("not an active window: {other:?}"),
    }
}

#[tokio::test]
async fn the_active_window_its_title_and_its_going_are_told() {
    let Some((conn, root)) = display() else { return };
    activate(&conn, root, 0);
    let (tx, mut rx) = mpsc::unbounded_channel();
    std::thread::spawn(move || follow_x(None, tx));
    assert_eq!(active(heard(&mut rx).await), None, "nothing is active at first");
    let mpv = window(&conn, root, "video.mkv - mpv", Some(4242));
    activate(&conn, root, mpv);
    assert_eq!(active(heard(&mut rx).await), Some(Active { id: mpv, title: "video.mkv - mpv".into(), pid: Some(4242), client: maker_of(&conn, mpv) }));
    retitle(&conn, mpv, "next.mkv - mpv");
    assert_eq!(heard(&mut rx).await, XNews::Title { id: mpv, title: "next.mkv - mpv".into() });
    // The desktop's own window is none of an application's.
    let desktop = window(&conn, root, "Desktop", Some(1));
    conn.change_property32(PropMode::REPLACE, desktop, atom(&conn, "_NET_WM_WINDOW_TYPE"), AtomEnum::ATOM, &[atom(&conn, "_NET_WM_WINDOW_TYPE_DESKTOP")]).unwrap();
    activate(&conn, root, desktop);
    assert_eq!(active(heard(&mut rx).await), None);
    // A title of a window no longer active is not followed.
    retitle(&conn, mpv, "third.mkv - mpv");
    activate(&conn, root, mpv);
    assert_eq!(active(heard(&mut rx).await).map(|w| w.title), Some("third.mkv - mpv".into()));
    // The window closes, and the property still names it: nothing is active.
    conn.unmap_window(mpv).unwrap();
    conn.sync().unwrap();
    assert_eq!(active(heard(&mut rx).await), None);
    activate(&conn, root, 0);
    assert_eq!(active(heard(&mut rx).await), None);
    // Under gamescope: the window it shows, of the process its list names (the window names none).
    let game = window(&conn, root, "Game", None);
    let (focused, focusable) = (atom(&conn, "GAMESCOPE_FOCUSED_WINDOW"), atom(&conn, "GAMESCOPE_FOCUSABLE_WINDOWS"));
    conn.change_property32(PropMode::REPLACE, root, focusable, AtomEnum::CARDINAL, &[game, 769, 5150]).unwrap();
    conn.change_property32(PropMode::REPLACE, root, focused, AtomEnum::CARDINAL, &[game]).unwrap();
    conn.sync().unwrap();
    assert_eq!(active(heard(&mut rx).await), Some(Active { id: game, title: "Game".into(), pid: Some(5150), client: maker_of(&conn, game) }));
    conn.change_property32(PropMode::REPLACE, root, focused, AtomEnum::CARDINAL, &[0]).unwrap();
    conn.sync().unwrap();
    assert_eq!(active(heard(&mut rx).await), None, "gamescope shows no window");
    conn.delete_property(root, focused).unwrap();
    conn.delete_property(root, focusable).unwrap();
    conn.sync().unwrap();
}

fn applications(on_bus: &[u32]) -> (Applications, Arc<Mutex<u32>>) {
    let on_bus = on_bus.to_vec();
    let asked = Arc::new(Mutex::new(0));
    let count = asked.clone();
    let look: Applications = Box::new(move || {
        *count.lock().unwrap() += 1;
        let on_bus = on_bus.clone();
        Box::pin(async move { on_bus })
    });
    (look, asked)
}

fn plain(news: Option<HostNews>) -> Option<(u32, String)> {
    match news.expect("the state owner is told") {
        HostNews::PlainWindow(window) => window.map(|w| (w.id, w.title)),
        other => panic!("not a plain window: {other:?}"),
    }
}

#[tokio::test]
async fn a_window_is_plain_when_no_application_on_the_bus_is_of_its_process_a_moment_after() {
    let (x, from_x) = mpsc::unbounded_channel();
    let (news, mut told) = mpsc::unbounded_channel();
    let (look, asked) = applications(&[100]);
    tokio::spawn(tell(from_x, news, look, Box::new(|_| {})));
    let window = |id, title: &str, pid| XNews::Active(Some(Active { id, title: title.into(), pid: Some(pid), client: None }), Instant::now());
    // Of a process with an application on the bus: not plain.
    x.send(window(1, "Editor", 100)).unwrap();
    assert_eq!(plain(told.recv().await), None);
    // And it is the one whose application holds the keyboard.
    assert_eq!(front(), Some(Front::Of(vec![100])));
    // Of another: plain, with the title it had by then.
    x.send(window(2, "Game", 200)).unwrap();
    x.send(XNews::Title { id: 2, title: "Game - level 1".into() }).unwrap();
    assert_eq!(plain(told.recv().await), Some((2, "Game - level 1".into())));
    assert_eq!(front(), Some(Front::Of(Vec::new())));
    // Switched away before the moment was up: only the last is looked at.
    let before = *asked.lock().unwrap();
    x.send(window(3, "First", 300)).unwrap();
    x.send(window(4, "Second", 400)).unwrap();
    assert_eq!(plain(told.recv().await), Some((4, "Second".into())));
    assert_eq!(*asked.lock().unwrap(), before + 1);
    // Auri's own, one without a process, and none at all: none is plain.
    x.send(window(5, "Auri", std::process::id())).unwrap();
    assert_eq!(plain(told.recv().await), None);
    x.send(XNews::Active(Some(Active { id: 6, title: "Unknown".into(), pid: None, client: None }), Instant::now())).unwrap();
    assert_eq!(plain(told.recv().await), None);
    x.send(XNews::Active(None, Instant::now())).unwrap();
    assert_eq!(plain(told.recv().await), None);
    // A new title of the active window is told as it is.
    x.send(XNews::Title { id: 4, title: "Second, renamed".into() }).unwrap();
    assert_eq!(told.recv().await, Some(HostNews::PlainWindowTitle { id: 4, title: "Second, renamed".into() }));
}

#[test]
fn an_application_holds_the_keyboard_only_where_the_x_server_says_its_window_is_in_front() {
    let editor = |pid: u32| pid == 100;
    // No X server followed (Wayland): nothing is said.
    assert_eq!(holds_keyboard(None, editor), None);
    // Another window just became active, whose it is not known yet: not this one's.
    assert_eq!(holds_keyboard(Some(&Front::Pending), editor), Some(false));
    assert_eq!(holds_keyboard(Some(&Front::Of(vec![100, 101])), editor), Some(true));
    // Another application's window, a password dialog's, is in front.
    assert_eq!(holds_keyboard(Some(&Front::Of(vec![300])), editor), Some(false));
    // A window of no application known (a sandbox's): nothing is said.
    assert_eq!(holds_keyboard(Some(&Front::Of(Vec::new())), editor), None);
}

#[test]
fn a_program_that_hid_its_window_is_told_from_the_one_in_front() {
    let window = |pid, client| Active { id: 1, title: String::new(), pid, client };
    let mine = std::process::id();
    // Nothing is known of what is in front: nobody is told to be behind it.
    set_processes(None);
    assert!(!another_in_front(mine));
    // Another program's window, whose number is that of no process here (a sandbox's), and the program that made it.
    set_processes(Some(&window(Some(1), None)));
    assert!(another_in_front(mine));
    // This one's own, by either of the two.
    set_processes(Some(&window(Some(1), Some(mine))));
    assert!(!another_in_front(mine));
    set_processes(None);
}

#[test]
fn gamescope_names_the_process_of_a_window_it_may_show() {
    // Window, application, process: one after the other.
    let triples = [0x40_0001, 7, 1234, 0x60_0003, 0, 0, 0x80_0005, 9, 5678];
    assert_eq!(gamescope_process(&triples, 0x80_0005), Some(5678));
    assert_eq!(gamescope_process(&triples, 0x40_0001), Some(1234));
    assert_eq!(gamescope_process(&triples, 0x60_0003), None, "a process of 0 is not known");
    assert_eq!(gamescope_process(&triples, 0x99), None);
    assert_eq!(gamescope_process(&triples[..4], 0x60_0003), None, "a triple cut short is not read");
}

#[test]
fn a_windows_corner_is_where_it_lies_on_the_screen_inside_another() {
    let Some((conn, root)) = display() else { return };
    // A virtual desktop of Wine's: a window placed on the screen, its programs' windows inside it.
    let desktop = conn.generate_id().unwrap();
    conn.create_window(0, desktop, root, 240, 130, 400, 300, 0, WindowClass::INPUT_OUTPUT, 0, &CreateWindowAux::new()).unwrap();
    let inside = conn.generate_id().unwrap();
    conn.create_window(0, inside, desktop, 15, 20, 100, 50, 0, WindowClass::INPUT_OUTPUT, 0, &CreateWindowAux::new()).unwrap();
    conn.map_window(desktop).unwrap();
    conn.map_window(inside).unwrap();
    conn.sync().unwrap();
    assert_eq!(corner_of(desktop), Some((240, 130)));
    assert_eq!(corner_of(inside), Some((255, 150)));
    assert_eq!(corner_of(0x7fff_fff0), None, "no such window");
    conn.destroy_window(desktop).unwrap();
    conn.sync().unwrap();
}
