//! Enter in browse mode: what the reading is on is pressed, as NVDA's
//! `_activatePosition` does it.
//!
//! Where the reading was sent to a heading, a cell, a list as a whole, what
//! it starts with is pressed, as NVDA's keys put the caret there; and a link
//! further in is followed where that is nothing to press (see `at_start_of`).
//! A field to type into gets the focus, and with it focus mode. Anything
//! else is focused first when it takes the focus, then pressed by what it
//! offers: the object the reading is on, the links and controls around it
//! in the line, the piece. When none of them does anything, the object is
//! clicked at the middle of where it is on the screen, as NVDA's
//! `_activateNVDAObject` clicks: an object that is not on the screen, or
//! has no size there, is passed over for the one it is in, up to the
//! document, which is never clicked.

use super::*;
use auri_ax::{AxResult, PointerAction, Rect, Role, State};

/// The objects above a piece that are asked, at most, for what they do.
const MAX_CLIMB: usize = 16;

impl<P: Provider> Core<P> {
    /// Enter in browse mode: a field to type into gets the focus (and with
    /// it focus mode); anything else does what it does when clicked. Focus
    /// goes to it first, so that what the activation changes on it is said.
    pub(in crate::core) async fn activate(&mut self, at: Instant) {
        let Some(mut node) = self.browse.cursor.clone().filter(|_| self.browse.document.is_some()) else {
            return self.say_result(&self.msg(Message::NotInDocument), Some(at));
        };
        let mut subject = match self.provider.snapshot(&node).await {
            Ok(s) => s,
            Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            Err(_) => return self.unread(Some(node)),
        };
        // On the document itself there is nothing to press.
        if self.browse.document.as_ref() == Some(&node) {
            return self.say_result(&self.msg(Message::NothingToActivate), Some(at));
        }
        let mut place = self.place_of_reading();
        let sent_to = node.clone();
        if let Some((object, found, read)) = self.at_start_of(&node, &subject).await {
            (node, place, subject) = (object, Some(found), read);
        }
        // A formula is gone into (NVDA).
        let here = place.as_ref().filter(|a| a.piece.node == node || a.piece.object_at(a.offset) == node);
        if let Some((mathml, language)) = here.and_then(|a| a.piece.formula_at(a.offset)) {
            return self.enter_formula(mathml, language, at).await;
        }
        let focused = self.tracker.focus.as_ref() == Some(&node);
        if is_widget(&subject, &[], focused) && focused {
            // It has the focus already: no report will come to switch the mode.
            let mode = self.browse.modes.entry(node.app.clone()).or_default();
            if !mode.focus_mode {
                mode.focus_mode = true;
                self.apply_layers();
                self.report_mode_result(true, at);
            }
            return;
        }
        if is_widget(&subject, &[], false) {
            // Not Auri's own movement: the focus report switches the mode.
            // The field itself was said when the reading arrived on it.
            if self.provider.grab_focus(&node).await.unwrap_or(false) {
                self.browse.said_before_focus = Some((node.clone(), Tick::now()));
                self.browse.pages.focus_mode_for = Some((node, Tick::now()));
                return;
            }
            // It does not take the focus when asked: it is pressed instead,
            // and what comes of that is said, rather than nothing at all.
        }
        if !focused && subject.states.contains(State::Focusable) {
            self.focus_before_acting(&node, subject.clone()).await;
        }
        // A link may lead away from the page: where the reading is is kept for it first.
        self.keep_place_now().await;
        // What the reading is on, and then what it lies inside of: an image
        // in a link is activated by the link.
        let mut tried = vec![node];
        if let Some(place) = &place {
            tried.extend(place.piece.inline.iter().rev().filter(|i| i.start <= place.offset && place.offset < i.end).map(|i| i.node.clone()));
            tried.push(place.piece.node.clone());
        }
        tried.push(sent_to);
        tried.dedup();
        tried.truncate(4);
        let mut outcome = Ok(false);
        for candidate in &tried {
            outcome = self.provider.activate(candidate).await;
            if !matches!(outcome, Ok(false) | Err(AxError::NotSupported)) {
                break;
            }
        }
        if matches!(outcome, Ok(false) | Err(AxError::NotSupported)) {
            outcome = self.click_instead(&tried, Some(subject)).await;
        }
        match outcome {
            // What was pressed may have written its own line anew ("Show
            // more", a counter): the piece the reading is in is read again
            // at the next key, not from what was read of it before.
            Ok(true) => self.browse.stale = true,
            Ok(false) | Err(AxError::NotSupported) => self.say_result(&self.msg(Message::NothingToActivate), Some(at)),
            Err(AxError::Unresponsive) => self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            Err(_) => self.unread(None),
        }
    }

