//! Text: following the caret, announcing selection and edits, reading lines,
//! and continuous reading.
//!
//! Two rules keep hidden content hidden:
//!
//! * Text is only ever taken from the provider's text queries, which return
//!   what the application shows (mask characters for a password field).
//!   Events carry offsets, never content.
//! * For an object known to be protected, no content query is made at all;
//!   and any text that consists only of mask characters is treated as hidden
//!   whatever the object claims to be.
//!
//! What a caret movement means comes from the kind of key that caused it
//! (character, word, line, …), reported by the input layer without saying
//! which typing key was pressed. Caret movements nobody typed are not spoken.

use super::*;
use crate::{KeyCause, MoveUnit};
use auri_ax::{State, TextSpan, TextState, TextUnit};
use auri_i18n::Message;
use auri_rules::{Fragment, StateWord};
use auri_text::{classify, selection_change, slice, Content, Range, SelectionChange};

/// Supersession group of text announcements: a newer one replaces older ones.
pub const TEXT_GROUP: Group = 3;
/// A key explains what an application reports for this long after it is released.
const KEY_EXPLAINS: Duration = Duration::from_millis(1000);
/// A key that never seemed to be released stops explaining anything after this long.
const MAX_KEY_HOLD: Duration = Duration::from_secs(30);
/// Longest inserted, removed, or selected text that is read out; beyond it, a count.
const MAX_SPOKEN_CHANGE: i32 = 500;
/// Longest field content added to a focus announcement.
const MAX_FOCUS_TEXT: usize = 200;
/// Utterances handed to speech ahead of the one being spoken during continuous reading.
const SAY_ALL_AHEAD: usize = 3;
/// Upper bound on what one continuous reading covers.
const SAY_ALL_MAX_LINES: u32 = 20_000;
/// Line queries made before the state owner looks at its other work again.
const SAY_ALL_BATCH: usize = 16;

/// The text object that has focus.
pub(super) struct TextTrack {
    pub node: NodeId,
    /// Marked as protected by the application: its content is never read.
    pub marked: bool,
    /// One line that is the whole content: the only shape in which "nothing
    /// but mask characters" means a password field rather than a row of stars.
    pub single_line: bool,
    /// The content currently consists only of mask characters. Re-evaluated
    /// whenever the line is read; not a permanent verdict.
    pub masked: bool,
    /// A spin button: Up and Down step its value instead of moving the caret,
    /// and the new value is announced as a change of the object.
    pub steps: bool,
    pub caret: i32,
    pub selection: Option<(i32, i32)>,
    /// The line last read, for saying what a deletion removed.
    pub line: Option<TextSpan>,
    /// The line read before holds its end offset too: it was read there
    /// (the caret after the last character of the text).
    pub line_holds_end: bool,
    /// The word said by the word movement just before, as offsets in the
    /// text. Forgotten at any other movement or change.
    pub said_word: Option<(i32, i32)>,
    /// That word was said as the one the caret came to, moving forward:
    /// the application stops before words, whatever its toolkit does.
    pub came_to_word: bool,
    /// When the object became the one followed: its focus was said then.
    pub adopted: Tick,
    /// The same on the clock of the reports.
    pub read_by: Instant,
    /// The office document the text is in (LibreOffice): where its
    /// formatting and its page are said from as the caret moves.
    pub document: Option<NodeId>,
    /// The toolkit of the object: where its word movement stops, and how its words are found.
    pub toolkit: auri_ax::Toolkit,
    /// How long the text is by the edits reported so far, once a report was
    /// of its end (`text_end.rs`).
    pub counted: Option<i32>,
    /// The keys that move the caret are Auri's here (`read_only_caret.rs`).
    pub moved_by_auri: bool,
}

impl TextTrack {
    /// The line read before, when `offset` is in it.
    pub fn line_with(&self, offset: i32) -> Option<&TextSpan> {
        self.line.as_ref().filter(|l| offset >= l.start && (offset < l.end || (offset == l.end && self.line_holds_end)))
    }
}

/// A caret report for the place the caret had when its object took the
/// focus, this soon after, is the focus said again (LibreOffice sends one
/// after every focus of a paragraph).
const CARET_AFTER_FOCUS: Duration = Duration::from_millis(500);

/// What was read about a text object when it gained focus.
pub(super) struct FocusText {
    pub state: TextState,
    pub line: Option<TextSpan>,
}

