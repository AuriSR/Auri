//! Where windows are on a Wayland desktop, asked of a desktop and of
//! programs made for the test. Without `dbus-daemon` each test says so and passes.

use super::*;

/// A key helper with a pointer: what was asked of it. The window in front is where the desktop says.
#[derive(Default)]
struct Pointer(Mutex<Vec<(u16, u16, auri_ax::PointerAction)>>, Option<auri_ax::Rect>);

impl wayland::WaylandDesktop for Pointer {
    fn front(&self) -> futures_util::future::BoxFuture<'_, Option<auri_ax::Rect>> {
        Box::pin(async { self.1 })
    }
    fn size(&self) -> futures_util::future::BoxFuture<'_, Option<(i32, i32)>> {
        Box::pin(async { None })
    }
    fn has_pointer(&self) -> bool {
        true
    }
    fn point(&self, x: u16, y: u16, action: auri_ax::PointerAction) -> futures_util::future::BoxFuture<'_, bool> {
        self.0.lock().unwrap().push((x, y, action));
        Box::pin(async { true })
    }
    fn press(&self, _button: auri_ax::PointerButton) -> futures_util::future::BoxFuture<'_, bool> {
        Box::pin(async { true })
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn on_wayland_gnome_shell_tells_where_the_window_in_front_is_and_how_large_the_desktop_is() {
    let panel = |name, parent, children| Object { role: 39, name, parent, children, states: vec![SHOWING], ..Default::default() };
    let objects = [
        ("/stage", Object { role: 69, name: "Main stage", children: vec!["/empty", "/desktop"], states: vec![SHOWING], ..Default::default() }),
        ("/empty", panel("", "/stage", vec![])),
        ("/desktop", panel("", "/stage", vec!["/windows", "/bar"])),
        ("/windows", panel("Window group", "/desktop", vec!["/back", "/below", "/front"])),
        ("/bar", panel("", "/desktop", vec![])),
        ("/back", panel("", "/windows", vec![])),
        ("/below", panel("X11 window", "/windows", vec![])),
        ("/front", panel("Wayland window", "/windows", vec![])),
    ];
    let Some(d) = Desktop::start("gnome-shell", "clutter", &objects).await else { return };
    let places = [
        ("/empty", Placed(0, 0, 0, 0, 0)),
        ("/desktop", Placed(0, 0, 1280, 800, 0)),
        ("/back", Placed(0, 0, 1280, 800, 0)),
        ("/below", Placed(310, 190, 788, 549, 0)),
        ("/front", Placed(249, 127, 782, 578, 0)),
    ];
    for (path, place) in places {
        d.application.object_server().at(path, place).await.unwrap();
    }
    assert_eq!(d.provider.wayland_size().await, None, "not a Wayland session");
    let pointer = Arc::new(Pointer::default());
    d.provider.on_wayland(pointer.clone());
    assert_eq!(d.provider.wayland_size().await, Some((1280, 800)));
    assert_eq!(d.provider.front_corner((732, 528)).await, Some((274, 152)));
    let (front, below) = (auri_ax::Rect::new(249, 127, 782, 578), auri_ax::Rect::new(310, 190, 788, 549));
    assert_eq!(d.provider.shell_surfaces(true).await, Some(vec![front, below]));
    assert_eq!(d.provider.shell_surfaces(false).await, Some(vec![front]));
    // Its windows are nothing the shell shows itself, as its overview is.
    let stage = d.provider.shell_window().await.unwrap();
    assert_eq!(d.provider.shown_in_stage(&stage).await, None);
    // An Auri that starts later knows it too, before it heard anything of the shell.
    let registry = d.daemon.connect().await;
    let applications = Object { role: 14, name: "main", children: vec![ROOT_PATH], bus: d.bus.clone(), ..Default::default() };
    registry.object_server().at(ROOT_PATH, applications).await.unwrap();
    registry.request_name(REGISTRY_BUS).await.unwrap();
    let later = d.daemon.provider().await;
    later.on_wayland(pointer.clone());
    assert_eq!(later.front_corner((732, 528)).await, Some((274, 152)));
    // A size none of them has is nowhere.
    assert_eq!(d.provider.front_corner((200, 100)).await, None);
    // What the shell draws itself is where it says; the pointer goes to that part of the desktop.
    assert_eq!(d.provider.screen_offset(&d.node("/bar")).await, Ok(Some((0, 0))));
    assert_eq!(d.provider.pointer(&d.node("/bar"), 640, 400, auri_ax::PointerAction::LeftClick).await, Ok(true));
    assert_eq!(d.provider.pointer_on_screen(1280, 10, auri_ax::PointerAction::Move).await, Ok(false), "outside the desktop");
    assert_eq!(*pointer.0.lock().unwrap(), [(32793, 32808, auri_ax::PointerAction::LeftClick)]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn where_qt_says_its_window_is_on_wayland_is_not_believed() {
    let window = Object { role: 23, name: "Kate", children: vec!["/button"], states: vec![1, SHOWING], ..Default::default() };
    let button = Object { role: 43, name: "Open", parent: "/window", states: vec![SHOWING], ..Default::default() };
    let objects = [("/window", window), ("/button", button)];
    let front = Pointer(Mutex::default(), Some(auri_ax::Rect::new(1344, 156, 640, 480)));
    let front = Arc::new(front);
    // On the second screen, Qt counts from the corner of that screen as if the window were there.
    for (toolkit, offset) in [("Qt", (1344, 156)), ("Gecko", (1024, 0))] {
        let Some(d) = Desktop::start("editor", toolkit, &objects).await else { return };
        for (path, place) in [("/window", Placed(0, 0, 640, 480, 1024)), ("/button", Placed(52, 194, 152, 34, 1024))] {
            d.application.object_server().at(path, place).await.unwrap();
        }
        d.provider.on_wayland(front.clone());
        assert_eq!(d.provider.screen_offset(&d.node("/button")).await, Ok(Some(offset)), "{toolkit}");
    }
}
