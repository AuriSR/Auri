//! The way from one object of a document to those beside and above it:
//! what the walk through the pieces of a document is made of, and the walk.

use super::*;

/// What is beside an object among what its parent holds.
pub(in crate::provider) enum Sibling {
    Is(NodeId),
    /// It is the last that way.
    None,
    /// The parent does not hold the object (any more): the page took it
    /// out. (One browser goes on naming the parent it had.)
    NotAmong,
}

/// Objects above one that are asked for their parents in one round trip,
/// when the climb before went through them.
const CLIMB_AHEAD: usize = 32;
/// Objects above the start of a walk that are asked together what they are.
/// A browser answers one after the other whatever is asked at once: asked
/// together, the answers are waited for once.
const ABOVE_BATCH: usize = 16;

/// The climb of [`AtspiProvider::lineage`], over anything that names the
/// parent of an object (`parent_of`). One round trip a level, unless the
/// way found last (`expected`, the objects above its start, nearest first)
/// says what the next levels will probably be: when the climb comes to an
/// object of that way, those that followed it are asked in the same round
/// trip. Nothing of the old way is believed: every object is asked now,
/// and what one asked ahead answered counts only when the object below it
/// names it as its parent; otherwise it is dropped and the climb goes on as
/// it would have without it.
async fn climbed<R, F>(document: &NodeId, n: &NodeId, levels: usize, expected: &[NodeId], parent_of: R) -> (Vec<(NodeId, NodeId)>, Option<AxError>)
where
    R: Fn(NodeId) -> F,
    F: std::future::Future<Output = AxResult<Option<NodeId>>>,
{
    let mut pairs = Vec::new();
    let mut up = n.clone();
    // What was asked ahead and has not been come to yet, lowest first.
    let mut ahead: VecDeque<(NodeId, AxResult<Option<NodeId>>)> = VecDeque::new();
    for _ in 0..levels {
        if &up == document {
            break;
        }
        let answer = match ahead.pop_front() {
            Some((predicted, answer)) if predicted == up => answer,
            _ => {
                ahead.clear();
                // Those that followed it last time, short of the document: that one is not asked.
                let above: Vec<NodeId> = match expected.iter().position(|e| *e == up) {
                    Some(at) => expected[at + 1..].iter().take(CLIMB_AHEAD).take_while(|e| *e != document).cloned().collect(),
                    None => Vec::new(),
                };
                let mut answers = join_all(std::iter::once(&up).chain(&above).map(|o| parent_of(o.clone()))).await.into_iter();
                let own = answers.next().unwrap_or(Err(AxError::Gone));
                ahead.extend(above.into_iter().zip(answers));
                own
            }
        };
        match answer {
            Ok(Some(parent)) => {
                pairs.push((up, parent.clone()));
                up = parent;
            }
            Err(AxError::Unresponsive) => return (pairs, Some(AxError::Unresponsive)),
            _ => return (pairs, Some(AxError::Gone)),
        }
    }
    (pairs, None)
}

impl AtspiProvider {
    /// The sibling after (or before) `n` among the children of `parent`,
    /// its runs among them.
    pub(in crate::provider) async fn sibling(&self, parent: &NodeId, n: &NodeId, forward: bool) -> AxResult<Sibling> {
        // A parent this walk found to hold more than is looked at for runs
        // holds no runs: its children are what the reading finds in it, and
        // the one beside `n` is asked for by its place, not picked from the
        // list of all of them.
        if let Some(count) = walk_memo::count(parent).filter(|count| *count > runs::MAX_RUN_CHILDREN) {
            if let Some(found) = self.sibling_by_place(parent, n, forward, count).await {
                return Ok(found);
            }
        }
        let siblings = self.reading_children(parent).await?;
        Ok(match (siblings.iter().position(|s| s == n), forward) {
            (Some(i), true) => siblings.get(i + 1).cloned().map_or(Sibling::None, Sibling::Is),
            (Some(i), false) => i.checked_sub(1).and_then(|i| siblings.get(i).cloned()).map_or(Sibling::None, Sibling::Is),
            (None, _) => Sibling::NotAmong,
        })
    }