/// A continuous reading in progress.
pub(super) struct SayAll {
    node: NodeId,
    /// Offset of the next line to queue.
    next: i32,
    length: i32,
    lines: u32,
    /// Its speech (see [`without_pauses`]): each line by where it starts.
    saying: without_pauses::Saying<i32>,
    /// The speech queue's cancel count when the reading started.
    epoch: u64,
    /// More lines are to be queued once the state owner has looked at its other work.
    pub feed_pending: bool,
    /// Line queries in a row that made no progress.
    stuck: u8,
}

/// The last key the user pressed that was not an Auri chord.
#[derive(Clone, Copy)]
pub(super) struct LastKey {
    pub cause: KeyCause,
    pub pressed: Instant,
    pub released: Option<Instant>,
}

fn range(r: Option<(i32, i32)>) -> Option<Range> {
    r.map(|(a, b)| Range { start: a.max(0) as usize, end: b.max(0) as usize })
}

/// Text of a line without its line break.
pub(super) fn line_text(span: &TextSpan) -> &str {
    span.text.trim_end_matches(['\n', '\r'])
}

/// Why there is no line to say.
enum NoLine {
    /// The object is protected: nothing is read from it.
    Hidden,
    /// The application did not answer in time.
    Unresponsive,
    /// There is no line there, or no text is being followed.
    Nothing,
}

/// Add the content of a text field to its presentation. Where the text is the
/// value (a spin button), it takes the place of the number: the field is said
/// once, and as it is shown ("5.00", not "5"). Content that the presentation
/// already holds is not added again.
pub(super) fn add_content(presentation: &mut Presentation, shown: String, is_the_value: bool) {
    let content = Fragment::Value(shown);
    if presentation.fragments.contains(&content) {
        return;
    }
    match presentation.fragments.iter_mut().find(|f| is_the_value && matches!(f, Fragment::Value(_))) {
        Some(value) => *value = content,
        // Before the key that operates the field, which comes last.
        None => {
            let at = presentation.fragments.iter().position(|f| matches!(f, Fragment::Shortcut(_))).unwrap_or(presentation.fragments.len());
            presentation.fragments.insert(at, content);
        }
    }
}

/// Read what a focus announcement needs from a text object. Never reads
/// content of an object marked protected.
pub(super) async fn read_focus_text<P: Provider>(provider: &P, subject: &Snapshot) -> Option<FocusText> {
    // The caret of LibreOffice goes into text that is protected too (a table of contents).
    let texty = subject.states.contains(State::Editable)
        || matches!(subject.role(), Role::Entry | Role::PasswordEntry | Role::Text | Role::Terminal)
        || (subject.libreoffice && matches!(subject.role(), Role::Paragraph | Role::Heading));
    if !texty {
        return None;
    }
    provider.expect_text(subject.id());
    let state = provider.text_state(subject.id()).await.ok()?;
    let line =
        if subject.protection == Protection::Protected { None } else { provider.text_unit(subject.id(), state.caret, TextUnit::Line).await.ok() };
    Some(FocusText { state, line })
}

