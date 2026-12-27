//! Runs: the text of a block that also holds blocks, between those blocks.
//!
//! Firefox gives the text right inside an element no object of its own: a
//! block that holds both text and blocks (`<div>Text<p>A paragraph</p>More
//! text</div>`, an item of a list with a list inside it) has that text in
//! its own text, with a placeholder for each object inside it. Read as the
//! blocks inside it, its own text is passed over; read as one piece, the
//! blocks inside it are lost. NVDA's buffer has a node for each stretch of
//! text between the objects of an element, and so does the reading here:
//! each stretch is a run, an object of its own to the walk through the
//! pieces of a document, as Chromium gives every text one. A run has the
//! role of text, its stretch of the block's text with the objects inside
//! that stretch, the block as its parent, and no children.
//!
//! What stands in a line is a line without words of the block's own too:
//! links, controls and pictures right inside a block (a row of links, a
//! field with its button) are a run, all of the block's text or the
//! stretch of it between two blocks, as NVDA's buffer has them on one line
//! with the screen layout on. Whether something inside a block stands in the
//! line or is a block of its own is what the page says of how it is
//! displayed (see `blocks`).
//!
//! A run is known by the path of its block with its number after a mark no
//! path of the bus holds (paths hold letters, digits, `_` and `/`): what is
//! asked of the bus about a run is asked of its block (see `calls`). Only the
//! walk through the pieces of a document sees runs; everything else sees the
//! objects the application has.

use super::*;
use crate::calls::RUN_MARK;
use auri_ax::OBJECT_CHAR;

/// Children of a block that are looked at for runs: a block with more is
/// read by the objects inside it. Chromium gives each text and each line
/// break an object: a long text with a quote in it holds a few hundred. What
/// they are is not asked at every step (see `blocks::Standings`).
pub(super) const MAX_RUN_CHILDREN: usize = 512;
/// Objects right inside one run at most. A longer run (a row of hundreds of
/// links) goes on in the next one, and nothing of it is left out.
const MAX_RUN_OBJECTS: usize = 64;
/// Objects that one run holds at most, with those inside them: as many as
/// are looked at inside one object of a piece, and as are told to the reader.
pub(super) const MAX_RUN_HOLDS: usize = 256;
/// Characters of the text of a block read for its runs, as many as a piece
/// reads of one object: a block whose text is cut is read as before.
pub(super) const RUN_TEXT: usize = 200_000;

/// After the number of a run that may hold nothing to read (see [`Layout::doubtful`]).
const IN_DOUBT: char = '?';

/// The run `k` of `block`.
pub(in crate::provider) fn run_node(block: &NodeId, k: usize) -> NodeId {
    NodeId { app: block.app.clone(), path: format!("{}{RUN_MARK}{k}", block.path).into(), generation: block.generation }
}

/// The block of a run, and its number; `None` for an object of the application.
pub(in crate::provider) fn run_of(n: &NodeId) -> Option<(NodeId, usize)> {
    let (path, k) = n.path.split_once(RUN_MARK)?;
    let k = k.strip_suffix(IN_DOUBT).unwrap_or(k);
    Some((NodeId { app: n.app.clone(), path: path.into(), generation: n.generation }, k.parse().ok()?))
}

/// Whether `n` is a run that may hold nothing to read.
fn in_doubt(n: &NodeId) -> bool {
    n.path.split_once(RUN_MARK).is_some_and(|(_, k)| k.ends_with(IN_DOUBT))
}

/// One part of a block that holds runs, in the order of its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// A run: where it starts and ends in the text of the block (in
    /// characters, a placeholder being one), how many placeholders come
    /// before it there, and how many it holds (objects that are no blocks).
    Run { start: usize, end: usize, before: usize, holds: usize },
    /// The block behind the placeholder of this number, which is the child of the same number.
    Block(usize),
}

