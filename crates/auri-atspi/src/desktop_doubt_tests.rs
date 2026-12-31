//! Where a desktop is not simply believed or waited for: a window in front
//! that is another one, very many reports at once, a program that hangs, and
//! what was known on a bus that was lost.

use super::*;
use auri_ax::{PointerAction, PointerButton, Rect};
use futures_util::future::BoxFuture;

const FOCUSED: u32 = 12;
const ACTIVE: u32 = 1;
/// More reports than two seconds have questions for: some have none, also
/// when the next second begins among them.
const VERY_MANY: usize = 45;

/// A desktop that tells of one window in front.
struct Front(Mutex<Rect>);

impl wayland::WaylandDesktop for Front {
    fn front(&self) -> BoxFuture<'_, Option<Rect>> {
        let front = *self.0.lock().unwrap();
        Box::pin(async move { Some(front) })
    }
    fn size(&self) -> BoxFuture<'_, Option<(i32, i32)>> {
        Box::pin(async { Some((1280, 800)) })
    }
    fn has_pointer(&self) -> bool {
        false
    }
    fn point(&self, _x: u16, _y: u16, _action: PointerAction) -> BoxFuture<'_, bool> {
        Box::pin(async { false })
    }
    fn press(&self, _button: PointerButton) -> BoxFuture<'_, bool> {
        Box::pin(async { false })
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_window_is_where_the_desktop_says_only_when_the_one_in_front_has_its_size() {
    let window = |states| Object { role: 23, name: "Notes", children: vec!["/button"], states, ..Default::default() };
    let button = Object { role: 43, name: "Save", parent: "/window", states: vec![SHOWING], ..Default::default() };
    for (states, active) in [(vec![SHOWING, ACTIVE], true), (vec![SHOWING], false)] {
        let Some(d) = Desktop::start("kate", "Qt", &[("/window", window(states)), ("/button", button.clone())]).await else { return };
        let objects = d.application.object_server();
        objects.at("/window", Placed(0, 0, 640, 480, 0)).await.unwrap();
        objects.at("/button", Placed(10, 20, 80, 30, 0)).await.unwrap();
        let desktop = Arc::new(Front(Mutex::new(Rect::new(100, 60, 640, 480))));
        d.provider.on_wayland(desktop.clone());
        assert_eq!(d.provider.screen_offset(&d.node("/button")).await, Ok(active.then_some((100, 60))));
        // Another window came to the front, and the program has not heard of it yet.
        *desktop.0.lock().unwrap() = Rect::new(0, 0, 1280, 800);
        assert_eq!(d.provider.screen_offset(&d.node("/button")).await, Ok(None));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_window_hidden_in_the_tray_that_says_it_is_active_is_passed_over() {
    let window = Object { role: 23, name: "Vault", states: vec![ACTIVE], ..Default::default() };
    let Some(d) = Desktop::start("electron", "Chromium", &[("/window", window)]).await else { return };
    let registry = d.daemon.connect().await;
    let applications = Object { role: 14, name: "main", children: vec![ROOT_PATH], bus: d.bus.clone(), ..Default::default() };
    registry.object_server().at(ROOT_PATH, applications).await.unwrap();
    registry.request_name(REGISTRY_BUS).await.unwrap();
    assert_eq!(d.provider.active_window().await, Ok(Some(d.node("/window"))));
    let hidden = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let told = hidden.clone();
    // Its process is this test's.
    d.provider.told_in_front(move |pid| pid == std::process::id() && told.load(std::sync::atomic::Ordering::Relaxed));
    assert_eq!(d.provider.active_window().await, Ok(None));
    // Shown again.
    hidden.store(false, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(d.provider.active_window().await, Ok(Some(d.node("/window"))));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_items_a_menu_hides_are_not_counted() {
    const VISIBLE: u32 = 30;
    const MENU: u32 = 33;
    let item = |states| Object { role: 35, name: "Item", parent: "/menu", states, ..Default::default() };
    let shown = || item(vec![VISIBLE, SHOWING]);
    let objects = [
        ("/menu", Object { role: MENU, children: vec!["/a", "/hidden", "/b", "/unsaid", "/c"], states: vec![VISIBLE, SHOWING], ..Default::default() }),
        ("/a", shown()),
        ("/hidden", item(vec![])),
        ("/b", shown()),
        ("/unsaid", item(vec![SHOWING])),
        ("/c", shown()),
    ];
    let Some(d) = Desktop::start("caja", "gtk", &objects).await else { return };
    let place = async |path: &str| d.provider.place_among_siblings(&d.node(path), None, Role::MenuItem).await;
    assert_eq!(place("/a").await, Some((1, 3)));
    assert_eq!(place("/b").await, Some((2, 3)));
    // One that the user is at is counted, whatever it says of itself.
    assert_eq!(place("/unsaid").await, Some((3, 4)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn of_very_many_notifications_some_are_told_without_waiting_for_their_words() {
    let Some(d) = Desktop::start("mate-notification-daemon", "gtk", &[]).await else { return };
    let mut told = d.drained().await;
    // None of them ever has words, so each that is waited for is asked for them as often as any can be.
    let mut asked_for = async |notifications: usize| {
        let asked = || d.provider.caller.counters.calls.load(std::sync::atomic::Ordering::Relaxed);
        let before = asked();
        for _ in 0..notifications {
            d.signals("/popup", "org.a11y.atspi.Event.Window", "Create", "").await;
        }
        for _ in 0..notifications {
            let event = tokio::time::timeout(Duration::from_secs(5), told.recv()).await.expect("none is lost");
            assert_eq!(event, Some(EventKind::Notified(d.node("/popup"))));
        }
        asked() - before
    };
    let one = asked_for(1).await;
    assert!(one > 0);
    assert!(asked_for(VERY_MANY).await < one * VERY_MANY as u64);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_window_of_gnome_shell_is_believed_when_it_says_too_often_that_it_has_the_focus() {
    // Not active: whenever it is asked, it has given the focus back.
    let stage = Object { role: 69, name: "Main stage", states: vec![FOCUSED], ..Default::default() };
    let Some(d) = Desktop::start("gnome-shell", "clutter", &[("/stage", stage)]).await else { return };
    let mut told = d.drained().await;
    for _ in 0..VERY_MANY {
        d.reports("/stage", "org.a11y.atspi.Event.Object", "StateChanged", ("focused", 1), "").await;
    }
    let event = tokio::time::timeout(Duration::from_secs(5), told.recv()).await.unwrap();
    assert_eq!(event, Some(EventKind::FocusGained(d.node("/stage"))));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_program_that_is_slow_while_the_shell_is_looked_for_is_not_taken_for_one_that_hangs() {
    let Some(d) = Desktop::start("gnome-shell", "clutter", &shell_with_overview(true, &[])).await else { return };
    // On the bus, and never answers.
    let slow = d.daemon.connect().await;
    let slow = slow.unique_name().unwrap().to_string();
    let applications = [slow.clone(), d.bus.clone()].map(|bus| (bus, OwnedObjectPath::try_from(ROOT_PATH).unwrap()));
    assert_eq!(d.provider.focused_stage(&applications).await, Some(d.node("/stage")));
    assert!(!d.provider.caller.is_failing_fast(&slow));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_that_was_known_of_gnome_shell_is_left_when_the_bus_is_another() {
    let Some(d) = Desktop::start("gnome-shell", "clutter", &shell_with_overview(true, &[])).await else { return };
    d.provider.ancestors(&d.node("/controls")).await.unwrap();
    assert_eq!(d.provider.shell_window().await, Some(d.node("/stage")));
    assert!(!d.provider.shell_panels.lock().unwrap().is_empty());
    let window = Object { role: 69, name: "Main stage", states: vec![SHOWING], ..Default::default() };
    let Some(next) = Desktop::start("gnome-shell", "clutter", &[("/window", window)]).await else { return };
    d.provider.connection_replaced(next.daemon.connect().await);
    assert_eq!(d.provider.shell_window().await, None, "the shell was not seen on this bus yet");
    assert!(d.provider.shell_panels.lock().unwrap().is_empty());
    d.provider.ensure_application(&next.bus).await;
    assert_eq!(d.provider.shell_window().await, Some(d.provider.node(&next.bus, "/window")));
}
