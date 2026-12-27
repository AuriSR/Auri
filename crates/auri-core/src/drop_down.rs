//! Alt+Down and Alt+Up on a drop-down that does not take them itself.
//!
//! A combo box opens with Alt+Down and closes with Alt+Up: the user of a
//! Windows screen reader expects it, and most toolkits do it themselves
//! (GTK 3, Qt and wxWidgets were tried: all three open the list). The
//! drop-down of GTK 4 does not: it opens with Space or Enter only. While
//! focus is on one, or in its open list, the two keys are Auri's, and
//! Auri clicks the button of the drop-down for the user, which opens it
//! when it is closed and closes it when it is open. What is said then is
//! what the application reports: the list and the item focus went to, or
//! the drop-down focus came back to.

use super::*;
use auri_ax::Toolkit;

/// How many levels above the focus the drop-down of an open list is looked
/// for: GTK 4 has the item five levels inside it.
const DROP_DOWN_DEPTH: usize = 8;

/// A drop-down that Auri opens and closes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Opener {
    combo: NodeId,
    /// The button of it, when it is what has the focus: otherwise it is
    /// looked for when the key is pressed.
    button: Option<NodeId>,
}

/// The drop-down the focus is on (`subject`, with `reported` the part of it
/// that the application says has the focus) or in the open list of, when
/// it is one that Auri opens and closes.
pub(super) fn opener(subject: &Snapshot, ancestors: &[Snapshot], reported: &NodeId) -> Option<Opener> {
    let ours = |s: &Snapshot| s.role() == Role::ComboBox && s.toolkit == Toolkit::Gtk4;
    if ours(subject) {
        let button = Some(reported.clone()).filter(|part| part != subject.id());
        return Some(Opener { combo: subject.id().clone(), button });
    }
    // In its list: on an item of it, not in a field for typing that it may have.
    if !matches!(subject.role(), Role::ListItem | Role::List | Role::MenuItem | Role::Menu) {
        return None;
    }
    let combo = ancestors.iter().take(DROP_DOWN_DEPTH).find(|a| ours(a))?;
    Some(Opener { combo: combo.node.clone()?, button: None })
}

impl<P: Provider> Core<P> {
    /// Alt+Down or Alt+Up on a drop-down that Auri opens and closes: its
    /// button is clicked. Without one, the key is the application's after all.
    pub(super) async fn open_or_close(&mut self, at: Instant) {
        let Some(opener) = self.tracker.opener.clone() else { return self.pass_key(at) };
        let button = match opener.button {
            Some(button) => Some(button),
            None => self.provider.find_role(&opener.combo, Role::ToggleButton).await.ok().flatten(),
        };
        let clicked = match button {
            Some(button) => self.provider.activate(&button).await.unwrap_or(false),
            None => false,
        };
        if !clicked {
            self.pass_key(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use auri_testkit::node;

    fn of(toolkit: Toolkit, role: Role, id: u32) -> Snapshot {
        Snapshot { node: Some(node(id)), role: Some(role), toolkit, ..Default::default() }
    }

    #[test]
    fn a_drop_down_of_gtk_4_is_opened_by_auri_and_no_other() {
        let combo = of(Toolkit::Gtk4, Role::ComboBox, 1);
        let button = of(Toolkit::Gtk4, Role::ToggleButton, 2);
        // Focus on its button: the user is on the drop-down, and the button is what is clicked.
        let on_it = opener(&combo, &[], button.id()).expect("a drop-down of GTK 4");
        assert_eq!((on_it.combo, on_it.button), (combo.id().clone(), Some(button.id().clone())));
        // Focus on the drop-down itself: its button is looked for when the key comes.
        assert_eq!(opener(&combo, &[], combo.id()).and_then(|o| o.button), None);
        // In its open list, some levels inside it.
        let item = of(Toolkit::Gtk4, Role::ListItem, 3);
        let inside = [of(Toolkit::Gtk4, Role::List, 4), of(Toolkit::Gtk4, Role::Panel, 5), combo.clone()];
        assert_eq!(opener(&item, &inside, item.id()).map(|o| o.combo), Some(combo.id().clone()));
        // Not from a field inside a combo box, which is typed into.
        assert_eq!(opener(&of(Toolkit::Gtk4, Role::Entry, 6), std::slice::from_ref(&combo), combo.id()), None);
        // The combo boxes of the other toolkits take the keys themselves.
        for toolkit in [Toolkit::Gtk3, Toolkit::Qt, Toolkit::Chromium, Toolkit::Gecko, Toolkit::Other] {
            assert_eq!(opener(&of(toolkit, Role::ComboBox, 7), &[], combo.id()), None, "{toolkit:?}");
        }
    }
}