/// The parts of a block from its text and, for each placeholder in it,
/// whether the object behind it is a block. `None` when it holds no run:
/// it has no block inside it, or nothing but blocks. A stretch with
/// nothing but white space between two blocks is no run; one with a line
/// break is (a blank line, as in NVDA's buffer), and so is one with an object
/// inside it that is no block (a link), and holds that object.
pub(super) fn parts(text: &str, blocks: &[bool]) -> Option<Vec<Part>> {
    if !blocks.iter().any(|b| *b) {
        return None;
    }
    let mut out = Vec::new();
    let (mut start, mut before, mut placeholder, mut filled) = (0usize, 0usize, 0usize, false);
    for (at, c) in text.chars().enumerate() {
        if c != OBJECT_CHAR {
            filled |= c == '\n' || !c.is_whitespace();
            continue;
        }
        if blocks.get(placeholder).copied().unwrap_or(false) {
            if filled {
                out.push(Part::Run { start, end: at, before, holds: placeholder - before });
            }
            out.push(Part::Block(placeholder));
            start = at + 1;
            before = placeholder + 1;
            filled = false;
        } else {
            filled = true;
        }
        placeholder += 1;
    }
    if filled {
        out.push(Part::Run { start, end: text.chars().count(), before, holds: placeholder - before });
    }
    out.iter().any(|part| matches!(part, Part::Run { .. })).then_some(out)
}

/// The same parts, with each run that holds more than [`MAX_RUN_OBJECTS`],
/// or more than [`MAX_RUN_HOLDS`] with what is inside those (`weights`: how
/// many each is), made several, one right after the other: the next one
/// starts at the first object that is not in the one before it.
fn bounded(parts: Vec<Part>, chars: &[char], weights: &[usize]) -> Vec<Part> {
    let mut out = Vec::with_capacity(parts.len());
    for part in parts {
        let Part::Run { mut start, end, mut before, holds } = part else {
            out.push(part);
            continue;
        };
        let after = before + holds;
        let (mut held, mut weight) = (0, 0);
        for at in (start..end.min(chars.len())).filter(|at| chars[*at] == OBJECT_CHAR) {
            let this = weights.get(before + held).copied().unwrap_or(1);
            if held > 0 && (held == MAX_RUN_OBJECTS || weight + this > MAX_RUN_HOLDS) {
                out.push(Part::Run { start, end: at, before, holds: held });
                (start, before, held, weight) = (at, before + held, 0, 0);
            }
            held += 1;
            weight += this;
        }
        out.push(Part::Run { start, end, before, holds: after - before });
    }
    out
}

/// A block that holds runs: its parts, its children, and for each
/// placeholder of its text the child behind it.
pub(super) struct Layout {
    pub parts: Vec<Part>,
    pub children: Vec<NodeId>,
    /// The number among `children` of the child behind each placeholder.
    pub objects: Vec<usize>,
    /// For each run, in order: it may hold nothing to read. It has no word
    /// of the block's, and nothing stands in its line that keeps a place
    /// there whatever it is called (a link, a control, a picture). Such a
    /// run is known as one by its name, and read before the walk stops at it.
    pub doubtful: Vec<bool>,
}

impl Layout {
    /// The run `k` of `block`, which this is the layout of.
    fn run(&self, block: &NodeId, k: usize) -> NodeId {
        let mut run = run_node(block, k);
        if self.doubtful.get(k).copied().unwrap_or(false) {
            run.path = format!("{}{IN_DOUBT}", run.path).into();
        }
        run
    }

