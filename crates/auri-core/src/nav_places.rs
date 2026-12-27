//! Where elements of a document are, asked for while the place of the
//! reading among them is found by halving.
//!
//! Each look of the halving asks where one element is, and that is a walk
//! from the element up to the document: one look after the other, a long
//! list costs as many walks one after the other. The halving goes on to one
//! of two elements after each look, and which one depends on the answer;
//! both are asked along with the look, so that the next look is answered by
//! the time it is made. The halving waits only for the answers it uses, and
//! makes the same looks in the same order as it would one by one: it comes
//! to the same element.

use auri_ax::{AxError, AxResult, NodeId, Provider};
use futures_util::stream::{FuturesUnordered, StreamExt};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;

type Asking<'a> = Pin<Box<dyn Future<Output = (usize, AxResult<Vec<i32>>)> + Send + 'a>>;

/// The places of the elements of `found` in `document`, by their index,
/// for the time of one search: nothing is kept after it.
pub(super) struct Places<'a, P: Provider> {
    provider: &'a P,
    document: &'a NodeId,
    found: &'a [NodeId],
    known: HashMap<usize, AxResult<Vec<i32>>>,
    asked: HashSet<usize>,
    asking: FuturesUnordered<Asking<'a>>,
}

impl<'a, P: Provider> Places<'a, P> {
    pub(super) fn new(provider: &'a P, document: &'a NodeId, found: &'a [NodeId]) -> Self {
        Places { provider, document, found, known: HashMap::new(), asked: HashSet::new(), asking: FuturesUnordered::new() }
    }

    /// Ask where the element at `index` is, unless that was asked already.
    fn ask(&mut self, index: usize) {
        if index < self.found.len() && self.asked.insert(index) {
            let (provider, document, node) = (self.provider, self.document, &self.found[index]);
            self.asking.push(Box::pin(async move { (index, provider.position(node, document).await) }));
        }
    }

    /// Ask for the look of the halving between `low` and `high`, and for the
    /// two looks it may make after it.
    fn ask_halving(&mut self, low: usize, high: usize) {
        if low >= high {
            return;
        }
        let middle = (low + high) / 2;
        self.ask(middle);
        if low < middle {
            self.ask((low + middle) / 2);
        }
        if middle + 1 < high {
            self.ask((middle + 1 + high) / 2);
        }
    }

    /// The first look of the halving between `low` and `high`, asked and
    /// waited for. Meant to be waited for along with something else.
    pub(super) async fn first_look(&mut self, low: usize, high: usize) {
        if low < high {
            self.at((low + high) / 2, low, high).await;
        }
    }

    /// Where the element at `index` is. `index` is the look of the halving
    /// between `low` and `high`: what that halving may look at next is asked
    /// along with it. A search that looks at one element only passes
    /// `index, index + 1`.
    pub(super) async fn at(&mut self, index: usize, low: usize, high: usize) -> &AxResult<Vec<i32>> {
        if !self.known.contains_key(&index) {
            self.ask_halving(low, high);
            self.ask(index);
            while !self.known.contains_key(&index) {
                let Some((asked, answer)) = self.asking.next().await else { break };
                self.known.insert(asked, answer);
            }
        }
        // An element that is not in the list is nowhere.
        self.known.entry(index).or_insert(Err(AxError::Gone))
    }
}
