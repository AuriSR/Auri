//! A typed character said from the keyboard, where the application tells
//! nothing of it. An online editor that draws its own document takes the
//! keys in a box it never fills: no text is reported as inserted, and what
//! was typed could not be said. NVDA says typed characters from the
//! keyboard everywhere. Here the key layer tells the character only while
//! it is asked to, which is in an editor of a web page in focus mode that
//! is not hidden; and the character is said from the keyboard only when the
//! application's own report of the insertion does not come.
//!
//! Any application can say that an object of its own has the focus, while
//! the keys go to another's (a password field). So the characters are asked
//! for only while the window system, where it tells, says the application
//! followed has the keyboard; and they stop as soon as another editable
//! object reports a change at the time of a key: the keys go there.

use super::*;
use crate::KeyCause;

/// How long the application's report of an insertion is waited for before
/// the character is said from the keyboard.
const REPORT_WAIT: Duration = Duration::from_millis(75);
/// How long after a key that may move the focus no character is taken from
/// the keyboard: where the focus lands (a hidden field, maybe) is not known yet.
const FOCUS_MOVING: Duration = Duration::from_millis(300);
/// How long a character said from the keyboard stands for the report of
/// its insertion, should that come after all.
const SAID_STANDS: Duration = Duration::from_secs(1);
/// The longest word kept for saying it as it ends.
const MAX_WORD: usize = 64;
/// How long after a character was taken from the keyboard a change of
/// another object is taken for where its key went.
const KEY_REACHES: Duration = Duration::from_millis(500);
/// The most objects elsewhere remembered as taking keys or not.
const MAX_ELSEWHERE: usize = 16;

#[derive(Default)]
pub(super) struct TypedEcho {
    /// Tells the key layer whether the characters are wanted.
    switch: Option<Box<dyn Fn(bool) + Send + Sync>>,
    /// What the key layer was told last.
    asked: bool,
    /// The text object all of the below is about.
    node: Option<NodeId>,
    /// A character whose insertion may still be reported: when its key was
    /// pressed, and when it is said if no report has come.
    waiting: Option<(char, Instant, Tick)>,
    /// The object took a key and reported no insertion: its characters are said at once.
    silent: bool,
    /// Characters said from the keyboard whose insertion was not reported, and when the last was said.
    said: u8,
    said_at: Option<Tick>,
    /// The letters typed since the last character that ends a word.
    word: String,
    /// No character is taken from the keyboard before this.
    not_before: Option<Instant>,
    /// Whether the window system says the application of the object holds
    /// the keyboard, once asked (`Some(None)`: it says nothing). Asked again
    /// whenever the focus or the window in front may have changed.
    holder: Option<Option<bool>>,
    /// Another editable object reported a change at the time of a key: the
    /// keys go there. Nothing is taken from the keyboard until the object
    /// reports a key typed of its own.
    keys_elsewhere: bool,
    /// When the last character was taken from the keyboard.
    last_key: Option<Instant>,
    /// The other objects looked at, and whether they take keys.
    elsewhere: Vec<(NodeId, bool)>,
}

impl<P: Provider> Core<P> {
    /// Give the state owner a way to ask the input layer for the character
    /// a key types for the application ([`UserInput::TypedThrough`]). It
    /// asks only in an editor of a web page in focus mode whose content is
    /// not hidden, and must not be made to wait.
    pub fn with_typed_characters(mut self, switch: impl Fn(bool) + Send + Sync + 'static) -> Self {
        self.typed.switch = Some(Box::new(switch));
        self
    }

    /// Whether a character typed now may be said from the keyboard, as far
    /// as the object followed tells.
    fn typing_in_editor(&self) -> bool {
        (self.cfg.echo_characters || self.cfg.echo_words)
            && self.terminal.is_none()
            && self.browse.modal.is_none()
            && !self.focus_asleep()
            && self.browse.document.is_some()
            && !self.in_browse_mode()
            && self.text.as_ref().is_some_and(|t| !t.steps)
            && !self.is_protected()
    }

