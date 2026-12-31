//! The reading position inside a document, and moving it by character, word,
//! line, sentence, paragraph and page.
//!
//! The keys and what they do follow the established Windows screen reader.
//! A document is read piece by piece: a block of text with the links and
//! controls inside it in place, or something that stands alone. A piece is
//! laid out in lines here, a hundred characters wide at most, broken where a
//! word starts, and with the screen layout off before each link, control and
//! any other object in it; that is what Up and Down move by. Left and Right move by
//! character, with Control by word, Alt+Up and Alt+Down by sentence, and all
//! of them go on into the neighbouring piece at the end of one. At either
//! end of the document, what is there is said again. Moving the reading
//! never moves the focus: focus follows when something is activated, when
//! Tab is pressed, and when focus mode is chosen.

use super::*;
use auri_ax::{AxResult, Inline};
use auri_rules::Fragment;
use auri_text::layout::{line_of, lines_broken_at, next_word, previous_word, sentences, word_starts_at};
use auri_text::{classify, Content, Range};

#[path = "containers.rs"]
pub(super) mod containers;
#[path = "doc_commands.rs"]
mod doc_commands;
#[path = "doc_speak.rs"]
pub(super) mod doc_speak;
#[path = "doc_start.rs"]
mod doc_start;
#[path = "piece.rs"]
mod piece;
pub(super) use containers::{Containers, Way};
pub(super) use piece::*;

/// Pieces passed over when one cannot be read.
const UNREADABLE_PIECES: usize = 4;
/// Characters of a paragraph that are said at once.
const MAX_SPOKEN: usize = 2000;
/// How long what was read of a piece is taken for what is there: after
/// that it is read again when the reading is next used.
pub(super) const PIECE_FRESH: Duration = Duration::from_secs(10);
/// How long a search through a document piece by piece may take.
pub(super) const WALK_BUDGET: Duration = Duration::from_secs(2);

/// Controls in the text of one piece that are read by themselves: a line
/// holds a few, and a piece that holds very many is no form.
const MAX_CONTROLS: usize = 24;

/// Whether the text of a piece of this role is read. What holds pieces is
/// said by what it is, and its text is never asked for (that of a table is
/// all its cells, that of the document all of the page); but a landmark or
/// a form that the page fills with words of its own (no paragraph inside)
/// is a piece of its own, and those words are read. So is a list to choose
/// from: its text is the item chosen in it.
fn reads_its_text(subject: &Snapshot) -> bool {
    let role = subject.role();
    !holds_pieces(role) || matches!(role, Role::Landmark | Role::Form) || is_chosen_from(subject)
}

impl<P: Provider> Core<P> {
    /// Read one piece. Nothing is read from what is protected.
    pub(super) async fn load(&self, node: &NodeId) -> AxResult<Arc<Loaded>> {
        let subject = self.provider.snapshot(node).await?;
        if subject.is_unreadable() {
            return Err(AxError::Gone);
        }
        self.load_as(node, subject).await
    }

