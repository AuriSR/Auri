//! Climbing from an object to the objects above it, several read at once
//! where the last climb says which come next.

use super::*;

/// Objects above an object that are read at most.
const MAX_ANCESTORS: usize = 64;
/// Objects read together while climbing: the one the climb has come to and
/// the next two it is expected to come to. Reading one object is seven
/// calls at once: three objects are about twenty calls, and the details
/// and the text of the focused object are asked meanwhile. Each call has
/// its own deadline, counted while the application answers the calls sent
/// before it: more at once would ask a slow application for more than it
/// answers within one deadline.
const CLIMB_AHEAD: usize = 3;

/// The objects above `node`, nearest first, from `first` up to the
/// application. Each is read with `read`, and says which one is next.
///
/// Read one after the other, that is a round trip for every level. Focus
/// mostly moves between objects that have the same objects above them, so
/// the chain that was found last (`expected`) says what the next levels will
/// probably be: when the climb comes to an object of that chain, the few
/// that followed it are read in the same round trip. Nothing of the old
/// chain is believed. Every object is read now, and one that was read ahead
/// counts only when the object below it names it as its parent; otherwise
/// it is dropped and the climb goes on as it would have without it.
async fn climb<R, F>(node: &NodeId, first: Option<NodeId>, expected: &[NodeId], read: R) -> AxResult<Vec<Snapshot>>
where
    R: Fn(NodeId) -> F,
    F: std::future::Future<Output = AxResult<Snapshot>>,
{
    let mut next = first;
    let mut out: Vec<Snapshot> = Vec::new();
    // What was read ahead and has not been come to yet, lowest first.
    let mut ahead: VecDeque<(NodeId, AxResult<Snapshot>)> = VecDeque::new();
    while let Some(p) = next {
        // Inconsistent trees must never loop.
        if out.len() >= MAX_ANCESTORS || &p == node || out.iter().any(|s| s.node.as_ref() == Some(&p)) {
            break;
        }
        let answer = match ahead.pop_front() {
            Some((predicted, answer)) if predicted == p => answer,
            _ => {
                ahead.clear();
                let above: &[NodeId] = match expected.iter().position(|e| *e == p) {
                    Some(at) => &expected[at + 1..expected.len().min(at + CLIMB_AHEAD)],
                    None => &[],
                };
                let mut answers = join_all(std::iter::once(&p).chain(above).map(|n| read(n.clone()))).await.into_iter();
                let own = answers.next().unwrap_or(Err(AxError::Gone));
                ahead.extend(above.iter().cloned().zip(answers));
                own
            }
        };
        match answer {
            Ok(s) if !s.is_unreadable() => {
                next = s.parent.clone();
                let top = s.role() == Role::Application;
                out.push(s);
                if top {
                    break;
                }
            }
            Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            _ => break,
        }
    }
    Ok(out)
}

impl AtspiProvider {
    /// The objects above `node`, whose parent is `parent`. The chain is
    /// remembered as identities only, to say which objects the next climb
    /// may read together (see [`climb`]).
    pub(super) async fn chain_above(&self, node: &NodeId, parent: Option<NodeId>) -> AxResult<Vec<Snapshot>> {
        let expected = self.last_chain.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        // The body of an edited page stands for the page.
        let parent = self.above_edited_page(node).or(parent);
        let chain = climb(node, parent, &expected, |n| async move { self.read(&n).await }).await?;
        if !chain.is_empty() {
            *self.last_chain.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = chain.iter().filter_map(|s| s.node.clone()).collect();
        }
        Ok(chain)
    }
}

#[cfg(test)]
#[path = "trait_impl_tests.rs"]
mod tests;