    /// The same, for a `parent` that says it holds `count` objects, by the
    /// place `n` says it has among them. `None` where that cannot be relied
    /// on: `n` is not at the place it says, or the parent names no object
    /// beside it. The whole list is asked for then, as ever.
    async fn sibling_by_place(&self, parent: &NodeId, n: &NodeId, forward: bool, count: usize) -> Option<Sibling> {
        if run_of(n).is_some() || run_of(parent).is_some() {
            return None;
        }
        let at = self.index_in_parent(n).await.ok()?;
        let place = usize::try_from(at).ok().filter(|place| *place < count)?;
        let beside = if forward { Some(place + 1).filter(|beside| *beside < count) } else { place.checked_sub(1) };
        let (here, there) = tokio::join!(self.child_at(parent, at), async {
            match beside {
                Some(beside) => self.child_at(parent, i32::try_from(beside).ok()?).await.ok().flatten().map(Sibling::Is),
                None => Some(Sibling::None),
            }
        });
        // The parent holds `n` where `n` says: what stands beside that place stands beside `n`.
        (here.ok()?.as_ref() == Some(n)).then_some(there).flatten()
    }

    /// The parent of `n`: as a climb of this walk found it (`known`: objects
    /// with their parents), or asked for.
    pub(in crate::provider) async fn parent_among(&self, known: &[(NodeId, NodeId)], n: &NodeId) -> AxResult<Option<NodeId>> {
        match known.iter().find(|(child, _)| child == n) {
            Some((_, parent)) => Ok(Some(parent.clone())),
            None => self.parent_of(n).await,
        }
    }

    /// The way up from `n` inside `document`: each object with its parent,
    /// nearest first, for at most `levels` levels. The last parent is the
    /// document when the climb reached it. And why it ended short of the
    /// document, when it did for another reason than its length: the
    /// application stopped answering, or something on the way has no parent
    /// any more (`Gone`): the page took `n` out, and it is in no document.
    ///
    /// The way found last is remembered, as identities only, to say which
    /// objects this climb may ask together (see [`climbed`]): a step to the
    /// next line climbs from another object to the same ones.
    pub(in crate::provider) async fn lineage(&self, document: &NodeId, n: &NodeId, levels: usize) -> (Vec<(NodeId, NodeId)>, Option<AxError>) {
        let expected = self.last_lineage.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        let (pairs, ended) = climbed(document, n, levels, &expected, |up| async move { self.parent_of(&up).await }).await;
        if ended.is_none() && !pairs.is_empty() {
            let way = pairs.iter().map(|(_, parent)| parent.clone()).collect();
            *self.last_lineage.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = way;
        }
        (pairs, ended)
    }

    /// The objects above the start of a lineage that are inside the document.
    pub(in crate::provider) fn above_in(lineage: &[(NodeId, NodeId)], document: &NodeId) -> Vec<NodeId> {
        lineage.iter().map(|(_, parent)| parent).filter(|parent| *parent != document).cloned().collect()
    }

    /// Whether `o`, an object above the one the climb came up through
    /// (`inside`), is read as one piece. What [`Self::piece_as`] says of it,
    /// without the list of what it holds where the answer does not turn on
    /// the list: an object without words of its own that holds anything
    /// holds pieces, whatever they are. Only that it holds something is
    /// asked then, which a browser answers at once however much it holds.
    /// `pictures`: what the climb started at may be a picture in a box that
    /// is read by its own words (see `picture_names`).
    async fn one_piece_above(&self, o: &NodeId, inside: &NodeId, pictures: bool) -> AxResult<bool> {
        let role = self.raw_role(o).await;
        let whole = async { Ok(matches!(self.piece_as(o, role.clone(), Some(inside)).await?, Piece::Stop)) };
        if run_of(o).is_some() {
            return whole.await;
        }
        if read_as_a_whole(role.clone()?) {
            return Ok(true);
        }
        let (text, count) = tokio::join!(self.whole_text(o, runs::RUN_TEXT), self.listed_count(o));
        let has_words = text.is_some_and(|(text, _)| text.chars().any(|c| c != OBJECT_CHAR && !c.is_whitespace()));
        // With words, what it holds decides; holding nothing (the page took
        // `inside` out of it), its name does: both as for any other object.
        if has_words || !count.is_ok_and(|count| count > 0) {
            return whole.await;
        }
        Ok(pictures && self.stands_for_its_pictures(o, role.clone()?).await)
    }

