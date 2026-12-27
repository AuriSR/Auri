//! The Touch Cursor's kinds of objects.
use super::*;
use auri_ax::{Outline, StateSet};

fn outline(role: Role, name: &str, states: &[State]) -> Outline {
    Outline { name: name.into(), states: StateSet::of(states), ..Outline::new(auri_testkit::node(1), role) }
}

#[test]
fn the_touch_cursor_stops_at_what_is_on_the_screen_and_says_something() {
    let shown = [State::Visible, State::Showing];
    assert!(stops_at(&outline(Role::Button, "", &shown)));
    assert!(stops_at(&outline(Role::Panel, "Tools", &shown)));
    assert!(!stops_at(&outline(Role::Panel, "", &shown)));
    assert!(!stops_at(&outline(Role::Filler, " ", &shown)));
    assert!(!stops_at(&outline(Role::Button, "OK", &[State::Visible])));
    assert!(of_kind(&outline(Role::Heading, "", &shown), "heading"));
    assert!(of_kind(&outline(Role::CheckBox, "", &shown), "form-field"));
    assert!(!of_kind(&outline(Role::Link, "", &[State::Visible]), "link"));
}
