//! What the add-ons are told of beside the focus, the window and the
//! application: what changes of the object with the focus, the caret and
//! the selection in its text, what is typed, what comes up to be read, the
//! mode on a page, the lock screen, and Auri's settings.

use super::*;

impl<P: Provider> Core<P> {
    /// Tell the add-ons that listen for `kind` what `event` makes, when it
    /// makes something and the screen is not hidden from them.
    pub(in crate::core) fn addons_tell(&self, kind: &str, event: impl FnOnce() -> Option<Event>) {
        let Some(keeper) = self.addons.keeper.as_ref().filter(|keeper| keeper.running() && keeper.listens(kind)) else { return };
        if self.hidden_from_addons() {
            return;
        }
        if let Some(event) = event() {
            keeper.event(event, &self.addon_application());
        }
    }

    /// The object with the focus was `previous` and is `current` now.
    pub(in crate::core) fn addons_changed(&self, previous: &Snapshot, current: &Snapshot) {
        self.addons_tell(event::CHANGED, || {
            let open = current.protection == auri_ax::Protection::None;
            let differs = [
                ("name", previous.name != current.name),
                ("value", open && previous.value != current.value),
                ("states", previous.states != current.states),
                ("description", previous.description != current.description),
            ];
            let what: Vec<String> = differs.iter().filter(|(_, differs)| *differs).map(|(name, _)| name.to_string()).collect();
            (!what.is_empty()).then(|| Event::Changed { object: self.addon_object(current, &self.addon_application()), what })
        });
    }

    /// Something came up to be read, and is being said.
    pub(in crate::core) fn addons_announced(&mut self, text: &str, source: &str) {
        self.braille_announced(text, source);
        self.addons_tell(event::ANNOUNCEMENT, || Some(Event::Announcement { text: text.trim().to_string(), source: source.to_string() }));
    }

    /// The lock screen came up or went. Told also when it came up: it is
    /// the last the add-ons hear until it goes.
    pub(in crate::core) fn addons_locked(&self, locked: bool) {
        if let Some(keeper) = self.addons.keeper.as_ref().filter(|keeper| keeper.running() && keeper.listens(event::LOCKED)) {
            keeper.event(Event::Locked { locked }, "");
        }
    }
}
