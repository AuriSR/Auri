//! Finding things in LibreOffice's windows: the line of a spreadsheet's
//! window that writes the current cell's formula, the fields of its status
//! bar, a comment and what it says, the error its spelling checker shows,
//! and where its caret is when the focus was given to its window's root
//! pane. Found by what each is, never by what it is called (that is in the
//! user's language).

use super::document::raw;
use super::office::{rgb, MAX_SMALL_CHILDREN};
use super::*;
use auri_ax::{Comment, SpellingError};
use futures_util::future::join_all;
use std::time::Instant;

/// The platform's role of a label, a tool bar and a comment.
const LABEL: u32 = 29;
const TOOL_BAR: u32 = 63;
pub(super) const COMMENT: u32 = 97;
/// Objects looked at while looking for something in a window or a dialog,
/// those not on screen included (a window of LibreOffice has hundreds).
const MAX_LOOKED_AT: usize = 1200;
/// Paragraphs walked at a time for the caret, and how long it is looked for.
const WALKED_AT_ONCE: usize = 64;
const CARET_LOOKED_FOR: Duration = Duration::from_secs(1);
/// Runs of a sentence asked for while looking for its marked word.
const MAX_SENTENCE_RUNS: usize = 32;
/// Characters of a comment, a line that are kept.
const MAX_FOUND_TEXT: usize = 2000;
/// Levels below a comment looked at for what it says.
const MAX_COMMENT_DEPTH: usize = 12;
/// Objects asked about at once while looking.
const LOOKED_AT_ONCE: usize = 8;
/// Windows whose Name Box and input line are kept.
const MAX_KEPT_WINDOWS: usize = 16;
/// The platform's role of a text that is no entry.
const TEXT: u32 = 61;
/// What the spelling checker's window of LibreOffice is called by its toolkit.
const SPELLING_DIALOG: &str = "SpellingDialog";

/// The Name Box and the input line of a spreadsheet's window.
#[derive(Clone, Default)]
pub(super) struct Bars {
    name_box: Option<NodeId>,
    line: Option<NodeId>,
}

/// One object looked at: its role, its states, and whether it is in a tool bar.
struct Found {
    node: NodeId,
    role: u32,
    states: StateSet,
    in_bar: bool,
}

/// The row and column (from zero) of a cell's address as a Name Box shows
/// it: "B4", or the first cell of "A1:C4". `None` for any other name.
fn cell_place(text: &str) -> Option<(i32, i32)> {
    let first = text.trim().split(':').next()?.trim().trim_start_matches('$');
    let letters: String = first.chars().take_while(|c| c.is_ascii_uppercase()).collect();
    let digits = first[letters.len()..].trim_start_matches('$');
    if letters.is_empty() || letters.len() > 3 || digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let column = letters.bytes().fold(0i64, |n, b| n * 26 + i64::from(b - b'A' + 1)) - 1;
    let row = digits.parse::<i64>().ok()? - 1;
    Some((i32::try_from(row).ok().filter(|r| *r >= 0)?, i32::try_from(column).ok()?))
}

impl AtspiProvider {
    /// True when the caret reports of every object of the application on
    /// `bus` say where the user is: the text followed is LibreOffice's.
    pub(crate) fn follows_carets_of(&self, bus: &str) -> bool {
        let watched = self.text_watch.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().is_some_and(|k| &*k.0 == bus);
        watched && self.known_libreoffice(bus)
    }

    /// True when the application on `bus` is known to be LibreOffice. Asked
    /// of what is known only: never a question to the application (one
    /// browser builds its tree when it is first asked something).
    pub(crate) fn known_libreoffice(&self, bus: &str) -> bool {
        self.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(bus).is_some_and(|a| a.libreoffice)
    }

    /// True when the toggle buttons of the application on `bus` are watched.
    pub(crate) fn watches_toggles(&self, bus: &str) -> bool {
        self.toggle_watch.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().is_some_and(|b| &**b == bus)
    }