impl<P: Provider> Core<P> {
    /// Start tracking the text of the newly focused object and add its
    /// content to the announcement.
    pub(super) fn adopt_text(&mut self, subject: &Snapshot, text: Option<FocusText>, presentation: &mut Presentation) {
        self.stop_say_all();
        let Some(FocusText { state, line }) = text else {
            self.leave_terminal();
            self.text = None;
            self.provider.watch_text(None);
            return;
        };
        self.track_terminal((subject.role() == Role::Terminal).then(|| subject.id()));
        let marked = subject.protection == Protection::Protected;
        let single_line = !subject.states.contains(State::MultiLine) && subject.role() != Role::Terminal;
        let whole = line.as_ref().is_some_and(|l| l.start <= 0 && l.end >= state.length);
        let content = line.as_ref().map(|l| classify(line_text(l), false));
        let masked = single_line && whole && matches!(content, Some(Content::Masked(_)));
        if !marked && !masked && matches!(content, Some(Content::Text(_) | Content::Masked(_))) {
            let shown: String = line.as_ref().map(line_text).unwrap_or_default().trim().chars().take(MAX_FOCUS_TEXT).collect();
            add_content(presentation, shown, subject.role() == Role::SpinButton);
            if state.selection.is_some() {
                presentation.fragments.push(Fragment::State(StateWord::Selected));
            }
        } else if let Some(shown) = subject.placeholder.as_ref().filter(|_| !marked && state.length <= 0) {
            // An empty field says what it shows in place of text.
            presentation.fragments.push(Fragment::Description(shown.clone()));
        }
        if subject.role() == Role::Terminal {
            // A terminal is said by the line its caret is on, as Orca says
            // it: what it is called and what it is add nothing to that.
            let shown = line.as_ref().map(line_text).unwrap_or_default().trim().to_string();
            presentation.fragments.retain(|f| matches!(f, Fragment::Context { .. }));
            // One left with a dialog in it: what is in the dialog is said once it was looked at.
            if !self.terminal_line_waits() {
                presentation.fragments.push(if shown.is_empty() { Fragment::Role(Role::Terminal) } else { Fragment::Message(shown) });
            }
        }
        let node = subject.id().clone();
        self.provider.watch_text(Some(&node));
        let line = if marked || masked { None } else { line };
        let steps = subject.role() == Role::SpinButton;
        self.text = Some(TextTrack {
            node,
            marked,
            single_line,
            masked,
            steps,
            caret: state.caret,
            selection: state.selection,
            line_holds_end: line.as_ref().is_some_and(|l| l.end == state.caret),
            line,
            said_word: None,
            came_to_word: false,
            adopted: Tick::now(),
            read_by: Instant::now(),
            document: None,
            toolkit: subject.toolkit,
            counted: None,
            moved_by_auri: read_only_caret::is_read_by_auri(subject),
        });
    }

    /// Stop following text (focus left it, or its window or object went away).
    pub(super) fn drop_text(&mut self) {
        self.stop_say_all();
        self.leave_terminal();
        if self.text.take().is_some() {
            self.provider.watch_text(None);
        }
    }

    /// The kind of key that explains an application report received at `arrival`.
    pub(super) fn cause(&self, arrival: Instant) -> Option<KeyCause> {
        let k = self.last_key?;
        let from = k.pressed.checked_sub(MODIFIER_SKEW).unwrap_or(k.pressed);
        let until = k.released.map_or(k.pressed + MAX_KEY_HOLD, |r| r + KEY_EXPLAINS);
        (arrival >= from && arrival <= until).then_some(k.cause)
    }

    fn tracked(&self, node: &NodeId) -> bool {
        self.text.as_ref().is_some_and(|t| &t.node == node)
    }

    fn speakable(&self, text: &str) -> String {
        speakable_in(self.cfg.language, text)
    }

    pub(super) fn say_text(&mut self, text: impl Into<String>, arrival: Option<Instant>) {
        let node = self.text.as_ref().map(|t| t.node.clone());
        self.say(Presentation::message(text), node, arrival, Some(TEXT_GROUP), Priority::Normal, false);
    }

    /// Like `say_text`, for typing echo: not something "repeat" should repeat.
    pub(super) fn say_echo(&mut self, text: impl Into<String>, arrival: Option<Instant>) {
        let keep = self.last_said.take();
        self.say_text(text, arrival);
        self.last_said = keep;
    }

    /// The line containing `offset`, from the cache when it covers it. `None`
    /// for a protected object (never read) or when the application fails.
    pub(super) async fn line_at(&mut self, offset: i32) -> Option<TextSpan> {
        self.line_or_why(offset).await.ok()
    }

    /// The same, saying why there is no line: "nothing there" and "could not
    /// be asked" are different things to tell the user.
    async fn line_or_why(&mut self, offset: i32) -> Result<TextSpan, NoLine> {
        let t = self.text.as_ref().ok_or(NoLine::Nothing)?;
        if t.marked {
            return Err(NoLine::Hidden);
        }
        if let Some(l) = t.line_with(offset) {
            return Ok(l.clone());
        }
        let (node, single_line) = (t.node.clone(), t.single_line);
        let span = match self.provider.text_unit(&node, offset, TextUnit::Line).await {
            Ok(span) => span,
            Err(AxError::Unresponsive) => return Err(NoLine::Unresponsive),

            // Some toolkits answer with an error past the last line.
            Err(_) => return Err(NoLine::Nothing),
        };
        // A one-line field whose whole content is mask characters is a password
        // field in everything but name. Judged on every read: when the content
        // stops being only mask characters, it is ordinary text again.
        let masked = single_line && span.start <= 0 && matches!(classify(line_text(&span), false), Content::Masked(_)) && {
            let length = self.provider.text_state(&node).await.map(|s| s.length).unwrap_or(i32::MAX);
            span.end >= length
        };
        let t = self.text.as_mut().ok_or(NoLine::Nothing)?;
        t.masked = masked;
        if masked {
            t.line = None;
            return Err(NoLine::Hidden);
        }
        t.line_holds_end = span.end == offset;
        t.line = Some(span.clone());
        Ok(span)
    }

