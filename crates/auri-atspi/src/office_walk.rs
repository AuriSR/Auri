//! Walking through a text document of LibreOffice, for browse mode there.
//!
//! The document names only the paragraphs on the screen as its children.
//! Every paragraph names the one that comes after it and the one before it,
//! though (its "flows to" and "flows from"), into and out of the cells of
//! tables and past what is on the screen: that is the way taken here. What
//! stands in a paragraph is told by its text, its links, its attributes and
//! the comments inside it. LibreOffice does not say that a paragraph is an
//! item of a list: its label is told from typed text by what it looks like
//! and where it stands (see [`AtspiProvider::item_label`]). Of a picture in
//! the text only its place is told; one beside the text is an object of the
//! document while it is on the screen.

use super::document::raw;
use super::geometry::COORD_WINDOW;
use super::office_find::COMMENT;
use super::*;
use auri_ax::{Floating, ListItem, MarkKind, Target, TextMark, OBJECT_CHAR};
use futures_util::future::join_all;

/// The platform's relations to what the text goes on with and came from.
const FLOWS_TO: u32 = 10;
const FLOWS_FROM: u32 = 11;
/// Characters of a paragraph looked through for its objects.
const MAX_PARAGRAPH: usize = 100_000;
/// Runs of one paragraph looked at for its changes and errors.
const MAX_RUNS: usize = 400;
/// Links of one paragraph that are listed.
const MAX_LISTED_LINKS: i32 = 200;
/// Tables inside each other looked at above a paragraph.
const MAX_TABLES: usize = 6;
/// Characters the label of an item of a list has at the most.
const MAX_LABEL: usize = 16;
/// How much higher than a paragraph a picture may start and still stand at
/// it: less than a line.
const SAME_LINE: i32 = 6;
/// Children of a document looked at for the pictures on the screen.
const MAX_ON_SCREEN: usize = 400;

/// The attributes of a stretch of text, and where it ends.
type Run = (HashMap<String, String>, i32);

/// Whether `text` could be the label of an item of a list with the blank
/// after it: a sign ("• ", "– "), or a number or letters as lists are
/// counted ("1. ", "a) ", "(iv) ", "2.1.3 ").
fn looks_like_a_label(text: &str) -> bool {
    let label = text.trim_end();
    if label.is_empty() || label.len() == text.len() || text.chars().count() > MAX_LABEL || label.contains(char::is_whitespace) {
        return false;
    }
    if !label.contains(char::is_alphanumeric) {
        return !label.contains(OBJECT_CHAR);
    }
    let count = label.trim_start_matches(['(', '[']).trim_end_matches(['.', ')', ']', ':', '-']);
    let marked = count.len() < label.len() || count.contains('.');
    // A number or one word of a few letters: "iv", "aa", "12".
    marked
        && count.split('.').all(|part| {
            !part.is_empty() && (part.chars().all(|c| c.is_ascii_digit()) || (part.chars().count() <= 5 && part.chars().all(char::is_alphabetic)))
        })
}

/// The two runs are written the same way, but for what the spelling checker marks.
fn written_alike(a: &HashMap<String, String>, b: &HashMap<String, String>) -> bool {
    let of = |m: &HashMap<String, String>| {
        let mut kept: Vec<(String, String)> = m.iter().filter(|(k, _)| *k != "text-spelling").map(|(k, v)| (k.clone(), v.clone())).collect();
        kept.sort();
        kept
    };
    of(a) == of(b)
}

fn misspelled(attributes: &HashMap<String, String>) -> bool {
    attributes.get("text-spelling").is_some_and(|v| v.trim() == "misspelled")
}

/// What a tracked change did to text with these attributes.
fn change_of(attributes: &HashMap<String, String>) -> Option<MarkKind> {
    match attributes.get("text-tracked-change")?.trim() {
        "insertion" => Some(MarkKind::Inserted),
        "deletion" => Some(MarkKind::Deleted),
        "attribute-change" => Some(MarkKind::Reformatted),
        _ => None,
    }
}

