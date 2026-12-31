//! Declared corrections for known toolkit and application defects.
//!
//! A quirk is data: what it matches and which of a fixed set of actions it
//! applies. Code that needs no more than a repaired snapshot calls
//! [`apply`] and names no toolkit or application itself. Every record names the
//! observation that justifies it.

use crate::{Role, Snapshot, State, StateSet, Toolkit};

/// What a snapshot-stage quirk does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repair {
    /// Replace the role.
    Role(Role),
    /// Remove a name that is only the application's name.
    DropApplicationName,
    /// Add the "has popup" state when the object has children.
    PopupWhenItHasChildren,
    /// Remove a name that only says where a box stands in the toolkit's own
    /// layout ("Browse Header Stack"), which tells a user nothing.
    DropLayoutName,
    /// Remove a name that is only the address of an empty page ("about:blank"):
    /// the browser's stand-in for a title the document does not have.
    DropBlankAddressName,
    /// Cut the end of a name that says where the window is in the words of a programmer ("Desktop @ QRect(0,0 1280x800)").
    CutRectangleFromName,
    /// What takes the focus is a page of text to read, whatever its role says.
    PageOfText,
    /// A text that takes the focus and cannot be typed into is a read-only field.
    ReadOnlyField,
    /// The same of what is no text by its role: only where it has several lines, as a caption never has.
    ReadOnlyPage,
    /// A cell or a row that has a place among all of its view, not in a row and a column, is an item.
    ItemWithAPlace,
}

/// How the names GTK 3 gives the boxes of its own dialogs end.
const LAYOUT_NAME_ENDINGS: [&str; 3] = [" Revealer", " Stack", " Layer"];

/// One declared snapshot quirk.
#[derive(Clone, Copy, Debug)]
pub struct SnapshotQuirk {
    pub id: &'static str,
    pub toolkit: Toolkit,
    /// Role the object reports.
    pub role: Role,
    /// Role its parent must have, when the quirk depends on position.
    pub parent_role: Option<Role>,
    /// The applications it is known of; none named: any.
    pub applications: &'static [&'static str],
    pub repair: Repair,
    /// The observation or upstream report behind the record.
    pub reference: &'static str,
}

