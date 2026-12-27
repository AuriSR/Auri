//! Moving through a document by what it holds: the single keys of browse
//! mode, Tab from where the reading is, the start and the end of a list or
//! a table, text past a block of links, paragraphs of text, and the long
//! description of what the reading is on.

use super::*;
use auri_ax::Target;
use auri_rules::Fragment;
use auri_text::layout::line_of;
use auri_text::Range;
use doc::{At, Came, Unit};
use std::collections::HashSet;

#[path = "nav_arrive.rs"]
mod arrive;
#[path = "nav_found.rs"]
mod found;
pub(super) use found::FoundBefore;
#[path = "nav_places.rs"]
mod places;
use places::Places;
#[path = "nav_similar.rs"]
mod similar;

/// The kinds NVDA reports by their first line when its single key comes to
/// one (`readUnit=textInfos.UNIT_LINE` in `browseMode.py`): tables, lists,
/// landmarks, frames and clickable elements. Its edit fields too, which are
/// said here by their name, role and value, as a control is.
fn reads_first_line(target: Target) -> bool {
    matches!(target, Target::Table | Target::AnyTable | Target::List | Target::Landmark | Target::Frame | Target::Clickable)
}

/// Text between two links that is long enough to be what the page is about, in characters.
const TEXT_AFTER_LINKS: usize = 30;
/// Pieces looked at when searching the document piece by piece.
const MAX_PIECES_SEARCHED: usize = 400;

impl<P: Provider> Core<P> {
    /// A command that moves to the next or previous element of a kind,
    /// `nav.<kind>.next` and `nav.<kind>.previous`. False when `id` is none.
    pub(super) async fn nav_command(&mut self, id: &str, at: Instant) -> bool {
        let Some(rest) = id.strip_prefix("nav.") else { return false };
        let (kind, forward) = match rest.rsplit_once('.') {
            Some((kind, "next")) => (kind, true),
            Some((kind, "previous")) => (kind, false),
            _ => return false,
        };
        match kind {
            "text-after-links" => self.past_links(forward, at).await,
            "text-paragraph" => self.text_paragraph(forward, at).await,
            "vertical-paragraph" => self.vertical_paragraph(forward, at).await,
            "same-style" => self.style_nav(true, forward, at).await,
            "different-style" => self.style_nav(false, forward, at).await,
            _ => match Target::from_id(kind).filter(|t| t.has_commands()) {
                Some(target) => self.quick_nav(target, forward, at).await,
                None => return false,
            },
        }
        true
    }

    /// A single key of browse mode: move to the next or previous element of a kind.
    pub(super) async fn quick_nav(&mut self, target: Target, forward: bool, at: Instant) {
        let Some(document) = self.browse.document.clone() else { return self.say_result(&self.msg(Message::NotInDocument), Some(at)) };
        // Tables that only lay the page out are tables too while they are included.
        let asked = if target == Target::Table && self.cfg.browse.layout_tables { Target::AnyTable } else { target };
        let picked = match self.next_of_kind(&document, asked, forward).await {
            Ok(picked) => picked,
            // A kind the document cannot be asked for, as NVDA says of it.
            Err(AxError::NotSupported) => return self.say_result(&self.msg(Message::NotSupportedInDocument), Some(at)),
            // A document that cannot be searched says so: "none" would be a lie.
            Err(e) => return self.say_document_error(e, at),
        };
        match picked {
            Ok(Some(node)) if reads_first_line(target) => self.arrive_by_line(&document, node, at).await,
            Ok(Some(node)) => self.arrive(node, at).await,
            Ok(None) => {
                let element = target.id();
                // Nothing yet, while the page is still loading.
                let message = match forward {
                    _ if self.still_loading(&document).await => Message::StillLoading,
                    true => Message::NoNext { element },
                    false => Message::NoPrevious { element },
                };
                self.say_result(&self.msg(message), Some(at))
            }
            Err(e) => self.say_document_error(e, at),
        }
    }