/// The stretches of `runs` that `kind_of` names, those that go on from one
/// run to the next as one.
fn stretches(runs: &[Run], kind_of: impl Fn(&HashMap<String, String>) -> Option<MarkKind>) -> Vec<TextMark> {
    let mut out: Vec<TextMark> = Vec::new();
    let mut start = 0;
    for (attributes, end) in runs {
        if let Some(kind) = kind_of(attributes) {
            match out.last_mut().filter(|last| last.end == start && last.kind == kind && kind != MarkKind::Misspelled) {
                Some(last) => last.end = *end,
                None => out.push(TextMark { start, end: *end, kind }),
            }
        }
        start = *end;
    }
    out
}

impl AtspiProvider {
    /// See [`Provider::paragraphs_from`].
    pub(in crate::provider) async fn flowing_from(&self, paragraph: &NodeId, forward: bool, most: usize) -> AxResult<Vec<NodeId>> {
        if !self.known_libreoffice(&paragraph.app) {
            return Err(AxError::NotSupported);
        }
        let wanted = if forward { FLOWS_TO } else { FLOWS_FROM };
        let mut out: Vec<NodeId> = Vec::new();
        while out.len() < most {
            let at = out.last().unwrap_or(paragraph);
            let relations: AxResult<Vec<(u32, Vec<ObjRef>)>> = self.caller.call(&at.app, &at.path, IFACE_ACCESSIBLE, "GetRelationSet", &()).await;
            let relations = match relations {
                Ok(relations) => relations,
                // Those found so far are what there is to look at now.
                Err(_) if !out.is_empty() => break,
                Err(e) => return Err(e),
            };
            let next = relations.iter().find(|(kind, _)| *kind == wanted).and_then(|(_, to)| to.first()).and_then(|r| self.node_of(r));
            match next {
                Some(next) if next != *at => out.push(next),
                _ => break,
            }
        }
        Ok(out)
    }

    /// See [`Provider::text_marks`].
    pub(in crate::provider) async fn marks_in(&self, paragraph: &NodeId, target: Target) -> AxResult<Vec<TextMark>> {
        if !self.known_libreoffice(&paragraph.app) {
            return Err(AxError::NotSupported);
        }
        let whole = |kind: MarkKind| async move {
            let length = self.int_property(paragraph, "CharacterCount").await?;
            Ok(vec![TextMark { start: 0, end: length, kind }])
        };
        match target {
            Target::Heading(wanted) => {
                if self.raw_role(paragraph).await? != raw::HEADING {
                    return Ok(Vec::new());
                }
                let level = self.attributes(paragraph).await?.get("level").and_then(|l| l.trim().parse::<u32>().ok()).unwrap_or(0);
                if wanted.is_some_and(|w| u32::from(w) != level) {
                    return Ok(Vec::new());
                }
                whole(MarkKind::Heading(level)).await
            }
            Target::BlockQuote if self.raw_role(paragraph).await? == raw::BLOCK_QUOTE => whole(MarkKind::Quote).await,
            Target::BlockQuote => Ok(Vec::new()),
            Target::List | Target::ListItem => match self.item_label(paragraph).await? {
                // The number of a heading looks the same.
                Some(label) if self.raw_role(paragraph).await? != raw::HEADING => whole(MarkKind::Item(self.list_item(paragraph, label).await)).await,
                _ => Ok(Vec::new()),
            },
            Target::Table | Target::AnyTable => match self.tables_around(paragraph).await? {
                tables if tables.is_empty() => Ok(Vec::new()),
                tables => whole(MarkKind::Table(tables)).await,
            },
            Target::Link => {
                let links = self.link_ranges(paragraph, MAX_LISTED_LINKS).await?;
                Ok(join_all(links.into_iter().map(|(link, start, end)| async move {
                    let address: AxResult<String> = self.caller.call(&link.app, &link.path, IFACE_HYPERLINK, "GetURI", &(0i32,)).await;
                    TextMark { start, end, kind: MarkKind::Link(address.unwrap_or_default()) }
                }))
                .await)
            }
            Target::Graphic | Target::EmbeddedObject => {
                let objects = self.placeholders(paragraph).await?;
                Ok(objects
                    .into_iter()
                    .filter(|(_, child)| child.as_ref().is_none_or(|(_, role)| *role != COMMENT))
                    .map(|(at, _)| mark_at(at, MarkKind::Object))
                    .collect())
            }
            Target::Annotation => {
                let (objects, runs) = tokio::join!(self.placeholders(paragraph), self.attribute_runs(paragraph, usize::MAX));
                let mut marks = stretches(&runs?, change_of);
                let comments = objects?.into_iter().filter(|(_, child)| child.as_ref().is_some_and(|(_, role)| *role == COMMENT));
                marks.extend(comments.map(|(at, _)| mark_at(at, MarkKind::Comment)));
                marks.sort_by_key(|m| (m.start, m.end));
                Ok(marks)
            }
            Target::Error => Ok(stretches(&self.attribute_runs(paragraph, usize::MAX).await?, |a| misspelled(a).then_some(MarkKind::Misspelled))),
            _ => Err(AxError::NotSupported),
        }
    }

