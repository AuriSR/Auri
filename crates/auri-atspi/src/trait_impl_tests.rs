//! Tests of how the provider climbs from an object to the ones above it.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

fn id(n: u32) -> NodeId {
    NodeId::new(":1.1", format!("/o/{n}"), 0)
}

/// Objects and what each says its parent is. Every read is counted and
/// takes a millisecond, so that the time a climb takes is the number of
/// round trips it makes one after the other.
#[derive(Default)]
struct Tree {
    objects: HashMap<NodeId, AxResult<Snapshot>>,
    reads: AtomicUsize,
}

impl Tree {
    /// `links`: (object, its parent). The object without a parent is the application.
    fn of(links: &[(u32, Option<u32>)]) -> Self {
        let mut tree = Tree::default();
        for (object, parent) in links {
            let role = if parent.is_some() { Role::Panel } else { Role::Application };
            let read = Snapshot { node: Some(id(*object)), role: Some(role), parent: parent.map(id), ..Default::default() };
            tree.objects.insert(id(*object), Ok(read));
        }
        tree
    }

    async fn read(&self, n: NodeId) -> AxResult<Snapshot> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        tokio::time::sleep(Duration::from_millis(1)).await;
        self.objects.get(&n).cloned().unwrap_or(Err(AxError::Gone))
    }

    /// The objects above object 0, whose parent is object 1: which they
    /// are, how many round trips it took, and how many objects were read.
    async fn climbed(&self, expected: &[u32]) -> (AxResult<Vec<u32>>, u128, usize) {
        let expected: Vec<NodeId> = expected.iter().map(|n| id(*n)).collect();
        let (start, before) = (tokio::time::Instant::now(), self.reads.load(Ordering::Relaxed));
        let chain = climb(&id(0), Some(id(1)), &expected, |n| self.read(n)).await;
        let tail = |s: &Snapshot| s.id().path.rsplit('/').next().and_then(|t| t.parse().ok()).unwrap_or(0);
        (chain.map(|c| c.iter().map(tail).collect()), start.elapsed().as_millis(), self.reads.load(Ordering::Relaxed) - before)
    }
}

/// 1 under 2 under 3 … under 9, which is the application.
fn nine_deep() -> Tree {
    let links: Vec<(u32, Option<u32>)> = (1..=9).map(|n| (n, (n < 9).then_some(n + 1))).collect();
    Tree::of(&links)
}

#[tokio::test(start_paused = true)]
async fn a_chain_nobody_expected_is_climbed_one_object_at_a_time() {
    let (chain, round_trips, reads) = nine_deep().climbed(&[]).await;
    assert_eq!(chain, Ok((1..=9).collect()));
    assert_eq!((round_trips, reads), (9, 9));
}

#[tokio::test(start_paused = true)]
async fn the_chain_found_last_is_read_a_few_at_a_time_and_gives_the_same_answer() {
    let expected: Vec<u32> = (1..=9).collect();
    let (chain, round_trips, reads) = nine_deep().climbed(&expected).await;
    assert_eq!(chain, Ok(expected.clone()));
    assert_eq!((round_trips, reads), (3, 9), "three at a time, and none read that is not in the chain");
    // Focus came from deeper in the same window: the chain is joined where it is met.
    let (chain, round_trips, _) = nine_deep().climbed(&[3, 4, 5, 6, 7, 8, 9]).await;
    assert_eq!(chain, Ok(expected));
    assert_eq!(round_trips, 5, "two that were not expected, then the rest three at a time");
}

#[tokio::test(start_paused = true)]
async fn an_object_read_ahead_counts_only_when_the_one_below_names_it() {
    // Expected 1, 2, 3, 4; but 1 is under 7 now, and 7 is under 3.
    let tree = Tree::of(&[(1, Some(7)), (7, Some(3)), (2, Some(3)), (3, Some(4)), (4, None)]);
    let (chain, round_trips, reads) = tree.climbed(&[1, 2, 3, 4]).await;
    assert_eq!(chain, Ok(vec![1, 7, 3, 4]), "what the objects say now, not what was expected");
    assert_eq!((round_trips, reads), (3, 6));
}

#[tokio::test(start_paused = true)]
async fn a_climb_ends_where_it_would_have_ended_one_by_one() {
    // An object that cannot be read ends the chain below it.
    let mut tree = nine_deep();
    tree.objects.insert(id(3), Ok(Snapshot { node: Some(id(3)), ..Default::default() }));
    assert_eq!(tree.climbed(&[1, 2, 3, 4, 5]).await.0, Ok(vec![1, 2]));
    tree.objects.insert(id(3), Err(AxError::Gone));
    assert_eq!(tree.climbed(&[1, 2, 3, 4, 5]).await.0, Ok(vec![1, 2]));
    // An application that does not answer for an object of the chain is not answering.
    tree.objects.insert(id(3), Err(AxError::Unresponsive));
    assert_eq!(tree.climbed(&[1, 2, 3, 4, 5]).await.0, Err(AxError::Unresponsive));
    assert_eq!(tree.climbed(&[]).await.0, Err(AxError::Unresponsive));
    // No answer for an object that was only expected, and is not above this one, is nothing.
    let mut tree = Tree::of(&[(1, Some(5)), (5, None)]);
    tree.objects.insert(id(2), Err(AxError::Unresponsive));
    assert_eq!(tree.climbed(&[1, 2, 3]).await.0, Ok(vec![1, 5]));
}

#[tokio::test(start_paused = true)]
async fn a_tree_that_goes_round_does_not_keep_the_climb_going() {
    // 1 under 2 under 1 again; and an object that is said to be above itself.
    let round = Tree::of(&[(1, Some(2)), (2, Some(1))]);
    assert_eq!(round.climbed(&[1, 2, 1, 2]).await.0, Ok(vec![1, 2]));
    let own = Tree::of(&[(1, Some(0)), (0, Some(1))]);
    assert_eq!(own.climbed(&[]).await.0, Ok(vec![1]));
}
