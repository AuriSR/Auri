//! The keys of the Configuration Profiles dialog, as NVDA's: Tab out of
//! the list, F2 and Delete in it, Enter for the default button, Escape for
//! Close; and its context menu of the list.

use super::{words, Win};
use crate::dialogs;
use auri_i18n::ProfileUi;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use std::rc::Rc;

impl Win {
    /// A key on the list: Tab and Shift+Tab leave it, F2 renames, Delete
    /// deletes, the context key and Shift+F10 open the context menu.
    pub(crate) fn list_key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        // The context menu, which is the list's, has its own keys while it is open.
        let focus = gtk::prelude::GtkWindowExt::focus(&self.window);
        let in_popup = focus.as_ref().is_some_and(|w| w.ancestor(gtk::Popover::static_type()).is_some());
        if in_popup || self.menu.is_open() {
            return glib::Propagation::Proceed;
        }
        let shift = state.contains(gdk::ModifierType::SHIFT_MASK);
        let other = state.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK);
        let profile = self.chosen_name().is_some();
        match key {
            gdk::Key::Tab | gdk::Key::ISO_Left_Tab if !other => {
                if shift || key == gdk::Key::ISO_Left_Tab {
                    self.close.grab_focus();
                } else if let Some(next) = self.after_list().into_iter().find(|w| w.is_sensitive()) {
                    next.grab_focus();
                }
            }
            gdk::Key::F2 if !shift && !other && profile => self.rename_chosen(),
            gdk::Key::Delete | gdk::Key::KP_Delete if !shift && !other && profile => self.delete_chosen(),
            gdk::Key::Menu if !other => self.context_menu(),
            gdk::Key::F10 if shift && !other => self.context_menu(),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    }

    /// What Tab goes to from the list, in order.
    fn after_list(&self) -> Vec<gtk::Widget> {
        let buttons = [&self.activate, &self.new, &self.rename, &self.delete, &self.triggers];
        let mut after: Vec<gtk::Widget> = buttons.iter().map(|b| (*b).clone().upcast()).collect();
        after.push(self.disable.clone().upcast());
        after.push(self.close.clone().upcast());
        after
    }

    /// A key in the dialog: Escape is Close; Enter presses the default
    /// button, Manual activate, but on a button, which it presses.
    pub(crate) fn key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        let focus = gtk::prelude::GtkWindowExt::focus(&self.window);
        let in_popup = focus.as_ref().is_some_and(|w| w.ancestor(gtk::Popover::static_type()).is_some());
        if key == gdk::Key::Escape && !in_popup && !state.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK) {
            self.close(true);
            return glib::Propagation::Stop;
        }
        if dialogs::enter_is_ok(&self.window, key, state) {
            if self.activate.is_sensitive() {
                self.change_state();
            }
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    }

    /// NVDA's context menu of the list: New, Triggers..., and for a profile
    /// Manual activate or Manual deactivate, Rename and Delete.
    pub(crate) fn context_model(&self) -> gio::Menu {
        let model = gio::Menu::new();
        model.append(Some(&words(&self.ctx, ProfileUi::New)), Some("profiles.new"));
        model.append(Some(&words(&self.ctx, ProfileUi::Triggers)), Some("profiles.triggers"));
        if let Some(name) = self.chosen_name() {
            let state = if self.is_manual(&name) { ProfileUi::ManualDeactivate } else { ProfileUi::ManualActivate };
            model.append(Some(&words(&self.ctx, state)), Some("profiles.activate"));
            model.append(Some(&words(&self.ctx, ProfileUi::Rename)), Some("profiles.rename"));
            model.append(Some(&words(&self.ctx, ProfileUi::Delete)), Some("profiles.delete"));
        }
        model
    }

    pub(super) fn context_menu(self: &Rc<Self>) {
        self.menu.open(&self.list, &self.context_model());
    }
}