    /// The runs of the text of `n`, up to `most` of them.
    async fn attribute_runs(&self, n: &NodeId, most: usize) -> AxResult<Vec<Run>> {
        let length = self.int_property(n, "CharacterCount").await?;
        let mut out: Vec<Run> = Vec::new();
        let mut at = 0;
        while at < length && out.len() < most.min(MAX_RUNS) {
            let (attributes, _, end): (HashMap<String, String>, i32, i32) =
                self.caller.call(&n.app, &n.path, IFACE_TEXT, "GetAttributeRun", &(at, false)).await?;
            // The last run may say that it has no end.
            let end = if end > at { end.min(length) } else { length };
            out.push((attributes, end));
            at = end;
        }
        Ok(out)
    }

    /// What tells which list the item `n` with this label is of.
    async fn list_item(&self, n: &NodeId, label: String) -> ListItem {
        let (within, start, whole) = tokio::join!(self.parent_of(n), self.character_rect(n, 0), self.extents(n, COORD_WINDOW));
        let indent = match (start, whole) {
            (Ok(start), Ok(whole)) if start.height > 0 => (start.x - whole.x).saturating_mul(100) / start.height,
            _ => 0,
        };
        ListItem { within: within.ok().flatten(), indent, label }
    }

    /// The label of the item of a list that the paragraph `n` is, without
    /// the blank after it; `None` for any other paragraph.
    ///
    /// The label is a run of its own though what follows is written the
    /// same way, which typed text never is. Where the spelling checker marks
    /// the word after it, typed text has a run that ends there too: then the
    /// label is told by the room it leaves before the word, which is wider
    /// than a blank.
    async fn item_label(&self, n: &NodeId) -> AxResult<Option<String>> {
        let runs = self.attribute_runs(n, 2).await?;
        let Some((label, end)) = runs.first().filter(|(_, end)| *end <= MAX_LABEL as i32) else { return Ok(None) };
        let text: String = self.caller.call(&n.app, &n.path, IFACE_TEXT, "GetText", &(0i32, *end)).await?;
        if !looks_like_a_label(&text) {
            return Ok(None);
        }
        let as_label = || Some(text.trim_end().to_string());
        // An item with nothing in it yet.
        let Some((after, _)) = runs.get(1) else { return Ok(as_label()) };
        if !written_alike(label, after) {
            return Ok(None);
        }
        if misspelled(label) == misspelled(after) {
            return Ok(as_label());
        }
        let last = text.trim_end().chars().count() as i32 - 1;
        let (last, first) = tokio::join!(self.character_rect(n, last), self.character_rect(n, *end));
        let (Ok(last), Ok(first)) = (last, first) else { return Ok(None) };
        Ok(as_label().filter(|_| first.x - (last.x + last.width) > first.height / 2))
    }

