//! What is said without the user's asking: Auri's own words in its language,
//! what an application announces, the status bar, alerts, progress.
use crate::support::text as support;
use support::*;

#[tokio::test(start_paused = true)]
async fn auri_speaks_its_own_words_in_the_configured_language() {
    let h = start(CoreConfig { language: auri_i18n::Language::Turkish, ..Default::default() });
    // Role words, and what a hidden field says of itself.
    h.provider.set_text(&node(PASSWORD), "secret", 0);
    h.focus(PASSWORD).await;
    assert!(h.last().contains("parola yazı alanı"), "{}", h.last());
    h.command("read.line", 1).await;
    assert_eq!(h.last(), "gizli, 6 karakter");
    // Messages, and names of characters.
    h.command("no.such-command", 1).await;
    assert_eq!(h.last(), "Bilinmeyen komut");
    h.focus(NAME).await;
    h.provider.set_text(&node(NAME), "a.", 2);
    h.command("read.line", 1).await;
    h.remove(NAME, KeyCause::Backspace, 1, 1, 1).await;
    assert_eq!(h.last(), "nokta");
    // What applications show is never translated.
    h.command("read.line", 1).await;
    assert_eq!(h.last(), "a");
}

#[tokio::test(start_paused = true)]
async fn what_an_application_announces_is_said_once_and_does_not_interrupt() {
    let h = default();
    h.focus(NAME).await;
    let before = h.said().len();
    let announce = |text: &str| EventKind::Announcement { node: node(BUTTON), text: text.into(), assertive: false, live: false };
    h.event(announce("Three new messages")).await;
    assert_eq!(h.one_new(before), "Three new messages");
    // What is being spoken is not cut off for it.
    {
        let log = h.log.lock().unwrap();
        assert!(log.entries().all(|e| e.fate != Some(auri_speech::Fate::Superseded)), "{:?}", log.entries().collect::<Vec<_>>());
    }
    // The same words again at once are a repetition by the toolkit, not news.
    h.queue.push(AxEvent::now(announce("Saved")));
    h.queue.push(AxEvent::now(announce("Saved")));
    h.settle().await;
    assert_eq!(h.said()[before + 1..], ["Saved"]);
    tokio::time::sleep(Duration::from_secs(2)).await;
    h.event(announce("Saved")).await;
    assert_eq!(h.said()[before + 1..], ["Saved", "Saved"]);
    // Nothing to say, and far too much to say.
    h.event(announce("  \n ")).await;
    h.event(announce(&"x".repeat(5000))).await;
    assert_eq!(h.said().len(), before + 4);
    assert_eq!(h.last().chars().count(), 1000);
}

#[tokio::test(start_paused = true)]
async fn the_same_words_after_another_key_are_news_and_are_said_again() {
    // An application that reads its own document (an office suite on the web) says the letter
    // the caret came to: the same letter twice, for two quick presses of an arrow key.
    let h = default();
    h.focus(NAME).await;
    let before = h.said().len();
    let letter = || EventKind::Announcement { node: node(BUTTON), text: "a".into(), assertive: true, live: true };
    h.key(KeyCause::Move { unit: MoveUnit::Character, select: false });
    h.event(letter()).await;
    h.key(KeyCause::Move { unit: MoveUnit::Character, select: false });
    h.event(letter()).await;
    assert_eq!(h.said()[before..], ["a", "a"]);
    // Without a key between them, the second is a repetition.
    h.event(letter()).await;
    assert_eq!(h.said()[before..], ["a", "a"]);
    // Two keys in a quick run, both pressed before the first answer comes: each is answered.
    tokio::time::sleep(Duration::from_secs(2)).await;
    h.key(KeyCause::Move { unit: MoveUnit::Character, select: false });
    h.key(KeyCause::Move { unit: MoveUnit::Character, select: false });
    h.event(letter()).await;
    tokio::time::sleep(Duration::from_millis(40)).await;
    h.event(letter()).await;
    tokio::time::sleep(Duration::from_millis(40)).await;
    h.event(letter()).await;
    assert_eq!(h.said()[before..], ["a", "a", "a", "a"]);
    // One change a browser reports twice at the same moment is said once, whatever keys were pressed.
    tokio::time::sleep(Duration::from_secs(2)).await;
    h.key(KeyCause::Focus);
    h.key(KeyCause::Other);
    h.queue.push(AxEvent::now(letter()));
    h.queue.push(AxEvent::now(letter()));
    h.settle().await;
    assert_eq!(h.said()[before..], ["a", "a", "a", "a", "a"]);
}

#[tokio::test(start_paused = true)]
async fn the_status_bar_is_read_when_asked_for() {
    let h = default();
    h.focus(NAME).await;
    h.command("read.status-bar", 1).await;
    assert_eq!(h.last(), "No status bar found");
    // A status bar changes without a word being said about it …
    let bar = h.provider.add(node(80), Some(&node(2)), Role::StatusBar, "Saved 2 files", &[State::Showing]);
    let before = h.said().len();
    h.event(EventKind::Changed(bar)).await;
    assert_eq!(h.said().len(), before);
    // … and is read by the command: said, spelled, copied.
    h.command("read.status-bar", 1).await;
    assert_eq!(h.last(), "Saved 2 files");
    h.command("read.status-bar", 2).await;
    assert_eq!(h.last(), "S  a  v  e  d  space  2  space  f  i  l  e  s");
    h.provider.update(&node(80), |s| s.name = String::new());
    h.command("read.status-bar", 1).await;
    assert_eq!(h.last(), "The status bar is empty");
}

