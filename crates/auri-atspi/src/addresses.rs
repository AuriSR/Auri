//! Where a page is, where its links lead, and the object at a place of a
//! document given as the index of each object in its parent.

use super::*;

const IFACE_DOCUMENT: &str = "org.a11y.atspi.Document";

/// True for the document attribute that holds the address of the page:
/// Firefox calls it `DocURL`, Chromium `URI`.
fn is_address(key: &str) -> bool {
    key == "DocURL" || key == "URI"
}

/// Levels followed down at most.
const MAX_DEPTH: usize = 64;

impl AtspiProvider {
    /// The address of the page a document shows: one question.
    pub(in crate::provider) async fn address_of(&self, document: &NodeId) -> AxResult<Option<String>> {
        let attributes: HashMap<String, String> = self.caller.call(&document.app, &document.path, IFACE_DOCUMENT, "GetAttributes", &()).await?;
        Ok(attributes.into_iter().find(|(key, _)| is_address(key)).map(|(_, value)| value).filter(|value| !value.trim().is_empty()))
    }

    /// Where a link leads, through the hyperlink interface: one question.
    pub(in crate::provider) async fn link_address(&self, node: &NodeId) -> AxResult<Option<String>> {
        let uri: String = self.caller.call(&node.app, &node.path, IFACE_HYPERLINK, "GetURI", &(0i32,)).await?;
        Ok(Some(uri).filter(|uri| !uri.trim().is_empty()))
    }

    /// The object at `position` in `document`, one question for each level
    /// (from the copy of the page when it may answer), as far down as there
    /// are children: the deepest object reached, all of it within one bound.
    pub(in crate::provider) async fn object_at(&self, document: &NodeId, position: &[i32]) -> AxResult<NodeId> {
        // Each level is `2 * index + 1` for a child, `2 * index` for the run
        // of a block that starts at its child `index` (see `path_in`).
        let walk = descend(document.clone(), position, |n, index| async move {
            match index {
                ..0 => Ok(None),
                odd if odd % 2 == 1 => self.child_at(&n, odd / 2).await,
                even => self.run_starting(&n, usize::try_from(even / 2).unwrap_or(0)).await,
            }
        });
        tokio::time::timeout(self.caller.timeout * WALK_DEADLINES, walk).await.map_err(|_| AxError::Unresponsive)?
    }
}

/// From `top` down by `position`, one level at a time, `child` giving the
/// child of an object at an index: the deepest object reached that is still
/// there. An object found gone is not that: the one it was found in is,
/// and `top` gone is gone.
async fn descend<F, A>(top: NodeId, position: &[i32], child: F) -> AxResult<NodeId>
where
    F: Fn(NodeId, i32) -> A,
    A: std::future::Future<Output = AxResult<Option<NodeId>>>,
{
    let mut reached = top;
    let mut above: Option<NodeId> = None;
    for index in position.iter().take(MAX_DEPTH) {
        match child(reached.clone(), *index).await {
            Ok(Some(next)) => above = Some(std::mem::replace(&mut reached, next)),
            // The page has fewer children there now.
            Ok(None) => break,
            Err(AxError::Gone) => return above.ok_or(AxError::Gone),
            Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            // Children it cannot be asked for: it is as deep as this goes.
            Err(_) => break,
        }
    }
    Ok(reached)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(n: u32) -> NodeId {
        NodeId::new(":1.1", format!("/o/{n}"), 0)
    }

    /// The document 0 with the child 1, which has the children 10 and 11;
    /// 11 has the child 110. `gone`: the objects that are gone.
    async fn reached(position: &[i32], gone: &[u32]) -> AxResult<NodeId> {
        let child = |n: NodeId, index: i32| {
            let at: u32 = n.path.rsplit('/').next().and_then(|t| t.parse().ok()).unwrap_or(0);
            let answer = if gone.contains(&at) {
                Err(AxError::Gone)
            } else {
                let children: &[u32] = match at {
                    0 => &[1],
                    1 => &[10, 11],
                    11 => &[110],
                    _ => &[],
                };
                Ok(usize::try_from(index).ok().and_then(|i| children.get(i)).map(|c| object(*c)))
            };
            async move { answer }
        };
        descend(object(0), position, child).await
    }

    #[tokio::test]
    async fn the_object_at_a_place_is_the_deepest_that_is_still_there() {
        assert_eq!(reached(&[0, 1, 0], &[]).await, Ok(object(110)));
        // The page has fewer children there now.
        assert_eq!(reached(&[0, 5, 0], &[]).await, Ok(object(1)));
        assert_eq!(reached(&[], &[]).await, Ok(object(0)));
        // An object that went away is not handed out: the one it was in is.
        assert_eq!(reached(&[0, 1, 0], &[11]).await, Ok(object(1)));
        assert_eq!(reached(&[0], &[0]).await, Err(AxError::Gone));
    }

    #[test]
    fn the_address_is_found_under_the_name_each_browser_gives_it() {
        assert!(is_address("DocURL"));
        assert!(is_address("URI"));
        assert!(!is_address("Title"));
        assert!(!is_address("MimeType"));
    }
}
