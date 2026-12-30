//! Copying what the Auri Cursor is on, and adding it to the clipboard:
//! Orca's flat review copies what it presented last, a line, a word or a
//! character. Here also the object that object navigation or the Touch
//! Cursor came to, by its name and value, as NVDA copies the navigator
//! object.
//!
//! Orca's flat review is left when the focus moves; the Auri Cursor goes
//! along with it. What was read before that is not what it is on: then, and
//! before anything was read, the line it is on is copied, and said, since
//! the user has not heard it. What was read before other keys were pressed
//! (a command typed in a terminal) is still what is copied, as Orca's; it
//! is said again, for the user to know which text that was.

use super::*;

/// Characters that are copied, at most.
pub(super) const MAX_CLIPBOARD: usize = 100_000;

/// What was read.
pub(in crate::core) enum Contents {
    Text(String),
    /// An object: its name and value, asked for when they are copied.
    Object(NodeId),
}

/// What was read last, and where the user was then.
pub(super) struct LastRead {
    contents: Contents,
    focus: Option<NodeId>,
    /// Where the reading of browse mode was.
    reading: Option<(NodeId, usize)>,
    /// A key that is not one of the Auri Cursor's was pressed since.
    pub(super) other_key: bool,
}

impl<P: Provider> Core<P> {
    /// The Auri Cursor (or the Touch Cursor) reads `contents`: the copy commands copy it.
    pub(in crate::core) fn review_reads(&mut self, contents: Contents) {
        self.review.last_read = Some(LastRead { contents, focus: self.tracker.focus.clone(), reading: self.reading_key(), other_key: false });
    }

    /// What was read last, unless the Auri Cursor followed the focus or the
    /// reading of browse mode somewhere else since.
    fn read_last(&self) -> Option<&LastRead> {
        let last = self.review.last_read.as_ref()?;
        let focus_moved = self.cfg.review_follow_focus && last.focus != self.tracker.focus;
        let reading_moved = self.cfg.review_follow_caret && last.reading != self.reading_key();
        (!focus_moved && !reading_moved).then_some(last)
    }

    /// Copy what was read last to the clipboard, or add it to what is
    /// there, on a line of its own.
    pub(super) async fn review_copy(&mut self, append: bool, at: Instant) {
        let last = self.read_last();
        let other_key = last.is_some_and(|last| last.other_key);
        let read = match last.map(|last| &last.contents) {
            Some(Contents::Text(text)) => Some(text.clone()),
            Some(Contents::Object(node)) => {
                let node = node.clone();
                let text = match self.object_words(&node).await {
                    Ok(text) => text,
                    Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
                    Err(_) => return self.unread(Some(node)),
                };
                // An object with neither: the line of its text, where the Auri Cursor reads it.
                match text.is_empty() {
                    true if self.review.on_object && self.review.object.as_ref() == Some(&node) => None,
                    true => return self.say_result(&self.msg(Message::NoTextToCopy), Some(at)),
                    false => Some(text),
                }
            }
            None => None,
        };
        let (text, told) = match read {
            Some(text) => (text, other_key),
            None => match self.review_line_here(at).await {
                Some(line) => (line, true),
                None => return,
            },
        };
        let text: String = text.trim_end_matches(['\n', '\r']).chars().take(MAX_CLIPBOARD).collect();
        if text.is_empty() && !append {
            return self.say_result(&self.msg(Message::NoTextToCopy), Some(at));
        }
        let before = match self.host.clone().filter(|_| append) {
            Some(host) => match host.clipboard_text().await {
                Ok(before) => before.filter(|before| !before.is_empty()),
                // Added to what is not known, it would take its place.
                Err(ClipboardUnread) => return self.say_result(&self.msg(Message::ClipboardUnavailable), Some(at)),
            },
            None => None,
        };
        let whole = match before {
            Some(before) => format!("{before}\n{text}"),
            None => text.clone(),
        };
        let done = match (self.clipboard.as_ref().is_some_and(|set| set(&whole)), append) {
            (false, _) => return self.say_result(&self.msg(Message::ClipboardUnavailable), Some(at)),
            (true, true) => self.msg(Message::ReviewAppended),
            (true, false) => self.msg(Message::ReviewCopied),
        };
        let said = match text.trim() {
            line if told && !line.is_empty() => format!("{done} {line}"),
            _ => done,
        };
        self.say_result(&said, Some(at));
    }

    /// The line the Auri Cursor is on now. `None` when there is nothing to
    /// review: that was said.
    async fn review_line_here(&mut self, at: Instant) -> Option<String> {
        let document = self.browse.document.clone();
        if let (Mode::Document, Some(document)) = (self.settle_review_mode(), document) {
            return match self.document_review_place(&document).await {
                Ok(place) => {
                    let line = place.piece.text(place.piece.lines[auri_text::layout::line_of(&place.piece.lines, place.offset)]);
                    self.review.document.at = Some((document, place));
                    Some(line)
                }
                Err(e) => {
                    self.say_document_error(e, at);
                    None
                }
            };
        }
        if !self.review_ready(at).await {
            return None;
        }
        self.reviewing().map(|(model, place)| model.line_text(place))
    }

    /// The name and the value of an object, as NVDA spells and copies the
    /// navigator object; empty when it has neither.
    pub(super) async fn object_words(&self, node: &NodeId) -> auri_ax::AxResult<String> {
        let outline = self.provider.outline(node).await?;
        let value = outline.value.and_then(|v| v.text);
        let words: Vec<String> = [Some(outline.name), value].into_iter().flatten().filter(|t| !t.trim().is_empty()).collect();
        Ok(words.join(" ").trim().to_string())
    }
}
