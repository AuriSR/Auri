//! What desktops draw with their own hands, asked of an application made for
//! the test, on a bus of its own: the switcher of a window manager, the
//! search field of GNOME Shell, a view of icons, the title inside a dialog.
//! Without `dbus-daemon` each test says so and passes.

use super::document::read_bounds_tests::PrivateBus;
use super::*;
use crate::PlatformCounters;
use auri_ax::{AxEvent, EventKind, Provider};
use zbus::OwnedObjectPath;

#[path = "desktop_doubt_tests.rs"]
mod doubt;

const FOCUSABLE: u32 = 11;
const EDITABLE: u32 = 7;
const SHOWING: u32 = 25;

/// An object of the application: what it answers when it is asked.
#[derive(Clone, Default)]
pub(super) struct Object {
    role: u32,
    name: &'static str,
    parent: &'static str,
    children: Vec<&'static str>,
    states: Vec<u32>,
    attributes: Vec<(&'static str, &'static str)>,
    /// The kind of a relation, and what it leads to.
    related: Option<(u32, &'static str)>,
    bus: String,
}

impl Object {
    pub(super) fn of_role(role: u32) -> Object {
        Object { role, ..Default::default() }
    }

    fn reference(&self, path: &str) -> (String, OwnedObjectPath) {
        (self.bus.clone(), OwnedObjectPath::try_from(if path.is_empty() { ROOT_PATH } else { path }).unwrap())
    }
}

#[zbus::interface(name = "org.a11y.atspi.Accessible")]
impl Object {
    #[zbus(property)]
    fn name(&self) -> String {
        self.name.into()
    }
    #[zbus(property)]
    fn description(&self) -> String {
        String::new()
    }
    #[zbus(property)]
    fn parent(&self) -> (String, OwnedObjectPath) {
        self.reference(self.parent)
    }
    #[zbus(property)]
    fn child_count(&self) -> i32 {
        self.children.len() as i32
    }
    fn get_role(&self) -> u32 {
        self.role
    }
    fn get_state(&self) -> Vec<u32> {
        let bits = self.states.iter().fold(0u64, |bits, state| bits | 1 << state);
        vec![bits as u32, (bits >> 32) as u32]
    }
    fn get_attributes(&self) -> HashMap<String, String> {
        self.attributes.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }
    fn get_children(&self) -> Vec<(String, OwnedObjectPath)> {
        self.children.iter().map(|c| self.reference(c)).collect()
    }
    fn get_child_at_index(&self, index: i32) -> (String, OwnedObjectPath) {
        self.reference(self.children[index as usize])
    }
    fn get_relation_set(&self) -> Vec<(u32, Vec<(String, OwnedObjectPath)>)> {
        self.related.iter().map(|(kind, to)| (*kind, vec![self.reference(to)])).collect()
    }
}

/// What an application says of itself.
struct Application(&'static str);

#[zbus::interface(name = "org.a11y.atspi.Application")]
impl Application {
    #[zbus(property)]
    fn toolkit_name(&self) -> String {
        self.0.into()
    }
    #[zbus(property)]
    fn version(&self) -> String {
        "4.24.2".into()
    }
}

/// The application `name` with these objects, and Auri's side of the bus.
pub(super) struct Desktop {
    pub(super) provider: Arc<AtspiProvider>,
    pub(super) application: zbus::Connection,
    bus: String,
    pub(super) daemon: PrivateBus,
}

impl Desktop {
    pub(super) async fn start(name: &'static str, toolkit: &'static str, objects: &[(&'static str, Object)]) -> Option<Desktop> {
        let Some(daemon) = PrivateBus::start() else {
            eprintln!("no dbus-daemon: not tested");
            return None;
        };
        let application = daemon.connect().await;
        let bus = application.unique_name()?.to_string();
        let server = application.object_server();
        let children = objects.iter().filter(|(_, o)| o.parent.is_empty()).map(|(path, _)| *path).collect();
        server.at(ROOT_PATH, Object { role: 75, name, children, bus: bus.clone(), ..Default::default() }).await.ok()?;
        server.at(ROOT_PATH, Application(toolkit)).await.ok()?;
        for (path, object) in objects {
            server.at(*path, Object { bus: bus.clone(), ..object.clone() }).await.ok()?;
        }
        // A task of its own takes the calls, and what is asked before it runs is never answered.
        let asks = daemon.connect().await;
        let answers = async || {
            let ping = asks.call_method(Some(bus.as_str()), ROOT_PATH, Some("org.freedesktop.DBus.Peer"), "Ping", &());
            tokio::time::timeout(Duration::from_millis(50), ping).await.is_ok_and(|answer| answer.is_ok())
        };
        let mut tries = 0;
        while !answers().await {
            tries += 1;
            assert!(tries < 100, "the application of the test answers");
        }
        let provider = daemon.provider().await;
        provider.ensure_application(&bus).await;
        Some(Desktop { provider, application, bus, daemon })
    }

    pub(super) fn node(&self, path: &str) -> NodeId {
        self.provider.node(&self.bus, path)
    }

    /// The message with which an object says it was given another name.
    fn renamed(&self, path: &str, name: &str) -> zbus::Message {
        let nothing: HashMap<&str, zbus::Variant<'_>> = HashMap::new();
        zbus::Message::signal(path, "org.a11y.atspi.Event.Object", "PropertyChange")
            .sender(self.bus.as_str())
            .build(&("accessible-name", 0i32, 0i32, zbus::Variant::from(name), nothing))
            .unwrap()
    }

    /// What Auri makes of the signals of the application from now on.
    async fn drained(&self) -> tokio::sync::mpsc::UnboundedReceiver<EventKind> {
        let connection = self.daemon.connect().await;
        connection
            .call_method(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                Some("org.freedesktop.DBus"),
                "AddMatch",
                &format!("type='signal',sender='{}'", self.bus),
            )
            .await
            .unwrap();
        let (tx, told) = tokio::sync::mpsc::unbounded_channel();
        let sink: crate::platform::drain::Sink = Arc::new(move |event: AxEvent| drop(tx.send(event.kind)));
        let stream = zbus::MessageStream::from(connection);
        tokio::spawn(crate::platform::drain::drain(stream, self.provider.clone(), Arc::new(PlatformCounters::default()), sink));
        told
    }

    /// The application sends a signal, with `words` for its data.
    async fn signals(&self, path: &str, interface: &str, member: &str, words: &str) {
        self.reports(path, interface, member, ("", 0), words).await;
    }

    /// The same, of `what`, which went on (1) or off.
    async fn reports(&self, path: &str, interface: &str, member: &str, (what, on): (&str, i32), words: &str) {
        let nothing: HashMap<&str, zbus::Variant<'_>> = HashMap::new();
        self.application.emit_signal(None::<&str>, path, interface, member, &(what, on, 0i32, zbus::Variant::from(words), nothing)).await.unwrap();
    }

    async fn rename(&self, path: &str, name: &'static str) {
        let object = self.application.object_server().interface::<_, Object>(path).await.unwrap();
        object.get_mut().await.name = name;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_window_chosen_in_the_switcher_of_a_window_manager_is_told_once() {
    let label = Object { role: 54, name: "Home", parent: "/box", states: vec![SHOWING], ..Default::default() };
    let hidden = Object { states: vec![], ..label.clone() };
    let Some(d) = Desktop::start("marco", "gtk", &[("/label", label), ("/hidden", hidden)]).await else { return };
    let (tx, mut told) = tokio::sync::mpsc::unbounded_channel();
    let sink = Arc::new(move |event: AxEvent| {
        if let EventKind::Announcement { text, .. } = event.kind {
            tx.send(text).unwrap();
        }
    });
    let switcher = switcher::spawn_follower(d.provider.clone(), sink, Arc::new(PlatformCounters::default()));
    let next = async |told: &mut tokio::sync::mpsc::UnboundedReceiver<String>| {
        tokio::time::timeout(Duration::from_secs(5), told.recv()).await.unwrap().unwrap()
    };
    // One that is not shown, and the same name reported twice, are followed by one that is news.
    switcher.property(&d.bus, "/hidden", &d.renamed("/hidden", "Home"));
    switcher.property(&d.bus, "/label", &d.renamed("/label", "Home"));
    assert_eq!(next(&mut told).await, "Home");
    switcher.property(&d.bus, "/label", &d.renamed("/label", "Home"));
    // Both are looked at before the label has its next name.
    tokio::time::sleep(Duration::from_millis(100)).await;
    d.rename("/label", "Terminal").await;
    switcher.property(&d.bus, "/label", &d.renamed("/label", "Terminal"));
    assert_eq!(next(&mut told).await, "Terminal");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_search_field_of_gnome_shell_is_called_what_stands_in_it_while_it_is_empty() {
    // The second is the one for the password on the lock screen.
    for (role, words) in [(61, "Type to search"), (40, "Password")] {
        let field =
            Object { role, parent: "/overview", states: vec![EDITABLE, FOCUSABLE, SHOWING], related: Some((18, "/hint")), ..Default::default() };
        let hint = Object { role: 29, name: words, parent: "/overview", states: vec![SHOWING], ..Default::default() };
        let Some(d) = Desktop::start("gnome-shell", "clutter", &[("/field", field), ("/hint", hint)]).await else { return };
        assert_eq!(d.provider.snapshot(&d.node("/field")).await.unwrap().name, words);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_lock_screen_of_gnome_shell_is_read_as_what_it_shows_while_it_has_the_focus() {
    const FOCUSED: u32 = 12;
    for (states, name) in [(vec![FOCUSED, SHOWING], "9:09 PM Click or press a key"), (vec![SHOWING], "")] {
        let lock = Object { role: 69, parent: "/group", children: vec!["/clock"], states, ..Default::default() };
        let label = |name| Object { role: 29, name, parent: "/clock", states: vec![SHOWING], ..Default::default() };
        let clock = Object { role: 39, parent: "/lock", children: vec!["/time", "/key"], states: vec![SHOWING], ..Default::default() };
        let objects = [("/lock", lock), ("/clock", clock), ("/time", label("9\u{2236}09 PM")), ("/key", label("Click or press a key"))];
        let Some(d) = Desktop::start("gnome-shell", "clutter", &objects).await else { return };
        assert_eq!(d.provider.snapshot(&d.node("/lock")).await.unwrap().name, name);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_view_of_icons_is_a_list_and_a_table_with_rows_is_not() {
    let view = |child| Object { role: 55, name: "Content View", children: vec![child], states: vec![SHOWING], ..Default::default() };
    let item =
        Object { role: 56, name: "lab. Folder", parent: "/icons", attributes: vec![("posinset", "9"), ("setsize", "12")], ..Default::default() };
    let row = Object { role: 90, parent: "/rows", ..Default::default() };
    let objects = [("/icons", view("/item")), ("/item", item), ("/rows", view("/row")), ("/row", row)];
    let Some(d) = Desktop::start("org.gnome.Nautilus", "GTK", &objects).await else { return };
    let role = async |path: &str| d.provider.snapshot(&d.node(path)).await.unwrap().role;
    assert_eq!(role("/icons").await, Some(Role::List));
    assert_eq!(role("/item").await, Some(Role::ListItem));
    assert_eq!(role("/rows").await, Some(Role::Table));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_title_a_dialog_shows_in_itself_is_not_read_with_what_it_says() {
    let words = |name| Object { role: 29, name, parent: "/dialog", states: vec![SHOWING], ..Default::default() };
    let dialog = Object { role: 16, name: "Exit Auri", children: vec!["/title", "/words"], states: vec![SHOWING], ..Default::default() };
    let objects = [("/dialog", dialog), ("/title", words("Exit Auri")), ("/words", words("What would you like to do?"))];
    let Some(d) = Desktop::start("auri-ui", "GTK", &objects).await else { return };
    assert_eq!(d.provider.dialog_text(&d.node("/dialog")).await.unwrap(), "What would you like to do?");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_input_line_of_libreoffice_is_in_its_tool_bar_though_the_box_around_it_says_it_is_gone() {
    const DEFUNCT: u32 = 6;
    let bar = Object { role: 63, name: "Formula Tool Bar", states: vec![SHOWING], ..Default::default() };
    let around = Object { role: 39, name: "Input line", parent: "/bar", states: vec![DEFUNCT], ..Default::default() };
    let line = Object { role: 73, parent: "/box", states: vec![FOCUSABLE, SHOWING], ..Default::default() };
    for (name, above) in [("soffice", vec![Role::Panel, Role::ToolBar]), ("application", vec![])] {
        let objects = [("/bar", bar.clone()), ("/box", around.clone()), ("/line", line.clone())];
        let Some(d) = Desktop::start(name, "gtk", &objects).await else { return };
        let read = d.provider.ancestors(&d.node("/line")).await.unwrap();
        assert_eq!(read.iter().map(|a| a.role()).filter(|r| *r != Role::Application).collect::<Vec<_>>(), above, "{name}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_combo_box_of_a_page_keeps_its_name_when_its_label_holds_it() {
    let combo = Object { role: 11, name: "Size", states: vec![FOCUSABLE, SHOWING], related: Some((2, "/label")), ..Default::default() };
    let label = Object { role: 29, name: "Size Small", states: vec![SHOWING], ..Default::default() };
    for (toolkit, name) in [("Gecko", "Size"), ("gtk", "Size Small")] {
        let Some(d) = Desktop::start("application", toolkit, &[("/combo", combo.clone()), ("/label", label.clone())]).await else { return };
        assert_eq!(d.provider.snapshot(&d.node("/combo")).await.unwrap().name, name, "{toolkit}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_closed_combo_box_of_a_page_without_a_list_in_it_shows_what_it_says_is_chosen() {
    let combo = Object { role: 11, name: "Size", states: vec![FOCUSABLE, SHOWING], attributes: vec![("tag", "select"), ("valuetext", "Small")], ..Default::default() };
    let Some(d) = Desktop::start("Firefox", "Gecko", &[("/combo", combo)]).await else { return };
    let read = d.provider.snapshot(&d.node("/combo")).await.unwrap();
    assert_eq!((read.name.as_str(), read.value.and_then(|v| v.text).as_deref()), ("Size", Some("Small")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_notification_is_told_once_all_its_words_are_written() {
    let label = |name| Object { role: 29, name, parent: "/popup", states: vec![SHOWING], ..Default::default() };
    let holds = |role, children| Object { role, children, states: vec![SHOWING], ..Default::default() };
    // The one of MATE has what it says below six boxes.
    let objects = [
        ("/popup", holds(2, vec!["/summary", "/a"])),
        ("/a", holds(20, vec!["/b"])),
        ("/b", holds(20, vec!["/c"])),
        ("/c", holds(20, vec!["/d"])),
        ("/d", holds(20, vec!["/e"])),
        ("/e", holds(20, vec!["/body"])),
        ("/summary", label("Backup")),
        ("/body", label("")),
    ];
    let Some(d) = Desktop::start("mate-notification-daemon", "gtk", &objects).await else { return };
    let mut told = d.drained().await;
    d.signals("/popup", "org.a11y.atspi.Event.Window", "Create", "").await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    d.rename("/body", "The backup is done.").await;
    let Some(EventKind::Notified(popup)) = tokio::time::timeout(Duration::from_secs(5), told.recv()).await.unwrap() else { panic!("another event") };
    assert_eq!(d.provider.dialog_text(&popup).await.unwrap(), "Backup The backup is done.");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_gnome_shell_asks_to_have_said_is_passed_on_wherever_the_focus_is() {
    let stage = Object { role: 69, name: "Main stage", ..Default::default() };
    for (name, passed) in [("gnome-shell", true), ("gnome-calculator", false)] {
        let Some(d) = Desktop::start(name, "clutter", &[("/stage", stage.clone())]).await else { return };
        let mut told = d.drained().await;
        d.signals("/stage", "org.a11y.atspi.Event.Object", "Announcement", "Workspace 2").await;
        let event = tokio::time::timeout(Duration::from_millis(if passed { 5000 } else { 300 }), told.recv()).await.ok().flatten();
        assert_eq!(matches!(event, Some(EventKind::Announcement { text, .. }) if text == "Workspace 2"), passed, "{name}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_item_chosen_in_a_menu_of_chromium_has_the_focus() {
    let item =
        |role, focused: bool| Object { role, name: "New tab", states: if focused { vec![SHOWING, 12] } else { vec![SHOWING] }, ..Default::default() };
    let objects = [("/left", item(35, false)), ("/option", item(32, true)), ("/item", item(35, true))];
    for (toolkit, focus) in [("Chromium", Some("/item")), ("gtk", None)] {
        let Some(d) = Desktop::start("Chromium", toolkit, &objects).await else { return };
        let mut told = d.drained().await;
        for path in ["/left", "/option", "/item"] {
            d.reports(path, "org.a11y.atspi.Event.Object", "StateChanged", ("selected", 1), "").await;
        }
        let event = tokio::time::timeout(Duration::from_millis(if focus.is_some() { 5000 } else { 300 }), told.recv()).await.ok().flatten();
        assert_eq!(event, focus.map(|path| EventKind::FocusGained(d.node(path))), "{toolkit}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_window_of_gnome_shell_has_the_focus_only_while_it_is_active() {
    const ACTIVE: u32 = 1;
    let focus = ("focused", 1);
    for (states, kept) in [(vec![12, ACTIVE], true), (vec![12], false)] {
        let stage = Object { role: 69, name: "Main stage", states, ..Default::default() };
        let button = Object { role: 43, name: "Settings", parent: "/stage", states: vec![12], ..Default::default() };
        let Some(d) = Desktop::start("gnome-shell", "clutter", &[("/stage", stage), ("/button", button)]).await else { return };
        let mut told = d.drained().await;
        d.reports("/stage", "org.a11y.atspi.Event.Object", "StateChanged", focus, "").await;
        let event = tokio::time::timeout(Duration::from_millis(if kept { 5000 } else { 300 }), told.recv()).await.ok().flatten();
        assert_eq!(event.is_some(), kept);
        // Anything in it has the focus at once.
        d.reports("/button", "org.a11y.atspi.Event.Object", "StateChanged", focus, "").await;
        assert_eq!(told.recv().await, Some(EventKind::FocusGained(d.node("/button"))));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_alert_says_what_describes_it_when_its_words_lie_too_deep_in_it() {
    const WORDS: &str = "Open documents contain unsaved changes.";
    let alert = Object { role: 2, name: "Save Changes?", states: vec![SHOWING], related: Some((18, "/words")), ..Default::default() };
    let words = Object { role: 29, name: WORDS, parent: "/box", states: vec![SHOWING], ..Default::default() };
    let Some(d) = Desktop::start("gnome-text-editor", "GTK", &[("/alert", alert), ("/words", words)]).await else { return };
    assert_eq!(d.provider.dialog_text(&d.node("/alert")).await.unwrap(), WORDS);
}

/// GNOME Shell with its overview: whether the overview is shown, and what more its window says of itself.
fn shell_with_overview(shown: bool, window: &[u32]) -> [(&'static str, Object); 4] {
    let state = if shown { vec![SHOWING] } else { vec![] };
    let panel = |name, parent, children: Vec<&'static str>| Object { role: 39, name, parent, children, states: state.clone(), ..Default::default() };
    [
        ("/stage", Object { role: 69, name: "Main stage", children: vec!["/group"], states: [window, &[12, SHOWING]].concat(), ..Default::default() }),
        ("/group", Object { states: vec![SHOWING], ..panel("", "/stage", vec!["/overview"]) }),
        ("/overview", panel("Overview", "/group", vec!["/controls"])),
        ("/controls", panel("", "/overview", vec![])),
    ]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_overview_gnome_opens_after_signing_in_is_where_the_user_is_though_nothing_has_the_focus() {
    for (name, shown, found) in [("gnome-shell", true, "/overview"), ("gnome-shell", false, "/stage"), ("gnome-calculator", true, "/stage")] {
        let Some(d) = Desktop::start(name, "clutter", &shell_with_overview(shown, &[])).await else { return };
        assert_eq!(d.provider.focused_within(&d.node("/stage")).await.unwrap(), Some(d.node(found)), "{name}");
        let applications = [(d.node("/stage").app.to_string(), OwnedObjectPath::try_from(ROOT_PATH).unwrap())];
        assert_eq!(d.provider.focused_stage(&applications).await.is_some(), found == "/overview", "{name}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_overview_that_closed_over_an_empty_desktop_does_not_keep_the_focus() {
    const ACTIVE: u32 = 1;
    for (window, left) in [(vec![ACTIVE], true), (vec![], false)] {
        let Some(d) = Desktop::start("gnome-shell", "clutter", &shell_with_overview(false, &window)).await else { return };
        let mut told = d.drained().await;
        let above = d.provider.ancestors(&d.node("/controls")).await.unwrap();
        assert_eq!(above[0].name, "Overview");
        d.reports("/overview", "org.a11y.atspi.Event.Object", "StateChanged", ("showing", 0), "").await;
        let event = tokio::time::timeout(Duration::from_millis(if left { 5000 } else { 300 }), told.recv()).await.ok().flatten();
        assert_eq!(event, left.then(|| EventKind::FocusGained(d.node("/stage"))));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_caret_of_a_text_that_is_being_read_is_told_before_the_text_is_watched() {
    let Some(d) = Desktop::start("pluma", "gtk", &[("/text", Object { role: 61, name: "Notes", ..Default::default() })]).await else { return };
    let mut told = d.drained().await;
    let caret = |offset| d.reports("/text", "org.a11y.atspi.Event.Object", "TextCaretMoved", ("", offset), "");
    // Nobody asked for this text yet: the next one is the first that is told.
    caret(3).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    d.provider.expect_text(&d.node("/text"));
    caret(7).await;
    let event = tokio::time::timeout(Duration::from_secs(5), told.recv()).await.ok().flatten();
    assert_eq!(event, Some(EventKind::CaretMoved { node: d.node("/text"), offset: 7 }));
    // The focus went to something without text meanwhile.
    d.provider.watch_text(None);
    caret(9).await;
    assert!(tokio::time::timeout(Duration::from_millis(300), told.recv()).await.is_err());
}

/// Where an object of the application is, in its window and on the screen alike.
struct Placed(i32, i32, i32, i32);

#[zbus::interface(name = "org.a11y.atspi.Component")]
impl Placed {
    fn get_extents(&self, _coordinates: u32) -> (i32, i32, i32, i32) {
        (self.0, self.1, self.2, self.3)
    }
}

/// A key helper with a pointer: what was asked of it.
#[derive(Default)]
struct Pointer(Mutex<Vec<(u16, u16, auri_ax::PointerAction)>>);

impl wayland::WaylandDesktop for Pointer {
    fn front(&self) -> futures_util::future::BoxFuture<'_, Option<auri_ax::Rect>> {
        Box::pin(async { None })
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
        ("/stage", Object { role: 69, name: "Main stage", children: vec!["/desktop"], states: vec![SHOWING], ..Default::default() }),
        ("/desktop", panel("", "/stage", vec!["/windows", "/bar"])),
        ("/windows", panel("Window group", "/desktop", vec!["/back", "/below", "/front"])),
        ("/bar", panel("", "/desktop", vec![])),
        ("/back", panel("", "/windows", vec![])),
        ("/below", panel("Wayland window", "/windows", vec![])),
        ("/front", panel("Wayland window", "/windows", vec![])),
    ];
    let Some(d) = Desktop::start("gnome-shell", "clutter", &objects).await else { return };
    let places = [
        ("/desktop", Placed(0, 0, 1280, 800)),
        ("/back", Placed(0, 0, 1280, 800)),
        ("/below", Placed(310, 190, 788, 549)),
        ("/front", Placed(249, 127, 782, 578)),
    ];
    for (path, place) in places {
        d.application.object_server().at(path, place).await.unwrap();
    }
    assert_eq!(d.provider.wayland_size().await, None, "not a Wayland session");
    let pointer = Arc::new(Pointer::default());
    d.provider.on_wayland(pointer.clone());
    assert_eq!(d.provider.wayland_size().await, Some((1280, 800)));
    assert_eq!(d.provider.front_corner((732, 528)).await, Some((274, 152)));
    // A size none of them has is nowhere.
    assert_eq!(d.provider.front_corner((200, 100)).await, None);
    // What the shell draws itself is where it says; the pointer goes to that part of the desktop.
    assert_eq!(d.provider.screen_offset(&d.node("/bar")).await, Ok(Some((0, 0))));
    assert_eq!(d.provider.pointer(&d.node("/bar"), 640, 400, auri_ax::PointerAction::LeftClick).await, Ok(true));
    assert_eq!(d.provider.pointer_on_screen(1280, 10, auri_ax::PointerAction::Move).await, Ok(false), "outside the desktop");
    assert_eq!(*pointer.0.lock().unwrap(), [(32793, 32808, auri_ax::PointerAction::LeftClick)]);
}