    /// The tables the paragraph `n` is in, the innermost first.
    async fn tables_around(&self, n: &NodeId) -> AxResult<Vec<NodeId>> {
        let mut tables = Vec::new();
        let mut at = n.clone();
        while tables.len() < MAX_TABLES {
            let Some(cell) = self.parent_of(&at).await? else { break };
            if self.raw_role(&cell).await? != raw::TABLE_CELL {
                break;
            }
            let Some(table) = self.parent_of(&cell).await? else { break };
            tables.push(table.clone());
            at = table;
        }
        Ok(tables)
    }

    /// Where the links of the text of `n` stand, `most` of them at the most.
    pub(super) async fn link_ranges(&self, n: &NodeId, most: i32) -> AxResult<Vec<(NodeId, i32, i32)>> {
        let count: AxResult<i32> = self.caller.call(&n.app, &n.path, IFACE_HYPERTEXT, "GetNLinks", &()).await;
        let count = match count {
            // A text that offers no links has none.
            Err(AxError::NotSupported) => 0,
            count => count?.clamp(0, most),
        };
        let ranges = join_all((0..count).map(|index| async move {
            let link: ObjRef = self.caller.call(&n.app, &n.path, IFACE_HYPERTEXT, "GetLink", &(index,)).await.ok()?;
            let link = self.node_of(&link)?;
            let (start, end) = tokio::join!(
                self.caller.property(&link.app, &link.path, IFACE_HYPERLINK, "StartIndex"),
                self.caller.property(&link.app, &link.path, IFACE_HYPERLINK, "EndIndex"),
            );
            let number = |v: AxResult<zbus::zvariant::OwnedValue>| v.ok().and_then(|v| i32::try_from(v).ok());
            Some((link, number(start)?, number(end)?))
        }))
        .await;
        let mut ranges: Vec<(NodeId, i32, i32)> = ranges.into_iter().flatten().filter(|(_, start, end)| *start >= 0 && end > start).collect();
        ranges.sort_by_key(|(_, start, _)| *start);
        Ok(ranges)
    }

    /// The characters that stand for objects in the text of `n`, each with
    /// its place and the object inside `n` it stands for, with its role,
    /// where LibreOffice tells of one: it does of comments, and of a picture
    /// or a formula in the text it does not.
    pub(super) async fn placeholders(&self, n: &NodeId) -> AxResult<Vec<(i32, Option<(NodeId, u32)>)>> {
        let Some((text, _)) = self.whole_text(n, MAX_PARAGRAPH).await else { return Ok(Vec::new()) };
        let places: Vec<i32> = text.chars().enumerate().filter(|(_, c)| *c == OBJECT_CHAR).map(|(i, _)| i as i32).collect();
        if places.is_empty() {
            return Ok(Vec::new());
        }
        let children: Vec<NodeId> = self.children(n).await?.into_iter().take(places.len()).collect();
        let roles = join_all(children.iter().map(|c| self.raw_role(c))).await;
        let children: Vec<(NodeId, u32)> = children.into_iter().zip(roles).map(|(c, role)| (c, role.unwrap_or(0))).collect();
        // Fewer objects than places: a comment takes no room in the line, and
        // the narrowest of the places are the comments'.
        let mut told: Vec<usize> = (0..places.len()).collect();
        if children.len() < places.len() && !children.is_empty() {
            let widths = join_all(places.iter().map(|at| self.character_rect(n, *at))).await;
            told.sort_by_key(|i| widths[*i].as_ref().map_or(i32::MAX, |r| r.width));
            told.truncate(children.len());
            told.sort_unstable();
        }
        let mut out: Vec<(i32, Option<(NodeId, u32)>)> = places.into_iter().map(|at| (at, None)).collect();
        for (place, child) in told.into_iter().zip(children) {
            out[place].1 = Some(child);
        }
        Ok(out)
    }