    /// Whether a character typed now may be said from the keyboard.
    fn wants_typed_characters(&self) -> bool {
        self.typing_in_editor() && !self.typed.keys_elsewhere && self.focus_corroborated()
    }

    /// Whether what the window system says leaves the keys with the object
    /// followed. A program read through a bridge (a Java program's agent, a
    /// Wine host) says itself which of its objects has the focus, whatever
    /// window has the keyboard: its word counts only where the window system
    /// says the same.
    fn focus_corroborated(&self) -> bool {
        let bridged = self.text.as_ref().is_some_and(|t| t.node.app.starts_with("java:") || t.node.app.starts_with("wine:"));
        match self.typed.holder {
            None => false,
            Some(told) => told.unwrap_or(!bridged),
        }
    }

    /// What is kept of another object is forgotten.
    fn typed_follows_text(&mut self) {
        let node = self.text.as_ref().map(|t| &t.node);
        if self.typed.node.as_ref() != node {
            let (switch, asked, node) = (self.typed.switch.take(), self.typed.asked, node.cloned());
            self.typed = TypedEcho { switch, asked, node, ..TypedEcho::default() };
        }
    }

    /// The window system is asked whether the application of the object
    /// followed holds the keyboard, when a character may be wanted and it
    /// was not asked since the focus or the window in front last changed.
    pub(super) async fn learn_keyboard_holder(&mut self) {
        self.typed_follows_text();
        if self.typed.holder.is_some() || !self.typing_in_editor() {
            return;
        }
        let Some(node) = self.text.as_ref().map(|t| t.node.clone()) else { return };
        let held = self.provider.holds_keyboard(&node).await;
        if held == Some(false) {
            tracing::debug!(node = ?node, "the window system says another application has the keyboard: no character is said from it");
        }
        self.typed.holder = Some(held);
    }

    /// The focus or the window in front may have moved.
    pub(super) fn keyboard_holder_may_have_changed(&mut self) {
        self.typed.holder = None;
    }

    /// The key layer is told whether the characters are wanted, when that
    /// changed; and what is kept of another object is forgotten.
    pub(super) fn ask_for_typed_characters(&mut self) {
        self.typed_follows_text();
        let wanted = self.wants_typed_characters();
        if self.typed.asked != wanted {
            self.typed.asked = wanted;
            self.provider.watch_typing(wanted);
            if let Some(switch) = &self.typed.switch {
                switch(wanted);
            }
        }
    }

    /// An object other than the one followed reported a change of its text
    /// or caret. Come at the time of a key, from an object that takes keys,
    /// the key went there: no character is said from the keyboard any more
    /// (and the one waiting is not), until the object followed reports a key
    /// typed of its own.
    pub(super) async fn on_text_elsewhere(&mut self, node: NodeId, arrival: Instant) {
        let key_time = self.typed.last_key.is_some_and(|key| arrival.saturating_duration_since(key) <= KEY_REACHES);
        if !self.typed.asked || !key_time || self.text.as_ref().is_some_and(|t| t.node == node) {
            return;
        }
        let known = self.typed.elsewhere.iter().find(|(n, _)| *n == node).map(|(_, takes)| *takes);
        let takes_keys = match known {
            Some(takes) => takes,
            None => {
                // An editable object of another application (a terminal's output is no key's), or a password
                // field; of the editor's own application not its other parts, which change as it is typed in.
                let same_application = self.text.as_ref().is_some_and(|t| t.node.app == node.app);
                let takes = self.provider.snapshot(&node).await.is_ok_and(|s| match same_application {
                    true => s.protection == Protection::Protected,
                    false => s.protection != Protection::None && s.role() != Role::Terminal,
                });
                if self.typed.elsewhere.len() >= MAX_ELSEWHERE {
                    self.typed.elsewhere.clear();
                }
                self.typed.elsewhere.push((node.clone(), takes));
                takes
            }
        };
        if takes_keys {
            tracing::debug!(node = ?node, "keys typed go to another object than the one followed: no character is said from the keyboard");
            self.typed.keys_elsewhere = true;
            self.typed.waiting = None;
            self.ask_for_typed_characters();
        }
    }