    /// Whether an object an event came from says it has the focus, asked
    /// with a short deadline that says nothing about the application's health.
    pub(crate) async fn focused_now(&self, node: &NodeId) -> bool {
        let states: AxResult<Vec<u32>> =
            self.caller.probe(PROBE_DEADLINE.min(self.caller.timeout), &node.app, &node.path, IFACE_ACCESSIBLE, "GetState", &()).await;
        states.is_ok_and(|w| StateSet::from_words(&w).contains(State::Focused))
    }

    /// Objects of a window or dialog, breadth first, with whether each is
    /// inside a tool bar, until `enough` says what was found is enough:
    /// never what is not on screen, nor what makes its children when asked
    /// (a sheet, a document); a few at a time, a bounded number of them
    /// (every one looked at counts) and in a bounded time.
    async fn looked_over(&self, root: &NodeId, enough: impl Fn(&[Found]) -> bool) -> Vec<Found> {
        let mut out: Vec<Found> = Vec::new();
        let walk = async {
            let mut queue: VecDeque<(NodeId, bool)> = VecDeque::from([(root.clone(), false)]);
            let mut looked = 0;
            while !queue.is_empty() && looked < MAX_LOOKED_AT && !enough(&out) {
                let batch: Vec<(NodeId, bool)> = queue.drain(..queue.len().min(LOOKED_AT_ONCE)).collect();
                looked += batch.len();
                let read = join_all(batch.iter().map(|(n, _)| async move { tokio::join!(self.raw_role(n), self.live_states(n)) })).await;
                let mut into = Vec::new();
                for ((n, in_bar), (role, states)) in batch.into_iter().zip(read) {
                    let (Ok(role), Ok(states)) = (role, states) else { continue };
                    // LibreOffice's input line says it is defunct, and works: inside
                    // a tool bar, what says so is looked into all the same.
                    let claims_gone = in_bar && states.contains(State::Defunct);
                    if n != *root && !states.contains(State::Showing) && !claims_gone {
                        continue;
                    }
                    out.push(Found { node: n.clone(), role, states, in_bar });
                    if !states.contains(State::ManagesDescendants) {
                        into.push((n, in_bar || role == TOOL_BAR));
                    }
                }
                for ((_, in_bar), children) in into.iter().zip(join_all(into.iter().map(|(n, _)| self.children(n))).await) {
                    queue.extend(children.unwrap_or_default().into_iter().map(|c| (c, *in_bar)));
                }
            }
        };
        // A walk that takes too long ends with what it found.
        let _ = tokio::time::timeout(self.caller.timeout * 2, walk).await;
        out
    }

    /// The Name Box and the input line of a spreadsheet's window, found
    /// once (a window of LibreOffice has hundreds of objects) and kept for
    /// as long as they answer.
    async fn bars_of(&self, window: &NodeId) -> Bars {
        let kept = self.office_bars.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(window).cloned();
        // What was found answers still; a walk that found nothing is not kept.
        if let Some(bars) = kept {
            let answers = |n: Option<NodeId>| async move {
                match n {
                    Some(n) => self.whole_text(&n, 1).await.is_some(),
                    None => true,
                }
            };
            let (line, name_box) = tokio::join!(answers(bars.line.clone()), answers(bars.name_box.clone()));
            if line && name_box {
                return bars;
            }
        }
        let is_line = |f: &Found| f.role == raw::PARAGRAPH && f.in_bar;
        let is_box = |f: &Found| f.in_bar && matches!(f.role, TEXT | raw::ENTRY);
        let found = self.looked_over(window, |f| f.iter().any(is_line) && f.iter().any(is_box)).await;
        let boxes: Vec<&Found> = found.iter().filter(|f| is_box(f)).take(MAX_SMALL_CHILDREN as usize).collect();
        let texts = join_all(boxes.iter().map(|f| self.whole_text(&f.node, 64))).await;
        let name_box = boxes.iter().zip(texts).find(|(_, t)| t.as_ref().is_some_and(|(t, _)| cell_place(t).is_some())).map(|(f, _)| f.node.clone());
        let bars = Bars { name_box, line: found.iter().find(|f| is_line(f)).map(|f| f.node.clone()) };
        let mut kept = self.office_bars.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if kept.len() >= MAX_KEPT_WINDOWS {
            kept.clear();
        }
        if bars.line.is_some() || bars.name_box.is_some() {
            kept.insert(window.clone(), bars.clone());
        }
        bars
    }

