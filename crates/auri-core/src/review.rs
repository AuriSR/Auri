//! The Auri Cursor: NVDA's review cursor. It reads what is shown by line,
//! word and character, without moving the focus or the caret, and it is
//! always there: it follows the focus, and the caret when it moves, as
//! NVDA's does with its Review Cursor settings on (the default).
//!
//! It has NVDA's three review modes. Object review reads the object that
//! has focus (or the one under the pointer, when it was sent there); screen
//! review reads the whole window, which is the picture of flat review that
//! Auri had before (Orca's model); document review reads the document of
//! browse mode, and follows its reading. Object review becomes document
//! review when the reading of browse mode moves, as NVDA's does.
//!
//! A picture of what is reviewed is looked at once and kept while the user
//! only reviews; it is made anew when it may show something else, and the
//! place is kept through that: in text the same character, wherever its
//! line is now (a terminal scrolls).

use super::*;
pub(super) use build::{all_objects, objects, Seen};

#[path = "review_act.rs"]
mod act;
#[path = "review_braille.rs"]
mod on_braille;
#[path = "review_build.rs"]
mod build;
#[path = "review_copy.rs"]
mod copy;
#[path = "review_document.rs"]
mod document;
#[path = "review_location.rs"]
mod location;
#[path = "review_mark.rs"]
mod mark;
#[path = "review_model.rs"]
mod model;
#[path = "review_modes.rs"]
mod modes;
#[path = "review_navigator.rs"]
mod navigator;
#[path = "review_speak.rs"]
mod speak;
#[path = "review_text.rs"]
mod text;

use build::Wording;
use model::{Model, Position};
pub(in crate::core) use copy::Contents;
pub(in crate::core) use on_braille::{Place, Shown};
pub(in crate::core) use modes::Mode;

/// A key reported this shortly before or after a review command is the key
/// of that command, not something else the user did.
const OWN_KEY: Duration = Duration::from_millis(100);
/// A picture of the window older than this is made anew before it is used.
const MAX_AGE: Duration = Duration::from_secs(10);
/// Objects above the focused one that are looked through for the menu, dialog or window it is in.
const MAX_CHAIN: usize = 64;
/// How long after the last command of the Auri Cursor what a terminal
/// writes stays unsaid, the user doing nothing else: long enough to go on
/// reviewing, short enough that the end of a command is heard.
const TERMINAL_HOLD: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct Review {
    /// NVDA's review mode.
    mode: Mode,
    /// The picture of what is reviewed, in object and screen review.
    model: Option<Model>,
    at: Position,
    built: Option<Tick>,
    /// The object that had focus when the Auri Cursor last looked (made a
    /// picture, or was sent somewhere).
    focus: Option<NodeId>,
    /// It has looked since Auri started: `focus` is the focus it was taken
    /// with, also when there was none.
    looked: bool,
    /// The caret of the object that had focus then: the Auri Cursor follows it when it moves.
    caret: Option<i32>,
    /// The navigator object, when it is not the focus: what object review
    /// reads. The object object navigation or the mouse sent it to, or the
    /// focus that was left while the Auri Cursor does not follow the focus.
    object: Option<NodeId>,
    /// From the window down to `object`, when object navigation brought it there.
    path: Vec<NodeId>,
    /// Object navigation (or the mouse) brought the Auri Cursor to `object`
    /// and it was not moved since: NVDA+Numpad 5 says that object.
    on_object: bool,
    /// The menu, dialog or window that focus is in, as it was known when focus arrived.
    roots: Vec<NodeId>,
    /// What the window shows may have changed: it is looked at again, and the place kept.
    stale: bool,
    /// The last thing the user did was a review command, at this time: what
    /// a terminal writes meanwhile is not said over the review, for a while.
    engaged: Option<Tick>,
    /// When the last review command was run.
    last_command: Option<Instant>,
    /// When the key pressed last was pressed.
    last_key: Option<Instant>,
    /// Keys before that one that were not the key of a review command, since
    /// the Auri Cursor last looked at what it reviews.
    earlier_keys: u32,
    /// Document review: where it is in the document of browse mode.
    document: document::DocumentReview,
    /// The speech of a say all (see [`without_pauses`]), each line by where it starts: the Auri Cursor follows it.
    saying: without_pauses::Saying<Position>,
    /// A character of an object the Auri Cursor was sent to by a command that
    /// is none of its own: it is there once it looks again.
    sent: Option<(NodeId, i32)>,
    /// What was read last: what the copy commands copy.
    last_read: Option<copy::LastRead>,
    /// The user was told that the window is not whole in the picture.
    partial_said: bool,
    /// Said before the next thing review says.
    notice: Option<String>,
    /// NVDA's start marker for selecting or copying, and the text its
    /// select then copy took the first time it was pressed.
    copy_mark: Option<mark::CopyMark>,
    copy_range: Option<String>,
}

