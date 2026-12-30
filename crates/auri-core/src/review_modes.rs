//! NVDA's review modes of the Auri Cursor, and the commands that bring it
//! somewhere: to the focus, and to the object under the pointer. Also how
//! it follows the speech of its say all.
//!
//! The modes are NVDA's (its `review.py`): object review, document review
//! and screen review, in that order. Document review is there only in
//! browse mode. Object review becomes document review when the reading of
//! browse mode moves (NVDA's `handleCaretMove`), and document review
//! becomes object review where there is no browse mode (NVDA's #3320).

use super::*;
use auri_rules::Reason;

/// NVDA's review modes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::core) enum Mode {
    /// The object that has focus, or the one the Auri Cursor was sent to.
    #[default]
    Object,
    /// The document of browse mode.
    Document,
    /// The window, as flat review saw it.
    Screen,
}

impl Mode {
    /// In NVDA's order.
    const ALL: [Mode; 3] = [Mode::Object, Mode::Document, Mode::Screen];

    /// The name of the mode in messages.
    fn key(self) -> &'static str {
        match self {
            Mode::Object => "object",
            Mode::Document => "document",
            Mode::Screen => "screen",
        }
    }
}

impl<P: Provider> Core<P> {
    /// Where the reading of browse mode is: its piece and the character in it.
    pub(in crate::core) fn reading_key(&self) -> Option<(NodeId, usize)> {
        match &self.browse.at {
            Some(at) => Some((at.piece.node.clone(), at.offset)),
            None => self.browse.cursor.clone().map(|cursor| (cursor, 0)),
        }
    }

    /// The review mode as things stand, after NVDA's switches by
    /// themselves; a document review that follows the reading of browse
    /// mode goes where it went.
    pub(super) fn settle_review_mode(&mut self) -> Mode {
        let browsing = self.in_browse_mode() && self.browse.document.is_some();
        let reading = self.reading_key();
        let moved = reading.is_some() && reading != self.review.document.seen;
        self.review.document.seen = reading;
        let follow = moved && self.cfg.review_follow_caret;
        // NVDA's "follow system focus": in a document the reading went with the focus.
        let focus_followed = self.cfg.review_follow_focus && self.focus_left_behind();
        match self.review.mode {
            Mode::Document if !browsing => {
                self.review.mode = Mode::Object;
                self.review.model = None;
                self.review.document.at = None;
            }
            Mode::Object if browsing && follow && self.review.object.is_none() => self.review.mode = Mode::Document,
            _ => {}
        }
        if self.review.mode == Mode::Document {
            if follow || focus_followed {
                self.review.document.at = None;
            }
            // Document review looks at no picture: it has looked now, with this focus.
            (self.review.focus, self.review.looked) = (self.tracker.focus.clone(), true);
        }
        self.review.mode
    }

    /// The navigator object as [`navigator`](Self::navigator) finds it, with
    /// nothing settled on the way: showing it is no look of the Auri
    /// Cursor's, and does not change where its next command goes.
    pub(in crate::core) fn navigator_seen(&self) -> Option<NodeId> {
        let focus = self.tracker.focus.clone();
        // The focus moved since the Auri Cursor last looked: the object it was sent to is let go.
        let follow = self.cfg.review_follow_focus && self.focus_left_behind();
        let object = if follow { None } else { self.review.object.clone() };
        if self.review.on_object && object.is_some() {
            return object;
        }
        let browsing = self.in_browse_mode() && self.browse.document.is_some();
        let reading = self.reading_key();
        let caret_moved = self.cfg.review_follow_caret && reading.is_some() && reading != self.review.document.seen;
        let mode = match self.review.mode {
            Mode::Document if !browsing => Mode::Object,
            Mode::Object if browsing && caret_moved && object.is_none() => Mode::Document,
            mode => mode,
        };
        match mode {
            Mode::Document => {
                let at = self.review.document.at.as_ref().filter(|_| !follow && !caret_moved);
                at.map(|(_, at)| at.piece.object_at(at.offset)).or_else(|| self.browse.cursor.clone())
            }
            Mode::Screen if follow => focus,
            Mode::Screen => self.reviewing().and_then(|(model, place)| model.piece(place)).map(|piece| piece.node.clone()).or(focus),
            Mode::Object => object.or(focus),
        }
    }

