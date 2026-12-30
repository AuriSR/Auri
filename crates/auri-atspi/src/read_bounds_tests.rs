//! What an application answers can make a read cost no more than a bounded
//! amount: an object named behind its own placeholders, a tree of many
//! objects behind them, and replies longer than what was asked. On a bus
//! of the test's own, never the user's; without `dbus-daemon` each test
//! says so and passes.

use super::*;
use crate::calls::Caller;
use crate::provider::page::{Facts, Page, Text, MAX_OBJECTS};
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// A bus daemon of the test's own, on a socket in a folder of its own.
pub(in crate::provider) struct PrivateBus {
    daemon: Child,
    dir: std::path::PathBuf,
    address: String,
}

impl PrivateBus {
    pub(in crate::provider) fn start() -> Option<PrivateBus> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("auri-read-bus-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).ok()?;
        let config = dir.join("bus.conf");
        let policy = r#"<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy>"#;
        let text = format!("<busconfig><type>session</type><listen>unix:path={}/socket</listen>{policy}</busconfig>", dir.display());
        std::fs::write(&config, text).ok()?;
        let mut daemon = Command::new("dbus-daemon")
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        let mut address = String::new();
        BufReader::new(daemon.stdout.take()?).read_line(&mut address).ok()?;
        let address = address.trim().to_string();
        Some(PrivateBus { daemon, dir, address })
    }

    pub(in crate::provider) async fn connect(&self) -> zbus::Connection {
        zbus::connection::Builder::address(self.address.as_str()).build().await.unwrap()
    }