    /// The last of `objects` that is read as one piece: the outermost, when
    /// they are the objects above something. What each of them is does not
    /// depend on the others, so they are asked a few at a time and not one
    /// after the other. An application that does not answer for one of them
    /// does not answer: what was found below it is not taken for the piece.
    pub(super) async fn outermost_piece(&self, below: &NodeId, objects: &[NodeId]) -> AxResult<Option<NodeId>> {
        let mut found = None;
        let pictures = !objects.is_empty() && self.may_be_a_picture(below).await;
        // Each with the object the climb came up through: `below`, then the one before it.
        let climbed: Vec<(&NodeId, &NodeId)> = objects.iter().zip(std::iter::once(below).chain(objects)).collect();
        for (batch, pairs) in objects.chunks(ABOVE_BATCH).zip(climbed.chunks(ABOVE_BATCH)) {
            let kinds = join_all(pairs.iter().map(|(o, inside)| self.one_piece_above(o, inside, pictures))).await;
            if kinds.iter().any(|kind| matches!(kind, Err(AxError::Unresponsive))) {
                return Err(AxError::Unresponsive);
            }
            let mut stops = batch.iter().zip(kinds).filter(|(_, kind)| matches!(kind, Ok(true)));
            if let Some((object, _)) = stops.next_back() {
                found = Some(object.clone());
            }
        }
        Ok(found)
    }

    /// The piece the first object of `lineage` is in, where one of the
    /// objects above it is read as one piece (`outer`, the outermost of
    /// them): that one, or the run of a block it stands in, or, with none,
    /// the object itself. `None` when it is in no piece.
    pub(super) async fn in_its_run(&self, outer: Option<NodeId>, lineage: &[(NodeId, NodeId)]) -> Option<NodeId> {
        let from = match &outer {
            Some(outer) => lineage.iter().position(|(child, _)| child == outer).unwrap_or(lineage.len()),
            None => 0,
        };
        self.run_holding(&lineage[from..]).await.or(outer)
    }

    /// `into`: something that holds pieces is gone into. Without it the
    /// walk goes on after everything inside `from`.
    pub(in crate::provider) async fn walk_pieces(&self, document: &NodeId, from: &NodeId, forward: bool, into: bool) -> AxResult<Option<NodeId>> {
        let walk = async {
            // A position inside a piece (focus on a link in a paragraph) is
            // the piece: reading goes on after all of it, not after the link.
            let (lineage, ended) = self.lineage(document, from, 32).await;
            // Taken out of the page: there is no next piece after what is in no document.
            if let Some(why) = ended {
                return Err(why);
            }
            let above = Self::above_in(&lineage, document);
            // Whether `from` holds pieces is wanted when nothing above it
            // is one piece, which is nearly always: its role is asked along
            // with them. Its text only when nothing above it is one piece:
            // what is inside a field is not read.
            let asks_own = into && forward && from != document;
            let (outer, own_role) = tokio::join!(self.outermost_piece(from, &above), async {
                if asks_own {
                    Some(self.raw_role(from).await)
                } else {
                    None
                }
            });
            let cur = self.in_its_run(outer?, &lineage).await.unwrap_or_else(|| from.clone());
            // Forward from the document itself: into it. From a piece: past it.
            // Also into something that holds pieces and is none itself (a
            // list, a table, a landmark reached by its key).
            // Backwards from the document: into it too, from its end.
            let inside = match own_role {
                Some(role) if &cur == from => match self.piece_as(from, role, None).await {
                    Ok(Piece::Inside(children)) => Some(children),
                    _ => None,
                },
                _ => None,
            };
            let enter = (into && from == document) || inside.is_some();
            self.walk_from(document, &lineage, cur, enter, inside, forward).await
        };
        // What the walk is told of an object, it is told once (see `walk_memo`).
        tokio::time::timeout(self.caller.timeout * WALK_DEADLINES, walk_memo::remembering(walk)).await.map_err(|_| AxError::Unresponsive)?
    }

