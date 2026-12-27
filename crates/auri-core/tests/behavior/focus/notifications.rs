//! Orca's notification presenter: the notifications Auri said are kept, and
//! said again (the last, the one before or after) with how long ago they
//! came, or listed in a window that asks for them and has them cleared. The
//! popups of the program that shows the desktop's notifications are
//! notifications too. Against the in-memory provider.
use crate::support::page;
use auri_control::CoreRequest;
use page::*;

const DAEMON: &str = ":1.77";

fn quiet() -> CoreConfig {
    CoreConfig { announce_lifecycle: false, read_on_load: false, ..Default::default() }
}

impl Harness {
    /// A notification of another application comes, saying `text`.
    async fn notified(&self, n: u32, text: &str) -> String {
        let app = self.provider.add(NodeId::new(DAEMON, "/app", 0), None, Role::Application, "Shell", &[]);
        let note = self.provider.add(NodeId::new(DAEMON, format!("/note/{n}"), 0), Some(&app), Role::Notification, "", &[State::Showing]);
        self.provider.set_content(&note, text);
        self.queue.push(AxEvent::now(EventKind::Appeared(note)));
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.last()
    }

    async fn pressed(&self, id: &str) -> String {
        self.command(id).await;
        self.last()
    }
}

/// What is said of a notification kept, without how long ago it came.
fn kept(said: &str) -> &str {
    let (text, ago) =
        said.rsplit_once(' ').and_then(|(rest, _)| rest.rsplit_once(' ')).and_then(|(rest, unit)| Some((rest.rsplit_once(' ')?.0, unit))).unwrap();
    assert!(matches!(ago, "second" | "seconds"), "{said}");
    text
}

#[tokio::test(start_paused = true)]
async fn the_notifications_said_are_said_again_the_last_and_the_ones_before_and_after() {
    let h = start_windowed(quiet(), true);
    h.focus(DOCS).await;
    assert_eq!(h.pressed("notifications.last").await, "No notification messages");
    assert_eq!(h.pressed("notifications.previous").await, "No notification messages");
    assert_eq!(h.notified(1, "Build done").await, "notification, Build done");
    h.notified(2, "Battery low").await;
    h.notified(3, "Ada: are you there?").await;
    assert_eq!(kept(&h.pressed("notifications.last").await), "Ada: are you there?");
    assert_eq!(kept(&h.pressed("notifications.previous").await), "Battery low");
    assert_eq!(kept(&h.pressed("notifications.previous").await), "Build done");
    // At the oldest, Orca's "Top" and the oldest again; at the newest, "Bottom".
    let top = h.pressed("notifications.previous").await;
    assert!(top.starts_with("Top") && kept(&top).ends_with("Build done"), "{top}");
    assert_eq!(kept(&h.pressed("notifications.next").await), "Battery low");
    assert_eq!(kept(&h.pressed("notifications.next").await), "Ada: are you there?");
    let bottom = h.pressed("notifications.next").await;
    assert!(bottom.starts_with("Bottom") && kept(&bottom).ends_with("Ada: are you there?"), "{bottom}");
    assert!(h.pressed("notifications.last").await.ends_with("0 seconds ago"));
}

#[tokio::test(start_paused = true)]
async fn a_popup_of_the_notification_program_is_a_notification_and_is_kept() {
    let h = start_windowed(quiet(), true);
    h.focus(DOCS).await;
    let app = h.provider.add(NodeId::new(DAEMON, "/app", 0), None, Role::Application, "xfce4-notifyd", &[]);
    let popup = h.provider.add(NodeId::new(DAEMON, "/popup", 0), Some(&app), Role::Window, "", &[State::Showing]);
    h.provider.set_content(&popup, "Build done All tests passed");
    let before = h.said().len();
    h.queue.push(AxEvent::now(EventKind::Notified(popup.clone())));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.said()[before..], ["notification, Build done All tests passed"]);
    // Reported twice: said once.
    h.queue.push(AxEvent::now(EventKind::Notified(popup)));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.said().len(), before + 1);
    assert_eq!(kept(&h.pressed("notifications.last").await), "Build done All tests passed");
    // One with no words is not said, nor kept.
    let empty = h.provider.add(NodeId::new(DAEMON, "/empty", 0), Some(&app), Role::Window, "", &[State::Showing]);
    h.queue.push(AxEvent::now(EventKind::Notified(empty)));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(kept(&h.pressed("notifications.last").await), "Build done All tests passed");
}

