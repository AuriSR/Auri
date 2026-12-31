//! A notification in GNOME's list: its buttons, which no key reaches, are offered in a spoken list.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_core::{layers, Core, CoreConfig, EventQueue, SharedLog, Typing, UserInput};
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const MAIL: u32 = 10;
const REPLY: u32 = 11;
const DELETE: u32 = 12;
const BACKUP: u32 = 20;

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
    layer: Arc<Mutex<u32>>,
    typed: Arc<Mutex<Vec<String>>>,
}

/// Two notifications, the first with two actions, and the focus on it.
async fn start() -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "gnome-shell", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "", &[]);
    let mail = p.add(node(MAIL), Some(&w), Role::Notification, "Message from Ada", &[State::Focusable]);
    p.update(&mail, |s| s.offers = Some(2));
    p.add(node(REPLY), Some(&mail), Role::Button, "Reply & archive", &[]);
    p.add(node(DELETE), Some(&mail), Role::Button, "Delete", &[]);
    let backup = p.add(node(BACKUP), Some(&w), Role::Notification, "Backup finished", &[State::Focusable]);
    p.update(&backup, |s| s.offers = Some(0));
    let queue = Arc::new(EventQueue::new(64));
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let (layer, typed) = (Arc::new(Mutex::new(0)), Arc::new(Mutex::new(Vec::new())));
    let (switched, pressed) = (layer.clone(), typed.clone());
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, CoreConfig { announce_lifecycle: false, ..CoreConfig::default() })
        .with_input(input_rx)
        .with_layers(move |on| *switched.lock().unwrap() = on)
        .with_typing(move |typing| {
            if let Typing::Key { key, .. } = typing {
                pressed.lock().unwrap().push(key);
            }
            true
        });
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    let h = Harness { provider: p, queue, input, log, layer, typed };
    h.focus(MAIL).await;
    h
}

impl Harness {
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(300)).await;
    }

    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        self.settle().await;
    }

    async fn command(&self, id: &str) {
        self.input.send(UserInput::Command { id: id.into(), repeat: 1, at: Instant::now() }).unwrap();
        self.settle().await;
    }

    async fn letter(&self, character: char) {
        self.input.send(UserInput::Typed { character, at: Instant::now() }).unwrap();
        self.settle().await;
    }

    fn last(&self) -> String {
        let t = self.log.lock().unwrap().transcript();
        t.lines().filter_map(|l| l.strip_prefix("say  ")).next_back().unwrap_or_default().trim_matches('"').to_string()
    }

    fn on(&self, layer: u32) -> bool {
        *self.layer.lock().unwrap() & layer != 0
    }
}

#[tokio::test(start_paused = true)]
async fn what_a_notification_offers_is_counted_listed_and_done() {
    let h = start().await;
    assert_eq!(h.last(), "Message from Ada, 2 actions");
    assert!(h.on(layers::NOTIFICATION), "the Applications key is Auri's");
    h.command("notifications.actions").await;
    assert_eq!(h.last(), "Notification actions. Reply & archive, 1 of 2");
    assert!(h.on(layers::MODAL));
    h.command("modal.next").await;
    assert_eq!(h.last(), "Delete, 2 of 2");
    h.letter('r').await;
    assert_eq!(h.last(), "Reply & archive, 1 of 2");
    h.command("modal.accept").await;
    assert_eq!(h.provider.focus_grabs(), [node(REPLY)], "the button has the focus before Enter is pressed");
    assert_eq!(*h.typed.lock().unwrap(), ["enter"]);
    assert!(!h.on(layers::MODAL));
}

#[tokio::test(start_paused = true)]
async fn a_notification_that_offers_nothing_says_so() {
    let h = start().await;
    h.focus(BACKUP).await;
    assert_eq!(h.last(), "Backup finished");
    h.command("notifications.actions").await;
    assert_eq!(h.last(), "No action");
    assert!(!h.on(layers::MODAL));
}

#[tokio::test(start_paused = true)]
async fn an_action_that_is_gone_presses_nothing() {
    let h = start().await;
    h.command("notifications.actions").await;
    h.provider.set_gone(&node(REPLY));
    h.command("modal.accept").await;
    assert_eq!(h.last(), "Action no longer available");
    assert!(h.typed.lock().unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_list_closes_with_escape_and_when_the_focus_goes_to_another() {
    let h = start().await;
    h.command("notifications.actions").await;
    h.command("modal.cancel").await;
    assert_eq!(h.last(), "Message from Ada, notification, 2 actions");
    assert!(!h.on(layers::MODAL));
    h.command("notifications.actions").await;
    h.focus(BACKUP).await;
    assert!(!h.on(layers::MODAL), "the keys are the desktop's again");
    assert!(h.typed.lock().unwrap().is_empty());
}
