//! Switching between browse mode and focus mode by hand, single letter
//! navigation on and off, the screen layout on and off, and native selection mode.

use super::*;

impl<P: Provider> Core<P> {
    /// The mode key: switch, and hold focus mode until the key is pressed again.
    pub(in crate::core) async fn toggle_mode(&mut self, at: Instant) {
        let (Some(_), Some(app)) = (self.browse.document.as_ref(), self.browse.app.clone()) else {
            return self.say_result(&self.msg(Message::NotInDocument), Some(at));
        };
        let mode = self.browse.modes.entry(app).or_default();
        mode.focus_mode = !mode.focus_mode;
        // Focus mode chosen by hand stays; so does browse mode chosen in a
        // part of the page that is an application, where focus would
        // otherwise take it away at the next step.
        mode.held = mode.focus_mode || self.browse.in_application;
        mode.by_page_load = false;
        let focus_mode = mode.focus_mode;
        // Browse mode chosen in a page that started in focus mode: the page
        // follows the focus from now on, as any other.
        if !focus_mode {
            let page = self.browse.pages.page().cloned();
            self.browse.pages.browse_by_hand(page.as_ref());
        }
        // What was read where the reading is may be edited meanwhile.
        self.browse.stale = true;
        self.apply_layers();
        // The keys now go to the page: to where the reading is, not to where focus happened to be.
        let cursor = match self.browse.cursor.clone().filter(|_| focus_mode) {
            Some(cursor) => Some(self.pressed_at(cursor).await),
            None => None,
        };
        if let Some(cursor) = cursor.filter(|c| self.tracker.focus.as_ref() != Some(c)) {
            if self.provider.grab_focus(&cursor).await.unwrap_or(false) {
                self.browse.asked_focus = Some((cursor, Tick::now()));
            }
        }
        self.report_mode_toggled(focus_mode, at);
    }

    /// Escape in focus mode: back to browse mode.
    pub(super) fn leave_focus_mode(&mut self, at: Instant) {
        let Some(app) = self.browse.app.clone().filter(|_| self.browse.document.is_some()) else { return };
        let mode = self.browse.modes.entry(app).or_default();
        if mode.focus_mode && !mode.held {
            mode.focus_mode = false;
            self.browse.stale = true;
            self.apply_layers();
            self.report_mode_result(false, at);
        }
    }

    /// Auri+V: links and controls are read in the line they stand in on
    /// screen, or each at the start of a line, from the next key on. The
    /// configuration file keeps it, as NVDA's configuration keeps
    /// `useScreenLayout`.
    pub(super) fn toggle_screen_layout(&mut self, at: Instant) {
        if self.browse.document.is_none() {
            return self.say_result(&self.msg(Message::NotInDocument), Some(at));
        }
        let on = !self.cfg.browse.screen_layout;
        self.cfg.browse.screen_layout = on;
        // The piece the reading is in is laid out anew.
        self.browse.stale = true;
        self.say_result(&self.msg(Message::ScreenLayout { on }), Some(at));
        self.keep_setting("browse.screen_layout", auri_control::SettingValue::Bool(on));
    }

    /// Single letter navigation on and off: off, the letters reach the page.
    pub(super) fn toggle_letters(&mut self, at: Instant) {
        self.browse.letters_off = !self.browse.letters_off;
        self.apply_layers();
        self.say_result(&self.msg(Message::SingleLetterNavigation { on: !self.browse.letters_off }), Some(at));
    }

    /// Auri+Shift+F10: native selection mode on and off, in which the
    /// page's own selection follows Auri's (NVDA's
    /// `script_toggleNativeAppSelectionMode`): switched on, what is selected
    /// is shown at once; off, the page's selection is taken away. Where the
    /// browser takes no selection, said so in NVDA's words. The
    /// configuration keeps it, as NVDA's keeps `nativeSelectionMode`.
    pub(super) async fn native_selection(&mut self, at: Instant) {
        let Some(document) = self.browse.document.clone() else { return self.say_result(&self.msg(Message::NotInDocument), Some(at)) };
        let on = !self.cfg.browse.native_selection;
        self.browse.shown_at = Some(Tick::now());
        if on {
            let selected = self.selected();
            let shown = match &selected {
                Some((low, high)) => {
                    let (a, b) = (low.place(), high.place());
                    self.provider.show_selection(&document, Some((&a, &b))).await
                }
                None => self.provider.show_selection(&document, None).await,
            };
            match shown {
                Ok(()) => self.browse.shown = selected,
                Err(AxError::NotSupported) => return self.say_result(&self.msg(Message::NativeSelectionUnsupported), Some(at)),
                Err(_) => return self.say_result(&self.msg(Message::NativeSelectionFailed), Some(at)),
            }
        } else {
            let _ = self.provider.show_selection(&document, None).await;
            self.browse.shown = None;
        }
        self.cfg.browse.native_selection = on;
        self.say_result(&self.msg(Message::NativeSelection { on }), Some(at));
        self.keep_setting("browse.native_selection", auri_control::SettingValue::Bool(on));
    }
}
