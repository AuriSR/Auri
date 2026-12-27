//! The keys of the list of elements: Tab out of the list, Escape, Enter for
//! the default button, and letters typed in the list to go to an element,
//! as in the elements list of the established Windows screen reader.

use super::{folded, Win};
use auri_protocol::ACTIVATED_KINDS;
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// For how long letters typed in the list make one name to go to, as in the established screen reader.
const TYPED_TOGETHER: Duration = Duration::from_secs(1);

/// Whether `key` only changes what the other keys do: pressed alone it is
/// no key of its own, and what is being typed goes on past it.
fn modifies(key: gdk::Key) -> bool {
    use gdk::Key;
    matches!(
        key,
        Key::Shift_L
            | Key::Shift_R
            | Key::Control_L
            | Key::Control_R
            | Key::Alt_L
            | Key::Alt_R
            | Key::Meta_L
            | Key::Meta_R
            | Key::Super_L
            | Key::Super_R
            | Key::Hyper_L
            | Key::Hyper_R
            | Key::Caps_Lock
            | Key::Shift_Lock
            | Key::Num_Lock
            | Key::ISO_Level3_Shift
            | Key::ISO_Level5_Shift
            | Key::Mode_switch
    )
}

impl Win {
    /// What was typed to go to an element is forgotten: the next letter starts anew.
    fn forget_typed(&self) {
        *self.typed.borrow_mut() = (String::new(), None);
    }

    /// A letter typed in the list: the next element whose name starts with
    /// what was typed within a second; a letter typed alone goes past the
    /// element chosen, and the same letter again goes on to the next.
    fn type_to_find(&self, typed: char) {
        let now = Instant::now();
        let typed = folded(&typed.to_string());
        let mut state = self.typed.borrow_mut();
        if state.1.is_none_or(|at| now.duration_since(at) > TYPED_TOGETHER) {
            state.0.clear();
        }
        state.1 = Some(now);
        if state.0 != typed {
            state.0.push_str(&typed);
        }
        let searched = state.0.clone();
        drop(state);
        let listing = self.listing.borrow();
        let (Some(listing), Some(row)) = (listing.as_ref(), self.list.selected_row()) else { return self.window.error_bell() };
        let shown = self.shown.borrow();
        let from = row.index().max(0) as usize;
        let skip = usize::from(searched.chars().count() == 1);
        let found = (0..shown.len())
            .map(|n| (from + skip + n) % shown.len())
            .find(|i| listing.items.get(shown[*i]).is_some_and(|item| folded(&item.label).starts_with(&searched)));
        match found.and_then(|i| self.list.row_at_index(i as i32)) {
            Some(row) => {
                self.list.select_row(Some(&row));
                row.grab_focus();
            }
            None => self.window.error_bell(),
        }
    }

    /// A key pressed in the list that is not one of the window's own: a
    /// letter goes to an element; any other key but one that only changes
    /// what keys do starts the typing anew, as in the established screen
    /// reader, and does what it does in a list.
    pub(super) fn typed_in_list(&self, key: gdk::Key) -> glib::Propagation {
        match key.to_unicode().filter(|c| !c.is_control()) {
            Some(typed) => {
                self.type_to_find(typed);
                glib::Propagation::Stop
            }
            None => {
                if !modifies(key) {
                    self.forget_typed();
                }
                glib::Propagation::Proceed
            }
        }
    }

    pub(super) fn key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        if state.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK) {
            if !modifies(key) {
                self.forget_typed();
            }
            return glib::Propagation::Proceed;
        }
        let focus = gtk::prelude::GtkWindowExt::focus(&self.window);
        let in_list = focus.as_ref().is_some_and(|w| w.is_ancestor(&self.list));
        match key {
            // Tab leaves the list for the filter, Shift+Tab for the kinds.
            // (By itself a list would go to its next row.)
            gdk::Key::Tab | gdk::Key::ISO_Left_Tab if in_list => {
                self.forget_typed();
                if state.contains(gdk::ModifierType::SHIFT_MASK) || key == gdk::Key::ISO_Left_Tab {
                    if let Some(kind) = self.kinds.iter().find(|k| k.is_active()) {
                        kind.grab_focus();
                    }
                } else {
                    self.filter.grab_focus();
                }
                glib::Propagation::Stop
            }
            gdk::Key::Escape => {
                self.close();
                glib::Propagation::Stop
            }
            gdk::Key::Return | gdk::Key::KP_Enter => {
                // On a button Enter presses it; everywhere else it is the default button.
                if focus.as_ref().is_some_and(crate::enter_presses) {
                    return glib::Propagation::Proceed;
                }
                let activate = ACTIVATED_KINDS.contains(&self.kind().as_str());
                let default = if activate { &self.activate } else { &self.move_to };
                if default.is_sensitive() {
                    self.act(activate);
                } else {
                    self.window.error_bell();
                }
                glib::Propagation::Stop
            }
            other if in_list => self.typed_in_list(other),
            _ => glib::Propagation::Proceed,
        }
    }
}