    /// The same for an object that was asked for already (`subject`).
    pub(super) async fn load_as(&self, node: &NodeId, subject: Snapshot) -> AxResult<Arc<Loaded>> {
        let mut opaque = is_protected(&subject);
        let (mut chars, mut inline, mut truncated) = (Vec::new(), Vec::new(), false);
        let (mut held, mut joints, mut breaks) = (Vec::new(), Vec::new(), Vec::new());
        // What holds pieces is said by what it is: its text is never asked
        // for (that of a document would be all of the page).
        let (mut language, mut foreign) = (None, Vec::new());
        if !opaque && reads_its_text(&subject) {
            // The language is asked beside the text, and only when it is to be spoken in.
            let asked = async {
                match self.cfg.speech.auto_language {
                    true => self.provider.language(node).await.ok().flatten(),
                    false => None,
                }
            };
            let text = async {
                match self.cfg.speech.auto_language {
                    true => self.provider.piece_text_with_languages(node).await,
                    false => self.provider.piece_text(node).await,
                }
            };
            let (piece, spoken_in) = tokio::join!(text, asked);
            let piece = piece?;
            let others = piece.languages.into_iter().filter(|(start, end, l)| start < end && !spoken_in.as_ref().is_some_and(|own| own.eq_ignore_ascii_case(l)));
            foreign = others.map(|(start, end, language)| (Range { start, end }, Arc::from(language))).collect();
            language = spoken_in.map(Arc::from);
            // A field that shows nothing but mask characters is a password
            // field in everything but name.
            if !may_be_said(&subject, &piece.text) {
                opaque = true;
            } else {
                chars = piece.text.chars().collect();
                // Each object in the text starts a line where the screen
                // layout is off, whatever is said of it; and a line that is
                // too long may end where one starts or ends (NVDA's buffer).
                let filled = |i: &&Inline| chars.get(i.start..i.end).is_some_and(|inside| inside.iter().any(|c| !c.is_whitespace()));
                joints = piece.inline.iter().filter(filled).flat_map(|i| [i.start, i.end]).collect();
                if !self.cfg.browse.screen_layout {
                    breaks = piece.inline.iter().filter(filled).map(|i| i.start).collect();
                }
                held = self.held_in(&piece.inline).await;
                // What starts after it ends, or lies outside the text, is not in it.
                // Text the page marks is said to be marked only with NVDA's
                // Document Formatting settings for it on.
                let formatting = &self.cfg.formatting;
                let said_marked = |role: Role| match role {
                    Role::Insertion | Role::Deletion => formatting.revisions,
                    Role::Mark => formatting.highlight,
                    _ => true,
                };
                inline = piece.inline.into_iter().filter(|i| i.start < i.end && i.end <= chars.len() && said_marked(i.role) && is_told_in_line(i)).collect();
                truncated = piece.truncated;
            }
        }
        // What the formulas in it say, all asked for together.
        let formulas = inline.iter().filter_map(|i| Some((i.start, i.math.as_ref()?)));
        let spoken_in = language.as_deref();
        let formulas = formulas.map(|(at, mathml)| async move { (at, self.formula_words(mathml, spoken_in).await) });
        let formulas = futures_util::future::join_all(formulas.collect::<Vec<_>>()).await;
        let lines = lines_broken_at(&chars, self.cfg.browse.max_line_length, &joints, &breaks);
        // A row of a form is a line: its sliders, combo boxes and fields
        // are read as focus would read them, each once, together.
        let asked = inline.iter().filter(|i| holds_a_value(i.role)).take(MAX_CONTROLS).map(|i| async move {
            let read = self.provider.snapshot(&i.node).await.ok().filter(|s| !s.is_unreadable())?;
            Some((i.node.clone(), read))
        });
        let controls = futures_util::future::join_all(asked).await.into_iter().flatten().collect();
        Ok(Arc::new(Loaded { node: node.clone(), subject, chars, inline, controls, lines, opaque, truncated, language, foreign, held, formulas, read: Tick::now() }))
    }

    /// The piece after (or before) `node` that can be read.
    pub(super) async fn neighbour(&self, document: &NodeId, node: &NodeId, forward: bool) -> AxResult<Option<Arc<Loaded>>> {
        let mut from = node.clone();
        for _ in 0..UNREADABLE_PIECES {
            let Some(next) = self.provider.step(document, &from, forward).await? else { return Ok(None) };
            match self.load(&next).await {
                Ok(loaded) => return Ok(Some(loaded)),
                Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                // Gone while it was looked at: on to the one after it.
                Err(_) => from = next,
            }
        }
        Ok(None)
    }

