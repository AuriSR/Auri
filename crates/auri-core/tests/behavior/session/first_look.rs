//! Auri started while the user signs in, before anything can be read.

use crate::support::text as support;
use support::*;

#[tokio::test(start_paused = true)]
async fn what_becomes_active_without_a_word_soon_after_auri_starts_is_said() {
    let h = default();
    h.settle().await;
    assert_eq!(h.said(), Vec::<String>::new());
    // The desktop came up, and tells nothing of it.
    h.provider.set_focus(&node(BUTTON));
    h.provider.set_active_window(Some(&node(2)));
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(h.said(), ["Form, window. Save, button"]);
}

#[tokio::test(start_paused = true)]
async fn a_report_from_before_auri_looked_does_not_keep_what_it_found_from_being_said() {
    let h = default();
    h.settle().await;
    h.provider.set_focus(&node(BUTTON));
    h.provider.set_active_window(Some(&node(2)));
    // It is found, and as it is about to be said, a report that it was left comes in late.
    tokio::time::sleep(Duration::from_millis(210)).await;
    h.queue.push(AxEvent::now(EventKind::WindowDeactivated(node(2))));
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(h.said(), ["Form, window. Save, button"]);
}

#[tokio::test(start_paused = true)]
async fn once_something_has_the_focus_or_after_a_while_nothing_is_looked_for() {
    let h = default();
    h.focus(NOTES).await;
    let before = h.said().len();
    h.provider.set_active_window(Some(&node(2)));
    h.provider.set_focus(&node(BUTTON));
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert_eq!(h.said().len(), before);

    let h = default();
    tokio::time::sleep(Duration::from_secs(10)).await;
    h.provider.set_active_window(Some(&node(2)));
    h.provider.set_focus(&node(BUTTON));
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert_eq!(h.said(), Vec::<String>::new());
}
