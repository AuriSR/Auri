//! Commands that report on demand: the status bar, the window title, and
//! the object that has focus.

use super::*;

impl<P: Provider> Core<P> {
    /// The status bar of the window focus is in. Applications change it all
    /// the time; it is never said by itself, only when asked for. Once: say
    /// it. Twice: spell it. Three times: copy it to the clipboard.
    pub(super) async fn read_status_bar(&mut self, repeat: u8, at: Instant) {
        let window = match self.tracker.chain.last().cloned() {
            Some(w) => Some(w),
            None => self.provider.active_window().await.ok().flatten(),
        };
        let Some(window) = window else { return self.say_result(&self.msg(Message::NoStatusBar), Some(at)) };
        let mut found = self.provider.find_role(&window, Role::StatusBar).await;
        if matches!(found, Ok(None)) {
            // A dialog has no status bar of its own: what it does is told in
            // that of the window it belongs to (Pluma's Find and Replace say
            // "not found" there). The application's other windows are looked in.
            if let Ok(s) = self.provider.snapshot(&window).await {
                if let (Role::Dialog | Role::Alert, Some(application)) = (s.role(), s.parent.as_ref()) {
                    found = self.provider.find_role(application, Role::StatusBar).await;
                }
            }
        }
        let bar = match found {
            Ok(Some(bar)) => bar,
            Ok(None) | Err(AxError::Gone | AxError::NotSupported | AxError::Application(_)) => {
                return self.say_result(&self.msg(Message::NoStatusBar), Some(at))
            }
            Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
        };
        let text = match self.provider.snapshot(&bar).await {
            Ok(s) => s.name.trim().to_string(),
            Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            Err(_) => String::new(),
        };
        if text.is_empty() {
            return self.say_result(&self.msg(Message::StatusBarEmpty), Some(at));
        }
        match repeat {
            0 | 1 => self.say_result(&text, Some(at)),
            2 => self.say_result(&self.spelled(&text), Some(at)),
            _ => {
                let copied = self.clipboard.as_ref().is_some_and(|set| set(&text));
                self.say_result(&self.msg(if copied { Message::Copied } else { Message::ClipboardUnavailable }), Some(at));
            }
        }
    }

    /// The title of the window focus is in. Once: say it. Twice: spell it.
    /// Three times: copy it to the clipboard.
    pub(super) async fn read_window_title(&mut self, repeat: u8, at: Instant) {
        // A window that offers nothing through the accessibility bus is known by its title alone.
        if let Some((_, title)) = self.plain_window.clone().filter(|_| self.tracker.chain.is_empty()) {
            return self.say_window_title(Some(title).filter(|t| !t.is_empty()), repeat, at);
        }
        // The window focus is in is the outermost object of the focus chain. While
        // the Auri modifier is held, applications may claim no window is active.
        let window = match self.tracker.chain.last().cloned() {
            Some(w) => Some(w),
            None => match self.provider.active_window().await {
                Ok(w) => w,
                Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
                Err(_) => None,
            },
        };
        let mut title = None;
        if let Some(w) = &window {
            match self.provider.snapshot(w).await {
                Ok(s) if !s.name.trim().is_empty() => title = Some(s.name.trim().to_string()),
                Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
                _ => {}
            }
            // A window without a title is known by its application.
            if title.is_none() {
                title = self.provider.application_name(w).await.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
            }
        }
        self.say_window_title(title, repeat, at);
    }

    fn say_window_title(&mut self, title: Option<String>, repeat: u8, at: Instant) {
        let Some(title) = title else { return self.say_result(&self.msg(Message::NoTitle), Some(at)) };
        match repeat {
            0 | 1 => self.say_result(&title, Some(at)),
            2 => self.say_result(&self.spelled(&title), Some(at)),
            _ => {
                let copied = self.clipboard.as_ref().is_some_and(|set| set(&title));
                self.say_result(&self.msg(if copied { Message::Copied } else { Message::ClipboardUnavailable }), Some(at));
            }
        }
    }

    /// Report the object that has focus, read fresh from the application.
    /// Twice: spell its name.
    pub(super) async fn read_focus(&mut self, repeat: u8, at: Instant) {
        // A window that offers nothing through the accessibility bus has the focus itself: its title is all there is.
        if let Some((_, title)) = self.plain_window.clone().filter(|_| self.tracker.focus.is_none()) {
            let message = match (repeat, title.is_empty()) {
                (_, true) => self.msg(Message::NoName),
                (0 | 1, false) => self.plain_window_said(title),
                (_, false) => self.spelled(&title),
            };
            return self.say_result(&message, Some(at));
        }
        let focus = match self.tracker.focus.clone() {
            Some(f) => Some(f),
            // Nothing tracked yet: ask the platform.
            None => match self.provider.active_window().await {
                Ok(Some(w)) => self.provider.focused_within(&w).await.ok().flatten().or(Some(w)),
                _ => None,
            },
        };
        let Some(focus) = focus else { return self.say_result(&self.msg(Message::NoFocus), Some(at)) };
        match resolve_focus(self.provider.clone(), focus, 0, self.cfg.retry_delay).await {
            Outcome::Ready { subject, text, .. } => {
                if repeat >= 2 {
                    let name = subject.name.trim();
                    let message = if name.is_empty() { self.msg(Message::NoName) } else { self.spelled(name) };
                    return self.say_result(&message, Some(at));
                }
                let mut presentation = present(&subject, Reason::Query, &Context::default(), &self.cfg.settings);
                // The content of a text field is part of what focus is on — unless it is hidden.
                if let Some(line) = text.as_ref().and_then(|t| t.line.as_ref()).filter(|_| subject.protection != Protection::Protected) {
                    if let auri_text::Content::Text(t) = auri_text::classify(line.text.trim_end_matches(['\n', '\r']), false) {
                        text::add_content(&mut presentation, t.trim().chars().take(200).collect(), subject.role() == Role::SpinButton);
                    }
                }
                self.say_offers(&subject, &mut presentation);
                let message = render_speech(&presentation, &self.lexicon);
                self.say_result(&message, Some(at));
            }
            Outcome::Unresponsive => self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            Outcome::Gone | Outcome::Unreadable => self.unread(None),
        }
    }
}