    /// Where the reading is, as a place in a piece. With `false`: the
    /// reading is on something that holds pieces, and the place is the start
    /// of the first of them.
    pub(super) async fn resolve(&mut self, document: &NodeId) -> AxResult<(At, bool)> {
        let stale = std::mem::take(&mut self.browse.stale);
        // The place that was kept counts only while the reading is still
        // there (another command may have moved it), and what was read
        // there only for a while: a page changes under the reading.
        let kept = self.browse.at.take().filter(|at| self.browse.cursor.as_ref().is_none_or(|c| *c == at.piece.object_at(at.offset)));
        // What the reading was in, and the character in it, when that goes away.
        let mut gone = self.browse.cursor.clone().map(|cursor| (cursor, None));
        if let Some(at) = kept {
            if !stale && at.piece.read.elapsed() < PIECE_FRESH {
                return Ok((at, true));
            }
            // Read again, where it is still the piece of the document it was:
            // a page that drew itself anew has taken it out.
            let still = match self.provider.piece_of(document, &at.piece.node).await {
                // The piece itself, or what holds pieces and the reading was sent to.
                Ok((piece, inside)) => piece == at.piece.node || !inside,
                Err(AxError::Unresponsive) => {
                    self.browse.at = Some(at);
                    return Err(AxError::Unresponsive);
                }
                Err(_) => false,
            };
            match self.load(&at.piece.node).await {
                Ok(piece) if still => {
                    let offset = at.offset.min(piece.len().saturating_sub(1));
                    return Ok((At { piece, offset }, true));
                }
                Err(AxError::Unresponsive) => {
                    self.browse.at = Some(at);
                    return Err(AxError::Unresponsive);
                }
                // It went away: where the reading was, or near it (below).
                _ => gone = Some((at.piece.node.clone(), Some(at.offset))),
            }
        }
        let cursor = self.browse.cursor.clone().unwrap_or_else(|| document.clone());
        match self.place_of(document, &cursor).await {
            Ok(Some(found)) => return Ok(found),
            Ok(None) => {}
            Err(e) => return Err(e),
        }
        if let Some(at) = match gone {
            Some((was, offset)) => self.drawn_anew(document, &was, offset).await?,
            None => None,
        } {
            self.browse.cursor = Some(at.piece.object_at(at.offset));
            return Ok((at, true));
        }
        // What the reading was on is no longer in the page: what it was
        // inside of and is still there, nearest first; then where the
        // focus is; then the top of the document.
        let around = self.browse.containers.as_ref().map(|c| c.nodes()).unwrap_or_default();
        let focus = self.tracker.focus.clone().filter(|focus| self.browse.focused.as_ref() == Some(focus));
        let mut found = None;
        for near in around.into_iter().chain(focus).filter(|near| *near != cursor && near != document) {
            if let Some((at, _)) = self.place_of(document, &near).await? {
                found = Some(at);
                break;
            }
        }
        let at = match found {
            Some(at) => at,
            None => match self.edge_of_document(document, false).await? {
                Some(top) => top,
                // Nothing in it to read: the document itself.
                None => return Ok((At { piece: self.load(document).await?, offset: 0 }, true)),
            },
        };
        // The reading is there now: the next key goes on from it, not from what is gone.
        self.browse.cursor = Some(at.piece.object_at(at.offset));
        Ok((at, false))
    }

    /// The piece the page drew anew where `was` had its place, and the
    /// character `offset` of it (or its start), as NVDA keeps the caret at
    /// the same place of what a page drew anew. The place is the index of
    /// each object in its parent from the document down, kept once the
    /// reading had rested in `was`; the object now there counts when it is
    /// a piece. `None` when the place was not kept yet, or something else
    /// than a piece is there now.
    async fn drawn_anew(&mut self, document: &NodeId, was: &NodeId, offset: Option<usize>) -> AxResult<Option<At>> {
        let Some(position) = self.kept_position(document, was).filter(|p| !p.is_empty()) else { return Ok(None) };
        let unless_unresponsive = |e: AxError| if e == AxError::Unresponsive { Err(e) } else { Ok(None) };
        let now = match self.provider.at_position(document, &position).await {
            Ok(now) if now != *document && now != *was => now,
            Ok(_) => return Ok(None),
            Err(e) => return unless_unresponsive(e),
        };
        match self.provider.piece_of(document, &now).await {
            Ok((piece, true)) if piece == now => {}
            Ok(_) => return Ok(None),
            Err(e) => return unless_unresponsive(e),
        }
        let piece = match self.load(&now).await {
            Ok(piece) => piece,
            Err(e) => return unless_unresponsive(e),
        };
        tracing::debug!(?was, ?now, "the reading goes on in what the page drew in place of the piece it was in");
        self.keep_drawn_anew(document, was, &now);
        let offset = offset.map_or(0, |offset| offset.min(piece.len().saturating_sub(1)));
        Ok(Some(At { piece, offset }))
    }