    pub(in crate::provider) async fn provider(&self) -> Arc<AtspiProvider> {
        AtspiProvider::new(Caller::new(self.connect().await, Duration::from_millis(800), Duration::from_secs(5)), 5000)
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const APP: &str = ":1.77";

pub(super) fn object(path: &str) -> NodeId {
    NodeId::new(APP, path, 0)
}

pub(super) fn doc() -> NodeId {
    object("/doc")
}

pub(super) fn facts(role: u32, parent: Option<NodeId>, children: Vec<NodeId>, text: Text) -> Facts {
    Facts {
        role,
        name: String::new(),
        description: String::new(),
        states: vec![0, 0],
        attributes: HashMap::new(),
        parent,
        child_refs: children.len(),
        children,
        text,
    }
}

/// An object of a page: itself, its parent, its text, the objects behind its placeholders.
type Copied = (NodeId, Option<NodeId>, String, Vec<Option<NodeId>>);

/// A complete copy of a page: the document holds `top`, and each object
/// is stored with its text and the objects behind its placeholders.
fn page(top: &NodeId, objects: Vec<Copied>) -> Page {
    let mut p = Page::new(doc(), 1, MAX_OBJECTS);
    let since = p.begin(&doc());
    p.store(&doc(), facts(raw::DOCUMENT_WEB, None, vec![top.clone()], Text::Nothing), since);
    for (n, parent, text, inside) in objects {
        let since = p.begin(&n);
        let children = inside.iter().flatten().filter(|o| **o != n).cloned().collect();
        p.store(&n, facts(raw::SECTION, parent, children, Text::Held { text, inside }), since);
    }
    p.complete();
    p
}

/// A paragraph whose text is a word and two placeholders, both of which
/// name the paragraph itself.
fn named_behind_itself() -> (NodeId, Page) {
    let para = object("/para");
    let text = format!("a{OBJECT_CHAR}{OBJECT_CHAR}");
    let copy = page(&para, vec![(para.clone(), Some(doc()), text, vec![Some(para.clone()), Some(para.clone())])]);
    (para, copy)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_object_named_behind_its_own_placeholders_is_read_once() {
    let Some(bus) = PrivateBus::start() else {
        eprintln!("no dbus-daemon: not tested");
        return;
    };
    let p = bus.provider().await;
    let (para, copy) = named_behind_itself();
    *p.page() = Some(copy);
    assert_eq!(p.flat_piece(&para).await.unwrap().text, "a");
    assert_eq!(p.reading_text(&para).await.unwrap(), "a");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_piece_reads_no_more_objects_than_its_budget() {
    let Some(bus) = PrivateBus::start() else {
        eprintln!("no dbus-daemon: not tested");
        return;
    };
    let p = bus.provider().await;
    // A section with 64 objects behind its placeholders, each with 64 more:
    // 4160 distinct objects in all, each with a word of its own.
    let top = object("/top");
    let mut objects = Vec::new();
    let level: Vec<NodeId> = (0..64).map(|i| object(&format!("/l/{i}"))).collect();
    objects.push((top.clone(), Some(doc()), OBJECT_CHAR.to_string().repeat(64), level.iter().cloned().map(Some).collect()));
    for (i, l) in level.iter().enumerate() {
        let below: Vec<NodeId> = (0..64).map(|j| object(&format!("/l/{i}/{j}"))).collect();
        objects.push((l.clone(), Some(top.clone()), format!("w{}", OBJECT_CHAR.to_string().repeat(64)), below.iter().cloned().map(Some).collect()));
        for b in below {
            objects.push((b, Some(l.clone()), "x ".to_string(), Vec::new()));
        }
    }
    *p.page() = Some(page(&top, objects));
    let piece = p.flat_piece(&top).await.unwrap();
    let read = piece.text.chars().filter(|c| *c == 'w' || *c == 'x').count();
    assert!(read <= read_budget::MAX_READ_OBJECTS, "{read} objects read");
    assert!(piece.truncated);
}

/// An object's text, longer than anything asked for.
struct Answering {
    text: String,
}

#[zbus::interface(name = "org.a11y.atspi.Text")]
impl Answering {
    fn get_text(&self, _start: i32, _end: i32) -> String {
        self.text.clone()
    }
}

/// An object's name and description, as long.
struct Named(String);

#[zbus::interface(name = "org.a11y.atspi.Accessible")]
impl Named {
    #[zbus(property)]
    fn name(&self) -> String {
        self.0.clone()
    }

    #[zbus(property)]
    fn description(&self) -> String {
        self.0.clone()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_more_is_handed_on_than_was_asked() {
    let Some(bus) = PrivateBus::start() else {
        eprintln!("no dbus-daemon: not tested");
        return;
    };
    let app = bus.connect().await;
    let long = "x".repeat(1 << 20);
    app.object_server().at("/o", Named(long.clone())).await.unwrap();
    app.object_server().at("/o", Answering { text: long }).await.unwrap();
    let p = bus.provider().await;
    let n = NodeId::new(app.unique_name().unwrap().as_str(), "/o", 0);
    assert_eq!(p.text_range(&n, 0, 1).await.unwrap(), "x");
    assert_eq!(p.text_range(&n, 10, 15).await.unwrap().chars().count(), 5);
    // To the end: as much as is read of a whole text, not nothing.
    let to_the_end = p.text_range(&n, 10, -1).await.unwrap().chars().count();
    assert_eq!(to_the_end, super::super::trait_impl::MAX_LOCAL_TEXT as usize);
    // Ends the other way round: the text between them.
    assert_eq!(p.text_range(&n, 15, 10).await.unwrap().chars().count(), 5);
    assert_eq!(p.text_range(&n, i32::MAX, 0).await.unwrap().chars().count(), super::super::trait_impl::MAX_LOCAL_TEXT as usize);
    assert_eq!(p.name(&n).await.unwrap().chars().count(), page_route::MAX_NAME_CHARS);
    let base = p.base(&n).await;
    assert_eq!(base.name.unwrap().chars().count(), page_route::MAX_NAME_CHARS);
    assert_eq!(base.description.unwrap().chars().count(), page_route::MAX_NAME_CHARS);
}

/// A page of one line, "In [combo box] go": `inside` is the text of the
/// combo box, and `objects` what is inside it (by path, role and text).
/// Each object holds those whose paths go on from its own.
fn page_with_a_combo_box(inside: &str, objects: &[(&str, u32, &str)]) -> (NodeId, NodeId, Page) {
    let (line, combo) = (object("/line"), object("/c"));
    let mut p = Page::new(doc(), 1, MAX_OBJECTS);
    let mut store = |n: &NodeId, role: u32, name: &str, parent: Option<NodeId>, children: Vec<NodeId>, text: Text| {
        let since = p.begin(n);
        p.store(n, Facts { name: name.into(), ..facts(role, parent, children, text) }, since);
    };
    let held = |text: &str, children: &[NodeId]| Text::Held { text: text.into(), inside: children.iter().cloned().map(Some).collect() };
    store(&doc(), raw::DOCUMENT_WEB, "", None, vec![line.clone()], Text::Nothing);
    store(&line, raw::PARAGRAPH, "", Some(doc()), vec![combo.clone()], held(&format!("In {OBJECT_CHAR} go"), std::slice::from_ref(&combo)));
    let right_inside = |path: &str| -> Vec<NodeId> {
        let below = |o: &&(&str, u32, &str)| o.0.rsplit_once('/').is_some_and(|(above, _)| above == path);
        objects.iter().filter(below).map(|o| object(o.0)).collect()
    };
    let children = right_inside("/c");
    store(&combo, raw::COMBO_BOX, "Month", Some(line.clone()), children.clone(), held(inside, &children));
    for (path, role, text) in objects {
        let (above, _) = path.rsplit_once('/').unwrap();
        let children = right_inside(path);
        store(&object(path), *role, "", Some(object(above)), children.clone(), held(text, &children));
    }
    p.complete();
    (line, combo, p)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_a_combo_box_is_chosen_from_is_no_text_of_the_page() {
    let Some(bus) = PrivateBus::start() else {
        eprintln!("no dbus-daemon: not tested");
        return;
    };
    let p = bus.provider().await;
    let one = OBJECT_CHAR.to_string();
    let two = one.repeat(2);
    let told = |piece: &auri_ax::PieceText| piece.inline.iter().map(|i| i.role).collect::<Vec<_>>();

    // A closed one of Chromium: its text is the menu of all it offers.
    let menu = [("/c/m", raw::MENU, two.as_str()), ("/c/m/1", raw::MENU_ITEM, "May"), ("/c/m/2", raw::MENU_ITEM, "June")];
    let (line, combo, copy) = page_with_a_combo_box(&one, &menu);
    *p.page() = Some(copy);
    let read = p.flat_piece(&line).await.unwrap();
    assert_eq!((read.text.as_str(), told(&read)), ("In Month go", vec![Role::ComboBox]));
    // Alone in its block it is the piece.
    let read = p.flat_piece(&combo).await.unwrap();
    assert_eq!((read.text.as_str(), told(&read)), ("Month", vec![]));

    // An open one that shows what is chosen, its list in a box inside it.
    let shown = format!("June{OBJECT_CHAR}");
    let list = [("/c/b", raw::SECTION, one.as_str()), ("/c/b/l", raw::LIST_BOX, &two), ("/c/b/l/1", raw::LIST_ITEM, "May"), ("/c/b/l/2", raw::LIST_ITEM, "June")];
    let (_, combo, copy) = page_with_a_combo_box(&shown, &list);
    *p.page() = Some(copy);
    assert_eq!(p.flat_piece(&combo).await.unwrap().text, "June");

    // The field inside one is read, the list beside it is not.
    let field = [("/c/e", raw::ENTRY, "Ju"), ("/c/l", raw::LIST_BOX, one.as_str()), ("/c/l/1", raw::LIST_ITEM, "June")];
    let (_, combo, copy) = page_with_a_combo_box(&two, &field);
    *p.page() = Some(copy);
    let read = p.flat_piece(&combo).await.unwrap();
    assert_eq!((read.text.as_str(), read.inline.iter().map(|i| i.node.clone()).collect::<Vec<_>>()), ("Ju", vec![object("/c/e")]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_application_that_is_gone_is_told_from_one_that_does_not_know_the_question() {
    let Some(bus) = PrivateBus::start() else {
        eprintln!("no dbus-daemon: not tested");
        return;
    };
    let app = bus.connect().await;
    app.object_server().at("/o", Named("a name".into())).await.unwrap();
    let there = app.unique_name().unwrap().to_string();
    let caller = Caller::new(bus.connect().await, Duration::from_secs(5), Duration::from_secs(5));
    let ask = |to: String, path: &'static str, method: &'static str| {
        let caller = &caller;
        async move { caller.call::<_, String>(&to, path, IFACE_ACCESSIBLE, method, &()).await.unwrap_err() }
    };
    assert_eq!(ask(":1.999".into(), "/o", "GetRole").await, AxError::Gone);
    assert_eq!(ask(there.clone(), "/no/such/object", "GetRole").await, AxError::Gone);
    assert_eq!(ask(there, "/o", "NoSuchMethod").await, AxError::NotSupported);
}