    /// Forget the cached line and read the one around `offset` again.
    pub(super) async fn refresh_line(&mut self, offset: i32) {
        if let Some(t) = self.text.as_mut() {
            t.line = None;
        }
        let _ = self.line_at(offset).await;
    }

    pub(super) fn is_protected(&self) -> bool {
        self.text.as_ref().is_none_or(|t| t.marked || t.masked)
    }

    pub(super) async fn on_caret_moved(&mut self, node: NodeId, offset: i32, arrival: Instant) {
        if !self.tracked(&node) {
            return;
        }
        self.braille_caret_moved();
        // No place at all: LibreOffice says so of the paragraph the caret leaves (Orca passes it over too).
        // Where it went is looked for in a moment, when no focus follows.
        // A field of GNOME Shell says it of its end.
        let offset = match offset {
            0.. => offset,
            _ if self.text.as_ref().is_some_and(|t| t.document.is_some()) => {
                self.office_caret_left(&node);
                return self.skip("caret report of no place", Some(node));
            }
            text_end::AT_THE_END => match self.caret_at_the_end(&node).await {
                Ok(caret @ 0..) => caret,
                _ => return self.skip("caret report of no place", Some(node)),
            },
            _ => return self.skip("caret report of no place", Some(node)),
        };
        let cause = self.cause(arrival);
        let Some(t) = self.text.as_mut() else { return };
        // It also comes from before the focus was said, when the caret moved while the text was being read.
        let after_focus = offset == t.caret && (arrival < t.read_by || t.document.is_some() && t.adopted.elapsed() < CARET_AFTER_FOCUS);
        if after_focus && matches!(cause, Some(KeyCause::Move { select: false, .. })) {
            return self.skip("caret report of the place said with the focus", Some(node));
        }
        let from = t.caret;
        tracing::trace!(from, to = offset, ?cause, "caret moved");
        t.caret = offset;
        if from != offset {
            self.addons_tell(auri_control::addon_wire::event::CARET, || Some(auri_control::addon_wire::Event::Caret { offset }));
        }
        if self.terminal.is_some() {
            return self.terminal_reported(&node).await;
        }
        let Some(t) = self.text.as_mut() else { return };
        if !matches!(cause, Some(KeyCause::Move { unit: MoveUnit::Word, select: false })) {
            t.said_word = None;
        }
        let steps = t.steps;
        self.caret_in_cell(&node, offset, arrival).await;
        let newer = self.queue.any_pending(|k| matches!(k, EventKind::CaretMoved { node: n, .. } if n == &node));
        match cause {
            // The key stepped the value; the change of the object says the new one.
            Some(KeyCause::Move { unit: MoveUnit::Line | MoveUnit::Page, select: false }) if steps => {
                let _ = self.line_at(offset).await;
            }
            Some(KeyCause::Move { unit, select: false }) if !newer => self.speak_at_caret(unit, from, Some(arrival)).await,
            Some(KeyCause::Move { select: false, .. }) => self.skip("caret movement superseded by a newer one", Some(node)),
            // With Shift the selection change is what gets announced; typing and
            // deleting are announced from the text change; nobody's key: silence.
            _ => {
                // With changes of this text still waiting, the application's
                // text is ahead of the one being handled: reading the line now
                // would replace the remembered one, which those changes are told from.
                let changes_waiting = self
                    .queue
                    .any_pending(|k| matches!(k, EventKind::TextDeleted { node: n, .. } | EventKind::TextInserted { node: n, .. } if n == &node));
                if !changes_waiting {
                    let _ = self.line_at(offset).await;
                }
                // Some toolkits tell of a selection made with the keys only by where the caret went: what
                // is selected now is compared here. Where the selection is reported too, it finds no change.
                if matches!(cause, Some(KeyCause::Move { select: true, .. })) && !newer {
                    self.on_selection_changed(node, arrival).await;
                }
            }
        }
    }

