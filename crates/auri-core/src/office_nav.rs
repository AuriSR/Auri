//! Moving through a text document of LibreOffice by what it holds, in the
//! words and with the keys of browse mode: the next heading, link, table,
//! list, picture, comment or tracked change, misspelled word. The caret goes
//! there, and what it came to is said when LibreOffice says that the focus
//! followed (`present_hop`), its text first and then what it is, after the
//! table that was entered or left on the way.

use super::*;
use auri_ax::{AxResult, MarkKind, Target, TextMark};
use auri_rules::Fragment;
use futures_util::future::join_all;

/// Paragraphs walked at a time, and asked at once for what is in them.
const WALKED_AT_ONCE: usize = 32;
const ASKED_AT_ONCE: usize = 16;
/// How long looking for something may take.
pub(super) const SEARCH_BUDGET: Duration = Duration::from_secs(2);
/// Characters of a paragraph, or of a stretch of one, that are said.
const MAX_SAID: i32 = 5000;
/// How long the focus may take to follow the caret Auri put somewhere.
const FOLLOWED_WITHIN: Duration = Duration::from_secs(2);

/// What the caret is sent to.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum What {
    Mark(MarkKind),
    /// The first item of a list, and how many there are.
    List(usize),
    /// A picture beside the text, by which one of its paragraph it is.
    Picture(usize),
    /// A paragraph of text, said whole.
    Paragraph,
    /// The line there is read, as after any move.
    Line,
    /// The search went no further than here.
    Stopped,
    /// Where the caret was all along: nothing is said.
    Unmoved,
}

/// A place in the document the caret is sent to.
#[derive(Clone, Debug)]
pub(super) struct Found {
    pub(super) node: NodeId,
    pub(super) start: i32,
    pub(super) end: i32,
    /// What is said of it: its text, a comment's words, a picture's name.
    pub(super) text: String,
    pub(super) what: What,
}

/// What came of looking for something.
pub(super) enum Search {
    Found(Found),
    Nothing,
    /// The time was up when the search had come to this paragraph.
    Stopped(NodeId),
}

#[derive(Default)]
pub(in crate::core) struct NavState {
    /// Where the caret was sent, until the focus is there.
    arriving: Option<(Found, Tick)>,
    /// The picture beside the text come to last: its paragraph, and which
    /// of its pictures. It holds while the caret is where it was put for it.
    picture: Option<(NodeId, usize)>,
}

impl NavState {
    /// Which of the pictures of `paragraph` the caret was sent to last.
    pub(super) fn picture_at(&self, paragraph: &NodeId) -> Option<usize> {
        self.picture.as_ref().filter(|(node, _)| node == paragraph).map(|(_, which)| *which)
    }
}

/// The kinds that are paragraphs one after the other: the key goes to the first of them.
fn is_group(target: Target) -> bool {
    matches!(target, Target::Table | Target::AnyTable | Target::List | Target::BlockQuote)
}

/// The kinds that are a whole paragraph: the one the caret is in is not looked for in it.
fn is_whole(target: Target) -> bool {
    matches!(target, Target::Heading(_) | Target::ListItem)
}

impl<P: Provider> Core<P> {
    /// Where the caret is.
    pub(in crate::core) fn office_caret(&self) -> Option<(NodeId, i32)> {
        self.text.as_ref().map(|t| (t.node.clone(), t.caret.max(0)))
    }

    /// The paragraphs after `from` (before it, nearest first), a few, with
    /// what `target` finds in each.
    pub(super) async fn marked_from(&self, from: &NodeId, forward: bool, target: Target) -> AxResult<Vec<(NodeId, Vec<TextMark>)>> {
        let paragraphs = self.provider.paragraphs_from(from, forward, WALKED_AT_ONCE).await?;
        let mut out = Vec::with_capacity(paragraphs.len());
        for some in paragraphs.chunks(ASKED_AT_ONCE) {
            let marks = join_all(some.iter().map(|p| self.provider.text_marks(p, target))).await;
            for (paragraph, marks) in some.iter().zip(marks) {
                match marks {
                    Ok(marks) => out.push((paragraph.clone(), marks)),
                    Err(e @ (AxError::NotSupported | AxError::Unresponsive)) => return Err(e),
                    // One that went away while it was looked at holds nothing.
                    Err(_) => out.push((paragraph.clone(), Vec::new())),
                }
            }
        }
        Ok(out)
    }