    /// The place of `node` in `document`, as [`Self::resolve`] gives it.
    /// `None` when it is not in the document (any more), or went away
    /// while it was read.
    pub(super) async fn place_of(&self, document: &NodeId, node: &NodeId) -> AxResult<Option<(At, bool)>> {
        let (piece, inside) = match self.provider.piece_of(document, node).await {
            Ok(found) => found,
            Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            Err(_) => return Ok(None),
        };
        match self.load(&piece).await {
            Ok(loaded) => {
                let offset = if inside { loaded.start_of(node).unwrap_or(0) } else { 0 };
                Ok(Some((At { piece: loaded, offset }, inside)))
            }
            Err(AxError::Unresponsive) => Err(AxError::Unresponsive),
            Err(_) => Ok(None),
        }
    }

    /// Where a movement key takes the reading from `from`. `None`: there is
    /// nowhere further that way.
    pub(super) async fn travel(&mut self, document: &NodeId, from: &At, unit: Unit, forward: bool) -> AxResult<Option<At>> {
        let piece = &from.piece;
        let offset = from.offset.min(piece.len());
        let within = |offset: usize| Some(At { piece: piece.clone(), offset });
        let next = |at: Option<Arc<Loaded>>, place: fn(&Loaded) -> usize| {
            at.map(|piece| {
                let offset = place(&piece);
                At { piece, offset }
            })
        };
        Ok(match (unit, forward) {
            (Unit::Character, true) if offset + 1 < piece.len() => within(offset + 1),
            (Unit::Character, true) => next(self.neighbour(document, &piece.node, true).await?, |_| 0),
            (Unit::Character, false) if offset > 0 => within(offset - 1),
            (Unit::Character, false) => next(self.neighbour(document, &piece.node, false).await?, |p| p.len().saturating_sub(1)),
            (Unit::Word, true) => match next_word(&piece.chars, offset) {
                Some(start) => within(start),
                None => next(self.neighbour(document, &piece.node, true).await?, |p| {
                    if word_starts_at(&p.chars, 0) {
                        0
                    } else {
                        next_word(&p.chars, 0).unwrap_or(0)
                    }
                }),
            },
            (Unit::Word, false) => match previous_word(&piece.chars, offset) {
                Some(start) => within(start),
                None => next(self.neighbour(document, &piece.node, false).await?, |p| previous_word(&p.chars, p.len()).unwrap_or(0)),
            },
            (Unit::Line, true) => {
                let line = line_of(&piece.lines, offset);
                match piece.lines.get(line + 1) {
                    Some(below) => within(below.start),
                    None => next(self.neighbour(document, &piece.node, true).await?, |_| 0),
                }
            }
            (Unit::Line, false) => match line_of(&piece.lines, offset) {
                0 => next(self.neighbour(document, &piece.node, false).await?, |p| p.lines.last().map_or(0, |l| l.start)),
                line => within(piece.lines[line - 1].start),
            },
            // The sentences of a piece, as the established Windows screen reader
            // finds them in a paragraph; back, from the start of the sentence the
            // reading is in to the one before it.
            (Unit::Sentence, true) => match sentences(&piece.chars).iter().find(|s| s.start > offset) {
                Some(sentence) => within(sentence.start),
                None => next(self.neighbour(document, &piece.node, true).await?, |_| 0),
            },
            (Unit::Sentence, false) => {
                let all = sentences(&piece.chars);
                match all.iter().rposition(|s| s.start <= offset).and_then(|i| i.checked_sub(1)) {
                    Some(before) => within(all[before].start),
                    None => next(self.neighbour(document, &piece.node, false).await?, |p| sentences(&p.chars).last().map_or(0, |s| s.start)),
                }
            }
            (Unit::Paragraph, _) => next(self.neighbour(document, &piece.node, forward).await?, |_| 0),
            (Unit::Page, _) => {
                let mut at: Option<At> = None;
                for _ in 0..self.cfg.browse.lines_per_page {
                    let from = at.as_ref().unwrap_or(from).clone();
                    match Box::pin(self.travel(document, &from, Unit::Line, forward)).await? {
                        Some(further) => at = Some(further),
                        None => break,
                    }
                }
                at
            }
        })
    }

