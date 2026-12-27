//! More an add-on can be told of: what changes of the object with the
//! focus, the caret and the selection, what is typed, what comes up to be
//! read, the mode on a page, the lock screen, Auri's settings, and the keys
//! pressed while the add-on holds the keyboard.

use crate::proto::{event, Event, Object};
use crate::{Addon, Auri};

impl<S> Addon<S> {
    /// Called when the object with the focus changes while it keeps the
    /// focus, with what it is now and what changed of it: `name`, `value`,
    /// `states`, `description`. Needs the permission `screen`. NVDA's
    /// `event_nameChange`, `event_valueChange` and `event_stateChange`.
    pub fn on_changed(self, then: impl FnMut(&mut S, &Auri, &Object, &[String]) + 'static) -> Addon<S> {
        self.on_changed_in(&[], then)
    }

    /// [`Addon::on_changed`], while the focus is in one of `apps` only.
    pub fn on_changed_in(self, apps: &[&str], mut then: impl FnMut(&mut S, &Auri, &Object, &[String]) + 'static) -> Addon<S> {
        self.on(
            event::CHANGED,
            apps,
            Box::new(move |state, auri, event| {
                if let Event::Changed { object, what } = event {
                    then(state, auri, object, what)
                }
            }),
        )
    }

    /// Called when the caret moves in the text with the focus, with the
    /// character it is before now. Needs the permission `screen`. NVDA's `event_caret`.
    pub fn on_caret(self, mut then: impl FnMut(&mut S, &Auri, i32) + 'static) -> Addon<S> {
        self.on(
            event::CARET,
            &[],
            Box::new(move |state, auri, event| {
                if let Event::Caret { offset } = event {
                    then(state, auri, *offset)
                }
            }),
        )
    }

    /// Called when other text is selected in the text with the focus, with
    /// the first character selected and the one after the last (the same
    /// when nothing is selected). Needs the permission `screen`.
    pub fn on_selection(self, mut then: impl FnMut(&mut S, &Auri, i32, i32) + 'static) -> Addon<S> {
        self.on(
            event::SELECTION,
            &[],
            Box::new(move |state, auri, event| {
                if let Event::Selection { start, end } = event {
                    then(state, auri, *start, *end)
                }
            }),
        )
    }

    /// Called with what the user types into the text with the focus, never
    /// with what goes into a field whose content is hidden. Needs the
    /// permission `keys`. NVDA's `event_typedCharacter`.
    pub fn on_typed(self, mut then: impl FnMut(&mut S, &Auri, &str) + 'static) -> Addon<S> {
        self.on(
            event::TYPED,
            &[],
            Box::new(move |state, auri, event| {
                if let Event::Typed { text } = event {
                    then(state, auri, text)
                }
            }),
        )
    }

    /// Called when something comes up to be read, with its words and where
    /// they are from: `alert`, `notification` (of the desktop) or `live`
    /// (what a page or an application announces). Needs the permission
    /// `screen`. NVDA's `event_alert` and `event_liveRegionChange`.
    pub fn on_announcement(self, mut then: impl FnMut(&mut S, &Auri, &str, &str) + 'static) -> Addon<S> {
        self.on(
            event::ANNOUNCEMENT,
            &[],
            Box::new(move |state, auri, event| {
                if let Event::Announcement { text, source } = event {
                    then(state, auri, text, source)
                }
            }),
        )
    }

    /// Called when, on a page, browse mode is switched on (`true`) or off.
    /// Needs the permission `screen`. NVDA's `post_browseModeStateChange`.
    pub fn on_mode(self, mut then: impl FnMut(&mut S, &Auri, bool) + 'static) -> Addon<S> {
        self.on(
            event::MODE,
            &[],
            Box::new(move |state, auri, event| {
                if let Event::Mode { browse } = event {
                    then(state, auri, *browse)
                }
            }),
        )
    }

    /// Called when the screen is locked (`true`) and when it is unlocked.
    /// While it is locked Auri tells the add-on nothing else and does not
    /// answer what it asks of the screen. NVDA's `post_sessionLockStateChanged`.
    pub fn on_lock(self, mut then: impl FnMut(&mut S, &Auri, bool) + 'static) -> Addon<S> {
        self.on(
            event::LOCKED,
            &[],
            Box::new(move |state, auri, event| {
                if let Event::Locked { locked } = event {
                    then(state, auri, *locked)
                }
            }),
        )
    }

    /// Called when Auri's own settings change, or another configuration
    /// profile comes into use. NVDA's `post_configProfileSwitch`.
    pub fn on_configured(self, mut then: impl FnMut(&mut S, &Auri) + 'static) -> Addon<S> {
        self.on(
            event::CONFIGURED,
            &[],
            Box::new(move |state, auri, event| {
                if let Event::Configured = event {
                    then(state, auri)
                }
            }),
        )
    }

    /// Called with each key pressed while the add-on holds the keyboard
    /// (`Auri::hold_keys`), written as gestures are: `auri+shift+k`,
    /// `control+f2`, `a`. Needs the permission `keys`.
    pub fn on_key(self, mut then: impl FnMut(&mut S, &Auri, &str) + 'static) -> Addon<S> {
        self.on(
            event::KEY,
            &[],
            Box::new(move |state, auri, event| {
                if let Event::Key { gesture } = event {
                    then(state, auri, gesture)
                }
            }),
        )
    }
}
