//! How much one read of the text of an object may read. The application
//! names the object behind each placeholder of a text, so it can name one
//! object behind all of them, the object itself among them, or a tree of
//! many distinct objects: what each level looks at is bounded, and so is
//! the read as a whole. Made where the read starts, and never shared with
//! another read (a walk through the pieces reads many).

use super::*;
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Objects one read follows at most, all levels together.
pub(super) const MAX_READ_OBJECTS: usize = 2048;

/// What may be done with an object behind a placeholder.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Take {
    /// It is read.
    Read,
    /// It was read already in this read: passed over.
    Again,
    /// The read has read all it may: the text ends here.
    Spent,
}

pub(super) struct Budget {
    read: Mutex<HashSet<NodeId>>,
    /// Characters of text read so far, placeholders not counted.
    chars: AtomicUsize,
    /// Characters after which no further object is followed.
    most_chars: usize,
}

impl Budget {
    /// The budget of a read of `n`, which counts as read already.
    pub(super) fn of(n: &NodeId, most_chars: usize) -> Budget {
        Budget { read: Mutex::new(HashSet::from([n.clone()])), chars: AtomicUsize::new(0), most_chars }
    }

    pub(super) fn take(&self, o: &NodeId) -> Take {
        let mut read = self.read.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if read.contains(o) {
            return Take::Again;
        }
        // The object the read started at is in the set and is not counted.
        if read.len() > MAX_READ_OBJECTS || self.chars.load(Ordering::Relaxed) >= self.most_chars {
            return Take::Spent;
        }
        read.insert(o.clone());
        Take::Read
    }

    /// `text` of an object was read.
    pub(super) fn add_text(&self, text: &str) {
        let chars = text.chars().filter(|c| *c != OBJECT_CHAR).count();
        self.chars.fetch_add(chars, Ordering::Relaxed);
    }

    /// The objects behind placeholders that are read: one read already is
    /// passed over (`None`), and where the budget is spent the list ends.
    pub(super) fn followed(&self, objects: Vec<Option<NodeId>>) -> Vec<Option<NodeId>> {
        let mut kept = Vec::with_capacity(objects.len());
        for object in objects {
            kept.push(match object {
                Some(o) => match self.take(&o) {
                    Take::Read => Some(o),
                    Take::Again => None,
                    Take::Spent => break,
                },
                None => None,
            });
        }
        kept
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(n: usize) -> NodeId {
        NodeId::new(":1.1", format!("/o/{n}"), 0)
    }

    #[test]
    fn an_object_is_read_once_and_the_start_never() {
        let budget = Budget::of(&object(0), usize::MAX);
        assert_eq!(budget.take(&object(0)), Take::Again);
        assert_eq!(budget.take(&object(1)), Take::Read);
        assert_eq!(budget.take(&object(1)), Take::Again);
    }

    #[test]
    fn no_more_objects_are_read_than_the_budget_holds() {
        let budget = Budget::of(&object(0), usize::MAX);
        let read = (1..=MAX_READ_OBJECTS + 10).filter(|n| budget.take(&object(*n)) == Take::Read).count();
        assert_eq!(read, MAX_READ_OBJECTS);
        // An object read before is still passed over, not ended at.
        assert_eq!(budget.take(&object(1)), Take::Again);
    }

    #[test]
    fn enough_text_ends_the_following() {
        let budget = Budget::of(&object(0), 5);
        budget.add_text("ab\u{fffc}c");
        let objects = vec![Some(object(1)), Some(object(1)), None, Some(object(2))];
        assert_eq!(budget.followed(objects.clone()), vec![Some(object(1)), None, None, Some(object(2))]);
        budget.add_text("de");
        assert_eq!(budget.followed(vec![None, Some(object(3))]), vec![None]);
    }
}
