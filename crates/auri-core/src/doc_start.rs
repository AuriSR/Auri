//! What a key pressed is meant for where the reading was sent to something
//! as a whole: a heading, the item of a list, the cell of a table.

use super::*;

impl<P: Provider> Core<P> {
    /// What a key pressed at `node` is meant for, when the reading was sent
    /// to `node` as a whole (a heading, the item of a list, a cell, a list
    /// or a table) or is on the words of a heading: the object, its place
    /// and what was read of it.
    ///
    /// NVDA's keys put the caret at the start of what they go to, and Enter
    /// presses what stands there: a link or a control it starts with, or
    /// the link it lies in. Where it starts with words (a number before the
    /// title of a topic) NVDA clicks at its middle, and misses a link that
    /// is not there: the first link in it is followed instead, but where a
    /// click on the whole of it does something (a row that opens a message),
    /// that is what is meant. A control further in is not pressed: that may
    /// do more than lead somewhere.
    pub(in crate::core) async fn at_start_of(&self, node: &NodeId, subject: &Snapshot) -> Option<(NodeId, At, Snapshot)> {
        let document = self.browse.document.as_ref().filter(|d| *d != node)?;
        let role = subject.role();
        if is_said_in_line(role) {
            return None;
        }
        let (object, place) = match self.place_of_reading() {
            // On the words of a heading, come to by line or by character.
            Some(at) if role == Role::Heading && at.piece.node == *node => {
                let link = at.piece.inline.iter().find(|i| i.role == Role::Link && i.start >= at.offset)?;
                // Where it cannot be told, nothing is followed that may not be meant.
                if link.start > at.offset && self.provider.clicks(node).await.unwrap_or(true) {
                    return None;
                }
                (link.node.clone(), At { offset: link.start, piece: at.piece.clone() })
            }
            Some(_) => return None,
            // What holds pieces: what is at the start of the first one.
            None if holds_pieces(role) => match self.place_of(document, node).await {
                Ok(Some((at, false))) => (at.piece.object_at(at.offset), at),
                _ => return None,
            },
            None => {
                let whole = self.load(node).await.ok()?;
                let pressed = |i: &&Inline| is_said_in_line(i.role) && !is_marked_text(i.role);
                let start = whole.inline.iter().filter(|i| i.start == 0).filter(pressed);
                let (pictures, start): (Vec<&Inline>, Vec<&Inline>) = start.partition(|i| i.role == Role::Image);
                let link = || whole.inline.iter().find(|i| i.role == Role::Link);
                let found = start.first().copied().or_else(link).or_else(|| pictures.first().copied());
                match found.map(|i| (i.node.clone(), i.start)) {
                    Some((_, 1..)) if self.provider.clicks(node).await.unwrap_or(true) => return None,
                    Some((object, offset)) => (object, At { piece: whole, offset }),
                    // Nothing in it: it may lie inside a link itself.
                    None => match self.place_of(document, node).await {
                        Ok(Some((at, true))) if at.piece.node != *node => (at.piece.object_at(at.offset), at),
                        _ => return None,
                    },
                }
            }
        };
        let read = self.provider.snapshot(&object).await.ok().filter(|s| object != *node && !s.is_unreadable())?;
        Some((object, place, read))
    }

    /// The object a key pressed at `node` is meant for (see `at_start_of`): `node` itself mostly.
    pub(in crate::core) async fn pressed_at(&self, node: NodeId) -> NodeId {
        match self.provider.snapshot(&node).await {
            Ok(subject) => self.at_start_of(&node, &subject).await.map_or(node, |(object, ..)| object),
            Err(_) => node,
        }
    }
}