    /// Where the first line of a paragraph is, and how high all of it is.
    /// LibreOffice goes on telling of a paragraph it told of before that one
    /// came on the screen as if it were nowhere (a point in the corner of the
    /// text): its place is not known then, only its height.
    async fn paragraph_height(&self, n: &NodeId) -> Option<(Option<i32>, i32)> {
        let last = (self.int_property(n, "CharacterCount").await.unwrap_or(1) - 1).max(0);
        let (first, last, whole) = tokio::join!(self.character_rect(n, 0), self.character_rect(n, last), self.extents(n, COORD_WINDOW));
        let (first, last) = (first.ok()?, last.ok()?);
        let placed = whole.is_ok_and(|whole| whole.height > 1 || whole.width > 1);
        Some((placed.then_some(first.y), (last.y + last.height - first.y).max(0)))
    }

    /// See [`Provider::floating_pictures`]: each stands at the last
    /// paragraph that starts no lower than it does.
    pub(in crate::provider) async fn pictures_beside(&self, document: &NodeId) -> AxResult<Vec<Floating>> {
        if !self.known_libreoffice(&document.app) {
            return Ok(Vec::new());
        }
        let children: Vec<NodeId> = self.children(document).await?.into_iter().take(MAX_ON_SCREEN).collect();
        let roles = join_all(children.iter().map(|c| self.raw_role(c))).await;
        let of = |wanted: &[u32]| -> Vec<NodeId> {
            children.iter().zip(&roles).filter(|(_, role)| role.as_ref().is_ok_and(|r| wanted.contains(r))).map(|(c, _)| c.clone()).collect()
        };
        let pictures = of(&[raw::IMAGE, raw::ICON]);
        if pictures.is_empty() {
            return Ok(Vec::new());
        }
        let paragraphs = of(&[raw::PARAGRAPH, raw::HEADING, raw::BLOCK_QUOTE]);
        let (heights, pictures) = tokio::join!(
            join_all(paragraphs.iter().map(|p| self.paragraph_height(p))),
            join_all(pictures.iter().map(|p| async move {
                let (place, name) = tokio::join!(self.extents(p, COORD_WINDOW), self.name(p));
                Some((place.ok()?, name.unwrap_or_default().trim().to_string()))
            }))
        );
        let tops: Vec<(i32, &NodeId)> = tops_of(&heights).into_iter().zip(&paragraphs).filter_map(|(top, p)| Some((top?, p))).collect();
        let mut pictures: Vec<(auri_ax::Rect, String)> = pictures.into_iter().flatten().collect();
        pictures.sort_by_key(|(place, _)| (place.y, place.x));
        Ok(pictures
            .into_iter()
            .filter_map(|(place, name)| {
                let at = tops.iter().rfind(|(top, _)| *top <= place.y + SAME_LINE).or(tops.first())?;
                Some(Floating { paragraph: at.1.clone(), name })
            })
            .collect())
    }

    /// See [`Provider::show_paragraph`].
    pub(in crate::provider) async fn bring_on_screen(&self, paragraph: &NodeId) -> AxResult<bool> {
        if !self.known_libreoffice(&paragraph.app) {
            return Ok(false);
        }
        // What is on the screen is what the document names as its children,
        // or is in one of them (a table). Its own word for it may be old.
        let mut top = paragraph.clone();
        for _ in 0..2 * MAX_TABLES {
            let Some(above) = self.parent_of(&top).await? else { return Ok(false) };
            if Role::from_atspi(self.raw_role(&above).await?, false) == Role::Document {
                if self.children(&above).await?.contains(&top) {
                    return Ok(false);
                }
                break;
            }
            top = above;
        }
        // 6: anywhere that makes it visible. An empty paragraph has no character to show.
        self.caller.call(&paragraph.app, &paragraph.path, IFACE_TEXT, "ScrollSubstringTo", &(0i32, 1i32, 6u32)).await
    }
}