    /// Sent to `node` by a kind NVDA reports by its first line (its
    /// `readUnit` of a line): what holds pieces is said with its first
    /// line, the containers entered on the way, itself among them, before
    /// it: "list with 3 items, one", and the reading is at the start of
    /// that line, as NVDA's caret is. Anything else is said whole.
    async fn arrive_by_line(&mut self, document: &NodeId, node: NodeId, at: Instant) {
        let (first, itself) = match self.provider.piece_of(document, &node).await {
            // Not inside a piece: it holds them, and this is its first.
            Ok((first, false)) => (first, false),
            // A piece itself: what holds pieces and has words of its own (a
            // landmark) by its first line too; anything else whole.
            Ok((piece, true)) if piece == node => (piece, true),
            _ => return self.arrive(node, at).await,
        };
        match self.load(&first).await {
            Ok(piece) if itself && !doc::holds_pieces(piece.subject.role()) => self.arrive(node, at).await,
            Ok(piece) => {
                let from = self.place_of_reading();
                self.read_line_at(from.as_ref(), At { piece, offset: 0 }, Came::Found, at).await
            }
            Err(_) => self.arrive(node, at).await,
        }
    }

    /// The element of `found` (in document order) after or before the reading position.
    ///
    /// An error only when the application does not answer. What the reading
    /// was on having gone away is no error: the search is from the top then.
    pub(super) async fn pick(&self, document: &NodeId, found: &[NodeId], forward: bool) -> Result<Option<NodeId>, AxError> {
        let from_top = || if forward { found.first().cloned() } else { None };
        let Some(cursor) = self.browse.cursor.as_ref() else { return Ok(from_top()) };
        if let Some(i) = found.iter().position(|n| n == cursor) {
            return Ok(if forward { found.get(i + 1).cloned() } else { i.checked_sub(1).and_then(|i| found.get(i).cloned()) });
        }
        // In the text of a piece, what lies in that piece is placed by where
        // it starts in the text; everything else by where the piece is. What
        // lies in it and was not found that way is behind or before the
        // reading: it is not looked at again (the text of a block between
        // the blocks inside it holds links that are not inside it by place).
        let mut anchor = cursor.clone();
        let outside: Vec<NodeId>;
        let mut found = found;
        if let Some(place) = &self.browse.at {
            let wanted: HashSet<&NodeId> = found.iter().collect();
            let mut inside = place.piece.inline.iter().filter(|i| wanted.contains(&i.node));
            let near = if forward { inside.find(|i| i.start > place.offset) } else { inside.rfind(|i| i.end <= place.offset) };
            if let Some(near) = near {
                return Ok(Some(near.node.clone()));
            }
            anchor = place.piece.node.clone();
            let inline: HashSet<&NodeId> = place.piece.inline.iter().map(|i| &i.node).collect();
            outside = found.iter().filter(|n| !inline.contains(n)).cloned().collect();
            found = &outside;
            if found.is_empty() {
                return Ok(None);
            }
        }
        // Where the reading is among them is found by halving: each look asks
        // where one element is in the document. Where the reading is and the
        // first look are asked together.
        let mut places = Places::new(&*self.provider, document, found);
        let (low, high) = (0usize, found.len());
        let here = {
            let here = self.provider.position(&anchor, document);
            let look = places.first_look(low, high);
            tokio::pin!(here, look);
            // Where the reading is decides first: when it is gone, the
            // search is from the top at once, and the look is not waited for.
            tokio::select! {
                biased;
                here = &mut here => here,
                () = &mut look => here.await,
            }
        };
        let here = match here {
            Ok(here) => here,
            Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            Err(_) => return Ok(from_top()),
        };
        let (mut low, mut high) = (low, high);
        while low < high {
            let middle = (low + high) / 2;
            match places.at(middle, low, high).await {
                Ok(there) if *there > here => high = middle,
                Ok(_) => low = middle + 1,
                Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                // An element that went away while it was looked at: step past it.
                Err(_) => low = middle + 1,
            }
        }
        if forward {
            // What lies inside the piece the reading is in was placed above.
            let mut index = low;
            if self.browse.at.is_some() {
                while index < found.len() {
                    match places.at(index, index, index + 1).await {
                        Ok(there) if there.starts_with(&here) => index += 1,
                        _ => break,
                    }
                }
            }
            return Ok(found.get(index).cloned());
        }
        // Backwards, the innermost element of the kind the reading is inside
        // of does not count: the heading the position is in is not "the
        // previous heading". One around that one does, as NVDA's buffer
        // skips only the first containing match going back
        // (`VBufStorage_findDirection_back`): from inside a table inside a
        // table, the previous table is the one around it.
        let mut index = low;
        let mut passed_inner = false;
        while index > 0 {
            index -= 1;
            match places.at(index, index, index + 1).await {
                Ok(there) if !passed_inner && here.starts_with(there) => passed_inner = true,
                Ok(_) => return Ok(Some(found[index].clone())),
                Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                Err(_) => continue,
            }
        }
        Ok(None)
    }

