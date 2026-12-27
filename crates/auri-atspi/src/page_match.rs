//! What the copy of a page does with all of a part of it: the collection
//! query (the objects that answer a rule, in the order of the document, as
//! the collection interface of the platform answers it), and marking all of
//! a part as changed.

use super::*;

/// A question for the objects of a document, as the collection interface asks it.
pub(in crate::provider) struct Rule<'a> {
    /// Any of these roles; any role at all when there are none.
    pub roles: &'a [u32],
    /// All of these states.
    pub states: &'a [u32],
    /// Any of these attributes with this value; none asked for when there are none.
    pub attributes: &'a [(&'a str, &'a str)],
}

impl Rule<'_> {
    /// True when an object of this role, these state words and these
    /// attributes (looked up only when asked for) answers the question as
    /// the platform decides it: role and state numbers past the ends of its
    /// sets are left out, and attribute names and values are compared
    /// regardless of case.
    pub(super) fn admits<'f>(&self, role: u32, states: &[u32], attributes: impl FnOnce() -> Option<&'f HashMap<String, String>>) -> bool {
        let mut roles = self.roles.iter().filter(|r| **r < 128).peekable();
        let role = roles.peek().is_none() || roles.any(|r| *r == role);
        let has = |s: u32| states.get((s / 32) as usize).is_some_and(|word| word & (1 << (s % 32)) != 0);
        let states = self.states.iter().filter(|s| **s < 64).all(|s| has(*s));
        let attributes = self.attributes.is_empty()
            || attributes().is_some_and(|attributes| {
                self.attributes
                    .iter()
                    .any(|(k, v)| attributes.iter().any(|(name, value)| name.eq_ignore_ascii_case(k) && value.eq_ignore_ascii_case(v)))
            });
        role && states && attributes
    }
}

/// One object in the order of the document, with what a question asks of it.
pub(super) struct Placed {
    node: NodeId,
    role: u32,
    states: [u32; 2],
}

/// The first `count` of `found`; all of them for 0.
fn first(found: impl Iterator<Item = NodeId>, count: usize) -> Vec<NodeId> {
    if count == 0 {
        found.collect()
    } else {
        found.take(count).collect()
    }
}

/// Objects inside one container that are marked together at most. A larger
/// part of a page that changed is better copied again whole.
const MAX_SUBTREE: usize = 2000;

impl Page {
    /// Every object the copy holds inside the object at `path` changed.
    /// Chromium reports that the children of a container changed, and
    /// nothing of what a script changed deeper inside it at the same time
    /// (a page that goes from offline to online renders a part of itself
    /// anew), so all of the part is copied again, as NVDA's buffer renders a
    /// changed part anew. Once per container until a refresh begins: a list
    /// that is filled reports once for each item. False when the part holds
    /// more than `MAX_SUBTREE` objects: nothing is marked, and the page is
    /// to be copied again.
    pub fn changed_within(&mut self, path: &str) -> bool {
        if !self.deep_marked.insert(path.into()) {
            return true;
        }
        let mut found: Vec<Arc<str>> = Vec::new();
        let mut stack: Vec<Arc<str>> = self.objects.get(path).map(|e| e.facts.children.iter().map(|c| c.path.clone()).collect()).unwrap_or_default();
        while let Some(p) = stack.pop() {
            if found.len() >= MAX_SUBTREE {
                return false;
            }
            if let Some(e) = self.objects.get(&p) {
                stack.extend(e.facts.children.iter().map(|c| c.path.clone()));
                found.push(p);
            }
        }
        for p in found {
            self.changed(&p);
        }
        true
    }

    /// The objects inside `root` that answer `rule`, in the order of the
    /// document (each object before what is inside it, children in order),
    /// at most `count` of them (0: all). `None` when the copy cannot tell:
    /// something inside `root` is not held, or changed.
    pub fn matching(&mut self, root: &NodeId, rule: &Rule<'_>, count: usize) -> Option<Vec<NodeId>> {
        // Whether an object is on screen follows the scrolling of the page,
        // which is not reported: the copy cannot tell.
        if rule.states.contains(&SHOWING) {
            return None;
        }
        if *root != self.document {
            let inside = self.inside(root)?;
            let found = inside.into_iter().filter(|(_, f)| rule.admits(f.role, &f.states, || Some(&f.attributes))).map(|(n, _)| n.clone());
            return Some(first(found, count));
        }
        if self.order.is_none() {
            let word = |f: &Facts, i: usize| f.states.get(i).copied().unwrap_or(0);
            let order = self
                .inside(root)
                .map(|inside| inside.into_iter().map(|(n, f)| Placed { node: n.clone(), role: f.role, states: [word(f, 0), word(f, 1)] }).collect());
            self.order = Some(order);
        }
        let objects = &self.objects;
        let order = self.order.as_ref()?.as_ref()?;
        let found = order
            .iter()
            .filter(|p| rule.admits(p.role, &p.states, || objects.get(&*p.node.path).map(|e| &e.facts.attributes)))
            .map(|p| p.node.clone());
        Some(first(found, count))
    }

    /// The objects inside `root` in the order of the document, each with
    /// what the copy says of it. `None` when the copy cannot tell: something
    /// inside `root` is not held, or changed.
    fn inside(&self, root: &NodeId) -> Option<Vec<(&NodeId, &Facts)>> {
        let mut found = Vec::new();
        let mut stack: Vec<&NodeId> = self.facts(root)?.children.iter().rev().collect();
        while let Some(n) = stack.pop() {
            // A tree that goes round has more objects in it than the copy holds.
            if found.len() >= self.objects.len() {
                return None;
            }
            let f = self.facts(n)?;
            found.push((n, f));
            stack.extend(f.children.iter().rev());
        }
        Some(found)
    }
}
