//! Focus the user went to while nothing told it, or while the program was too busy to say what has it.

use crate::support::text as support;
use support::*;

async fn seconds(n: u64) {
    tokio::time::sleep(Duration::from_secs(n)).await;
}

fn app() -> String {
    node(1).app.to_string()
}

#[tokio::test(start_paused = true)]
async fn focus_in_a_program_that_was_busy_is_said_once_the_program_answers() {
    let h = default();
    h.focus(NAME).await;
    h.provider.set_unresponsive(&app(), true);
    h.focus(BUTTON).await;
    seconds(3).await;
    let before = h.said().len();
    h.provider.set_unresponsive(&app(), false);
    seconds(1).await;
    assert_eq!(h.one_new(before), "Save, button");
    seconds(10).await;
    assert_eq!(h.said().len(), before + 1);
}

#[tokio::test(start_paused = true)]
async fn a_program_that_answers_long_after_or_after_the_focus_went_is_not_said() {
    let h = default();
    h.focus(NAME).await;
    h.provider.set_unresponsive(&app(), true);
    h.focus(BUTTON).await;
    seconds(12).await;
    let before = h.said().len();
    h.provider.set_unresponsive(&app(), false);
    seconds(5).await;
    assert_eq!(h.said().len(), before, "{:?}", &h.said()[before..]);

    h.provider.set_unresponsive(&app(), true);
    h.focus(BUTTON).await;
    seconds(2).await;
    h.event(EventKind::WindowDeactivated(node(2))).await;
    let before = h.said().len();
    h.provider.set_unresponsive(&app(), false);
    seconds(5).await;
    assert_eq!(h.said().len(), before, "{:?}", &h.said()[before..]);
}

#[tokio::test(start_paused = true)]
async fn the_window_that_is_active_after_another_was_left_is_found_though_nothing_tells_of_it() {
    let h = default();
    let w = h.provider.add(node(30), Some(&node(1)), Role::Window, "Mail", &[State::Active]);
    h.provider.add(node(31), Some(&w), Role::Button, "Send", &[State::Focusable]);
    h.focus(NAME).await;
    let before = h.said().len();
    h.queue.push(AxEvent::now(EventKind::WindowDeactivated(node(2))));
    h.provider.set_focus(&node(31));
    h.provider.set_active_window(Some(&w));
    seconds(3).await;
    assert_eq!(h.said()[before..], ["Mail, window. Send, button"]);
}
