//! An object of a copy with words of its own beside blocks it holds (`<li>Fruits<ul>…</ul></li>`, `<div>Intro<p>…`):
//! its words, each stretch of them between two blocks with the objects in their line, become an object of their own
//! (a run, a paragraph), as the bus provider reads the runs of such an object. Browse mode reads pieces: without
//! this, the words of an object read by what is inside it would never be read.

use crate::wine_document::{Item, Page};
use auri_ax::{NodeId, Role, StateSet, OBJECT_CHAR};
use std::collections::HashMap;

/// Objects within each other gone into, one in another, at most: a copy read is no deeper than the host makes one
/// (`wine_document::parse`), with a run between each two; what is deeper still is put after the rest, on its own,
/// so that no copy runs out of the stack.
const MOST_NESTED: usize = 160;

/// The copy with the words of each object that holds blocks beside them in runs of their own, named by `name`.
pub fn runs_apart(page: &mut Page, mut name: impl FnMut() -> NodeId) {
    if !(0..page.items.len()).any(|at| needs_runs(&page.items, at)) {
        return;
    }
    let old = std::mem::take(&mut page.items);
    let mut made = Made { old: &old, new: Vec::with_capacity(old.len() + 8), seen: vec![false; old.len()], name: &mut name, depth: 0 };
    for (at, item) in old.iter().enumerate() {
        if !made.seen[at] {
            made.visit(at, None, item.offset);
        }
    }
    let new = made.new;
    page.index = new.iter().enumerate().map(|(at, item)| (item.id.clone(), at)).collect();
    page.items = new;
}

fn has_words(text: &[char]) -> bool {
    text.iter().any(|c| *c != OBJECT_CHAR && !c.is_whitespace())
}

fn needs_runs(items: &[Item], at: usize) -> bool {
    let item = &items[at];
    has_words(&item.text) && item.children.iter().any(|&c| apart(items, c))
}

/// Whether an object inside another stands apart from its words: a block, or what holds blocks (a frame with its
/// document), which is read by what is inside it and is in no line.
fn apart(items: &[Item], at: usize) -> bool {
    use crate::wine_pieces::is_block;
    is_block(items[at].role) || items[at].children.iter().any(|&c| is_block(items[c].role))
}

struct Made<'a, F> {
    old: &'a [Item],
    new: Vec<Item>,
    seen: Vec<bool>,
    name: &'a mut F,
    /// How deep within each other the object being put is.
    depth: usize,
}

/// A stretch of an object's text between two blocks, and the objects in it with where they stand in it.
#[derive(Default)]
struct Run {
    text: Vec<char>,
    units: u32,
    inline: Vec<(usize, u32)>,
}

impl<F: FnMut() -> NodeId> Made<'_, F> {
    /// The object `at` of the old copy and what is inside it, put in the new one; its place there.
    fn visit(&mut self, at: usize, parent: Option<usize>, offset: Option<u32>) -> usize {
        self.seen[at] = true;
        let me = self.new.len();
        self.new.push(Item { parent, offset, children: Vec::new(), ..self.old[at].clone() });
        if self.depth < MOST_NESTED {
            self.depth += 1;
            self.visit_inside(at, me);
            self.depth -= 1;
        }
        me
    }

    /// What is inside the object `at` of the old copy, put in the new one inside the object `me`.
    fn visit_inside(&mut self, at: usize, me: usize) {
        let old = self.old;
        if !needs_runs(old, at) {
            for &c in &old[at].children {
                if !self.seen[c] {
                    let k = self.visit(c, Some(me), old[c].offset);
                    self.new[me].children.push(k);
                }
            }
            return;
        }
        let by_offset: HashMap<u32, usize> = old[at].children.iter().rev().filter_map(|&c| old[c].offset.map(|o| (o, c))).collect();
        let (mut text, mut units, mut run, mut unit) = (Vec::new(), 0u32, Run::default(), 0u32);
        for &c in &old[at].text {
            let child = (c == OBJECT_CHAR).then(|| by_offset.get(&unit).copied()).flatten().filter(|k| !self.seen[*k]);
            unit += c.len_utf16() as u32;
            match child {
                Some(k) if apart(old, k) => {
                    self.run_out(std::mem::take(&mut run), me, &mut text, &mut units);
                    text.push(OBJECT_CHAR);
                    let block = self.visit(k, Some(me), Some(units));
                    self.new[me].children.push(block);
                    units += 1;
                }
                Some(k) => {
                    self.seen[k] = true;
                    run.inline.push((k, run.units));
                    run.text.push(c);
                    run.units += 1;
                }
                None => {
                    run.text.push(c);
                    run.units += c.len_utf16() as u32;
                }
            }
        }
        self.run_out(run, me, &mut text, &mut units);
        self.new[me].text = text;
        // What is inside it and stands nowhere in its text: after the rest, as before.
        for &c in &old[at].children {
            if !self.seen[c] {
                let k = self.visit(c, Some(me), old[c].offset);
                self.new[me].children.push(k);
            }
        }
    }

    /// A run that says something put in its object (`parent`) as a paragraph of its own, with its objects in it.
    fn run_out(&mut self, run: Run, parent: usize, text: &mut Vec<char>, units: &mut u32) {
        if !has_words(&run.text) && run.inline.is_empty() {
            return;
        }
        let me = self.new.len();
        self.new.push(Item {
            id: (self.name)(),
            parent: Some(parent),
            children: Vec::new(),
            offset: Some(*units),
            role: Role::Paragraph,
            states: StateSet::default(),
            level: None,
            position: None,
            cell: None,
            name: String::new(),
            value: String::new(),
            description: String::new(),
            attributes: HashMap::new(),
            text: run.text,
            target: None,
            page_part: None,
            current: None,
        });
        self.new[parent].children.push(me);
        text.push(OBJECT_CHAR);
        *units += 1;
        for (k, offset) in run.inline {
            // Marked as seen when met in the text; put inside the run now, where it stands in it.
            self.seen[k] = false;
            let inside = self.visit(k, Some(me), Some(offset));
            self.new[me].children.push(inside);
        }
    }
}
