//! What is a block of its own in a page and what stands in a line, as
//! NVDA's buffer tells them apart (`isBlock`): by how the page says a thing
//! is displayed, whatever it is. An item of a list that the page shows
//! beside the others is in one line with them, and a link that the page lays
//! out as a block is a line of its own. Only what does not say how it is
//! displayed is told by its role.

use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// What stands behind the placeholders of the text of a block.
pub(super) struct Standing {
    /// The number among the children of the block of the child behind each placeholder.
    pub objects: Vec<usize>,
    /// Whether each of them is a block of its own.
    pub blocks: Vec<bool>,
    /// Whether each of them keeps a place in a line whatever it is called.
    pub placed: Vec<bool>,
    /// How many objects each of them is in a line: itself, and what it holds
    /// where that was looked into.
    pub weights: Vec<usize>,
}

impl Standing {
    /// Whether all of it is more than one run holds.
    pub fn is_too_long(&self) -> bool {
        self.weights.iter().sum::<usize>() > runs::MAX_RUN_HOLDS
    }
}

/// What was found of the blocks the reading came through last. Every step
/// from one line to the next comes through the same ones, and a list of a
/// few hundred items would be asked twice as many questions at each. What a
/// block holds is asked at every step all the same: what was found counts
/// only while that is the same, and only for a moment, as a page may show the
/// same objects in another way. While it counts, it is the answer for
/// everyone who asks: the walk and the search for the piece an object is in
/// never disagree.
#[derive(Default)]
pub(in crate::provider) struct Standings(VecDeque<Kept>);

struct Kept {
    /// What the block held.
    key: u64,
    at: std::time::Instant,
    found: Arc<Standing>,
    /// Whether each object the block held is a block of its own.
    blocks: HashMap<NodeId, bool>,
}

impl Standings {
    const KEPT: usize = 16;
    pub(super) const FRESH: Duration = Duration::from_secs(1);

    fn fresh(&self) -> impl Iterator<Item = &Kept> {
        self.0.iter().filter(|kept| kept.at.elapsed() < Self::FRESH)
    }

    fn find(&self, key: u64) -> Option<Arc<Standing>> {
        self.fresh().find(|kept| kept.key == key).map(|kept| kept.found.clone())
    }

    /// Whether `object` was found to be a block of its own.
    fn is_block(&self, object: &NodeId) -> Option<bool> {
        self.fresh().find_map(|kept| kept.blocks.get(object).copied())
    }

    fn keep(&mut self, key: u64, found: Arc<Standing>, children: &[NodeId]) {
        let blocks: HashMap<NodeId, bool> = found.objects.iter().map(|i| children[*i].clone()).zip(found.blocks.iter().copied()).collect();
        // What the same block was found to hold before counts no more.
        self.0.retain(|kept| kept.key != key && !kept.blocks.keys().any(|object| blocks.contains_key(object)));
        self.0.truncate(Self::KEPT - 1);
        self.0.push_front(Kept { key, at: std::time::Instant::now(), found, blocks });
    }
}

/// What was seen while it was told whether an object is a block.
struct Looked<'a> {
    /// The application did not say something, and it was told by less: what
    /// comes of that is not kept.
    guessed: AtomicBool,
    /// Objects found inside the object.
    held: AtomicUsize,
    /// The same for all that is told together: what a page holds is not to
    /// be asked about without end, however broad it is.
    all: &'a AtomicUsize,
}

impl Looked<'_> {
    fn new(all: &AtomicUsize) -> Looked<'_> {
        Looked { guessed: AtomicBool::new(false), held: AtomicUsize::new(0), all }
    }

    fn guess(&self) {
        self.guessed.store(true, Ordering::Relaxed);
    }

    /// `count` more objects are inside: whether they may be looked at, as
    /// the object can still be read in one piece with what is around it.
    fn take(&self, count: usize) -> bool {
        let held = self.held.fetch_add(count, Ordering::Relaxed) + count;
        let all = self.all.fetch_add(count, Ordering::Relaxed) + count;
        held < runs::MAX_RUN_HOLDS && all <= read_budget::MAX_READ_OBJECTS
    }
}