    /// The runs, in order: each with the number among the children of the
    /// first child that comes after the block before it (0 for a run at
    /// the start), which is where the run starts among them. One that goes on
    /// from the run before it starts at its first object.
    fn runs(&self) -> impl Iterator<Item = (Part, usize)> + '_ {
        self.parts.iter().enumerate().filter_map(|(i, part)| {
            let Part::Run { before, .. } = *part else { return None };
            let goes_on = i > 0 && matches!(self.parts[i - 1], Part::Run { .. });
            let first = if goes_on {
                self.objects.get(before).copied().unwrap_or(0)
            } else {
                before.checked_sub(1).and_then(|b| self.objects.get(b)).map_or(0, |child| child + 1)
            };
            Some((*part, first))
        })
    }

    /// What the walk finds inside the block: its runs, and the blocks inside it.
    pub(super) fn reading(&self, block: &NodeId) -> Vec<NodeId> {
        let mut out = Vec::with_capacity(self.parts.len());
        let mut runs = 0;
        for part in &self.parts {
            match part {
                Part::Run { .. } => {
                    out.push(self.run(block, runs));
                    runs += 1;
                }
                Part::Block(p) => out.extend(self.objects.get(*p).and_then(|c| self.children.get(*c)).cloned()),
            }
        }
        out
    }

    /// The number of the run the child number `child` lies inside, when it
    /// lies inside one: an object behind a placeholder that is no block, or
    /// a text of its own (Chromium's) between two placeholders.
    fn run_holding(&self, child: usize) -> Option<usize> {
        let placeholder = self.objects.iter().position(|c| *c == child);
        let before = self.objects.iter().filter(|c| **c < child).count();
        self.parts.iter().filter(|p| matches!(p, Part::Run { .. })).position(|p| match (*p, placeholder) {
            (Part::Run { before: b, holds, .. }, Some(at)) => (b..b + holds).contains(&at),
            (Part::Run { before: b, holds, .. }, None) => (b..=b + holds).contains(&before),
            _ => false,
        })
    }
}

impl AtspiProvider {
    /// The layout of `block`, when it holds runs. `None` when it does not,
    /// or when the placeholders of its text are not the children it has
    /// that are no text, one for one, in order: what the runs hold would
    /// not be known then.
    pub(super) async fn layout_of(&self, block: &NodeId) -> Option<Layout> {
        if run_of(block).is_some() {
            return None;
        }
        let (text, children) = tokio::join!(self.whole_text(block, RUN_TEXT), self.children(block));
        let (text, cut) = text?;
        self.layout_from(&text, cut, children.ok()?).await
    }

    /// The layout of a block with this text (`cut`: not all of it) and
    /// these children, when it holds runs. `None` when the placeholders of
    /// its text are not the children it has that are no text, one for one,
    /// in order: what stands where would not be known then.
    pub(super) async fn layout_from(&self, text: &str, cut: bool, children: Vec<NodeId>) -> Option<Layout> {
        if cut {
            return None;
        }
        let placeholders = text.chars().filter(|c| *c == OBJECT_CHAR).count();
        let standing = self.standing(placeholders, &children).await?;
        let words = text.chars().any(|c| c != OBJECT_CHAR && !c.is_whitespace());
        let parts = match parts(text, &standing.blocks) {
            Some(parts) => parts,
            // Nothing but what stands in a line, and no word of its own: all of it is one run.
            // With words it is one piece itself, unless it holds more than a piece reads.
            None if (!words || standing.is_too_long()) && !standing.blocks.contains(&true) => {
                vec![Part::Run { start: 0, end: text.chars().count(), before: 0, holds: placeholders }]
            }
            None => return None,
        };
        let chars: Vec<char> = text.chars().collect();
        let parts = bounded(parts, &chars, &standing.weights);
        let doubtful = parts
            .iter()
            .filter_map(|part| match *part {
                Part::Run { start, end, before, holds } => {
                    let worded = chars[start.min(chars.len())..end.min(chars.len())].iter().any(|c| *c == '\n' || (*c != OBJECT_CHAR && !c.is_whitespace()));
                    let placed = standing.placed.iter().skip(before).take(holds).any(|placed| *placed);
                    Some(!worded && !placed)
                }
                Part::Block(_) => None,
            })
            .collect();
        Some(Layout { parts, children, objects: standing.objects.clone(), doubtful })
    }

    /// What the walk through the pieces finds inside `n`: its children, or
    /// for a block that holds runs, its runs and the blocks inside it. A run
    /// holds nothing.
    pub(in crate::provider) async fn reading_children(&self, n: &NodeId) -> AxResult<Vec<NodeId>> {
        if run_of(n).is_some() {
            return Ok(Vec::new());
        }
        // The children are asked for once: they are the answer where the block holds no runs.
        let (text, children) = tokio::join!(self.whole_text(n, RUN_TEXT), self.children(n));
        let children = children?;
        let Some((text, cut)) = text else { return Ok(children) };
        // What `layout_from` says at once, said before the children are handed to it.
        if cut || children.is_empty() || children.len() > MAX_RUN_CHILDREN {
            return Ok(children);
        }
        Ok(match self.layout_from(&text, cut, children.clone()).await {
            Some(layout) => layout.reading(n),
            None => children,
        })
    }