    /// The next (or previous) `target` from the caret on.
    async fn next_in_office(&self, from: &(NodeId, i32), target: Target, forward: bool) -> AxResult<Search> {
        let (paragraph, caret) = from;
        let own = self.provider.text_marks(paragraph, target).await?;
        if is_group(target) {
            return self.next_group(paragraph, own.into_iter().next().map(|m| m.kind), target, forward).await;
        }
        let at = |node: &NodeId, mark: TextMark| {
            Search::Found(Found { node: node.clone(), start: mark.start, end: mark.end, text: String::new(), what: What::Mark(mark.kind) })
        };
        if !is_whole(target) {
            let near = match forward {
                true => own.into_iter().find(|m| m.start > *caret),
                false => own.into_iter().rfind(|m| m.end <= *caret),
            };
            if let Some(mark) = near {
                return Ok(at(paragraph, mark));
            }
        }
        let deadline = Tick::now() + SEARCH_BUDGET;
        let mut last = paragraph.clone();
        loop {
            let some = self.marked_from(&last, forward, target).await?;
            let Some((reached, _)) = some.last() else { return Ok(Search::Nothing) };
            last = reached.clone();
            for (node, mut marks) in some {
                let mark = if forward { (!marks.is_empty()).then(|| marks.remove(0)) } else { marks.pop() };
                if let Some(mark) = mark {
                    return Ok(at(&node, mark));
                }
            }
            if Tick::now() >= deadline {
                return Ok(Search::Stopped(last));
            }
        }
    }

    /// The next (or previous) paragraph with a sentence in it, by NVDA's rule.
    async fn next_text_paragraph(&self, from: &NodeId, forward: bool) -> AxResult<Search> {
        let deadline = Tick::now() + SEARCH_BUDGET;
        let mut last = from.clone();
        loop {
            let paragraphs = self.provider.paragraphs_from(&last, forward, WALKED_AT_ONCE).await?;
            let Some(reached) = paragraphs.last() else { return Ok(Search::Nothing) };
            last = reached.clone();
            for some in paragraphs.chunks(ASKED_AT_ONCE) {
                let texts = join_all(some.iter().map(|p| self.paragraph_text(p, MAX_SAID))).await;
                for (node, text) in some.iter().zip(texts) {
                    let text = text.unwrap_or_default();
                    if auri_text::is_text_paragraph(&text.chars().collect::<Vec<_>>()) {
                        let node = node.clone();
                        return Ok(Search::Found(Found { node, start: 0, end: MAX_SAID, text, what: What::Paragraph }));
                    }
                }
            }
            if Tick::now() >= deadline {
                return Ok(Search::Stopped(last));
            }
        }
    }

    /// The commands that move by what the document holds, its list of
    /// elements and looking for text in it. False for any other.
    pub(super) async fn office_nav_command(&mut self, id: &str, at: Instant) -> bool {
        let Some((kind, forward)) = id.strip_prefix("nav.").and_then(|rest| match rest.rsplit_once('.') {
            Some((kind, "next")) => Some((kind, true)),
            Some((kind, "previous")) => Some((kind, false)),
            _ => None,
        }) else {
            return false;
        };
        if kind == "text-paragraph" {
            let Some((from, _)) = self.office_caret() else { return false };
            let found = self.next_text_paragraph(&from, forward).await;
            self.office_searched(found, "text-paragraph", forward, at).await;
            return true;
        }
        match Target::from_id(kind).filter(|t| t.has_commands()) {
            Some(target) => self.office_quick_nav(target, forward, at).await,
            // Same style, a vertical paragraph: a page's, as in NVDA's Word.
            None => self.say_result(&self.msg(Message::NotSupportedInDocument), Some(at)),
        }
        true
    }

    /// Move to the next (or previous) `target` and say it.
    pub(super) async fn office_quick_nav(&mut self, target: Target, forward: bool, at: Instant) {
        let Some(from) = self.office_caret() else { return };
        let found = match target {
            Target::Graphic => {
                let (found, scrolled) = self.next_picture(&from, forward).await;
                if scrolled && !matches!(found, Ok(Search::Found(_) | Search::Stopped(_))) {
                    self.back_to_office_caret(Some(from.1)).await;
                }
                found
            }
            _ => self.next_in_office(&from, target, forward).await,
        };
        self.office_searched(found, target.id(), forward, at).await;
    }