    /// The walk itself: from `cur`, into it first when `enter`, on to the
    /// next piece that way. `inside`: the objects inside `cur`, when they
    /// were asked for already. `known`: objects with their parents, as the
    /// climb before the walk found them. Bounded in the number of objects
    /// looked at; the caller bounds the time.
    pub(super) async fn walk_from(
        &self,
        document: &NodeId,
        known: &[(NodeId, NodeId)],
        mut cur: NodeId,
        mut enter: bool,
        mut inside: Option<Vec<NodeId>>,
        forward: bool,
    ) -> AxResult<Option<NodeId>> {
        // Whether the walk has left what it started from.
        let mut moved = false;
        for _ in 0..MAX_STEP_CANDIDATES {
            let candidate = if enter {
                let children = match inside.take() {
                    Some(children) => children,
                    None => self.reading_children(&cur).await?,
                };
                match if forward { children.first() } else { children.last() } {
                    Some(c) => {
                        moved = true;
                        c.clone()
                    }
                    None => {
                        enter = false;
                        continue;
                    }
                }
            } else {
                if &cur == document {
                    return Ok(None);
                }
                let Some(parent) = self.parent_among(known, &cur).await? else { return Ok(None) };
                match self.sibling(&parent, &cur, forward).await? {
                    Sibling::Is(s) => {
                        moved = true;
                        s
                    }
                    // What the walk starts from is in the page no longer:
                    // nothing comes after it, and that is not the end of the document.
                    Sibling::NotAmong if !moved => return Err(AxError::Gone),
                    // No sibling that way: on from the parent.
                    Sibling::None | Sibling::NotAmong => {
                        moved = true;
                        if &parent == document {
                            return Ok(None);
                        }
                        // Backwards, a parent that is one piece is the piece before its content.
                        if !forward && matches!(self.piece(&parent).await, Ok(Piece::Stop)) {
                            return Ok(Some(parent));
                        }
                        cur = parent;
                        continue;
                    }
                }
            };
            match self.piece(&candidate).await {
                Ok(Piece::Stop) => return Ok(Some(candidate)),
                Ok(Piece::Inside(children)) => {
                    cur = candidate;
                    enter = true;
                    inside = Some(children);
                }
                Ok(Piece::Nothing) | Err(AxError::Gone | AxError::NotSupported | AxError::Application(_)) => {
                    cur = candidate;
                    enter = false;
                }
                Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            }
        }
        // Given up: that is not the end of the document, and is not said to be.
        Err(AxError::Application(format!("nothing to read within {MAX_STEP_CANDIDATES} objects")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn id(n: u32) -> NodeId {
        NodeId { app: ":1.1".into(), path: format!("/o/{n}").into(), generation: 0 }
    }

    /// Objects with their parents; every question takes a millisecond, so
    /// that the time a climb took is the number of its round trips.
    struct Tree {
        parents: HashMap<NodeId, AxResult<Option<NodeId>>>,
        asked: AtomicUsize,
    }

    impl Tree {
        fn of(links: &[(u32, u32)]) -> Tree {
            Tree { parents: links.iter().map(|(n, parent)| (id(*n), Ok(Some(id(*parent))))).collect(), asked: AtomicUsize::new(0) }
        }

        async fn parent_of(&self, n: NodeId) -> AxResult<Option<NodeId>> {
            self.asked.fetch_add(1, Ordering::Relaxed);
            tokio::time::sleep(Duration::from_millis(1)).await;
            self.parents.get(&n).cloned().unwrap_or(Ok(None))
        }

        /// The climb from `from` to the document, object 9: the parents it
        /// found, why it ended, its round trips and its questions.
        async fn climbed(&self, from: u32, expected: &[u32]) -> (Vec<u32>, Option<AxError>, u128, usize) {
            let expected: Vec<NodeId> = expected.iter().map(|n| id(*n)).collect();
            let (start, before) = (tokio::time::Instant::now(), self.asked.load(Ordering::Relaxed));
            let (pairs, ended) = climbed(&id(9), &id(from), 32, &expected, |n| self.parent_of(n)).await;
            let tail = |n: &NodeId| n.path.rsplit('/').next().and_then(|t| t.parse().ok()).unwrap_or(0);
            (pairs.iter().map(|(_, parent)| tail(parent)).collect(), ended, start.elapsed().as_millis(), self.asked.load(Ordering::Relaxed) - before)
        }
    }

    /// 1 under 2 under 3 … under 9, the document; 11 under 2 as well.
    fn nine_deep() -> Tree {
        let mut links: Vec<(u32, u32)> = (1..9).map(|n| (n, n + 1)).collect();
        links.push((11, 2));
        Tree::of(&links)
    }

    #[tokio::test(start_paused = true)]
    async fn a_way_nobody_expected_is_climbed_a_level_at_a_time() {
        let (way, ended, round_trips, asked) = nine_deep().climbed(1, &[]).await;
        assert_eq!((way, ended), ((2..=9).collect(), None));
        assert_eq!((round_trips, asked), (8, 8));
    }

    #[tokio::test(start_paused = true)]
    async fn the_way_found_last_is_asked_together_from_where_it_is_met() {
        // The line before was under 2 as well: its way was 2, 3, … 9.
        let expected: Vec<u32> = (2..=9).collect();
        let (way, ended, round_trips, asked) = nine_deep().climbed(11, &expected).await;
        assert_eq!((way, ended), (expected, None));
        assert_eq!((round_trips, asked), (2, 8), "the object itself, then all above it at once; the document is not asked");
    }

    #[tokio::test(start_paused = true)]
    async fn what_was_asked_ahead_counts_only_when_the_one_below_names_it() {
        // Expected 2, 3, 4, 9; but 2 is under 7 now, and 7 under 4.
        let tree = Tree::of(&[(1, 2), (2, 7), (7, 4), (3, 4), (4, 9)]);
        let (way, ended, round_trips, _) = tree.climbed(1, &[2, 3, 4, 9]).await;
        assert_eq!((way, ended), (vec![2, 7, 4, 9], None), "what the objects say now, not what was expected");
        assert_eq!(round_trips, 4);
    }

    #[tokio::test(start_paused = true)]
    async fn a_climb_ends_where_it_would_have_ended_a_level_at_a_time() {
        // 3 has no parent any more: the page took what is below it out.
        let tree = Tree::of(&[(1, 2), (2, 3)]);
        for expected in [&[][..], &[2, 3, 4, 9][..]] {
            let (way, ended, ..) = tree.climbed(1, expected).await;
            assert_eq!((way, ended), (vec![2, 3], Some(AxError::Gone)));
        }
        // An application that stops answering ends it as not answering.
        let mut tree = Tree::of(&[(1, 2), (2, 3), (3, 9)]);
        tree.parents.insert(id(2), Err(AxError::Unresponsive));
        for expected in [&[][..], &[2, 3, 9][..]] {
            let (way, ended, ..) = tree.climbed(1, expected).await;
            assert_eq!((way, ended), (vec![2], Some(AxError::Unresponsive)));
        }
    }
}
