//! What one walk through the pieces of a document was told already.
//!
//! A step from one piece to the next asks the same objects the same things
//! from several places: what an object above the start is, then what is
//! beside the start among what that object holds. Each answer is kept for
//! the length of the one walk, and asked of the application once. A browser
//! answers on its main thread, one question after the other, and the list of
//! what a large object holds is its slowest answer (40 ms for the 2,000
//! children of one object in Chromium, where a small answer takes 0.3 ms).
//!
//! The text of a piece is put together the same way, and a run of a block
//! (see `runs`) asks how its block is laid out for itself, for its text and
//! for every object in it: the block is asked once.
//!
//! Nothing outlives the walk: the next one asks anew. Only answers are kept,
//! never that the application gave none.

use auri_ax::NodeId;
use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;

#[derive(Default)]
struct Told {
    roles: HashMap<NodeId, u32>,
    children: HashMap<NodeId, Vec<NodeId>>,
    /// All the text of an object, before it is cut to what the asker reads.
    texts: HashMap<NodeId, String>,
    /// How many objects an object lists inside it, where that was asked without the list.
    counts: HashMap<NodeId, usize>,
    attributes: HashMap<NodeId, HashMap<String, String>>,
}

tokio::task_local! {
    static TOLD: RefCell<Told>;
}

/// Run `walk`, keeping what it is told for as long as it runs. A walk inside
/// a walk shares what the outer one was told.
pub(super) async fn remembering<T>(walk: impl Future<Output = T>) -> T {
    if TOLD.try_with(|_| ()).is_ok() {
        return walk.await;
    }
    TOLD.scope(RefCell::default(), walk).await
}

fn told<T>(read: impl FnOnce(&Told) -> Option<T>) -> Option<T> {
    TOLD.try_with(|t| read(&t.borrow())).ok().flatten()
}

fn keep(write: impl FnOnce(&mut Told)) {
    let _ = TOLD.try_with(|t| write(&mut t.borrow_mut()));
}

pub(super) fn role(n: &NodeId) -> Option<u32> {
    told(|t| t.roles.get(n).copied())
}

pub(super) fn keep_role(n: &NodeId, role: u32) {
    keep(|t| {
        t.roles.insert(n.clone(), role);
    });
}

pub(super) fn children(n: &NodeId) -> Option<Vec<NodeId>> {
    told(|t| t.children.get(n).cloned())
}

pub(super) fn keep_children(n: &NodeId, children: &[NodeId]) {
    keep(|t| {
        t.children.insert(n.clone(), children.to_vec());
    });
}

pub(super) fn text(n: &NodeId) -> Option<String> {
    told(|t| t.texts.get(n).cloned())
}

pub(super) fn keep_text(n: &NodeId, text: &str) {
    keep(|t| {
        t.texts.insert(n.clone(), text.to_string());
    });
}

/// How many objects `n` lists inside it, when this walk asked.
pub(super) fn count(n: &NodeId) -> Option<usize> {
    told(|t| t.counts.get(n).copied())
}

pub(super) fn keep_count(n: &NodeId, count: usize) {
    keep(|t| {
        t.counts.insert(n.clone(), count);
    });
}

pub(super) fn attributes(n: &NodeId) -> Option<HashMap<String, String>> {
    told(|t| t.attributes.get(n).cloned())
}

pub(super) fn keep_attributes(n: &NodeId, attributes: &HashMap<String, String>) {
    keep(|t| {
        t.attributes.insert(n.clone(), attributes.clone());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(path: &str) -> NodeId {
        NodeId { app: ":1.1".into(), path: path.into(), generation: 0 }
    }

    #[tokio::test]
    async fn an_answer_is_kept_for_the_walk_and_not_after_it() {
        let n = node("/a");
        // Outside a walk nothing is kept.
        keep_role(&n, 7);
        assert_eq!(role(&n), None);
        remembering(async {
            assert_eq!(role(&n), None);
            keep_role(&n, 7);
            keep_children(&n, &[node("/b")]);
            keep_text(&n, "words");
            keep_count(&n, 3);
            // Across a wait, and in a walk inside the walk.
            tokio::task::yield_now().await;
            remembering(async {
                assert_eq!(role(&n), Some(7));
                assert_eq!(children(&n), Some(vec![node("/b")]));
                assert_eq!(text(&n).as_deref(), Some("words"));
                assert_eq!(count(&n), Some(3));
                assert_eq!(role(&node("/b")), None);
            })
            .await;
            assert_eq!(role(&n), Some(7), "the walk inside did not end what the outer one keeps");
        })
        .await;
        assert_eq!(role(&n), None);
        remembering(async { assert_eq!(children(&n), None, "the next walk asks anew") }).await;
    }
}
