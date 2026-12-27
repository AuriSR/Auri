//! The elements of a kind a single key moves among: asked of the document,
//! and kept for the same key again.

use super::*;
use auri_ax::AxResult;

/// How long the elements a single key was told of answer the same key again.
const FOUND_AGAIN: Duration = Duration::from_millis(800);

/// What the single key pressed last was told: the elements of a kind in a document, and when.
pub(in crate::core) struct FoundBefore {
    document: NodeId,
    asked: Target,
    elements: Vec<NodeId>,
    /// Some of them may be none of the kind (see [`Provider::find_likely`]).
    likely: bool,
    at: Tick,
}

impl<P: Provider> Core<P> {
    /// The element of a kind after or before the reading position. An error
    /// is that of the document, which cannot be searched; what the picking
    /// came to is inside.
    pub(super) async fn next_of_kind(&mut self, document: &NodeId, asked: Target, forward: bool) -> AxResult<AxResult<Option<NodeId>>> {
        // The same key again within a moment (a user going through the
        // headings) picks from what the key before was told: a browser
        // looks through all of a page for the answer, 50 ms for one of
        // 15,000 objects. Only an element that is still there is taken from
        // it, and never that there is none.
        let again = self.browse.found.take().filter(|f| f.document == *document && f.asked == asked && f.at.elapsed() < FOUND_AGAIN);
        if let Some(again) = again {
            if let Ok(Some(node)) = self.pick(document, &again.elements, forward).await {
                let (there, one) = tokio::join!(self.provider.snapshot(&node), self.is_of_kind(&node, asked, again.likely));
                if one && there.is_ok_and(|s| !s.is_unreadable()) {
                    self.browse.found = Some(again);
                    return Ok(Ok(Some(node)));
                }
            }
        }
        // Where only a question to each element tells whether it is one, the
        // one that is gone to is asked. When it is none, every one of them is.
        if let Some(elements) = self.provider.find_likely(document, asked).await? {
            let at = Tick::now();
            let picked = self.pick(document, &elements, forward).await;
            let one = match &picked {
                Ok(Some(node)) => self.is_of_kind(node, asked, true).await,
                _ => true,
            };
            if one {
                self.browse.found = Some(FoundBefore { document: document.clone(), asked, elements, likely: true, at });
                return Ok(picked);
            }
        }
        let elements = self.provider.find_all(document, asked).await?;
        let at = Tick::now();
        let picked = self.pick(document, &elements, forward).await;
        self.browse.found = Some(FoundBefore { document: document.clone(), asked, elements, likely: false, at });
        Ok(picked)
    }

    /// Whether an element found is of the kind: asked only of what is `likely` to be.
    async fn is_of_kind(&self, node: &NodeId, asked: Target, likely: bool) -> bool {
        !likely || self.provider.is_of_kind(node, asked).await == Ok(true)
    }
}
