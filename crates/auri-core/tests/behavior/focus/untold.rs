//! Focus that went to something its toolkit says nothing of.

use crate::support::text as support;
use support::*;

/// Every object of the window as this toolkit has it, and the focus in it.
async fn form_of(toolkit: auri_ax::Toolkit) -> Harness {
    let h = default();
    for n in [2, NAME, BUTTON] {
        h.provider.update(&node(n), |s| s.toolkit = toolkit);
    }
    h.provider.update(&node(2), |s| s.top_level = true);
    h.focus(NAME).await;
    h
}

/// A new tab opens: what had the focus says that it lost it.
async fn focus_goes_untold(h: &Harness, to: u32) {
    h.provider.set_focus(&node(to));
    h.event(EventKind::FocusLost(node(NAME))).await;
}

#[tokio::test(start_paused = true)]
async fn what_has_the_focus_is_looked_for_where_gtk_4_only_says_that_it_was_lost() {
    let h = form_of(auri_ax::Toolkit::Gtk4).await;
    focus_goes_untold(&h, BUTTON).await;
    assert_eq!(h.last(), "Save, button");
    // Told a moment later all the same, it is not said twice.
    let before = h.said().len();
    h.event(EventKind::FocusGained(node(BUTTON))).await;
    assert_eq!(h.said().len(), before);
}

#[tokio::test(start_paused = true)]
async fn focus_that_is_still_there_or_that_another_toolkit_reports_is_not_looked_for() {
    let h = form_of(auri_ax::Toolkit::Gtk4).await;
    let before = h.said().len();
    focus_goes_untold(&h, NAME).await;
    assert_eq!(h.said().len(), before);

    let h = form_of(auri_ax::Toolkit::Gtk3).await;
    let before = h.said().len();
    focus_goes_untold(&h, BUTTON).await;
    assert_eq!(h.said().len(), before);
}

#[tokio::test(start_paused = true)]
async fn a_text_that_is_read_only_while_its_document_loads_is_said_as_what_it_becomes() {
    for loads in [true, false] {
        let h = form_of(auri_ax::Toolkit::Gtk4).await;
        let loading = |s: &mut auri_ax::Snapshot| {
            s.role = Some(Role::Text);
            s.toolkit = auri_ax::Toolkit::Gtk4;
            s.states = s.states.without(State::Editable).with(State::ReadOnly);
        };
        h.provider.update(&node(NOTES), loading);
        h.provider.set_focus(&node(NOTES));
        h.queue.push(AxEvent::now(EventKind::FocusGained(node(NOTES))));
        tokio::time::sleep(Duration::from_millis(30)).await;
        if loads {
            h.provider.update(&node(NOTES), |s| {
                s.role = Some(Role::Entry);
                s.states = s.states.without(State::ReadOnly).with(State::Editable);
            });
        }
        h.settle().await;
        assert_eq!(h.last(), if loads { "Notes, edit, multi-line, First line." } else { "Notes, First line." });
    }
}