const OTHER_APP: &str = ":1.99";

#[tokio::test(start_paused = true)]
async fn an_alert_that_appears_in_the_application_is_said_with_what_it_shows() {
    let h = default();
    h.focus(NAME).await;
    let alert = h.provider.add(node(81), Some(&node(2)), Role::Alert, "Warning", &[State::Showing]);
    h.provider.set_content(&alert, "Disk almost full");
    let before = h.said().len();
    h.event(EventKind::Appeared(alert.clone())).await;
    assert_eq!(h.one_new(before), "Warning, alert, Disk almost full");
    // Reported again at once (toolkits report every part of it): said once.
    h.event(EventKind::Appeared(alert.clone())).await;
    assert_eq!(h.said().len(), before + 1);
    // Something else that appears is not news.
    let panel = h.provider.add(node(82), Some(&node(2)), Role::Panel, "Tools", &[State::Showing]);
    h.event(EventKind::Appeared(panel)).await;
    assert_eq!(h.said().len(), before + 1);
}

#[tokio::test(start_paused = true)]
async fn alerts_of_other_applications_are_not_said_but_notifications_are() {
    let h = default();
    h.focus(NAME).await;
    let other = auri_ax::NodeId::new(OTHER_APP, "/a", 0);
    let app = h.provider.add(other, None, Role::Application, "Shell", &[]);
    let alert = h.provider.add(auri_ax::NodeId::new(OTHER_APP, "/alert", 0), Some(&app), Role::Alert, "Update failed", &[State::Showing]);
    let note = h.provider.add(auri_ax::NodeId::new(OTHER_APP, "/note", 0), Some(&app), Role::Notification, "", &[State::Showing]);
    h.provider.set_content(&note, "Ada: are you there?");
    let before = h.said().len();
    h.event(EventKind::Appeared(alert)).await;
    assert_eq!(h.said().len(), before);
    h.event(EventKind::Appeared(note)).await;
    assert_eq!(h.one_new(before), "notification, Ada: are you there?");
}

#[tokio::test(start_paused = true)]
async fn a_notification_with_nothing_in_it_is_not_said_until_it_has_words() {
    let h = default();
    h.focus(NAME).await;
    let note = h.provider.add(node(84), Some(&node(2)), Role::Notification, "", &[State::Showing]);
    let before = h.said().len();
    h.event(EventKind::Appeared(note.clone())).await;
    assert_eq!(h.said().len(), before);
    h.provider.set_content(&note, "Search key not found");
    h.event(EventKind::Appeared(note)).await;
    assert_eq!(h.one_new(before), "notification, Search key not found");
}

#[tokio::test(start_paused = true)]
async fn progress_is_said_now_and_then_and_when_it_is_done() {
    let h = default();
    h.focus(NAME).await;
    let bar = h.provider.add(node(83), Some(&node(2)), Role::ProgressBar, "Copying", &[State::Showing]);
    let set = |percent: f64| h.provider.update(&node(83), |s| s.value = Some(Value { current: percent, minimum: 0.0, maximum: 100.0, text: None }));
    let before = h.said().len();
    set(10.0);
    h.event(EventKind::ProgressChanged(bar.clone())).await;
    assert_eq!(h.one_new(before), "Copying, 10 percent");
    // Not every step: the next one is said ten seconds later.
    set(20.0);
    h.event(EventKind::ProgressChanged(bar.clone())).await;
    assert_eq!(h.said().len(), before + 1);
    tokio::time::sleep(Duration::from_secs(10)).await;
    set(50.0);
    h.event(EventKind::ProgressChanged(bar.clone())).await;
    assert_eq!(h.last(), "50 percent");
    // The end is said at once, and once.
    set(100.0);
    h.event(EventKind::ProgressChanged(bar.clone())).await;
    h.event(EventKind::ProgressChanged(bar.clone())).await;
    assert_eq!(h.said()[before..], ["Copying, 10 percent", "50 percent", "100 percent"]);
}

#[tokio::test(start_paused = true)]
async fn progress_is_not_said_when_switched_off() {
    let h = start(CoreConfig { progress_bars: auri_control::ProgressOutput::Off, ..Default::default() });
    h.focus(NAME).await;
    let bar = h.provider.add(node(83), Some(&node(2)), Role::ProgressBar, "Copying", &[State::Showing]);
    h.provider.update(&node(83), |s| s.value = Some(Value { current: 10.0, minimum: 0.0, maximum: 100.0, text: None }));
    let before = h.said().len();
    h.event(EventKind::ProgressChanged(bar)).await;
    assert_eq!(h.said().len(), before);
}