    /// What the window of a spreadsheet shows of its current cell in its
    /// tool bars: the address in its Name Box, and the line that writes what
    /// the cell holds (its formula in full).
    pub(in crate::provider) async fn line_of_input(&self, window: &NodeId) -> AxResult<Option<auri_ax::InputLine>> {
        let bars = self.bars_of(window).await;
        let Some(line) = bars.line else { return Ok(None) };
        let address = async {
            match &bars.name_box {
                Some(name_box) => self.whole_text(name_box, 64).await.map(|(t, _)| t.trim().to_string()),
                None => None,
            }
        };
        let (address, text) = tokio::join!(address, self.whole_text(&line, MAX_FOUND_TEXT));
        let text = text.map(|(t, _)| t.trim().to_string()).unwrap_or_default();
        Ok(Some(auri_ax::InputLine { address, text }))
    }

    /// The current cell of the sheet `table` in `window`, by the address
    /// the window's Name Box shows: LibreOffice says which cell is current
    /// only when it changes.
    pub(in crate::provider) async fn sheet_cursor(&self, window: &NodeId, table: &NodeId) -> AxResult<Option<NodeId>> {
        let Some(name_box) = self.bars_of(window).await.name_box else { return Ok(None) };
        let Some((text, _)) = self.whole_text(&name_box, 64).await else { return Ok(None) };
        match cell_place(&text) {
            Some((row, column)) => self.cell_in(table, row, column).await,
            None => Ok(None),
        }
    }

    /// The status bar of LibreOffice: its fields have no names, only text,
    /// and are said one after the other, as NVDA says them.
    pub(in crate::provider) async fn status_fields(&self, bar: &NodeId) -> Option<String> {
        let fields = self.children(bar).await.ok()?;
        let fields: Vec<NodeId> = fields.into_iter().take(32).collect();
        let read = join_all(fields.iter().map(|f| async move {
            let (name, text, states) = tokio::join!(self.name(f), self.whole_text(f, 200), self.live_states(f));
            let shown = states.is_ok_and(|s| s.contains(State::Showing));
            let name = name.ok().map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
            let text = text.map(|(t, _)| t.trim().to_string()).filter(|t| !t.is_empty());
            shown.then(|| name.or(text)).flatten()
        }))
        .await;
        let joined: Vec<String> = read.into_iter().flatten().collect();
        (!joined.is_empty()).then(|| joined.join(" "))
    }

    /// The comment on the text of the paragraph `n` nearest `offset`: each
    /// stands in the text as a placeholder at the end of what it is about.
    pub(in crate::provider) async fn comment_near(&self, n: &NodeId, offset: i32) -> AxResult<Option<Comment>> {
        let objects = self.placeholders(n).await?;
        let comments: Vec<(i32, NodeId)> =
            objects.into_iter().filter_map(|(at, child)| child.filter(|(_, role)| *role == COMMENT).map(|(child, _)| (at, child))).collect();
        let chosen = comments.iter().find(|(at, _)| *at >= offset).or(comments.last());
        let Some((_, comment)) = chosen else { return Ok(None) };
        Ok(self.comment_text(comment).await)
    }

    /// What a comment says, and who wrote it when: its paragraphs, then the
    /// texts of its first two labels.
    async fn comment_text(&self, comment: &NodeId) -> Option<Comment> {
        let mut level = vec![comment.clone()];
        let (mut said, mut labels) = (Vec::new(), Vec::new());
        // The comment's window is a dozen levels deep; its button's menu is not looked into.
        for _ in 0..MAX_COMMENT_DEPTH {
            let children: Vec<NodeId> = join_all(level.iter().map(|p| self.children(p)))
                .await
                .into_iter()
                .filter_map(Result::ok)
                .flatten()
                .take(MAX_SMALL_CHILDREN as usize)
                .collect();
            if children.is_empty() {
                break;
            }
            let roles = join_all(children.iter().map(|c| self.raw_role(c))).await;
            level = Vec::new();
            for (child, role) in children.into_iter().zip(roles) {
                match role {
                    Ok(raw::PARAGRAPH) => {
                        said.extend(self.whole_text(&child, MAX_FOUND_TEXT).await.map(|(t, _)| t.trim().to_string()).filter(|t| !t.is_empty()))
                    }
                    Ok(LABEL) => labels.extend(self.whole_text(&child, 200).await.map(|(t, _)| t.trim().to_string()).filter(|t| !t.is_empty())),
                    Ok(raw::TOGGLE_BUTTON | raw::PUSH_BUTTON | raw::MENU_ITEM) => {}
                    _ => level.push(child),
                }
            }
        }
        let text: String = said.join(" ").chars().take(MAX_FOUND_TEXT).collect();
        let mut labels = labels.into_iter();
        (!text.is_empty()).then(|| Comment { text, author: labels.next(), date: labels.next() })
    }