/// The built-in snapshot quirks.
pub const SNAPSHOT_QUIRKS: &[SnapshotQuirk] = &[
    SnapshotQuirk {
        id: "qt-toplevel-filler-is-window",
        toolkit: Toolkit::Qt,
        role: Role::Filler,
        parent_role: Some(Role::Application),
        applications: &[],
        repair: Repair::Role(Role::Window),
        reference: "a Qt 6 top-level widget is exposed as a filler named after the window title",
    },
    SnapshotQuirk {
        id: "qt-menu-named-after-application",
        toolkit: Toolkit::Qt,
        role: Role::Menu,
        parent_role: None,
        applications: &[],
        repair: Repair::DropApplicationName,
        reference: "Qt 6.12 widgets fixture: the popup of a menu-bar item is named after the application, not after the item",
    },
    SnapshotQuirk {
        id: "qt-menu-item-with-children-opens-a-menu",
        toolkit: Toolkit::Qt,
        role: Role::MenuItem,
        parent_role: None,
        applications: &[],
        repair: Repair::PopupWhenItHasChildren,
        reference: "Qt 6.12 widgets fixture: an item that opens a submenu has the menu as its child and no state that says so",
    },
    SnapshotQuirk {
        id: "gtk3-layout-panel-name",
        toolkit: Toolkit::Gtk3,
        role: Role::Panel,
        parent_role: None,
        applications: &[],
        repair: Repair::DropLayoutName,
        reference: "GTK 3.24 file chooser (Pluma's Open dialog): its path bar sits in panels named \"Browse Header Revealer\" and \"Browse Header Stack\"",
    },
    SnapshotQuirk {
        id: "gtk3-layout-filler-name",
        toolkit: Toolkit::Gtk3,
        role: Role::Filler,
        parent_role: None,
        applications: &[],
        repair: Repair::DropLayoutName,
        reference: "GTK 3.24 file chooser (Pluma's Open dialog): a filler named \"PathBar Layer\" holds its path bar",
    },
    SnapshotQuirk {
        id: "gecko-frame-document-named-by-its-blank-address",
        toolkit: Toolkit::Gecko,
        role: Role::Document,
        parent_role: None,
        applications: &[],
        repair: Repair::DropBlankAddressName,
        reference: "Firefox 2026-12: the document of a frame without a title is named \"about:srcdoc\" or \"about:blank\" (the frame an online editor takes its keys in), said before the field in it",
    },
    SnapshotQuirk {
        id: "wnck-workspace-switcher",
        toolkit: Toolkit::Gtk3,
        role: Role::Unknown(67),
        parent_role: None,
        applications: &["mate-panel", "wnck-applet"],
        repair: Repair::Role(Role::Pager),
        reference: "MATE 1.28, Bottom Panel: the workspace switcher takes the focus with the role unknown, no name and nothing inside it",
    },
    SnapshotQuirk {
        id: "papers-page",
        toolkit: Toolkit::Gtk4,
        role: Role::Paragraph,
        parent_role: None,
        applications: &["papers"],
        repair: Repair::PageOfText,
        reference: "Papers 50: the page shown is a paragraph that takes the focus, its text the page's, its caret that of the caret navigation (F7)",
    },
    SnapshotQuirk {
        id: "gtk3-read-only-field",
        toolkit: Toolkit::Gtk3,
        role: Role::Text,
        parent_role: None,
        applications: &[],
        repair: Repair::ReadOnlyField,
        reference: "GTK 3.24: an entry or a text view that cannot be changed has no state \"editable\", and none that says it is read only",
    },
    SnapshotQuirk {
        id: "qt-page-of-text",
        toolkit: Toolkit::Qt,
        role: Role::Label,
        parent_role: None,
        applications: &[],
        repair: Repair::ReadOnlyPage,
        reference: "Qt 6.12: a QTextBrowser (help, licences, the messages of Konversation) is a label of several lines that takes the focus and is read only",
    },
    SnapshotQuirk {
        id: "gtk4-item-of-a-grid-view",
        toolkit: Toolkit::Gtk4,
        role: Role::Cell,
        parent_role: None,
        applications: &[],
        repair: Repair::ItemWithAPlace,
        reference: "GTK 4.24, GNOME's Files 51: the files shown as icons are cells of a table without rows, each with its place among all of them",
    },
    SnapshotQuirk {
        id: "gtk4-row-of-a-column-view",
        toolkit: Toolkit::Gtk4,
        role: Role::Unknown(90),
        parent_role: None,
        applications: &[],
        repair: Repair::ItemWithAPlace,
        reference: "GTK 4.24, GNOME's Files 51: the files shown as a list are rows of a table that take the focus, each with its place among all of them",
    },
    SnapshotQuirk {
        id: "plasma-desktop-named-with-its-rectangle",
        toolkit: Toolkit::Qt,
        role: Role::Window,
        parent_role: None,
        applications: &["plasmashell"],
        repair: Repair::CutRectangleFromName,
        reference: "Plasma 6.8 gives the window of the desktop the title \"Desktop @ QRect(0,0 1280x800)\"",
    },
];

/// The states without what a toolkit says wrongly with them, for whatever reads states and no snapshot. `toolkit` is
/// asked only where it matters.
///
/// Chromium 146 takes "enabled" and "sensitive" away from a control that is read only, as from one that is
/// unavailable, and says "read only" of the first alone. Firefox 160 says of a field how many lines it has and never
/// that it is read only: such a field only lacks "editable", which one that is unavailable has.
#[must_use]
pub fn states_repaired(states: StateSet, toolkit: impl FnOnce() -> Toolkit) -> StateSet {
    let doubtful = states.contains(State::ReadOnly) && !states.contains(State::Enabled) && !states.contains(State::Sensitive);
    let field = states.contains(State::SingleLine) || states.contains(State::MultiLine);
    let untold = field && states.contains(State::Focusable) && !states.contains(State::Editable) && !states.contains(State::ReadOnly);
    if !doubtful && !untold {
        return states;
    }
    match toolkit() {
        Toolkit::Chromium if doubtful => states.with(State::Enabled).with(State::Sensitive),
        Toolkit::Gecko if untold => states.with(State::ReadOnly),
        _ => states,
    }
}