    /// Nothing of `tried` did anything when pressed: the first of them that
    /// is on the screen is clicked at its middle, and with none of them
    /// there, what the last is inside of, nearest first, is pressed or
    /// clicked in the same way, up to the document (NVDA's
    /// `_activateNVDAObject`). `subject`: what was read of the first.
    async fn click_instead(&mut self, tried: &[NodeId], subject: Option<Snapshot>) -> AxResult<bool> {
        let Some(document) = self.browse.document.clone() else { return Ok(false) };
        let mut subject = subject;
        for candidate in tried {
            let read = match subject.take() {
                Some(read) => read,
                None => match self.provider.snapshot(candidate).await {
                    Ok(read) => read,
                    Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                    Err(_) => continue,
                },
            };
            if let Some(clicked) = self.click_middle(candidate, &read).await? {
                return Ok(clicked);
            }
        }
        let Some(last) = tried.last() else { return Ok(false) };
        let above = match self.provider.ancestors(last).await {
            Ok(above) => above,
            Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            Err(_) => return Ok(false),
        };
        for read in above.into_iter().take(MAX_CLIMB) {
            let Some(node) = read.node.clone() else { break };
            // Never the document itself, nor past it.
            if node == document || read.role() == Role::Document {
                break;
            }
            match self.provider.activate(&node).await {
                Ok(true) => return Ok(true),
                Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                Err(AxError::Gone) => return Err(AxError::Gone),
                _ => {}
            }
            if let Some(clicked) = self.click_middle(&node, &read).await? {
                return Ok(clicked);
            }
        }
        Ok(false)
    }

    /// Click `node` at the middle of where it is in its window. `None`: it
    /// is not on the screen (hidden, scrolled away, or of no size), and what
    /// it is inside of is to be tried instead. Otherwise whether the click
    /// could be made (it cannot where the platform does not move the
    /// pointer).
    async fn click_middle(&mut self, node: &NodeId, read: &Snapshot) -> AxResult<Option<bool>> {
        if !read.states.contains(State::Visible) || !read.states.contains(State::Showing) {
            return Ok(None);
        }
        // A session in which Auri may not move the pointer (Wayland): no
        // click, and what it is inside of is asked to act instead.
        if !self.cfg.pointer {
            return Ok(None);
        }
        let place = match self.provider.location(node).await {
            Ok(Some(place)) => place,
            Ok(None) => return Ok(None),
            Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            Err(_) => return Ok(None),
        };
        let (x, y) = middle(&place);
        tracing::debug!(?node, "nothing to press: clicked at its middle");
        match self.point(node, x, y, PointerAction::LeftClick).await {
            Ok(done) => Ok(Some(done)),
            Err(AxError::Unresponsive) => Err(AxError::Unresponsive),
            Err(_) => Ok(Some(false)),
        }
    }
}

/// The middle of a place, rounded as NVDA rounds the centre of a location
/// (`int(round(left + width / 2.0))`: half to even).
fn middle(place: &Rect) -> (i32, i32) {
    let at = |from: i32, size: i32| (f64::from(from) + f64::from(size) / 2.0).round_ties_even() as i32;
    (at(place.x, place.width), at(place.y, place.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_of_a_place_is_rounded() {
        assert_eq!(middle(&Rect::new(10, 20, 30, 40)), (25, 40));
        assert_eq!(middle(&Rect::new(0, 0, 5, 3)), (2, 2));
        assert_eq!(middle(&Rect::new(10, 1, 5, 3)), (12, 2));
    }
}