impl<P: Provider> Core<P> {
    /// A lock screen came or went: what the Auri Cursor knew is of the other
    /// side of it, and is forgotten; how it reviews is kept.
    pub(in crate::core) fn review_forget(&mut self) {
        let mode = self.review.mode;
        self.review = Review { mode, ..Review::default() };
    }

    /// A key that is not an Auri chord was pressed. The key of a review
    /// command on the keypad is reported like any other, just before or
    /// just after its command: that one is not something else the user did.
    /// Nor is a key that types into the find prompt of review, or edits there.
    pub(in crate::core) fn review_key(&mut self, at: Instant) {
        if matches!(self.browse.modal, Some(modal::Modal::Find(_, _, true))) {
            return;
        }
        let review = &mut self.review;
        if review.last_command.is_some_and(|command| at >= command && at.duration_since(command) <= OWN_KEY) {
            return;
        }
        if review.last_key.replace(at).is_some() {
            review.earlier_keys += 1;
        }
        review.engaged = None;
        if let Some(last) = review.last_read.as_mut() {
            last.other_key = true;
        }
        // A key stops speech, and with it a say all of the Auri Cursor.
        review.saying = Default::default();
        self.say_all_over();
    }

    /// A say all of the Auri Cursor is on.
    pub(in crate::core) fn review_says_all(&self) -> bool {
        !self.review.saying.is_idle()
    }

    /// End a say all of the Auri Cursor: what it queued is taken back, and
    /// the Auri Cursor stays on the line it was on.
    pub(in crate::core) fn stop_review_say_all(&mut self) {
        let queued: Vec<u64> = std::mem::take(&mut self.review.saying).ids();
        if !queued.is_empty() {
            self.speech.cancel(queued);
        }
        self.say_all_over();
    }

    /// A review command runs, or the find prompt of review closes. The key
    /// reported just before it (or just after) is its own; a key before that
    /// one is something else the user did, and the next look at the window
    /// is told so. Every review command does this, also one that does not
    /// look at the window.
    fn review_own_key(&mut self, at: Instant) {
        let review = &mut self.review;
        if let Some(key) = review.last_key.take() {
            if at.saturating_duration_since(key) > OWN_KEY && key < at {
                review.earlier_keys += 1;
            }
        }
        review.last_command = Some(at);
    }