    /// Tab while the reading is somewhere else than the focus: focus goes to
    /// the next thing that takes it after the reading (before it, with
    /// Shift). When there is none, the key is the browser's, which takes
    /// focus to its own controls (NVDA's `_tabOverride`).
    pub(super) async fn tab_from_reading(&mut self, forward: bool, at: Instant) {
        let Some(document) = self.browse.document.clone() else { return self.say_result(&self.msg(Message::NotInDocument), Some(at)) };
        let found = match self.provider.find_all(&document, Target::Focusable).await {
            Ok(found) => found,
            Err(e) => return self.say_document_error(e, at),
        };
        let picked = match self.pick(&document, &found, forward).await {
            Ok(picked) => picked,
            Err(e) => return self.say_document_error(e, at),
        };
        let Some(target) = picked else { return self.pass_key(at) };
        // It has the focus already, or does not take it after all: no report
        // will come, and the reading goes there by itself.
        if self.tracker.focus.as_ref() == Some(&target) || !self.provider.grab_focus(&target).await.unwrap_or(false) {
            self.arrive(target, at).await;
        }
    }

    /// Comma and Shift+comma: past the end, or to the start, of the list or
    /// table the reading is in (of the landmark, when it is in neither).
    pub(super) async fn leave_container(&mut self, past_end: bool, at: Instant) {
        let (Some(document), Some(cursor)) = (self.browse.document.clone(), self.browse.cursor.clone()) else {
            return self.say_result(&self.msg(Message::NotInDocument), Some(at));
        };
        let ancestors = match self.provider.ancestors(&cursor).await {
            Ok(a) => a,
            Err(e) => return self.say_document_error(e, at),
        };
        // Up to the document: a page, or a dialog read as a document of its own.
        let within: Vec<&Snapshot> = ancestors.iter().take_while(|a| a.role() != Role::Document && a.node.as_ref() != Some(&document)).collect();
        let container = within
            .iter()
            .find(|a| matches!(a.role(), Role::List | Role::Table))
            .or_else(|| within.iter().find(|a| a.role() == Role::Landmark))
            .and_then(|a| a.node.clone());
        let Some(container) = container else { return self.say_result(&self.msg(Message::NotInContainer), Some(at)) };
        let target = if past_end {
            match self.provider.step_past(&document, &container).await {
                Ok(Some(after)) => self.load(&after).await.map(|piece| Some(At { piece, offset: 0 })),
                // Nothing after it: the end of the document.
                Ok(None) => {
                    self.say_result(&self.msg(Message::Bottom), Some(at));
                    match self.edge_of_document(&document, true).await {
                        Ok(Some(bottom)) => {
                            self.browse.selection = None;
                            return self.place(bottom).await;
                        }
                        other => other,
                    }
                }
                Err(e) => Err(e),
            }
        } else {
            match self.provider.piece_of(&document, &container).await {
                Ok((first, _)) => self.load(&first).await.map(|piece| Some(At { piece, offset: 0 })),
                Err(e) => Err(e),
            }
        };
        match target {
            // NVDA says the line there as it says focus: what is entered on the way, the text first.
            Ok(Some(to)) => self.read_line_at(None, to, Came::Found, at).await,
            Ok(None) => self.say_result(&self.msg(Message::Blank), Some(at)),
            Err(e) => self.say_document_error(e, at),
        }
    }