    /// Say where the reading arrived, and put it there. Moving, the
    /// containers left and entered on the way from `from` (`None`: from the
    /// object the reading is on) are said first.
    pub(super) async fn arrive_at(&mut self, from: Option<&At>, to: At, unit: Unit, came: Came, time: Instant) {
        let landed = to.clone();
        self.arrive_saying(from, to, unit, came, time).await;
        self.focus_mode_on_arrival(&landed).await;
    }

    /// Sent to `to` by quick navigation that NVDA reports as it reports
    /// moving the caret (a paragraph of text, a vertically aligned one):
    /// said as [`Self::arrive_at`] says it, but never with focus mode for
    /// caret movement, which NVDA's quick navigation does not switch on
    /// (its reason is `QUICKNAV`, not `CARET`).
    pub(super) async fn arrive_by_quick_nav(&mut self, from: &At, to: At, unit: Unit, time: Instant) {
        self.arrive_saying(Some(from), to, unit, Came::Moving, time).await;
    }

    async fn arrive_saying(&mut self, from: Option<&At>, to: At, unit: Unit, came: Came, time: Instant) {
        let empty = to.piece.len() == 0;
        let entering = self.browse.last_piece.as_ref() != Some(&to.piece.node);
        let mut presentation = match unit {
            Unit::Character | Unit::Word if !empty => self.unit_presentation(from.unwrap_or(&to), &to, unit),
            Unit::Paragraph => self.presentation_of(&to.piece.clone(), Range { start: 0, end: to.piece.len() }, true, came).await,
            Unit::Sentence => {
                let sentence = sentences(&to.piece.chars).into_iter().rfind(|s| s.start <= to.offset).unwrap_or(Range { start: 0, end: 0 });
                self.presentation_of(&to.piece.clone(), sentence, entering, came).await
            }
            // A line; and what has no text of its own (an image without a
            // name, a separator) is said by what it is.
            _ => {
                let line = to.piece.lines[line_of(&to.piece.lines, to.offset)];
                self.presentation_of(&to.piece.clone(), line, entering, came).await
            }
        };
        self.arrival_indent(&to, unit, &mut presentation, time);
        if came == Came::Moving {
            // By character or word, a link, a control or a heading that is
            // left says so first, being inside the containers left.
            let mut around = match from {
                Some(from) if matches!(unit, Unit::Character | Unit::Word) => self.left_closely(from, &to),
                _ => Vec::new(),
            };
            around.extend(self.containers_moved(from, &to, unit).await);
            presentation.fragments.splice(0..0, around);
        }
        // Moving without Shift lets go of what was selected.
        if self.browse.selection.take().is_some() {
            presentation.fragments.push(Fragment::Message(self.msg(Message::SelectionRemoved)));
        }
        let node = to.piece.object_at(to.offset);
        self.say(presentation, Some(node), Some(time), Some(COMMAND_GROUP), Priority::Interrupt, false);
        self.place(to).await;
    }

    /// Put the reading at `at`. The application is asked to bring what is
    /// there into view when it is another object than before.
    pub(super) async fn place(&mut self, at: At) {
        let object = at.piece.object_at(at.offset);
        let changed = self.browse.cursor.as_ref() != Some(&object);
        self.browse.cursor = Some(object.clone());
        self.browse.last_piece = Some(at.piece.node.clone());
        self.browse.at = Some(at);
        self.reading_moved();
        if changed {
            let _ = self.provider.scroll_into_view(&object).await;
        }
    }

    /// A command of browse mode could not read the page. An application
    /// that does not answer is said; anything else (what was asked for went
    /// away while it was read) is not: nothing can be told about it that
    /// helps, and where the reading is is found anew at the next key.
    pub(super) fn say_document_error(&mut self, error: AxError, time: Instant) {
        match error {
            AxError::Unresponsive => self.say_result(&self.msg(Message::ApplicationNotResponding), Some(time)),
            _ => {
                self.browse.stale = true;
                self.unread(None);
            }
        }
    }
}