#[tokio::test(start_paused = true)]
async fn the_list_shows_the_newest_first_and_clear_forgets_them() {
    let h = start_windowed(quiet(), true);
    h.focus(DOCS).await;
    // None to list: said, as Orca says it, and no window.
    assert_eq!(h.pressed("notifications.list").await, "No notification messages");
    assert!(h.opened().is_empty());
    h.notified(1, "Build done").await;
    h.notified(2, "Battery low").await;
    let before = h.said().len();
    h.command("notifications.list").await;
    assert_eq!((h.opened(), h.said().len()), (vec!["notifications".to_string()], before));
    let listed = h.ask(CoreRequest::NotificationsDescribe).await;
    assert_eq!(listed.title, "2 notifications");
    let texts: Vec<&str> = listed.notifications.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(texts, ["Battery low", "Build done"]);
    assert!(listed.notifications.iter().all(|n| n.received.ends_with("seconds ago")), "{listed:?}");
    h.ask(CoreRequest::NotificationsClear).await;
    // Cleared, it is said there are none, as Orca's list says it.
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert_eq!(h.said().last().map(String::as_str), Some("No notification messages"));
    assert_eq!(h.pressed("notifications.last").await, "No notification messages");
    assert!(h.ask(CoreRequest::NotificationsDescribe).await.notifications.is_empty());
}

#[tokio::test(start_paused = true)]
async fn only_the_last_55_are_kept_and_no_window_is_said_so() {
    let h = start_windowed(quiet(), false);
    h.focus(DOCS).await;
    for n in 0..60 {
        h.notified(n, &format!("Message {n}")).await;
    }
    let listed = h.ask(CoreRequest::NotificationsDescribe).await;
    assert_eq!(listed.notifications.len(), 55);
    assert_eq!((listed.notifications[0].text.as_str(), listed.notifications[54].text.as_str()), ("Message 59", "Message 5"));
    assert_eq!(h.pressed("notifications.list").await, "The Auri menu could not be opened");
}

#[tokio::test(start_paused = true)]
async fn what_a_notification_says_by_its_description_is_kept_and_said_again_on_demand() {
    let h = start_windowed(quiet(), true);
    h.focus(DOCS).await;
    let app = h.provider.add(NodeId::new(DAEMON, "/app", 0), None, Role::Application, "Shell", &[]);
    let note = h.provider.add(NodeId::new(DAEMON, "/updater", 0), Some(&app), Role::Notification, "Updater", &[State::Showing]);
    h.provider.update(&note, |s| s.description = "Restart required".into());
    h.queue.push(AxEvent::now(EventKind::Appeared(note)));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.last(), "Updater, notification, Restart required");
    // NVDA's on-demand speech mode: what is asked for is said.
    h.command("speech.mode").await;
    assert_eq!(h.last(), "Speech mode on-demand");
    assert_eq!(kept(&h.pressed("notifications.last").await), "Updater Restart required");
}

#[tokio::test(start_paused = true)]
async fn the_list_fits_on_a_line_of_the_control_protocol() {
    let h = start_windowed(quiet(), true);
    h.focus(DOCS).await;
    for n in 0..55 {
        h.notified(n, &format!("{n} {}", "ğ".repeat(1000))).await;
    }
    let listed = h.ask(CoreRequest::NotificationsDescribe).await;
    let written: usize = listed.notifications.iter().map(|n| n.text.len() + n.received.len()).sum();
    assert!(written <= auri_protocol::MAX_LINE / 2, "{written} bytes");
    // The newest are there, the oldest left out; the title counts those listed.
    assert!(listed.notifications.len() < 55 && listed.notifications[0].text.starts_with("54 "));
    assert_eq!(listed.title, format!("{} notifications", listed.notifications.len()));
}