/// Where paragraphs one below the other start, from where some do and how
/// high each is: those whose place is not known follow the one before.
fn tops_of(paragraphs: &[Option<(Option<i32>, i32)>]) -> Vec<Option<i32>> {
    let mut tops: Vec<Option<i32>> = Vec::with_capacity(paragraphs.len());
    let mut goes_on_at = None;
    for paragraph in paragraphs {
        let top = paragraph.and_then(|(top, _)| top).or(goes_on_at);
        goes_on_at = top.zip(*paragraph).map(|(top, (_, height))| top + height).or(goes_on_at);
        tops.push(top);
    }
    // Those before the first one whose place is known end where it starts.
    if let Some(known) = tops.iter().position(Option::is_some) {
        let mut below = tops[known];
        for i in (0..known).rev() {
            below = below.map(|below| below - paragraphs[i].map_or(0, |(_, height)| height));
            tops[i] = below;
        }
    }
    tops
}

/// The mark of the one character at `at`.
fn mark_at(at: i32, kind: MarkKind) -> TextMark {
    TextMark { start: at, end: at + 1, kind }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attributes(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn a_label_is_a_sign_or_a_count_and_a_blank() {
        for label in ["• ", "– ", "\u{f0b7} ", "1. ", "12) ", "a) ", "(iv) ", "2.1.3 ", "2.1. ", "A.\t", "[3] "] {
            assert!(looks_like_a_label(label), "{label:?}");
        }
        for text in ["The ", "A ", "1.", "•", " ", "", "12 ", "see also ", "\u{fffc} ", "Conclusion. ", "a very long label. "] {
            assert!(!looks_like_a_label(text), "{text:?}");
        }
    }

    #[test]
    fn a_change_that_goes_on_past_a_run_is_one_and_words_misspelled_are_each_their_own() {
        let inserted = attributes(&[("text-tracked-change", "insertion")]);
        let wrong = attributes(&[("text-tracked-change", "insertion"), ("text-spelling", "misspelled")]);
        let deleted = attributes(&[("text-tracked-change", "deletion")]);
        let runs = vec![(attributes(&[]), 4), (inserted, 9), (wrong, 14), (deleted, 20), (attributes(&[]), 25)];
        assert_eq!(
            stretches(&runs, change_of),
            [TextMark { start: 4, end: 14, kind: MarkKind::Inserted }, TextMark { start: 14, end: 20, kind: MarkKind::Deleted }]
        );
        assert_eq!(stretches(&runs, |a| misspelled(a).then_some(MarkKind::Misspelled)), [TextMark { start: 9, end: 14, kind: MarkKind::Misspelled }]);
    }

    #[test]
    fn paragraphs_whose_place_is_not_known_follow_the_one_before() {
        let known = |top: i32, height: i32| Some((Some(top), height));
        let unknown = |height: i32| Some((None, height));
        let tops = tops_of(&[unknown(20), known(100, 74), unknown(74), unknown(19), None, known(300, 20), unknown(20)]);
        assert_eq!(tops, [Some(80), Some(100), Some(174), Some(248), Some(267), Some(300), Some(320)]);
        assert_eq!(tops_of(&[unknown(20), None]), [None, None]);
    }

    #[test]
    fn a_word_marked_by_the_spelling_checker_is_written_as_the_text_around_it() {
        let plain = attributes(&[("weight", "400")]);
        assert!(written_alike(&plain, &attributes(&[("weight", "400"), ("text-spelling", "misspelled")])));
        assert!(!written_alike(&plain, &attributes(&[("weight", "700")])));
    }
}
