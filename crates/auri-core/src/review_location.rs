//! NVDA's reports of locations: where the text at the caret is
//! (NVDA+Numpad Delete) and where the text at the review cursor is
//! (NVDA+Shift+Numpad Delete); pressed twice, where the object that has
//! the focus is, or the navigator object. A place in a text is said as NVDA
//! says one of an offsets text: how far into the text it is, and the top
//! left corner of its character on the screen when the application says
//! where that is; an object by its edges, in percent of the screen. In
//! browse mode, where the object that is being read is.

use super::*;
use auri_ax::Rect;
use model::Kind;

/// A share as NVDA writes the edges of an object: in percent, one decimal.
fn percent(part: i32, whole: i32) -> String {
    format!("{:.1}", f64::from(part) / f64::from(whole.max(1)) * 100.0)
}

impl<P: Provider> Core<P> {
    /// Where `rect`, a rectangle in the window of `node`, is on the screen;
    /// `None` where nobody tells the place of the window.
    async fn on_screen(&self, node: &NodeId, rect: Rect) -> Option<Rect> {
        let (dx, dy) = self.provider.screen_offset(node).await.ok().flatten()?;
        Some(Rect { x: rect.x + dx, y: rect.y + dy, ..rect })
    }

    /// NVDA's location of an object: its edges in percent of the screen.
    async fn object_location(&self, node: &NodeId) -> Option<String> {
        let rect = self.provider.location(node).await.ok().flatten()?;
        let (width, height) = match self.screen_size.as_ref().and_then(|size| size()) {
            Some(size) => size,
            None => self.provider.desktop_size().await?,
        };
        let r = self.on_screen(node, rect).await?;
        let (left, top, w, h) = (percent(r.x, width), percent(r.y, height), percent(r.width, width), percent(r.height, height));
        Some(self.msg(Message::ObjectEdges { left: &left, top: &top, width: &w, height: &h }))
    }

    /// NVDA's location of a place in a text: how far into the text, and the
    /// top left corner of its character on the screen (NVDA's `pointAtStart`).
    async fn text_location(&self, node: &NodeId, offset: i32, length: i32) -> String {
        let share = format!("{:.0}", f64::from(offset) / f64::from(length.max(1)) * 100.0);
        let rect = self.provider.character_extents(node, offset).await.ok().filter(|r| r.width > 0 || r.height > 0);
        let place = match rect {
            Some(rect) => self.on_screen(node, rect).await,
            None => None,
        };
        match place {
            Some(r) => {
                let (x, y) = (r.x.to_string(), r.y.to_string());
                self.msg(Message::TextLocation { percent: &share, x: &x, y: &y })
            }
            // Where its character is cannot be had (an empty field, the end of the text, a window of
            // which nobody tells the place): how far in alone.
            None => self.msg(Message::TextPercent { percent: &share }),
        }
    }

    /// Say a location, or that there is none (NVDA's `_reportLocationText`).
    fn say_location(&mut self, said: Option<String>, at: Instant) {
        let said = said.unwrap_or_else(|| self.msg(Message::NoLocation));
        self.say_result(&said, Some(at));
    }

    /// NVDA+Numpad Delete: where the text at the caret is, else the object
    /// that has the focus; twice, where that object is.
    pub(in crate::core) async fn report_caret_location(&mut self, repeat: u8, at: Instant) {
        // In browse mode the caret is the place the reading is at, not the one of
        // the page: how long the text of a page is is not known, but where the
        // object is that is read there.
        if repeat == 1 && self.in_browse_mode() {
            let read = self.browse.at.as_ref().map(|at| at.piece.object_at(at.offset)).or_else(|| self.browse.cursor.clone());
            if let Some(read) = read {
                let said = self.object_location(&read).await;
                return self.say_location(said, at);
            }
        }
        let Some(focus) = self.tracker.focus.clone() else { return self.say_location(None, at) };
        let text = match (repeat, self.provider.text_state(&focus).await) {
            // A text without a caret in it says -1.
            (1, Ok(state)) if state.caret >= 0 => Some(self.text_location(&focus, state.caret, state.length).await),
            _ => None,
        };
        let said = match text {
            Some(text) => Some(text),
            None => self.object_location(&focus).await,
        };
        self.say_location(said, at);
    }

    /// NVDA+Shift+Numpad Delete: where the text at the Auri Cursor is, else
    /// the navigator object; twice, where the navigator object is.
    pub(in crate::core) async fn report_review_location(&mut self, repeat: u8, at: Instant) {
        if repeat == 1 && self.settle_review_mode() != Mode::Document {
            // What could not be looked at is said so already.
            if !self.review_ready(at).await {
                return;
            }
            let place = self.reviewing().and_then(|(model, place)| {
                let piece = model.piece(place)?;
                Some((piece.node.clone(), matches!(piece.kind, Kind::Text { .. }).then(|| model.text_offset(place)).flatten()))
            });
            if let Some((node, Some(offset))) = place {
                let length = self.provider.text_state(&node).await.map_or(offset + 1, |s| s.length);
                let said = self.text_location(&node, offset, length).await;
                return self.say_location(Some(said), at);
            }
        }
        let said = match self.navigator().await {
            Some(node) => self.object_location(&node).await,
            None => None,
        };
        self.say_location(said, at);
    }
}

impl<P: Provider> Core<P> {
    /// NVDA's toggle of simple review mode: said, and kept in the configuration.
    pub(in crate::core) fn toggle_simple_review(&mut self, at: Instant) {
        self.cfg.review_simple = !self.cfg.review_simple;
        let on = self.cfg.review_simple;
        self.keep_setting("review.simple_review_mode", auri_control::SettingValue::Bool(on));
        self.say_result(&self.msg(Message::SimpleReviewMode { on }), Some(at));
    }
}