    /// The stretch of its block that the run `n` is: the block, where the
    /// run starts and ends in its text, and the placeholders before it.
    /// `None` when the block holds no such run (any more).
    pub(in crate::provider) async fn run_part(&self, n: &NodeId) -> Option<(NodeId, usize, usize, usize)> {
        let (block, k) = run_of(n)?;
        let layout = self.layout_of(&block).await?;
        let found = layout.runs().nth(k).map(|(part, _)| part);
        let Some(Part::Run { start, end, before, .. }) = found else { return None };
        Some((block, start, end, before))
    }

    /// The text of the run `n`: its stretch of the text of its block.
    pub(in crate::provider) async fn run_text(&self, n: &NodeId) -> Option<(String, bool)> {
        let (block, start, end, _) = self.run_part(n).await?;
        let (text, _) = self.whole_text(&block, RUN_TEXT).await?;
        Some((text.chars().skip(start).take(end - start).collect(), false))
    }

    /// Whether the run `n` has anything to read. One with a word of its
    /// block has, and one with a link, a control or a picture in its line.
    /// Any other is read to know: the objects in its line may all be
    /// without text and name and keep no place (a meter, a box that is only
    /// drawn), and a line of those is none to stop at. A run that cannot be
    /// read now is left to say so when it is read.
    pub(in crate::provider) async fn run_reads(&self, n: &NodeId) -> bool {
        !in_doubt(n) || !matches!(self.flat_piece(n).await, Ok(piece) if piece.text.trim().is_empty())
    }

    /// Where the run `n` starts among the children of its block, for its
    /// position in the document: the number of the first child after the
    /// block before it. What it holds comes after that, and the block after
    /// it after all of it.
    pub(in crate::provider) async fn run_place(&self, n: &NodeId) -> AxResult<usize> {
        let (block, k) = run_of(n).ok_or(AxError::Gone)?;
        let layout = self.layout_of(&block).await.ok_or(AxError::Gone)?;
        let first = layout.runs().nth(k).map(|(_, first)| first);
        first.ok_or(AxError::Gone)
    }

    /// The run of `block` that starts at its child number `first` (see
    /// [`Self::run_place`]), when there is one.
    pub(in crate::provider) async fn run_starting(&self, block: &NodeId, first: usize) -> AxResult<Option<NodeId>> {
        let Some(layout) = self.layout_of(block).await else { return Ok(None) };
        let k = layout.runs().position(|(_, at)| at == first);
        Ok(k.map(|k| layout.run(block, k)))
    }