/// Apply every matching quirk. `parent_role` is the role of the object's
/// parent when the caller knows it; `application` is the name of the
/// application the object belongs to.
pub fn apply(snapshot: &mut Snapshot, parent_role: Option<Role>, application: &str) {
    for q in SNAPSHOT_QUIRKS {
        if q.toolkit != snapshot.toolkit || snapshot.role != Some(q.role) {
            continue;
        }
        if !q.applications.is_empty() && !q.applications.iter().any(|a| application.trim().eq_ignore_ascii_case(a)) {
            continue;
        }
        if q.parent_role.is_some() && q.parent_role != parent_role {
            continue;
        }
        match q.repair {
            Repair::Role(r) => snapshot.role = Some(r),
            Repair::DropApplicationName => {
                // Programs of KDE write their name with a capital there ("Kate") and without one on the bus.
                if application.is_empty() || !snapshot.name.trim().eq_ignore_ascii_case(application.trim()) {
                    continue;
                }
                snapshot.name.clear();
                snapshot.name_source = crate::NameSource::None;
            }
            Repair::PopupWhenItHasChildren => {
                if snapshot.child_count <= 0 || snapshot.states.contains(State::HasPopup) {
                    continue;
                }
                snapshot.states = snapshot.states.with(State::HasPopup);
            }
            Repair::DropBlankAddressName => {
                if !matches!(snapshot.name.trim(), "about:blank" | "about:srcdoc") {
                    continue;
                }
                snapshot.name.clear();
                snapshot.name_source = crate::NameSource::None;
            }
            Repair::ItemWithAPlace => {
                if snapshot.position.is_none() {
                    continue;
                }
                snapshot.role = Some(Role::ListItem);
            }
            Repair::CutRectangleFromName => {
                let Some(name) = snapshot.name.split_once(" @ QRect(").map(|(name, _)| name.to_string()) else { continue };
                snapshot.name = name;
            }
            Repair::PageOfText => {
                if !snapshot.states.contains(State::Focusable) {
                    continue;
                }
                snapshot.role = Some(Role::Text);
                snapshot.states = snapshot.states.with(State::MultiLine);
            }
            Repair::ReadOnlyField => {
                if !snapshot.states.contains(State::Focusable) || snapshot.states.contains(State::Editable) {
                    continue;
                }
                snapshot.role = Some(Role::Entry);
                snapshot.states = snapshot.states.with(State::ReadOnly);
            }
            Repair::ReadOnlyPage => {
                let read = [State::Focusable, State::MultiLine, State::ReadOnly].iter().all(|s| snapshot.states.contains(*s));
                if !read || snapshot.states.contains(State::Editable) {
                    continue;
                }
                snapshot.role = Some(Role::Entry);
            }
            Repair::DropLayoutName => {
                if !LAYOUT_NAME_ENDINGS.iter().any(|end| snapshot.name.trim_end().ends_with(end)) {
                    continue;
                }
                snapshot.name.clear();
                snapshot.name_source = crate::NameSource::None;
            }
        }
        snapshot.quirks.push(q.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qt_toplevel_filler_becomes_window() {
        let mut s = Snapshot { role: Some(Role::Filler), toolkit: Toolkit::Qt, name: "Editor".into(), ..Default::default() };
        apply(&mut s, Some(Role::Application), "editor");
        assert_eq!(s.role, Some(Role::Window));
        assert_eq!(s.quirks, vec!["qt-toplevel-filler-is-window"]);
    }

    #[test]
    fn a_text_of_gtk_3_that_takes_the_focus_and_no_typing_is_a_read_only_field() {
        let text = |states: &[State]| {
            let mut s = Snapshot { role: Some(Role::Text), toolkit: Toolkit::Gtk3, states: crate::StateSet::of(states), ..Default::default() };
            apply(&mut s, None, "viewer");
            (s.role(), s.states.contains(State::ReadOnly))
        };
        assert_eq!(text(&[State::Focusable, State::MultiLine]), (Role::Entry, true));
        assert_eq!(text(&[State::MultiLine]), (Role::Text, false), "a text nobody can come to is no field");
        assert_eq!(text(&[State::Focusable, State::Editable]), (Role::Text, false));
    }

    #[test]
    fn a_label_of_qt_with_several_lines_that_takes_the_focus_is_a_read_only_field() {
        let label = |states: &[State]| {
            let mut s = Snapshot { role: Some(Role::Label), toolkit: Toolkit::Qt, states: crate::StateSet::of(states), ..Default::default() };
            apply(&mut s, None, "viewer");
            s.role()
        };
        assert_eq!(label(&[State::Focusable, State::MultiLine, State::ReadOnly]), Role::Entry);
        assert_eq!(label(&[State::MultiLine, State::ReadOnly]), Role::Label, "nobody can come to it");
        assert_eq!(label(&[State::Focusable, State::ReadOnly]), Role::Label, "a caption with a link in it");
    }

    #[test]
    fn what_is_read_only_in_chromium_is_available() {
        let read_only = StateSet::of(&[State::Focusable, State::ReadOnly]);
        let repaired = states_repaired(read_only, || Toolkit::Chromium);
        assert!(repaired.contains(State::Enabled) && repaired.contains(State::Sensitive) && repaired.contains(State::ReadOnly));
        // In Firefox a field can be both; and what is only unavailable stays so.
        assert_eq!(states_repaired(read_only, || Toolkit::Gecko), read_only);
        let unavailable = StateSet::of(&[State::Focusable]);
        assert_eq!(states_repaired(unavailable, || Toolkit::Chromium), unavailable);
    }

    #[test]
    fn a_field_of_firefox_that_takes_the_focus_and_no_typing_is_read_only() {
        let read_only = |states: &[State], toolkit| states_repaired(StateSet::of(states), || toolkit).contains(State::ReadOnly);
        for lines in [State::SingleLine, State::MultiLine] {
            assert!(read_only(&[State::Focusable, State::Enabled, lines], Toolkit::Gecko));
            assert!(!read_only(&[State::Focusable, State::Enabled, State::Editable, lines], Toolkit::Gecko));
            assert!(!read_only(&[State::Editable, lines], Toolkit::Gecko), "an unavailable field stays that");
            assert!(!read_only(&[State::Focusable, State::Enabled, lines], Toolkit::Qt));
        }
        assert!(!read_only(&[State::Focusable, State::Enabled], Toolkit::Gecko), "a paragraph that takes the focus is no field");
    }

    #[test]
    fn a_quirk_of_one_application_is_of_no_other() {
        let page = || Snapshot {
            role: Some(Role::Paragraph),
            toolkit: Toolkit::Gtk4,
            states: crate::StateSet::of(&[State::Focusable]),
            ..Default::default()
        };
        let (mut papers, mut other) = (page(), page());
        apply(&mut papers, None, "papers");
        assert_eq!((papers.role, papers.states.contains(State::MultiLine)), (Some(Role::Text), true));
        apply(&mut other, None, "gnome-text-editor");
        assert_eq!(other, page());
    }

    #[test]
    fn the_desktop_of_plasma_is_not_named_with_its_rectangle() {
        let window = |name: &str| Snapshot { role: Some(Role::Window), toolkit: Toolkit::Qt, name: name.into(), ..Default::default() };
        for (application, name, is) in [
            ("plasmashell", "Desktop @ QRect(0,0 1280x800)", "Desktop"),
            ("plasmashell", "Calendar", "Calendar"),
            ("editor", "a @ QRect(b", "a @ QRect(b"),
        ] {
            let mut s = window(name);
            apply(&mut s, None, application);
            assert_eq!(s.name, is);
        }
    }

    #[test]
    fn a_cell_or_a_row_of_gtk4_with_a_place_in_its_view_is_an_item_and_no_other_is() {
        for was in [Role::Cell, Role::Unknown(90)] {
            for (toolkit, position, role) in
                [(Toolkit::Gtk4, Some((9, 12)), Role::ListItem), (Toolkit::Gtk4, None, was), (Toolkit::Chromium, Some((9, 12)), was)]
            {
                let mut s = Snapshot { role: Some(was), toolkit, position, ..Default::default() };
                apply(&mut s, None, "org.gnome.Nautilus");
                assert_eq!(s.role, Some(role), "{was:?} {toolkit:?} {position:?}");
            }
        }
    }

    #[test]
    fn a_qt_menu_named_after_its_application_loses_that_name() {
        let mut menu = Snapshot { role: Some(Role::Menu), toolkit: Toolkit::Qt, name: "editor".into(), ..Default::default() };
        apply(&mut menu, None, "editor");
        assert_eq!(menu.name, "");
        assert_eq!(menu.quirks, vec!["qt-menu-named-after-application"]);
        // A menu with a name of its own keeps it, and other toolkits are left alone.
        let mut named = Snapshot { role: Some(Role::Menu), toolkit: Toolkit::Qt, name: "Recent".into(), ..Default::default() };
        apply(&mut named, None, "editor");
        assert_eq!(named.name, "Recent");
        assert!(named.quirks.is_empty());
        let mut gtk = Snapshot { role: Some(Role::Menu), toolkit: Toolkit::Gtk3, name: "editor".into(), ..Default::default() };
        apply(&mut gtk, None, "editor");
        assert_eq!(gtk.name, "editor");
    }

    #[test]
    fn a_qt_menu_item_with_children_opens_a_menu() {
        let mut item = Snapshot { role: Some(Role::MenuItem), toolkit: Toolkit::Qt, name: "Recent".into(), child_count: 1, ..Default::default() };
        apply(&mut item, None, "editor");
        assert!(item.states.contains(State::HasPopup));
        let mut leaf = Snapshot { role: Some(Role::MenuItem), toolkit: Toolkit::Qt, name: "Open".into(), ..Default::default() };
        apply(&mut leaf, None, "editor");
        assert!(!leaf.states.contains(State::HasPopup));
        assert!(leaf.quirks.is_empty());
        // Elsewhere a menu item has children that are only its label.
        let mut gtk = Snapshot { role: Some(Role::MenuItem), toolkit: Toolkit::Gtk4, child_count: 1, ..Default::default() };
        apply(&mut gtk, None, "editor");
        assert!(!gtk.states.contains(State::HasPopup));
    }

    #[test]
    fn a_gtk3_box_named_after_its_place_in_the_layout_loses_that_name() {
        for (role, name) in [(Role::Panel, "Browse Header Revealer"), (Role::Panel, "Browse Header Stack"), (Role::Filler, "PathBar Layer")] {
            let mut s = Snapshot { role: Some(role), toolkit: Toolkit::Gtk3, name: name.into(), ..Default::default() };
            apply(&mut s, None, "pluma");
            assert_eq!(s.name, "", "{name}");
        }
        // A panel with a name of its own keeps it.
        let mut billing = Snapshot { role: Some(Role::Panel), toolkit: Toolkit::Gtk3, name: "Billing".into(), ..Default::default() };
        apply(&mut billing, None, "pluma");
        assert_eq!(billing.name, "Billing");
        assert!(billing.quirks.is_empty());
    }

    #[test]
    fn quirk_does_not_touch_other_toolkits_or_positions() {
        let mut gtk = Snapshot { role: Some(Role::Filler), toolkit: Toolkit::Gtk3, ..Default::default() };
        apply(&mut gtk, Some(Role::Application), "");
        assert_eq!(gtk.role, Some(Role::Filler));
        let mut nested = Snapshot { role: Some(Role::Filler), toolkit: Toolkit::Qt, ..Default::default() };
        apply(&mut nested, Some(Role::Window), "");
        assert_eq!(nested.role, Some(Role::Filler));
        assert!(nested.quirks.is_empty());
    }
}