    /// Focus arrived on the first of `chain`, which goes on with what it is
    /// inside of, each with what it is. The menu focus is in, else the
    /// dialog, else the window is what screen review looks at: it is known
    /// from what was read for the focus, and finding it asks nothing.
    pub(in crate::core) fn review_focus_in<'a>(&mut self, chain: impl Iterator<Item = (&'a NodeId, Role)>) {
        let (mut menu, mut dialog, mut window) = (None, None, None);
        for (node, role) in chain.take(MAX_CHAIN) {
            match role {
                Role::Menu if menu.is_none() && dialog.is_none() && window.is_none() => menu = Some(node.clone()),
                Role::Dialog | Role::Alert if dialog.is_none() => dialog = Some(node.clone()),
                // The outermost one: the window itself.
                Role::Window => window = Some(node.clone()),
                _ => {}
            }
        }
        self.review.roots = [menu, dialog.or(window)].into_iter().flatten().collect();
    }

    /// An application reported something: what the window shows may have changed.
    pub(in crate::core) fn review_saw_change(&mut self) {
        self.review.stale = self.review.model.is_some();
    }

    /// True when what a terminal writes is to stay unsaid: the last thing
    /// the user did, a moment ago, was reviewing it (as in Orca's flat
    /// review). What it wrote is looked at by the next review command.
    pub(in crate::core) fn review_over_terminal(&mut self) -> bool {
        self.review_saw_change();
        // Also while its say all goes on.
        let held = self.review.engaged.is_some_and(|since| since.elapsed() < TERMINAL_HOLD) || !self.review.saying.is_idle();
        self.review.model.is_some() && held
    }

    /// What is reviewed. Object review: the object (the focus, unless the
    /// Auri Cursor was sent elsewhere). Screen review: the menu focus is
    /// in, else the dialog, else the window. Without focus, or when focus
    /// is in none of them, the active window.
    async fn review_roots(&self) -> Result<Vec<NodeId>, AxError> {
        if self.review.mode == Mode::Object {
            if let Some(object) = self.review.object.clone().or_else(|| self.tracker.focus.clone()) {
                return Ok(vec![object]);
            }
        }
        match self.tracker.focus.clone() {
            Some(_) if !self.review.roots.is_empty() => Ok(self.review.roots.clone()),
            _ => Ok(self.provider.active_window().await?.into_iter().collect()),
        }
    }

    /// The focus moved since the Auri Cursor last looked.
    fn focus_left_behind(&self) -> bool {
        self.review.looked && self.tracker.focus != self.review.focus
    }

    /// The focus moved, and the Auri Cursor follows it: the object it was
    /// sent to (by object navigation, or the mouse) is let go.
    fn follow_moved_focus(&mut self) {
        if self.cfg.review_follow_focus && self.focus_left_behind() {
            (self.review.object, self.review.on_object) = (None, false);
            self.review.path.clear();
        }
    }

    /// The caret of the focused object, when it has text.
    async fn review_caret(&self) -> Option<i32> {
        let node = self.text.as_ref().map(|t| t.node.clone()).filter(|n| self.tracker.focus.as_ref() == Some(n))?;
        self.provider.text_state(&node).await.ok().map(|state| state.caret)
    }

    /// The Auri Cursor to the character `offset` of the text of `node`, the
    /// focus, by a command that is none of its own and has said `said` there.
    pub(in crate::core) fn review_to_text(&mut self, node: NodeId, offset: i32, said: String) {
        (self.review.object, self.review.on_object) = (None, false);
        self.review.path.clear();
        self.review_reads(Contents::Text(said));
        self.review.sent = Some((node, offset));
    }

    /// Where the Auri Cursor is in the text of `node`, when a command of its
    /// own was run after `since`: where its line starts, that line, and how
    /// far into it.
    pub(in crate::core) fn review_in_text(&self, node: &NodeId, since: Option<Instant>) -> Option<(i32, String, i32)> {
        let (model, place) = self.reviewing().filter(|_| self.review.sent.is_none() && self.review.last_command > since)?;
        let piece = model.piece(place).filter(|piece| piece.node == *node)?;
        let within = model.offset_in_piece(place)?;
        Some((model.text_offset(place)? - within, piece.chars.iter().collect(), within))
    }

    /// Make sure there is a picture of what is reviewed that can be
    /// believed, and the Auri Cursor in it: where another command sent it,
    /// else as [`Core::review_look`] says. False when there is nothing to
    /// review: that was said.
    pub(in crate::core) async fn review_ready(&mut self, at: Instant) -> bool {
        let sent = self.review.sent.take();
        if !self.review_look(at).await {
            return false;
        }
        let place = sent.and_then(|(node, offset)| self.review.model.as_ref()?.showing(&node, offset));
        self.review.at = place.unwrap_or(self.review.at);
        true
    }

    /// Make sure there is a picture of what is reviewed that can be
    /// believed, and a place in it. The Auri Cursor goes to the focus that
    /// moved, and in object review to the caret that moved; otherwise it
    /// stays where it was. False when there is nothing to review: that was said.
    async fn review_look(&mut self, at: Instant) -> bool {
        let others = std::mem::take(&mut self.review.earlier_keys);
        self.review.engaged = Some(Tick::now());
        let focus = self.tracker.focus.clone();
        let had = self.review.model.is_some();
        // Also when there is no picture now (object navigation let it go): the focus it was taken with is known.
        let focus_moved = self.focus_left_behind();
        // The caret is asked for only when something else was done since the last look.
        let caret = if !had || others > 0 || focus_moved { self.review_caret().await } else { self.review.caret };
        let caret_moved = had && !focus_moved && caret != self.review.caret;
        let follow_focus = focus_moved && self.cfg.review_follow_focus;
        if follow_focus {
            (self.review.object, self.review.on_object) = (None, false);
            self.review.path.clear();
        } else if focus_moved && self.review.object.is_none() {
            // Not following the focus, object review stays on the object it was on.
            self.review.object = self.review.focus.clone();
        }
        let follow = follow_focus || (caret_moved && self.cfg.review_follow_caret && self.review.mode == Mode::Object && self.review.object.is_none());
        let review = &mut self.review;
        let moved = had && (others > 0 || focus_moved);
        let aged = review.built.is_none_or(|built| built.elapsed() > MAX_AGE);
        if let (Some(model), false) = (&review.model, moved || review.stale || aged) {
            // The same picture, as long as its window is the size it was.
            let now = self.provider.outline(&model.root).await.ok().and_then(|o| o.rect);
            if now.map(|r| (r.width, r.height)) == model.root_rect.map(|r| (r.width, r.height)) {
                return true;
            }
        }
        // Where review was: the object, the place in the picture, and the place in the text where it is in text.
        let was = self.review.at;
        let previous = self.review.model.as_ref().and_then(|m| m.piece(was).map(|p| (p.node.clone(), was, m.text_offset(was))));
        let wording = Wording { lexicon: &self.lexicon, settings: &self.cfg.settings };
        let mut model = None;
        let roots = match self.review_roots().await {
            Ok(roots) => roots,
            Err(_) => return self.review_failed(Message::ApplicationNotResponding, at),
        };
        // A menu that shows nothing but itself (one that is closed) is not what is on screen: the window is.
        let last = roots.len().saturating_sub(1);
        for (index, root) in roots.into_iter().enumerate() {
            match build::build(&*self.provider, &root, &wording).await {
                Ok(picture) if picture.lines.iter().flat_map(|l| &l.pieces).any(|p| index == last || p.node != root) => {
                    model = Some(picture);
                    break;
                }
                Ok(_) | Err(AxError::Gone | AxError::NotSupported | AxError::Application(_)) => {}
                Err(AxError::Unresponsive) => return self.review_failed(Message::ApplicationNotResponding, at),
            }
        }
        let Some(model) = model else { return self.review_failed(Message::NothingToReview, at) };
        // Where the Auri Cursor goes when it follows: the object it was sent to, else the focus and its caret.
        let navigator = self.review.object.clone().or_else(|| focus.clone());
        let at_focus = navigator.as_ref().and_then(|n| model.locate(n, caret.filter(|_| Some(n) == focus.as_ref()))).unwrap_or_default();
        let place = match previous {
            Some((node, was, offset)) if !follow => match offset.and_then(|offset| model.showing(&node, offset)) {
                // In text the same character, wherever its line is now: a terminal scrolls.
                Some(same) => same,
                None => {
                    // Elsewhere the same place by line, piece, word and character, as far as it still exists.
                    let candidates =
                        [was, Position { character: 0, ..was }, Position { word: 0, character: 0, ..was }, Position { line: was.line, ..Default::default() }];
                    let by_place = candidates.into_iter().find(|c| model.holds(*c));
                    match by_place {
                        Some(same) if moved || model.piece(same).is_some_and(|p| p.node == node) => same,
                        _ => model.locate(&node, None).or(by_place).unwrap_or(at_focus),
                    }
                }
            },
            _ => at_focus,
        };
        let review = &mut self.review;
        if model.partial && !std::mem::replace(&mut review.partial_said, true) {
            review.notice = Some(auri_i18n::text(self.cfg.language, &Message::ReviewPartial));
        }
        (review.model, review.at, review.built, review.focus, review.caret, review.stale) = (Some(model), place, Some(Tick::now()), focus, caret, false);
        review.looked = true;
        true
    }

    /// Review cannot go on: say why (after what was to be told first, the
    /// mode it was switched to), and let the picture go.
    fn review_failed(&mut self, why: Message<'_>, at: Instant) -> bool {
        let notice = self.review.notice.take();
        self.leave_review();
        let why = self.msg(why);
        let said = match notice {
            Some(notice) => format!("{}. {why}", notice.trim_end_matches('.')),
            None => why,
        };
        self.say_result(&said, Some(at));
        false
    }

    /// The picture is let go: the next review command looks again. The
    /// navigator object stays, and so does the focus it was taken with.
    pub(in crate::core) fn leave_review(&mut self) {
        let review = std::mem::take(&mut self.review);
        let Review { mode, roots, document, object, path, on_object, focus, looked, copy_mark, copy_range, .. } = review;
        self.review =
            Review { mode, roots, document, object, path, on_object, focus, looked, copy_mark, copy_range, ..Default::default() };
    }

    /// The picture and the place in it. Only after `review_ready` said yes.
    fn reviewing(&self) -> Option<(&Model, Position)> {
        self.review.model.as_ref().map(|model| (model, self.review.at))
    }

    /// Run a command of the Auri Cursor.
    pub(in crate::core) async fn review_command(&mut self, id: &str, repeat: u8, at: Instant) {
        self.review_own_key(at);
        self.review.saying = Default::default();
        self.say_all_over();
        self.follow_moved_focus();
        // Moving the Auri Cursor leaves the object object navigation brought it to, as NVDA's review does.
        let stays = [
            "review.current-object",
            "review.next-mode",
            "review.previous-mode",
            "review.copy",
            "review.append",
            "review.focus-here",
            "review.mark-start",
            "review.select-copy",
            "review.location",
            "review.simple-mode",
        ];
        if !stays.contains(&id) && !id.contains("click") && !id.contains("pointer") {
            self.review.on_object = false;
        }
        match id {
            "review.current-object" => return self.report_navigator(repeat, at).await,
            "review.next-mode" => return self.switch_review_mode(false, at).await,
            "review.previous-mode" => return self.switch_review_mode(true, at).await,
            "review.to-focus" => return self.review_to_focus(at).await,
            "review.to-pointer" => return self.review_to_pointer(at).await,
            "review.copy" => return self.review_copy(false, at).await,
            "review.append" => return self.review_copy(true, at).await,
            "review.mark-start" | "review.move-to-mark" | "review.select-copy" => return self.review_mark_command(id, repeat, at).await,
            "review.location" => return self.report_review_location(repeat, at).await,
            "review.simple-mode" => return self.toggle_simple_review(at),
            _ => {}
        }
        if self.settle_review_mode() == Mode::Document {
            return self.document_review_command(id, repeat, at).await;
        }
        match id {
            "review.find-next" | "review.find-previous" if self.browse.searched.is_none() => {
                return self.open_review_find(id == "review.find-next", at)
            }
            "review.find" => return self.open_review_find(true, at),
            _ => {}
        }
        if !self.review_ready(at).await {
            return;
        }
        let Some((model, place)) = self.reviewing() else { return };
        // Where the command goes: `None` at an edge. The characters stay in
        // their line, as NVDA's do: its start and its end are edges.
        let moved = match id {
            "review.home" => Some(model.home()),
            // The terminal the user is in ends where its text does, not at the empty rows under the prompt.
            "review.end" if self.terminal.is_some() && self.review.mode == Mode::Object && self.review.object.is_none() => Some(model.end_of_text()),
            "review.end" => Some(model.end()),
            "review.start-of-line" => Some(Position { line: place.line, ..Default::default() }),
            "review.end-of-line" => Some(model.line_end(place)),
            "review.previous-line" => model.previous_line(place),
            "review.next-line" => model.next_line(place),
            "review.previous-word" => model.previous_word(place),
            "review.next-word" => model.next_word(place),
            "review.previous-character" => model.previous_character(place).filter(|to| to.line == place.line),
            "review.next-character" => model.next_character(place).filter(|to| to.line == place.line),
            "review.above" => model.vertically(place, false),
            "review.below" => model.vertically(place, true),
            _ => Some(place),
        };
        let to = match moved {
            Some(to) => to,
            // At an edge NVDA says so, and then what the Auri Cursor is on.
            None => {
                let edge = match id {
                    "review.previous-character" => Message::Left,
                    "review.next-character" => Message::Right,
                    _ if id.contains("previous") || id == "review.above" => Message::Top,
                    _ => Message::Bottom,
                };
                self.review.notice = Some(self.msg(edge));
                place
            }
        };
        self.review.at = to;
        match id {
            "review.home" | "review.end" | "review.previous-line" | "review.next-line" => self.review_line(1, at),
            "review.current-line" => self.review_line(repeat, at),
            "review.previous-word" | "review.next-word" | "review.above" | "review.below" => self.review_word(1, at),
            "review.current-word" => self.review_word(repeat, at),
            "review.start-of-line" | "review.end-of-line" | "review.previous-character" | "review.next-character" => self.review_character(1, at),
            "review.current-character" => self.review_character(repeat, at),
            "review.say-all" => self.review_say_all(at),
            "review.focus-here" => self.focus_to_review(at).await,
            "review.route-pointer" => self.review_pointer(auri_ax::PointerAction::Move, at).await,
            "review.left-click" => self.review_pointer(auri_ax::PointerAction::LeftClick, at).await,
            "review.right-click" => self.review_pointer(auri_ax::PointerAction::RightClick, at).await,
            "review.find-next" => self.review_find(true, at),
            "review.find-previous" => self.review_find(false, at),
            _ => self.say_result(&self.msg(Message::CommandNotAvailable), Some(at)),
        }
    }
}