    /// Go to what a search found, or say why there is nothing.
    pub(super) async fn office_searched(&mut self, found: AxResult<Search>, element: &'static str, forward: bool, at: Instant) {
        match found {
            Ok(Search::Found(found)) => self.land_in_office(found, at).await,
            Ok(Search::Nothing) if forward => self.say_result(&self.msg(Message::NoNext { element }), Some(at)),
            Ok(Search::Nothing) => self.say_result(&self.msg(Message::NoPrevious { element }), Some(at)),
            // Asked again, it goes on from where it came to.
            Ok(Search::Stopped(node)) => self.land_in_office(Found { node, start: 0, end: 0, text: String::new(), what: What::Stopped }, at).await,
            Err(AxError::NotSupported) => self.say_result(&self.msg(Message::NotSupportedInDocument), Some(at)),
            Err(e) => self.say_document_error(e, at),
        }
    }

    /// What is said of what was found, read before the caret goes there.
    async fn read_found(&self, found: &mut Found) {
        let node = found.node.clone();
        let (start, end) = match &found.what {
            What::Mark(MarkKind::Comment) => {
                let comment = self.provider.comment_at(&node, found.start).await.ok().flatten();
                found.text = comment
                    .map_or_else(String::new, |c| self.office_msg(OfficeMessage::CommentText { text: c.text, author: c.author, date: c.date }));
                return;
            }
            What::List(_) => {
                found.what = What::List(self.items_from(&node).await);
                return found.text = self.office_paragraph(&node).await;
            }
            // Said whole, whatever of it was looked for.
            What::Mark(MarkKind::Heading(_) | MarkKind::Quote | MarkKind::Item(_)) => return found.text = self.office_paragraph(&node).await,
            What::Mark(MarkKind::Table(_) | MarkKind::Object) | What::Picture(_) | What::Paragraph | What::Line | What::Stopped | What::Unmoved => {
                return
            }
            What::Mark(_) => (found.start, found.end.min(found.start + MAX_SAID)),
        };
        let text = self.provider.text_range(&node, start, end).await.unwrap_or_default();
        found.text = self.office_line(&node, start, &text).await.trim().to_string();
    }

    /// All of the paragraph `node`, as it is said.
    async fn office_paragraph(&self, node: &NodeId) -> String {
        let text = self.paragraph_text(node, MAX_SAID).await.unwrap_or_default();
        self.office_line(node, 0, &text).await.trim().to_string()
    }

    /// The text of a paragraph, its first `most` characters. LibreOffice
    /// gives none at all where more is asked for than there is.
    pub(super) async fn paragraph_text(&self, node: &NodeId, most: i32) -> AxResult<String> {
        let length = self.provider.text_state(node).await?.length;
        self.provider.text_range(node, 0, length.min(most)).await
    }

    /// Put the caret where something was found. In another paragraph, what
    /// is there is said when the focus is; in this one, at once.
    pub(super) async fn land_in_office(&mut self, mut found: Found, at: Instant) {
        self.read_found(&mut found).await;
        self.office.nav.picture = match found.what {
            What::Picture(which) => Some((found.node.clone(), which)),
            _ => None,
        };
        let here = self.text.as_ref().is_some_and(|t| t.node == found.node);
        if !here {
            self.caret_moved_by_auri(&found.node);
            // A table come to says all of its first cell, as its own keys do.
            self.office.text.said_by_cell(matches!(found.what, What::Mark(MarkKind::Table(_))));
            self.office.nav.arriving = Some((found.clone(), Tick::now() + FOLLOWED_WITHIN));
        }
        if let Err(e) = self.provider.set_caret(&found.node, found.start).await {
            self.office.nav.arriving = None;
            return self.say_document_error(e, at);
        }
        if !here {
            return;
        }
        if let Some(t) = self.text.as_mut() {
            t.caret = found.start;
        }
        let mut said = Vec::new();
        if let (Some(document), Ok(format)) = (self.office_text_here().cloned(), self.provider.text_format(&found.node, found.start).await) {
            said.extend(self.formatting_of_found(&document, format).into_iter().map(Fragment::Message));
        }
        said.extend(self.found_words(&found));
        if found.what == What::Line {
            let line = self.line_at(found.start).await.unwrap_or_default();
            said.push(Fragment::Name(self.office_line(&found.node, line.start, line.text.trim_end_matches(['\n', '\r'])).await));
        }
        self.say(Presentation { fragments: said }, Some(found.node), Some(at), Some(COMMAND_GROUP), Priority::Interrupt, false);
    }