    /// N and Shift+N: text that follows (or comes before) a block of links —
    /// the first run of text between two links that is long enough to be
    /// what the page is about.
    pub(super) async fn past_links(&mut self, forward: bool, at: Instant) {
        let Some(document) = self.browse.document.clone() else { return self.say_result(&self.msg(Message::NotInDocument), Some(at)) };
        let from = match self.resolve(&document).await {
            Ok((from, _)) => from,
            Err(e) => return self.say_document_error(e, at),
        };
        let mut piece = from.piece.clone();
        // A link was passed, and the text met since: where it starts, and how long it is.
        let mut passed_link = false;
        let mut run: Option<(At, usize)> = None;
        let mut found = None;
        let deadline = Tick::now() + doc::WALK_BUDGET;
        let mut stopped = false;
        'pieces: for looked_at in 0..MAX_PIECES_SEARCHED {
            if Tick::now() >= deadline {
                stopped = true;
                break;
            }
            let whole_link = piece.subject.role() == Role::Link;
            // The parts of the piece in reading order: (start, end, is a link).
            let mut parts: Vec<(usize, usize, bool)> = Vec::new();
            let mut covered = 0;
            for link in piece.inline.iter().filter(|i| i.role == Role::Link && !whole_link) {
                if link.start < covered {
                    continue;
                }
                parts.push((covered, link.start, false));
                parts.push((link.start, link.end, true));
                covered = link.end;
            }
            parts.push((covered, piece.len(), whole_link));
            // Only what lies beyond the reading counts in the piece it is in.
            if looked_at == 0 {
                parts = parts
                    .into_iter()
                    .filter_map(|(a, b, link)| {
                        if forward {
                            (b > from.offset).then(|| (a.max(from.offset + 1).min(b), b, link))
                        } else {
                            (a < from.offset).then(|| (a, b.min(from.offset), link))
                        }
                    })
                    .collect();
            }
            if !forward {
                parts.reverse();
            }
            for (start, end, link) in parts {
                if link {
                    if run.as_ref().is_some_and(|(_, length)| *length >= TEXT_AFTER_LINKS) {
                        break 'pieces;
                    }
                    passed_link = true;
                    run = None;
                    continue;
                }
                let text = &piece.chars[start.min(piece.len())..end.min(piece.len())];
                // As long as it is read: the blanks between its words count, those around it do not.
                let length = text.iter().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").chars().count();
                if !passed_link || length == 0 {
                    continue;
                }
                let first = start + text.iter().position(|c| !c.is_whitespace()).unwrap_or(0);
                let place = At { piece: piece.clone(), offset: first };
                run = Some(match run.take() {
                    // Forward the run starts where it was first met; backward, where it is met last.
                    Some((began, so_far)) if forward => (began, so_far + length),
                    Some((_, so_far)) => (place, so_far + length),
                    None => (place, length),
                });
                // Forward, the run is found as soon as it is long enough.
                if forward && run.as_ref().is_some_and(|(_, length)| *length >= TEXT_AFTER_LINKS) {
                    break 'pieces;
                }
            }
            match self.neighbour(&document, &piece.node, forward).await {
                Ok(Some(next)) => piece = next,
                Ok(None) => break,
                Err(e) => {
                    self.browse.at = Some(from);
                    return self.say_document_error(e, at);
                }
            }
        }
        if let Some((start, _)) = run.filter(|(_, length)| *length >= TEXT_AFTER_LINKS) {
            found = Some(start);
        }
        match found {
            Some(to) => self.read_line_at(Some(&from), to, Came::Found, at).await,
            None if stopped => self.search_stopped(piece, at).await,
            None => {
                self.browse.at = Some(from);
                let element = "text-after-links";
                self.say_result(&self.msg(if forward { Message::NoNext { element } } else { Message::NoPrevious { element } }), Some(at))
            }
        }
    }

    /// A search piece by piece was given up for taking too long: the
    /// reading stays where the search came to, so that asking again goes on
    /// from there, and the user is told that this is not the end.
    pub(super) async fn search_stopped(&mut self, reached: Arc<doc::Loaded>, at: Instant) {
        self.browse.selection = None;
        self.place(At { piece: reached, offset: 0 }).await;
        self.say_result(&self.msg(Message::SearchStopped), Some(at));
    }

    /// P and Shift+P: the next (or previous) paragraph of text, by NVDA's
    /// rule: one that has the end of a sentence in it, whatever it is.
    pub(super) async fn text_paragraph(&mut self, forward: bool, at: Instant) {
        let Some(document) = self.browse.document.clone() else { return self.say_result(&self.msg(Message::NotInDocument), Some(at)) };
        let from = match self.resolve(&document).await {
            Ok((from, _)) => from,
            Err(e) => return self.say_document_error(e, at),
        };
        let mut piece = from.piece.clone();
        let deadline = Tick::now() + doc::WALK_BUDGET;
        for _ in 0..MAX_PIECES_SEARCHED {
            if Tick::now() >= deadline {
                return self.search_stopped(piece, at).await;
            }
            piece = match self.neighbour(&document, &piece.node, forward).await {
                Ok(Some(next)) => next,
                Ok(None) => break,
                Err(e) => {
                    self.browse.at = Some(from);
                    return self.say_document_error(e, at);
                }
            };
            if auri_text::is_text_paragraph(&piece.chars) {
                let to = At { piece: piece.clone(), offset: 0 };
                // NVDA reports a text paragraph as it reports moving the caret (OutputReason.CARET).
                return self.arrive_by_quick_nav(&from, to, Unit::Paragraph, at).await;
            }
        }
        self.browse.at = Some(from);
        let element = "text-paragraph";
        self.say_result(&self.msg(if forward { Message::NoNext { element } } else { Message::NoPrevious { element } }), Some(at))
    }

    /// NVDA's "report details": the text of what holds the details of what
    /// the reading is on in a document, or of the focus, or of what either
    /// is inside of, nearest first.
    pub(super) async fn read_details(&mut self, at: Instant) {
        let on = self.browse.cursor.clone().filter(|_| self.browse.document.is_some()).or_else(|| self.tracker.focus.clone());
        let Some(on) = on else { return self.say_result(&self.msg(Message::NoDetails), Some(at)) };
        match self.provider.details_text(&on).await {
            Ok(Some(text)) => self.say_result(&text, Some(at)),
            Ok(None) => self.say_result(&self.msg(Message::NoDetails), Some(at)),
            Err(AxError::Unresponsive) => self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            Err(_) => self.unread(Some(on)),
        }
    }

    /// Show the long description of what the reading is on, or of what that
    /// is inside of (NVDA's long description command): what the browser
    /// offers to show it is done; "No long description" when nothing there
    /// offers it.
    pub(super) async fn long_description(&mut self, at: Instant) {
        let Some(cursor) = self.browse.cursor.clone().filter(|_| self.browse.document.is_some()) else {
            return self.say_result(&self.msg(Message::NotInDocument), Some(at));
        };
        match self.provider.long_description(&cursor).await {
            Ok(true) => {}
            Ok(false) => self.say_result(&self.msg(Message::NoLongDescription), Some(at)),
            Err(e) => self.say_document_error(e, at),
        }
    }
}