    /// The error a spelling checker's window shows: the word written in red
    /// in its sentence, and the suggestion chosen in its list. Found by what
    /// it is, not by what it is called (that is in the user's language).
    pub(in crate::provider) async fn error_in_dialog(&self, dialog: &NodeId) -> AxResult<Option<SpellingError>> {
        // The spelling checker's window says what it is by the identifier its
        // toolkit gives it, which is in no language: no other dialog is walked.
        let id = self.caller.property(&dialog.app, &dialog.path, IFACE_ACCESSIBLE, "AccessibleId").await.ok().and_then(|v| String::try_from(v).ok());
        if id.as_deref().is_some_and(|id| !id.is_empty() && id != SPELLING_DIALOG) {
            return Ok(None);
        }
        let is_sentence = |f: &Found| f.role == raw::PARAGRAPH && f.states.contains(State::Editable) && f.states.contains(State::MultiLine);
        let is_list = |f: &Found| matches!(f.role, raw::TREE_TABLE | raw::TABLE | raw::LIST | raw::LIST_BOX | raw::TREE);
        let found = self.looked_over(dialog, |f| f.iter().any(is_sentence) && f.iter().any(is_list)).await;
        let Some(sentence) = found.iter().find(|f| is_sentence(f)).map(|f| &f.node) else { return Ok(None) };
        let Some((text, _)) = self.whole_text(sentence, MAX_FOUND_TEXT).await else { return Ok(None) };
        let length = text.chars().count() as i32;
        let mut offset = 0;
        let mut word: Option<(String, i32)> = None;
        for _ in 0..MAX_SENTENCE_RUNS {
            if offset >= length {
                break;
            }
            let run: AxResult<(HashMap<String, String>, i32, i32)> =
                self.caller.call(&sentence.app, &sentence.path, IFACE_TEXT, "GetAttributeRun", &(offset, false)).await;
            let Ok((attributes, start, end)) = run else { break };
            if attributes.get("fg-color").and_then(|v| rgb(v)) == Some((255, 0, 0)) && end > start {
                let marked: String = text.chars().skip(start.max(0) as usize).take((end - start) as usize).collect();
                let marked = marked.trim().trim_end_matches(['.', ',', ';', ':', '!', '?']).trim().to_string();
                if !marked.is_empty() {
                    word = Some((marked, start));
                    break;
                }
            }
            if end <= offset {
                break;
            }
            offset = end;
        }
        let Some((word, at)) = word else { return Ok(None) };
        let list = found.iter().find(|f| is_list(f)).map(|f| &f.node);
        let (suggestion, suggestions_label) = match list {
            Some(list) => {
                let (chosen, label) = tokio::join!(self.told_selection(list), self.label_from_relations(list));
                let chosen = match chosen.ok().and_then(|(_, c)| c) {
                    Some(item) => self.name(&item).await.ok().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()),
                    None => None,
                };
                (chosen, label)
            }
            None => (None, None),
        };
        Ok(Some(SpellingError { word, at, sentence: text.trim().to_string(), suggestion, suggestions_label }))
    }

    /// Where the caret of the office document inside `root` is: the sheet of
    /// a spreadsheet, or the paragraph (perhaps in a cell of a table) whose
    /// caret is somewhere; LibreOffice puts the others' at -1.
    pub(in crate::provider) async fn office_caret_holder(&self, root: &NodeId) -> AxResult<Option<NodeId>> {
        let Some(document) = self.walk_for(root, Some(Role::Document)).await? else { return Ok(None) };
        let role = self.raw_role(&document).await?;
        let mut queue: VecDeque<NodeId> = self.children(&document).await?.into();
        let mut looked = 0;
        while let Some(n) = queue.pop_front() {
            looked += 1;
            if looked > MAX_LOOKED_AT {
                break;
            }
            match self.raw_role(&n).await {
                Ok(raw::TABLE) if role == 92 => return Ok(Some(n)),
                Ok(raw::PARAGRAPH | raw::HEADING | raw::BLOCK_QUOTE) => {
                    let caret = self.caller.property(&n.app, &n.path, IFACE_TEXT, "CaretOffset").await.ok().and_then(|v| i32::try_from(v).ok());
                    if caret.is_some_and(|c| c >= 0) {
                        return Ok(Some(n));
                    }
                }
                // Anything else may hold paragraphs: a table, a frame, a header
                // or footer, a footnote. A sheet does not say it has few children.
                Ok(_) => queue.extend(self.children(&n).await.unwrap_or_default()),
                Err(_) => {}
            }
        }
        if role == 92 { Ok(None) } else { self.caret_off_screen(&document).await }
    }

    /// The paragraph of a text document whose caret is somewhere, when it is
    /// none on the screen (the text was scrolled): looked for from the first
    /// one on the screen on, back and then forward.
    async fn caret_off_screen(&self, document: &NodeId) -> AxResult<Option<NodeId>> {
        let children = self.children(document).await?;
        let mut first = None;
        for n in children {
            if matches!(self.raw_role(&n).await, Ok(raw::PARAGRAPH | raw::HEADING | raw::BLOCK_QUOTE)) {
                first = Some(n);
                break;
            }
        }
        let Some(first) = first else { return Ok(None) };
        for forward in [false, true] {
            let deadline = Instant::now() + CARET_LOOKED_FOR;
            let mut last = first.clone();
            while Instant::now() < deadline {
                let some = self.flowing_from(&last, forward, WALKED_AT_ONCE).await?;
                let Some(reached) = some.last() else { break };
                last = reached.clone();
                let carets = join_all(some.iter().map(|n| self.int_property(n, "CaretOffset"))).await;
                if let Some(at) = carets.iter().position(|caret| caret.as_ref().is_ok_and(|c| *c >= 0)) {
                    return Ok(some.into_iter().nth(at));
                }
            }
        }
        Ok(None)
    }

    /// What stands in the text of the paragraph `n` for each object inside
    /// it, in the order of the text: a comment, or the name of what it is.
    pub(in crate::provider) async fn objects_in_text(&self, n: &NodeId) -> AxResult<Vec<auri_ax::Embedded>> {
        let objects = self.placeholders(n).await?;
        Ok(join_all(objects.into_iter().map(|(_, child)| async move {
            match child {
                Some((_, COMMENT)) => auri_ax::Embedded::Comment,
                Some((child, role)) => {
                    let name = self.name(&child).await.unwrap_or_default().trim().to_string();
                    auri_ax::Embedded::Object { role: Role::from_atspi(role, false), name }
                }
                None => auri_ax::Embedded::Object { role: Role::Unknown(0), name: String::new() },
            }
        }))
        .await)
    }
}

#[cfg(test)]
mod tests {
    use super::cell_place;

    #[test]
    fn a_name_box_shows_the_address_of_a_cell_or_of_a_range() {
        assert_eq!(cell_place("A1"), Some((0, 0)));
        assert_eq!(cell_place("B4"), Some((3, 1)));
        assert_eq!(cell_place("A1:C4"), Some((0, 0)));
        assert_eq!(cell_place("XFD1048576"), Some((1_048_575, 16383)));
        assert_eq!(cell_place("$C$3"), Some((2, 2)));
        // Not an address: a named range, a font, a size.
        assert_eq!(cell_place("Totals"), None);
        assert_eq!(cell_place("Liberation Sans"), None);
        assert_eq!(cell_place("12 pt"), None);
        assert_eq!(cell_place("A0"), None);
    }
}