    /// NVDA+Numpad 7 and NVDA+Numpad 1: the next (or previous) review mode
    /// there is; the Auri Cursor goes to the object it reviews there, and
    /// the mode is said with the line it is on.
    pub(super) async fn switch_review_mode(&mut self, previous: bool, at: Instant) {
        let browsing = self.in_browse_mode() && self.browse.document.is_some();
        let now = self.settle_review_mode();
        let index = Mode::ALL.iter().position(|m| *m == now).unwrap_or(0);
        let mut further: Vec<Mode> = if previous { Mode::ALL[..index].iter().rev().copied().collect() } else { Mode::ALL[index + 1..].to_vec() };
        further.retain(|m| *m != Mode::Document || browsing);
        let Some(&mode) = further.first() else {
            let none = if previous { Message::NoPreviousReviewMode } else { Message::NoNextReviewMode };
            return self.say_result(&self.msg(none), Some(at));
        };
        // NVDA's setCurrentMode: the new mode is at the navigator object,
        // which is what the Auri Cursor is on in the mode it leaves.
        if mode == Mode::Object {
            let navigator = self.navigator().await;
            if navigator.is_some() && navigator != self.tracker.focus {
                (self.review.object, self.review.on_object) = (navigator, true);
                self.review.path.clear();
            }
        }
        self.review.mode = mode;
        self.review.model = None;
        self.review.document.at = None;
        let label = self.msg(Message::ReviewMode { mode: mode.key() });
        if mode == Mode::Document {
            self.review.notice = Some(label);
            return self.document_review_command("review.current-line", 0, at).await;
        }
        // Said first, also when there is nothing to review there.
        self.review.notice = Some(label.clone());
        if self.review_ready(at).await {
            // After what review had to tell (that the window is not whole).
            let partial = self.review.notice.take().filter(|notice| *notice != label);
            let notice = [label].into_iter().chain(partial).collect::<Vec<_>>().join(". ");
            self.review.notice = Some(notice);
            self.review_line(0, at);
        }
    }

    /// NVDA+Numpad Minus: the Auri Cursor to the focus, and to its caret;
    /// in document review, to the reading of browse mode. "Move to focus",
    /// and the focus as it is said when it arrives.
    pub(super) async fn review_to_focus(&mut self, at: Instant) {
        (self.review.object, self.review.on_object) = (None, false);
        self.review.path.clear();
        let Some(focus) = self.tracker.focus.clone() else { return self.say_result(&self.msg(Message::NothingToReview), Some(at)) };
        if self.settle_review_mode() == Mode::Document {
            self.review.document.at = None;
        } else {
            self.review.model = None;
            if !self.review_ready(at).await {
                return;
            }
        }
        // What it is on now, the line of the caret, has not been read.
        self.review.last_read = None;
        self.review_say_object(focus, Some(self.msg(Message::MoveToFocus)), Reason::Focus, at).await;
    }

    /// NVDA+Numpad Star: the Auri Cursor to the object under the pointer,
    /// in object review or screen review, as the window shows it. Only
    /// where the session tells where the pointer is (X11, and some desktops of Wayland).
    pub(super) async fn review_to_pointer(&mut self, at: Instant) {
        let unavailable = self.msg(if self.pointer_is_told() { Message::PointerUnavailable } else { Message::NotInWayland });
        let told = match self.pointer_at.as_ref().and_then(|at| at()) {
            Some(place) => Some(place),
            None => self.pointer_place().await,
        };
        let Some((x, y)) = told else { return self.say_result(&unavailable, Some(at)) };
        let window = match self.review.roots.last().cloned() {
            Some(window) => Some(window),
            None => self.provider.active_window().await.ok().flatten(),
        };
        let Some(window) = window else { return self.say_result(&self.msg(Message::NothingToReview), Some(at)) };
        let wording = build::Wording { lexicon: &self.lexicon, settings: &self.cfg.settings };
        let picture = match build::build(&*self.provider, &window, &wording).await {
            Ok(picture) => picture,
            Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            Err(_) => return self.say_result(&self.msg(Message::NothingToReview), Some(at)),
        };
        // The picture is of the window: where the window lies on the screen says where the pointer is in it.
        let Ok(Some((dx, dy))) = self.provider.screen_offset(&window).await else { return self.say_result(&unavailable, Some(at)) };
        let node = picture.nearest(x - dx, y - dy).and_then(|place| picture.piece(place)).map(|piece| piece.node.clone());
        let Some(node) = node else { return self.say_result(&unavailable, Some(at)) };
        self.review_to_object(node.clone());
        if self.review_ready(at).await {
            self.review_say_object(node, Some(self.msg(Message::MoveToPointer)), Reason::Query, at).await;
        }
    }

    /// The Auri Cursor to `node`, where the mouse is: object review of it.
    pub(in crate::core) fn review_to_object(&mut self, node: NodeId) {
        if self.settle_review_mode() == Mode::Document {
            self.review.mode = Mode::Object;
        }
        self.review_reads(Contents::Object(node.clone()));
        (self.review.object, self.review.on_object) = (Some(node), true);
        self.review.path.clear();
        // Sent here with the focus as it is: not a focus to follow away from it.
        (self.review.focus, self.review.looked) = (self.tracker.focus.clone(), true);
        self.review.model = None;
    }

    /// Follow the speech of the Auri Cursor's say all: it is on the line being said.
    pub(in crate::core) fn on_review_speech(&mut self, ev: &SpeechEvent) {
        if self.review.saying.is_idle() {
            return;
        }
        match self.review.saying.heard(ev) {
            without_pauses::Heard::Reached(place, cues) => {
                self.play_line_cues(cues, None);
                if let Some(line) = self.review.model.as_ref().filter(|model| model.holds(place)).map(|model| model.line_text(place)) {
                    self.review_reads(Contents::Text(line));
                    self.review.at = place;
                }
            }
            // Interrupted: the rest is not said, and the Auri Cursor stays on the line it was on.
            without_pauses::Heard::Stopped => self.review.saying = Default::default(),
            without_pauses::Heard::Spoken | without_pauses::Heard::Nothing => {}
        }
    }
}
