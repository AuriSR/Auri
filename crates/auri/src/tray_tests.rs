//! The icons on a session bus of the test's own, with the test as the
//! programs that have them and as the panel.
use super::*;
use crate::private_bus::PrivateBus;
use auri_protocol::{OpenWindow, TrayMenu, TrayMenuEntry};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use zbus::fdo::RequestNameFlags;
use zbus::message::Header;
use zbus::{interface, ObjectPath};

/// A tooltip as the protocol sends it: an icon, pictures of it, a title and a text.
type ToolTip = (String, Vec<(i32, i32, Vec<u8>)>, String, String);
type Told = Arc<std::sync::Mutex<Vec<String>>>;

/// An icon that does something of its own when it is clicked.
struct Chat {
    told: Told,
    status: &'static str,
}

#[interface(name = "org.kde.StatusNotifierItem")]
impl Chat {
    fn activate(&self, _x: i32, _y: i32) {
        self.told.lock().unwrap().push("activated".into());
    }
    #[zbus(property)]
    fn title(&self) -> String {
        "Chat".into()
    }
    #[zbus(property)]
    fn id(&self) -> String {
        "chat-program".into()
    }
    #[zbus(property)]
    fn status(&self) -> String {
        self.status.into()
    }
    #[zbus(property)]
    fn tool_tip(&self) -> ToolTip {
        (String::new(), Vec::new(), "Chat".into(), "<b>3</b> unread &amp; 1 call".into())
    }
    #[zbus(property)]
    fn menu(&self) -> ObjectPath<'static> {
        ObjectPath::from_static_str_unchecked("/NO_DBUSMENU")
    }
}

/// An icon as libappindicator makes them: it knows nothing but its menu.
struct Network;

#[interface(name = "org.kde.StatusNotifierItem")]
impl Network {
    #[zbus(property)]
    fn title(&self) -> String {
        String::new()
    }
    #[zbus(property)]
    fn id(&self) -> String {
        "nm-applet".into()
    }
    #[zbus(property)]
    fn status(&self) -> String {
        "Active".into()
    }
    #[zbus(property)]
    fn menu(&self) -> ObjectPath<'static> {
        ObjectPath::from_static_str_unchecked("/menu")
    }
}

/// Its menu, whose submenu is empty until it is about to be shown. There is nothing under the entry 9.
struct Menu {
    told: Told,
}

type Entry = (i32, HashMap<String, Variant<'static>>, Vec<Variant<'static>>);