/// The roles of objects that are blocks where they do not say how they are displayed.
pub(super) fn is_block(role: u32) -> bool {
    use raw::*;
    matches!(
        role,
        PARAGRAPH
            | HEADING
            | SECTION
            | LIST
            | LIST_ITEM
            | TABLE
            | TABLE_ROW
            | TABLE_CELL
            | FORM
            | LANDMARK
            | PANEL
            | GROUPING
            | BLOCK_QUOTE
            | DOCUMENT_FRAME
            | DOCUMENT_WEB
    )
}

/// What is a block however it is displayed: a table, its rows and cells
/// (the keys of a table go from cell to cell), and a document in the page.
fn is_always_block(role: u32) -> bool {
    use raw::*;
    matches!(
        role,
        TABLE
            | TABLE_ROW
            | TABLE_CELL
            | COLUMN_HEADER
            | ROW_HEADER
            | TABLE_COLUMN_HEADER
            | TABLE_ROW_HEADER
            | DOCUMENT_FRAME
            | DOCUMENT_WEB
            | INTERNAL_FRAME
    )
}

impl AtspiProvider {
    /// Whether the page lays an object out as a block of its own: how it
    /// says it is displayed is not one of those NVDA's buffer keeps in the
    /// line (`inline`, `inline-block`, `inline-flex`). `None` when it does
    /// not say.
    async fn displayed_as_block(&self, object: &NodeId, looked: &Looked<'_>) -> Option<bool> {
        let attributes = self.attributes(object).await.inspect_err(|_| looked.guess()).ok()?;
        attributes.get("display").map(|display| !matches!(display.trim(), "inline" | "inline-block" | "inline-flex"))
    }

    /// Whether `object`, of the platform's role `role`, is a block inside
    /// the one around it. A field of several lines always is. What the page
    /// shows in a line but holds blocks is gone into as a block is, unless
    /// it is read as a whole: the blocks in it break the line. So is what
    /// holds more than one piece reads, or holds it deeper: nothing of it
    /// is to be left out.
    pub(super) async fn is_own_block(&self, object: &NodeId, role: u32) -> bool {
        if let Some(block) = self.standings().is_block(object) {
            return block;
        }
        self.own_block(object, role, &Looked::new(&AtomicUsize::new(0))).await
    }

    async fn own_block(&self, object: &NodeId, role: u32, looked: &Looked<'_>) -> bool {
        if is_always_block(role) {
            return true;
        }
        match self.shown_block(object, role, looked).await {
            false if !read_as_a_whole(role) && role != raw::STATIC => self.holds_a_block(object, MAX_TEXT_DEPTH, looked).await,
            block => block,
        }
    }

    /// The same without looking at what it holds: whether the line ends
    /// where it starts and where it ends.
    pub(super) async fn shown_as_block(&self, object: &NodeId, role: u32) -> bool {
        self.shown_block(object, role, &Looked::new(&AtomicUsize::new(0))).await
    }

    async fn shown_block(&self, object: &NodeId, role: u32, looked: &Looked<'_>) -> bool {
        if is_always_block(role) {
            return true;
        }
        // The layout of a formula is not that of the words around it.
        let shown = self.displayed_as_block(object, looked).await.unwrap_or_else(|| is_block(role));
        shown || (role == raw::ENTRY && self.states(object).await.is_ok_and(|states| states.contains(State::MultiLine)))
    }