    /// The document was scrolled away from the caret, and LibreOffice did
    /// away with the object of its paragraph: the caret is looked for again,
    /// and brought back on the screen when it was at `caret` before Auri
    /// scrolled. Nothing is said. False when it is not found.
    pub(super) async fn back_to_office_caret(&mut self, caret: Option<i32>) -> bool {
        let Some(document) = self.office.browsing.document().cloned() else { return false };
        let node = match self.provider.caret_holder(&document).await {
            Ok(Some(node)) => node,
            // The document was closed: its keys are nobody's.
            Err(AxError::Gone) => {
                self.office.browsing.left();
                self.apply_layers();
                return false;
            }
            _ => return false,
        };
        let found = Found { node: node.clone(), start: 0, end: 0, text: String::new(), what: What::Unmoved };
        self.office.nav.arriving = Some((found, Tick::now() + FOLLOWED_WITHIN));
        if let Some(caret) = caret {
            let _ = self.provider.show_paragraph(&node).await;
            let _ = self.provider.set_caret(&node, caret).await;
        }
        Box::pin(self.on_focus(node, Instant::now(), false)).await;
        self.office_text_here().is_some()
    }

    /// The focus came to `node`: what was found there, when it is where the
    /// caret was sent.
    pub(super) fn arrived_in_office(&mut self, node: &NodeId) -> Option<Found> {
        self.office.nav.arriving.take().filter(|(found, until)| found.node == *node && Tick::now() <= *until).map(|(found, _)| found)
    }

    /// What is said of what was found, unless it is its line, or the first
    /// cell of a table: those are said as after any move.
    pub(super) fn said_as_found(found: &Found) -> bool {
        !matches!(found.what, What::Line | What::Mark(MarkKind::Table(_)))
    }

    /// What is said of what was found: its text, and then what it is.
    pub(super) fn found_words(&self, found: &Found) -> Vec<Fragment> {
        let text = || Fragment::Name(if found.text.trim().is_empty() { self.msg(Message::Blank) } else { found.text.clone() });
        let word = |message: OfficeMessage| Fragment::Message(self.office_msg(message));
        match &found.what {
            What::Mark(MarkKind::Heading(level)) => {
                let mut said = vec![text(), Fragment::Role(Role::Heading)];
                said.extend((*level > 0).then_some(Fragment::Level(*level)));
                said
            }
            What::Mark(MarkKind::Link(_)) => vec![text(), Fragment::Role(Role::Link)],
            What::Mark(MarkKind::Quote) => vec![Fragment::Message(self.office_msg(OfficeMessage::Quotation)), text()],
            What::Mark(MarkKind::Object) => vec![word(OfficeMessage::EmbeddedObject)],
            What::Mark(MarkKind::Comment) if found.text.is_empty() => vec![word(OfficeMessage::Comment)],
            What::Mark(MarkKind::Inserted) => vec![text(), word(OfficeMessage::Inserted)],
            What::Mark(MarkKind::Deleted) => vec![text(), word(OfficeMessage::Deleted)],
            What::Mark(MarkKind::Reformatted) => vec![text(), word(OfficeMessage::Reformatted)],
            What::Mark(MarkKind::Misspelled) => vec![text(), word(OfficeMessage::SpellingError)],
            What::Mark(MarkKind::Comment | MarkKind::Item(_)) | What::Paragraph => vec![text()],
            What::List(items) => {
                let count = i32::try_from(*items).unwrap_or(i32::MAX);
                vec![Fragment::Role(Role::List), Fragment::Message(self.msg(Message::WithItems { count })), text()]
            }
            What::Picture(_) if found.text.is_empty() => vec![Fragment::Role(Role::Image)],
            What::Picture(_) => vec![Fragment::Name(found.text.clone()), Fragment::Role(Role::Image)],
            What::Stopped => vec![Fragment::Message(self.msg(Message::SearchStopped))],
            What::Mark(MarkKind::Table(_)) | What::Line | What::Unmoved => Vec::new(),
        }
    }
}