    /// A key was pressed that is not Auri's.
    pub(super) fn typed_key(&mut self, cause: KeyCause, at: Instant) {
        match cause {
            KeyCause::Typing => {}
            KeyCause::Focus | KeyCause::Other => {
                self.typed.word.clear();
                self.typed.not_before = Some(at + FOCUS_MOVING);
            }
            _ => self.typed.word.clear(),
        }
    }

    /// The key just pressed types `character` for the application.
    pub(super) async fn on_typed_through(&mut self, character: char, at: Instant) {
        self.learn_keyboard_holder().await;
        self.ask_for_typed_characters();
        if !self.typed.asked || self.typed.not_before.is_some_and(|t| at < t) {
            return;
        }
        self.typed.last_key = Some(at);
        // The key before was not reported before this one came: it will not be.
        if let Some((earlier, pressed, _)) = self.typed.waiting.take() {
            self.typed.silent = true;
            self.say_from_keyboard(earlier, pressed).await;
        }
        if self.typed.silent {
            self.say_from_keyboard(character, at).await;
        } else {
            self.typed.waiting = Some((character, at, Tick::now() + REPORT_WAIT));
        }
    }

    pub(super) fn typed_deadline(&self) -> Option<Tick> {
        self.typed.waiting.map(|(_, _, due)| due)
    }

    /// No insertion was reported for the character that waited: it is said.
    pub(super) async fn on_typed_timer(&mut self) {
        self.learn_keyboard_holder().await;
        self.ask_for_typed_characters();
        if let Some((character, pressed, _)) = self.typed.waiting.take() {
            self.typed.silent = true;
            self.say_from_keyboard(character, pressed).await;
        }
    }

    /// The object followed reported an insertion, of which `typed` characters
    /// are what keys typed. How many of them, the first ones, were said from
    /// the keyboard already, and are not said again.
    pub(super) fn typed_reported(&mut self, typed: usize) -> usize {
        self.typed.waiting = None;
        self.typed.silent = false;
        // The object followed took a key itself: the keys are its again.
        if typed > 0 {
            self.typed.keys_elsewhere = false;
        }
        let stands = self.typed.said_at.is_some_and(|at| at.elapsed() <= SAID_STANDS);
        let said = usize::from(self.typed.said).min(typed);
        if stands && said > 0 {
            self.typed.said -= said as u8;
            return said;
        }
        self.typed.said = 0;
        0
    }

    async fn say_from_keyboard(&mut self, c: char, pressed: Instant) {
        // Nothing is known yet of an object no line of which was read, not even whether it is hidden.
        if let Some(caret) = self.text.as_ref().filter(|t| t.line.is_none()).map(|t| t.caret) {
            self.refresh_line(caret).await;
        }
        if !self.wants_typed_characters() {
            return;
        }
        self.addons_tell(auri_control::addon_wire::event::TYPED, || Some(auri_control::addon_wire::Event::Typed { text: c.to_string() }));
        let boundary = !(c.is_alphanumeric() || c == '\'' || c == '_');
        let word = if boundary {
            Some(std::mem::take(&mut self.typed.word)).filter(|w| self.cfg.echo_words && !w.is_empty())
        } else {
            if self.typed.word.chars().count() < MAX_WORD {
                self.typed.word.push(c);
            }
            None
        };
        match (word, self.cfg.echo_characters) {
            (Some(w), true) => self.say_echo(format!("{w}, {}", self.char_name(c)), Some(pressed)),
            (Some(w), false) => self.say_echo(w, Some(pressed)),
            (None, true) => self.say_echo(self.char_name(c), Some(pressed)),
            (None, false) => {}
        }
        self.typed.said = self.typed.said.saturating_add(1).min(8);
        self.typed.said_at = Some(Tick::now());
    }
}