    /// Whether anything inside `object` is a block, as far as `levels` down
    /// through what stands in a line itself. True when it cannot be told,
    /// and when it holds more, or deeper, than is read in one piece.
    fn holds_a_block<'a>(
        &'a self,
        object: &'a NodeId,
        levels: usize,
        looked: &'a Looked<'a>,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = bool> + Send + 'a>> {
        Box::pin(async move {
            // Its text would not be put together with that around it.
            if levels == 0 {
                return true;
            }
            let Ok(children) = self.children(object).await else {
                looked.guess();
                return true;
            };
            if !looked.take(children.len()) {
                return true;
            }
            let blocks = children.iter().map(|child| async move {
                match self.raw_role(child).await {
                    Ok(role) if read_as_a_whole(role) || role == raw::STATIC => role != raw::STATIC && self.shown_block(child, role, looked).await,
                    Ok(role) => self.shown_block(child, role, looked).await || self.holds_a_block(child, levels - 1, looked).await,
                    Err(_) => {
                        looked.guess();
                        false
                    }
                }
            });
            join_all(blocks).await.into_iter().any(|block| block)
        })
    }

    /// How many objects a list of a page holds, as NVDA counts its items:
    /// not the blanks between items shown beside each other, which Chromium
    /// gives an object each. `None` for anything else, whose count stands.
    pub(in crate::provider) async fn items_counted(&self, n: &NodeId, role: u32, attributes: &HashMap<String, String>) -> Option<i32> {
        if role != raw::LIST || !attributes.contains_key("display") {
            return None;
        }
        let (text, cut) = self.whole_text(n, MAX_READING_TEXT).await?;
        let objects = text.chars().filter(|c| *c == OBJECT_CHAR).count();
        i32::try_from(objects).ok().filter(|count| *count > 0 && !cut)
    }

    fn standings(&self) -> std::sync::MutexGuard<'_, Standings> {
        self.standings.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// What stands behind the `placeholders` of the text of a block that
    /// holds `children`. `None` where nothing does, where it holds too many,
    /// and where the placeholders and the children do not come out one for
    /// one: what stands where is not known then.
    pub(super) async fn standing(&self, placeholders: usize, children: &[NodeId]) -> Option<Arc<Standing>> {
        use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
        if placeholders == 0 || children.len() > runs::MAX_RUN_CHILDREN {
            return None;
        }
        let key = BuildHasherDefault::<DefaultHasher>::default().hash_one((placeholders, children));
        if let Some(found) = self.standings().find(key) {
            return Some(found);
        }
        let roles = join_all(children.iter().map(|c| self.raw_role(c))).await;
        let objects = self.objects_among(children, &roles, placeholders).await?;
        let role = |i: &usize| roles[*i].as_ref().ok().copied();
        let all = AtomicUsize::new(0);
        let looked: Vec<Looked> = objects.iter().map(|_| Looked::new(&all)).collect();
        let blocks = join_all(objects.iter().zip(&looked).map(|(i, looked)| async move {
            match role(i) {
                Some(role) => self.own_block(&children[*i], role, looked).await,
                None => false,
            }
        }))
        .await;
        let placed = objects.iter().map(|i| role(i).is_some_and(|role| pieces::keeps_a_place(role, true))).collect();
        let whole = roles.iter().all(Result::is_ok) && !looked.iter().any(|looked| looked.guessed.load(Ordering::Relaxed));
        let weights = looked.iter().map(|looked| 1 + looked.held.load(Ordering::Relaxed)).collect();
        let found = Arc::new(Standing { objects, blocks, placed, weights });
        if whole {
            self.standings().keep(key, found.clone(), children);
        }
        Some(found)
    }

    /// Which of `children` (of the platform's `roles`) are objects behind
    /// the `placeholders` of the text around them, and not text of its own:
    /// Chromium gives every text an object of the static role, which has no
    /// placeholder; but what the page only writes in another way (`strong`,
    /// `code`) has that role and a placeholder too. Those say what element
    /// they are. `None` when the two do not come out one for one.
    async fn objects_among(&self, children: &[NodeId], roles: &[AxResult<u32>], placeholders: usize) -> Option<Vec<usize>> {
        let is_static = |i: usize| matches!(roles[i], Ok(raw::STATIC));
        let sure = (0..children.len()).filter(|i| !is_static(*i)).count();
        let mut objects: Vec<usize> = (0..children.len()).collect();
        if sure == placeholders {
            objects.retain(|i| !is_static(*i));
        } else if children.len() != placeholders {
            let elements = join_all(children.iter().enumerate().map(|(i, child)| async move {
                !is_static(i) || self.attributes(child).await.is_ok_and(|attributes| attributes.contains_key("tag"))
            }))
            .await;
            objects.retain(|i| elements[*i]);
        }
        (objects.len() == placeholders).then_some(objects)
    }
}