    /// The run that the first object of `lineage` (objects with their
    /// parents, nearest first) lies inside, as the walk comes to it: a run
    /// of the block around it. A link right inside a block that holds runs
    /// is in one of them, and so is what is in an object the page shows in
    /// that line; a paragraph is a block of its own, in no run.
    pub(in crate::provider) async fn run_holding(&self, lineage: &[(NodeId, NodeId)]) -> Option<NodeId> {
        let mut found = None;
        for (child, parent) in lineage {
            if run_of(child).is_some() {
                return Some(child.clone());
            }
            let Ok(role) = self.raw_role(child).await else { return found };
            if self.is_own_block(child, role).await {
                return found;
            }
            match self.layout_of(parent).await {
                Some(layout) => {
                    let at = layout.children.iter().position(|c| c == child)?;
                    found = Some(layout.run(parent, layout.run_holding(at)?));
                }
                // The walk goes through what `parent` holds, one after the other.
                None if found.is_some() => return found,
                None => {}
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: char = OBJECT_CHAR;

    #[test]
    fn a_block_with_words_and_blocks_holds_a_run_on_each_side_of_its_blocks() {
        let text = format!("Text right here.{P}More after it.");
        assert_eq!(
            parts(&text, &[true]),
            Some(vec![Part::Run { start: 0, end: 16, before: 0, holds: 0 }, Part::Block(0), Part::Run { start: 17, end: 31, before: 1, holds: 0 }])
        );
        // A link inside a run stays inside it; white space between two blocks is no run.
        let text = format!("See {P} here.{P} {P}");
        assert_eq!(
            parts(&text, &[false, true, true]),
            Some(vec![Part::Run { start: 0, end: 11, before: 0, holds: 1 }, Part::Block(1), Part::Block(2)])
        );
        // A block that starts with a block, and ends with text.
        let text = format!("{P}Last.");
        assert_eq!(parts(&text, &[true]), Some(vec![Part::Block(0), Part::Run { start: 1, end: 6, before: 1, holds: 0 }]));
    }

    #[test]
    fn text_without_blocks_and_blocks_without_anything_between_them_hold_no_run() {
        assert_eq!(parts(&format!("A {P} link."), &[false]), None);
        assert_eq!(parts(&format!("{P} {P}"), &[true, true]), None);
        assert_eq!(parts("Plain text.", &[]), None);
    }

    #[test]
    fn a_row_of_links_between_blocks_is_a_run_without_a_word_of_the_block_s_own() {
        // Two links, a paragraph, a link: the links before the paragraph are one run, the one after it another.
        let text = format!("{P} {P}{P}{P}");
        assert_eq!(
            parts(&text, &[false, false, true, false]),
            Some(vec![Part::Run { start: 0, end: 3, before: 0, holds: 2 }, Part::Block(2), Part::Run { start: 4, end: 5, before: 3, holds: 1 }])
        );
        // A link and a block.
        assert_eq!(parts(&format!("{P} {P}"), &[true, false]), Some(vec![Part::Block(0), Part::Run { start: 1, end: 3, before: 1, holds: 1 }]));
    }

    #[test]
    fn a_run_is_known_by_its_block_and_its_number_and_the_bus_by_the_block() {
        let block = NodeId::new(":1.5", "/org/a11y/atspi/accessible/12", 3);
        let run = run_node(&block, 2);
        assert_eq!(run_of(&run), Some((block.clone(), 2)));
        assert_eq!(run_of(&block), None);
        assert_eq!(crate::calls::bus_path(&run.path), "/org/a11y/atspi/accessible/12");
        assert_eq!(crate::calls::bus_path(&block.path), &*block.path);
    }

    #[test]
    fn a_layout_reads_its_runs_and_blocks_and_tells_which_run_holds_a_child() {
        let block = NodeId::new(":1.5", "/b", 0);
        let child = |n: u32| NodeId::new(":1.5", format!("/c/{n}"), 0);
        // Chromium's children: text, a link, text, a paragraph, text. The
        // placeholders are the link (0) and the paragraph (1).
        let text = format!("Text with {OBJECT_CHAR} in it.{OBJECT_CHAR}After.");
        let mut layout = Layout {
            parts: parts(&text, &[false, true]).unwrap(),
            children: (0..5).map(child).collect(),
            objects: vec![1, 3],
            doubtful: vec![false, false],
        };
        assert_eq!(layout.reading(&block), vec![run_node(&block, 0), child(3), run_node(&block, 1)]);
        assert_eq!(layout.runs().map(|(_, first)| first).collect::<Vec<_>>(), [0, 4]);
        // The text before the link, the link and the text after it are in the first run; the text after the paragraph in the second.
        assert_eq!([0, 1, 2, 4].map(|c| layout.run_holding(c)), [Some(0), Some(0), Some(0), Some(1)]);
        // The paragraph is in none.
        assert_eq!(layout.run_holding(3), None);
        // A run that may hold nothing to read is known as one, and is the same run of the same block.
        layout.doubtful[1] = true;
        let doubted = layout.reading(&block)[2].clone();
        assert!(in_doubt(&doubted) && !in_doubt(&run_node(&block, 1)) && !in_doubt(&block));
        assert_eq!(run_of(&doubted), Some((block.clone(), 1)));
        assert_eq!(crate::calls::bus_path(&doubted.path), "/b");
    }
}