fn menu_entry(id: i32, known: &[(&str, Variant<'static>)]) -> Variant<'static> {
    let known: HashMap<String, Variant<'static>> = known.iter().map(|(name, value)| (name.to_string(), value.try_clone().unwrap())).collect();
    Variant::from((id, known, Vec::<Variant<'static>>::new()))
}

#[interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn about_to_show(&self, id: i32) -> bool {
        self.told.lock().unwrap().push(format!("about to show {id}"));
        true
    }
    fn event(&self, id: i32, what: String, _data: Variant<'_>, _time: u32) {
        self.told.lock().unwrap().push(format!("{what} {id}"));
    }
    fn get_layout(&self, parent: i32, _depth: i32, _asked: Vec<String>) -> zbus::fdo::Result<(u32, Entry)> {
        let text = |words: &'static str| ("label", Variant::from(words));
        let shown = self.told.lock().unwrap().contains(&format!("about to show {parent}"));
        let children = match parent {
            0 => vec![
                menu_entry(1, &[text("_Enable networking"), ("toggle-type", "checkmark".into()), ("toggle-state", 1i32.into())]),
                menu_entry(2, &[("type", "separator".into())]),
                menu_entry(3, &[text("VPN"), ("children-display", "submenu".into())]),
                menu_entry(4, &[text("Edit"), ("enabled", false.into())]),
                menu_entry(5, &[text("Secret"), ("visible", false.into())]),
            ],
            3 if shown => vec![menu_entry(6, &[text("Office")])],
            7 => (100..356).map(|id| menu_entry(id, &[("label", Variant::from("語".repeat(300)))])).collect(),
            9 => return Err(zbus::fdo::Error::InvalidArgs("no such entry".into())),
            _ => Vec::new(),
        };
        Ok((1, (parent, HashMap::new(), children)))
    }
}

/// A program follows the name of the list, and registers when it appears.
async fn register(program: &Connection, as_what: &str) {
    let told: Answer<()> = ask(program, watcher::NAME, watcher::PATH, watcher::NAME, "RegisterStatusNotifierItem", &(as_what,), ANSWER).await;
    assert!(matches!(told, Answer::Given(())), "{as_what}");
}

fn tray_on(bus: Connection) -> Tray {
    Tray { bus: OnceCell::new_with(Some(bus)), ..Default::default() }
}

fn names(tray: &TrayDescription) -> Vec<&str> {
    tray.icons.iter().map(|icon| icon.name.as_str()).collect()
}

async fn eventually(mut done: impl AsyncFnMut() -> bool) -> bool {
    for _ in 0..100 {
        if done().await {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    false
}

#[tokio::test]
async fn where_there_is_no_tray_auri_keeps_the_list_and_forgets_a_program_that_ended() {
    let Some(bus) = PrivateBus::start("tray-own") else { return };
    let tray = tray_on(bus.connect().await);
    let (chat, network) = (bus.connect().await, bus.connect().await);
    let told = Told::default();
    chat.object_server().at(ITEM_PATH, Chat { told, status: "Active" }).await.unwrap();
    network.object_server().at("/org/ayatana/NotificationItem/nm", Network).await.unwrap();
    assert!(tray.describe().await.icons.is_empty(), "nobody registered");
    // By a name on the bus, and by the path of the icon.
    register(&chat, "org.kde.StatusNotifierItem-1-1").await;
    register(&chat, "org.kde.StatusNotifierItem-1-1").await;
    register(&network, "/org/ayatana/NotificationItem/nm").await;
    let listed = tray.describe().await;
    assert_eq!(names(&listed), ["Chat, 3 unread & 1 call", "nm-applet"]);
    assert!(listed.icons.iter().all(|icon| !icon.clicked));
    // What is not the path of an icon is not kept.
    for path in ["/no path", &format!("/{}", "a".repeat(100_000))] {
        let told: Answer<()> = ask(&network, watcher::NAME, watcher::PATH, watcher::NAME, "RegisterStatusNotifierItem", &(path,), ANSWER).await;
        assert!(matches!(told, Answer::Refused));
    }
    assert_eq!(tray.own.lock().await.as_ref().map(|kept| kept.items().len()), Some(2));
    chat.close().await.unwrap();
    assert!(eventually(async || names(&tray.describe().await) == ["nm-applet"]).await);
}

#[tokio::test]
async fn an_icon_is_asked_under_the_name_it_was_registered_with() {
    let Some(bus) = PrivateBus::start("tray-name") else { return };
    let tray = tray_on(bus.connect().await);
    tray.describe().await;
    // The icon is on a connection of its own, and the program registers it from another.
    let (icon, program) = (bus.connect().await, bus.connect().await);
    icon.object_server().at(ITEM_PATH, Chat { told: Told::default(), status: "Active" }).await.unwrap();
    icon.request_name("org.kde.StatusNotifierItem-2-1").await.unwrap();
    register(&program, "org.kde.StatusNotifierItem-2-1").await;
    let listed = tray.describe().await;
    assert_eq!(names(&listed), ["Chat, 3 unread & 1 call"]);
    assert!(tray.call("tray.press", json!({ "id": listed.icons[0].id, "press": "left" })).await.is_ok());
    // It goes with its name, while the program stays.
    icon.close().await.unwrap();
    assert!(eventually(async || tray.own.lock().await.as_ref().is_some_and(|kept| kept.items().is_empty())).await);
}

#[tokio::test(start_paused = true)]
async fn an_x_server_that_hangs_is_waited_for_so_long_and_holds_one_thread() {
    let tray = Arc::new(Tray::new(true));
    let (answers, hangs) = std::sync::mpsc::channel::<()>();
    let (first, second) = (tray.clone(), tray.clone());
    let first = tokio::spawn(async move { first.x11(move |_| hangs.recv().is_err()).await });
    while tray.x11_asked.try_lock().is_ok() {
        tokio::task::yield_now().await;
    }
    let second = tokio::spawn(async move { second.x11(|_| panic!("it waits for its turn")).await });
    tokio::task::yield_now().await;
    tokio::time::advance(X_SERVER).await;
    assert_eq!((first.await.unwrap(), second.await.unwrap()), (None, None::<()>));
    // It answers again.
    drop(answers);
    assert_eq!(tray.x11(|_| 7).await, Some(7));
}

#[tokio::test]
async fn a_program_that_waits_for_a_tray_is_listed_the_first_time() {
    let Some(bus) = PrivateBus::start("tray-first") else { return };
    let tray = tray_on(bus.connect().await);
    let network = bus.connect().await;
    network.object_server().at("/icon", Network).await.unwrap();
    let mut owners = DBusProxy::new(&network).await.unwrap().receive_name_owner_changed().await.unwrap();
    let follows = async {
        use futures_util::StreamExt;
        while owners.next().await.is_some_and(|signal| signal.args().is_ok_and(|args| args.name.as_str() != watcher::NAME)) {}
        register(&network, "/icon").await;
    };
    let (listed, ()) = tokio::join!(tray.describe(), follows);
    assert_eq!(names(&listed), ["nm-applet"]);
}

/// A panel that keeps the list.
struct Panel(Vec<String>);

#[interface(name = "org.kde.StatusNotifierWatcher")]
impl Panel {
    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.0.clone()
    }
}

#[tokio::test]
async fn the_list_is_a_panels_where_one_runs_and_is_left_to_one_that_comes() {
    let Some(bus) = PrivateBus::start("tray-panel") else { return };
    let tray = tray_on(bus.connect().await);
    let (chat, hidden, panel) = (bus.connect().await, bus.connect().await, bus.connect().await);
    for (program, status) in [(&chat, "NeedsAttention"), (&hidden, "Passive")] {
        program.object_server().at(ITEM_PATH, Chat { told: Told::default(), status }).await.unwrap();
    }
    assert!(tray.describe().await.icons.is_empty(), "Auri keeps the list");
    let items = [&hidden, &chat].map(|program| format!("{}{ITEM_PATH}", program.unique_name().unwrap()));
    // One that no longer exists is left out, as one that its program hides.
    let items = items.into_iter().chain([":1.999/StatusNotifierItem".to_string()]).collect();
    panel.object_server().at(watcher::PATH, Panel(items)).await.unwrap();
    // It does not take the name from whoever has it, and waits.
    DBusProxy::new(&panel).await.unwrap().request_name(watcher::NAME.try_into().unwrap(), RequestNameFlags::empty()).await.unwrap();
    assert_eq!(names(&tray.describe().await), ["Chat, 3 unread & 1 call"]);
    assert!(tray.own.lock().await.is_none());
}

#[tokio::test]
async fn an_icon_is_pressed_and_one_that_knows_nothing_but_its_menu_shows_it() {
    let Some(bus) = PrivateBus::start("tray-press") else { return };
    let tray = tray_on(bus.connect().await);
    let (chat, network) = (bus.connect().await, bus.connect().await);
    let (clicked, chosen) = (Told::default(), Told::default());
    chat.object_server().at(ITEM_PATH, Chat { told: clicked.clone(), status: "Active" }).await.unwrap();
    network.object_server().at("/icon", Network).await.unwrap();
    network.object_server().at("/menu", Menu { told: chosen.clone() }).await.unwrap();
    tray.describe().await;
    register(&chat, ITEM_PATH).await;
    register(&network, "/icon").await;
    let [chat, network] = tray.describe().await.icons.try_into().expect("two icons");
    let press =
        async |id: &str, press: &str| tray.call("tray.press", json!({ "id": id, "press": press })).await.map(|pressed| pressed["menu"] == true);
    assert!(!press(&chat.id, "left").await.unwrap());
    assert_eq!(*clicked.lock().unwrap(), ["activated"]);
    assert!(press(&chat.id, "right").await.is_err(), "it has no menu and opens none");
    for how in ["left", "left-double", "right"] {
        assert!(press(&network.id, how).await.unwrap(), "{how}");
    }
    assert!(press(":1.999/StatusNotifierItem", "left").await.is_err(), "its program ended");
    let menu = async |under: i32| -> TrayMenu {
        serde_json::from_value(tray.call("tray.menu", json!({ "id": network.id, "under": under })).await.unwrap()).unwrap()
    };
    let entry = |id, text: &str| TrayMenuEntry { id, text: text.into(), enabled: true, ..Default::default() };
    assert_eq!(
        menu(0).await.entries,
        [
            TrayMenuEntry { checked: Some(true), ..entry(1, "Enable networking") },
            TrayMenuEntry { submenu: true, ..entry(3, "VPN") },
            TrayMenuEntry { enabled: false, ..entry(4, "Edit") },
        ]
    );
    assert_eq!(menu(3).await.entries, [entry(6, "Office")], "filled as it is opened");
    tray.call("tray.choose", json!({ "id": network.id, "entry": 6 })).await.unwrap();
    tray.call("tray.menu-closed", json!({ "id": network.id, "menus": [3, 0] })).await.unwrap();
    let last = |events: [&str; 3]| assert!(chosen.lock().unwrap().ends_with(&events.map(String::from)), "{events:?}");
    last(["clicked 6", "closed 3", "closed 0"]);
    let size = serde_json::to_vec(&menu(7).await).unwrap().len();
    assert!((LIST_FITS / 2..auri_protocol::MAX_LINE - 200).contains(&size), "{size} bytes: as much as one message holds");
    assert!(tray.call("tray.menu", json!({ "id": network.id, "under": 9 })).await.is_err());
    last(["about to show 9", "opened 9", "closed 9"]);
    assert!(tray.call("tray.menu", json!({ "id": chat.id })).await.is_err());
}

/// The menu of a program that answers each question, but slowly.
struct Slow;

#[interface(name = "com.canonical.dbusmenu")]
impl Slow {
    async fn event(&self, _id: i32, _what: String, _data: Variant<'_>, _time: u32) {
        tokio::time::sleep(PRESSED / 2).await;
    }
}

#[tokio::test]
async fn a_slow_program_is_told_of_its_closed_menus_in_the_time_for_one_answer() {
    let Some(bus) = PrivateBus::start("tray-slow") else { return };
    let (own, program) = (bus.connect().await, bus.connect().await);
    program.object_server().at("/menu", Slow).await.unwrap();
    let name = program.unique_name().unwrap().to_string();
    let started = Instant::now();
    menu::closed(&own, (&name, "/menu"), &[5, 4, 3, 2, 1, 0]).await;
    assert!(started.elapsed() < PRESSED * 2, "{:?}", started.elapsed());
}

/// An icon whose window stays open as long as the click is not answered.
struct Busy;

#[interface(name = "org.kde.StatusNotifierItem")]
impl Busy {
    async fn activate(&self, _x: i32, _y: i32, #[zbus(header)] _header: Header<'_>) {
        std::future::pending::<()>().await;
    }
}

#[tokio::test]
async fn an_icon_that_answers_only_when_its_window_closes_was_pressed() {
    let Some(bus) = PrivateBus::start("tray-busy") else { return };
    let tray = tray_on(bus.connect().await);
    let program = bus.connect().await;
    program.object_server().at(ITEM_PATH, Busy).await.unwrap();
    let id = program.unique_name().unwrap().to_string();
    let pressed =
        tokio::time::timeout(Duration::from_secs(10), tray.press(TrayAct { id, press: TrayPress::Left })).await.expect("it is not waited for");
    assert_eq!(pressed, Some(TrayPressed { menu: false }));
}

#[test]
fn of_a_list_that_is_too_long_for_one_message_what_fits_is_told() {
    let title = |characters: usize| OpenWindow { id: 1, title: "語".repeat(characters) };
    assert_eq!(fitting([title(3), title(LIST_FITS), title(5)]), [title(3), title(5)], "one that is too long keeps no other out");
    let many = fitting((0..512).map(|_| title(200)));
    let written = serde_json::to_vec(&many).unwrap().len();
    assert!(written <= LIST_FITS + 2 && written > LIST_FITS - 1000, "{written} bytes");
}

#[test]
fn an_icon_is_named_by_what_its_program_says_of_it() {
    let program = || Some("discord".to_string());
    let called = |title, tip, id| named(title, tip, id, program()).unwrap();
    assert_eq!(called("Network", ("Connected", "Home"), "nm"), "Network, Connected, Home");
    assert_eq!(called("Volume", ("Volume: 50%", ""), "kmix"), "Volume: 50%", "nothing is said twice");
    assert_eq!(called("Mail", ("", ""), "x"), "Mail");
    assert_eq!(called("", ("", ""), "nm-applet"), "nm-applet");
    assert_eq!(called("", ("", ""), "chrome_status_icon_1"), "discord", "a number of Chromium's says nothing");
    assert_eq!(called(" \n", ("", ""), ""), "discord");
    assert_eq!(named("", ("", ""), "", None), None);
}

#[test]
fn the_markup_of_a_tooltip_is_not_read() {
    assert_eq!(unmarked("<b>Home</b><br/>50&nbsp;% &lt;ok&gt;"), "Home 50 % <ok>");
    assert_eq!(unmarked("1 < 2 and <"), "1 < 2 and <");
    assert_eq!(unmarked("a &amp;lt; b"), "a &lt; b");
    // Marks without an end, far more than any tooltip has.
    assert_eq!(unmarked(&"<a".repeat(1_000_000)).chars().count(), LONGEST_MARKUP);
}

#[test]
fn the_list_of_a_panel_names_the_program_and_its_icon() {
    assert_eq!(parts(":1.7/org/ayatana/NotificationItem/x"), (":1.7", "/org/ayatana/NotificationItem/x"));
    assert_eq!(parts("org.kde.StatusNotifierItem-5-1"), ("org.kde.StatusNotifierItem-5-1", "/StatusNotifierItem"));
}
