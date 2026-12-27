//! The reading follows the browser's caret, as the Windows screen reader's
//! browse mode follows where the page scrolls to (`_handleScrollTo`); here
//! it is the caret the browser reports that is followed:
//! a link to a place in the same page was followed, a script moved the
//! caret, the browser's find bar found a match. And the reading that comes
//! onto a field gives it focus and focus mode, when the setting for focus
//! mode on caret movement asks for it.

use super::*;
use auri_text::layout::line_of;
use doc::{At, Unit};

/// How long after Auri gave the page a selection (native selection mode)
/// the browser's caret moving is taken for the selection's doing.
const SHOWN_CARET: Duration = Duration::from_secs(1);

/// The browser's caret on something that can take focus is followed this
/// long after it moved, when no focus report came meanwhile: Chromium moves
/// it into a field just before it reports the field's focus.
const CARET_SETTLE: Duration = Duration::from_millis(50);

impl<P: Provider> Core<P> {
    /// The browser put its caret on `node`. While focus is away from the
    /// page (the browser's find bar has it), where it went is kept for when
    /// focus comes back.
    pub(in crate::core) async fn on_page_caret(&mut self, node: NodeId, arrival: Instant) {
        let Some(document) = self.browse.document.clone() else {
            // Not the caret of what has focus (the find bar's own field).
            if self.browse.pages.page().is_some_and(|page| page.app == node.app) && self.tracker.focus.as_ref() != Some(&node) {
                self.browse.pages.caret_away = Some(node);
            }
            return;
        };
        if document.app != node.app || node == document || !self.in_browse_mode() || self.browse.modal.is_some() {
            return;
        }
        // A continuous reading goes on; a focus report on its way takes the
        // reading along by itself; on what has focus, the reading is there.
        if self.browse.reading.is_some() || self.queue.has_pending_focus() || self.tracker.focus.as_ref() == Some(&node) {
            return self.skip("the browser's caret moved where the reading follows anyway", Some(node));
        }
        if self.browse.shown_at.is_some_and(|at| at.elapsed() < SHOWN_CARET) {
            return self.skip("the browser's caret moved with the selection Auri gave the page", Some(node));
        }
        // Only what can take focus is waited for: the caret that comes before
        // a focus report is in a field; on text (the place a link in the page
        // leads to, a click on a paragraph) it is followed at once.
        let settle = match self.provider.snapshot(&node).await {
            Ok(subject) if !subject.states.contains(State::Focusable) => Duration::ZERO,
            _ => CARET_SETTLE,
        };
        self.browse.pages.caret = Some((node, arrival, Tick::now() + settle));
    }

    /// The reading goes to the line of `node` and the line is read, unless
    /// the reading is on that line already.
    pub(in crate::core) async fn follow_caret(&mut self, node: NodeId, time: Instant) {
        let Some(document) = self.browse.document.clone() else { return };
        // Only what is in the document browse mode reads.
        if self.provider.position(&node, &document).await.is_err() {
            return self.skip("the browser's caret is outside the document", Some(node));
        }
        let Ok((piece, inside)) = self.provider.piece_of(&document, &node).await else { return };
        let Ok(piece) = self.load(&piece).await else { return };
        let offset = if inside { piece.start_of(&node).unwrap_or(0) } else { 0 };
        // The caret of a field that has no focus is no place to read (Orca
        // passes it over too): Firefox reports it in an editor that has no focus.
        let editable = piece.inline_at(offset).map_or(piece.subject.states, |i| i.states).contains(State::Editable);
        if editable || piece.subject.states.contains(State::Editable) {
            return self.skip("the browser's caret is in a field that has no focus", Some(node));
        }
        let here = match &self.browse.at {
            Some(at) if at.piece.node == piece.node => Some(at.offset),
            Some(_) => None,
            None => self.browse.cursor.as_ref().and_then(|c| if *c == piece.node { Some(0) } else { piece.start_of(c) }),
        };
        let line = line_of(&piece.lines, offset);
        if here.is_some_and(|here| line_of(&piece.lines, here) == line) {
            return self.skip("the browser's caret is on the line the reading is on", Some(node));
        }
        // The start of the line, as the Windows screen reader puts it there.
        let to = At { offset: piece.lines.get(line).map_or(0, |l| l.start), piece };
        let from = self.browse.at.clone();
        // NVDA's _handleScrollTo reports the place as caret movement, by no
        // unit: the line's indentation is not said.
        self.indent.scrolled = true;
        self.arrive_at(from.as_ref(), to, Unit::Line, doc::Came::Moving, time).await;
    }

    /// The reading came onto `at` with a key that moves it: onto a field,
    /// with focus mode for caret movement on, the field gets the focus, and
    /// its focus report switches to focus mode without saying the field
    /// again (NVDA's `_set_selection` with the reason "caret").
    pub(in crate::core) async fn focus_mode_on_arrival(&mut self, at: &At) {
        if !self.cfg.browse.focus_mode_on_caret_move || !self.in_browse_mode() {
            return;
        }
        let object = at.piece.object_at(at.offset);
        let subject = match at.piece.inline_at(at.offset) {
            Some(inside) if object != at.piece.node => {
                Snapshot { node: Some(inside.node.clone()), role: Some(inside.role), states: inside.states, ..Default::default() }
            }
            _ => at.piece.subject.clone(),
        };
        if self.tracker.focus.as_ref() == Some(&object) || !is_widget(&subject, &[], false) {
            return;
        }
        if self.provider.grab_focus(&object).await.unwrap_or(false) {
            self.browse.said_before_focus = Some((object.clone(), Tick::now()));
            self.browse.pages.focus_mode_for = Some((object, Tick::now()));
        }
    }
}
