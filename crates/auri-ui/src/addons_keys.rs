//! What the buttons and the keys of the Add-ons window do: Tab out of the
//! list, Delete in it, Escape for Close; and NVDA's actions of the add-on
//! chosen as the context menu of the list, which Enter opens as well.

use super::{install, settings, words, Win};
use auri_i18n::AddonUi;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use std::rc::Rc;

/// What an action does with the window.
type Act = fn(&Rc<Win>);

/// The actions of the context menu, with what each does.
const ACTIONS: [(&str, Act); 6] = [
    ("enable", |win| win.set_enabled(true)),
    ("disable", |win| win.set_enabled(false)),
    ("remove", |win| win.remove_chosen()),
    ("help", |win| win.help_chosen()),
    ("settings", |win| settings::open(win)),
    ("install", |win| install::choose(win)),
];

impl Win {
    /// What the buttons, the keys, the list and the context menu do. Each
    /// handler holds the window weakly: a closed one is let go.
    pub(super) fn connect(self: &Rc<Self>) {
        let buttons = [&self.enable, &self.disable, &self.remove, &self.help, &self.settings, &self.install];
        for ((name, act), button) in ACTIONS.into_iter().zip(buttons) {
            let pressed = crate::dialogs::weakly(self, act);
            button.connect_clicked(move |_| pressed());
            let action = gio::SimpleAction::new(name, None);
            let done = crate::dialogs::weakly(self, act);
            action.connect_activate(move |_, _| done());
            self.actions.add_action(&action);
        }
        let pressed = crate::dialogs::weakly(self, |win| win.close());
        self.close.connect_clicked(move |_| pressed());
        let chose = crate::dialogs::weakly(self, |win| win.update());
        self.list.connect_row_selected(move |_, _| chose());
        // Enter on an add-on: its actions, as in NVDA's list.
        let entered = crate::dialogs::weakly(self, |win| win.context_menu());
        self.list.connect_row_activated(move |_, _| entered());
        crate::dialogs::keys_to(&self.list, self, |win, key, state| win.list_key(key, state));
        crate::dialogs::keys_to(&self.window, self, |win, key, state| win.key(key, state));
        let weak = Rc::downgrade(self);
        self.window.connect_close_request(move |_| {
            if let Some(win) = weak.upgrade() {
                win.forget();
            }
            glib::Propagation::Proceed
        });
    }

    fn in_popup(&self) -> bool {
        let focus = gtk::prelude::GtkWindowExt::focus(&self.window);
        let inside = focus.as_ref().is_some_and(|w| w.ancestor(gtk::Popover::static_type()).is_some());
        inside || self.menu.is_open()
    }

    /// A key on the list: Tab and Shift+Tab leave it, Delete removes the
    /// add-on chosen, the context key and Shift+F10 open the context menu.
    pub(super) fn list_key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        // The context menu, which is the list's, has its own keys while it is open.
        if self.in_popup() {
            return glib::Propagation::Proceed;
        }
        let shift = state.contains(gdk::ModifierType::SHIFT_MASK);
        let other = state.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK);
        match key {
            gdk::Key::Tab | gdk::Key::ISO_Left_Tab if !other => {
                if shift || key == gdk::Key::ISO_Left_Tab {
                    self.close.grab_focus();
                } else {
                    self.details.grab_focus();
                }
            }
            gdk::Key::Delete | gdk::Key::KP_Delete if !shift && !other && self.can().remove => self.remove_chosen(),
            gdk::Key::Menu if !other => self.context_menu(),
            gdk::Key::F10 if shift && !other => self.context_menu(),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    }

    /// A key in the window: Escape is Close.
    pub(super) fn key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        let plain = !state.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK);
        if key == gdk::Key::Escape && plain && !self.in_popup() {
            self.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    }

    /// NVDA's actions of the add-on chosen: those that can be done now.
    pub(super) fn context_model(&self) -> gio::Menu {
        let can = self.can();
        let model = gio::Menu::new();
        let each = [
            (can.enable, AddonUi::Enable, "addons.enable"),
            (can.disable, AddonUi::Disable, "addons.disable"),
            (can.remove, AddonUi::Remove, "addons.remove"),
            (can.help, AddonUi::Help, "addons.help"),
            (can.settings, AddonUi::Settings, "addons.settings"),
            (true, AddonUi::InstallFromFile, "addons.install"),
        ];
        for (_, text, action) in each.into_iter().filter(|(on, _, _)| *on) {
            model.append(Some(&words(&self.ctx, text)), Some(action));
        }
        model
    }

    pub(super) fn context_menu(self: &Rc<Self>) {
        self.menu.open(&self.list, &self.context_model());
    }
}