    /// Speak the unit at the caret. `from` is where the caret was before,
    /// which matters for words: see `word_moved_to`.
    async fn speak_at_caret(&mut self, unit: MoveUnit, from: i32, arrival: Option<Instant>) {
        let Some((node, caret)) = self.text.as_ref().map(|t| (t.node.clone(), t.caret)) else { return };
        if self.is_protected() {
            // Nothing is read from a protected object: say only that something is there.
            let message = match unit {
                MoveUnit::Character | MoveUnit::LineEdge => match self.provider.text_state(&node).await {
                    Ok(s) if caret < s.length => self.star(),
                    _ => self.msg(Message::Blank),
                },
                _ => self.hidden_summary(&node).await,
            };
            return self.say_text(message, arrival);
        }
        if unit == MoveUnit::Paragraph {
            let message = match self.provider.text_unit(&node, caret, TextUnit::Paragraph).await {
                Ok(p) => self.speakable(&p.text),
                Err(_) => return,
            };
            return self.say_text(message, arrival);
        }
        let line = match self.line_or_why(caret).await {
            Ok(line) => line,
            // Not "blank": the line may well have text, it could not be asked for.
            Err(NoLine::Unresponsive) => return self.notice_unresponsive(&node).await,
            Err(_) if self.is_protected() => {
                let message = self.hidden_summary(&node).await;
                return self.say_text(message, arrival);
            }
            // The empty line past the last line break, which some toolkits
            // answer with an error: a line all the same, with no indentation.
            Err(_) => {
                let empty = TextSpan { start: caret, end: caret, ..TextSpan::default() };
                return self.say_caret_line(Vec::new(), &empty, unit, self.msg(Message::Blank), arrival);
            }
        };
        let index = (caret - line.start).max(0) as usize;
        // A picture in an editor is one character, said by its name.
        let picture = line.whole.iter().find(|(a, b)| *a <= caret && caret < *b);
        if let Some((a, b)) = picture.filter(|_| matches!(unit, MoveUnit::Character | MoveUnit::LineEdge)) {
            let name = slice(&line.text, (a - line.start).max(0) as usize, (b - line.start).max(0) as usize).to_string();
            return self.say_text(self.speakable(&name), arrival);
        }
        let message = match unit {
            // The end of a line sounds the same whether or not the toolkit counts
            // the line break as part of the line.
            MoveUnit::Character | MoveUnit::LineEdge => match auri_text::char_at(&line.text, index) {
                // An object in the text of an office document: what it is.
                Some(auri_ax::OBJECT_CHAR) if self.text.as_ref().is_some_and(|t| t.document.is_some()) => {
                    let said = self.office_line(&node, line.start + index as i32, &auri_ax::OBJECT_CHAR.to_string()).await;
                    if said.is_empty() {
                        self.msg(Message::Blank)
                    } else {
                        said
                    }
                }
                Some(c) if !matches!(c, '\n' | '\r') => self.char_moved_onto(c),
                _ => self.msg(Message::Blank),
            },
            MoveUnit::Word => self.word_moved_to(caret, from).await,
            _ if self.cfg.formatting.after_cursor && self.text.as_ref().is_some_and(|t| t.document.is_some()) => {
                return self.say_line_by_runs(&node, &line, arrival).await;
            }
            _ if self.text.as_ref().is_some_and(|t| t.document.is_some()) => {
                let said = self.office_line(&node, line.start, line_text(&line)).await;
                self.speakable(&said)
            }
            _ => self.speakable(line_text(&line)),
        };
        let said = self.office_moved(&node, caret).await;
        self.say_caret_line(said, &line, unit, message, arrival);
    }

    async fn hidden_summary(&self, node: &NodeId) -> String {
        match self.provider.text_state(node).await {
            Ok(s) if s.length > 0 => self.msg(Message::HiddenCount { count: s.length }),
            Ok(_) => self.msg(Message::Blank),
            // How much is there could not be asked; that it is hidden is known.
            Err(_) => self.msg(Message::Hidden),
        }
    }
}

/// How a piece of text is spoken as a unit.
fn speakable_in(language: auri_i18n::Language, text: &str) -> String {
    match classify(text, false) {
        Content::Blank => auri_i18n::text(language, &Message::Blank),
        Content::Masked(n) => auri_i18n::text(language, &Message::HiddenCount { count: n as i32 }),
        Content::Text(t) => t.trim().to_string(),
    }
}

#[path = "text_edits.rs"]
mod edits;
#[path = "text_office.rs"]
mod office;
#[path = "text_read.rs"]
mod read;
#[path = "text_words.rs"]
mod words;
