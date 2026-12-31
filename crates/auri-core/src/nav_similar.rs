//! Moving to what is like where the reading is: the next paragraph that
//! starts where this one starts on the screen, and the next text written in
//! the same style, or in another one.
//!
//! Both follow NVDA's browse mode (`_iterSimilarParagraph` and
//! `_iterTextStyle`). A paragraph is a piece of the document. Its left edge
//! is that of the object its text starts with. Styles are runs of the text
//! of each piece
//! as the application tells them; a run that reaches the end of its piece
//! goes on into the next piece while the style stays the same, as NVDA's
//! runs go on into the next paragraph.

use super::*;
use auri_ax::{AxResult, StyleRun};
use auri_rules::Fragment;
use auri_text::Range;
use doc::{At, Loaded, Unit};

/// How often, and after how long, the place of the paragraph the reading is
/// in is asked again when the application did not tell it.
const PLACE_TRIES: usize = 3;
const PLACE_WAIT: Duration = Duration::from_millis(100);

/// A run of one piece: the piece, its runs, and which of them.
#[derive(Clone)]
struct RunAt {
    piece: Arc<Loaded>,
    runs: Arc<Vec<StyleRun>>,
    index: usize,
}

impl RunAt {
    fn run(&self) -> &StyleRun {
        &self.runs[self.index]
    }
}

/// Why a walk through the runs of a document ended before it found anything.
enum Halt {
    /// The document ends there.
    End,
    /// It took too long: the piece it came to.
    Stopped(Arc<Loaded>),
    Failed(AxError),
}

/// What a walk through the document may still spend.
struct Budget {
    deadline: Tick,
    pieces: usize,
}

impl Budget {
    fn new() -> Budget {
        Budget { deadline: Tick::now() + doc::WALK_BUDGET, pieces: 0 }
    }

    /// One more piece is looked at; false when that is one too many.
    fn spend(&mut self) -> bool {
        self.pieces += 1;
        self.pieces <= MAX_PIECES_SEARCHED && Tick::now() < self.deadline
    }
}

impl<P: Provider> Core<P> {
    /// Where an object a paragraph starts with is, from the left edge of its
    /// window; `None` when the application does not say.
    async fn left_edge(&self, piece: &Loaded) -> AxResult<Option<i32>> {
        match self.provider.location(&piece.object_at(0)).await {
            Ok(rect) => Ok(rect.map(|r| r.x)),
            Err(AxError::Unresponsive) => Err(AxError::Unresponsive),
            Err(_) => Ok(None),
        }
    }

    /// The next (or previous) paragraph whose left edge is where that of
    /// the paragraph the reading is in is: NVDA's vertically aligned
    /// paragraph. Paragraphs whose place is not told match each other.
    pub(super) async fn vertical_paragraph(&mut self, forward: bool, at: Instant) {
        let Some(document) = self.browse.document.clone() else { return self.say_result(&self.msg(Message::NotInDocument), Some(at)) };
        let from = match self.resolve(&document).await {
            Ok((from, _)) => from,
            Err(e) => return self.say_document_error(e, at),
        };
        let found = async {
            let mut wanted = self.left_edge(&from.piece).await.map_err(Halt::Failed)?;
            // A browser may not know yet where things are when it is first
            // asked (Firefox starts keeping it then): asked again after a moment.
            for _ in 0..PLACE_TRIES {
                if wanted.is_some() {
                    break;
                }
                tokio::time::sleep(PLACE_WAIT).await;
                wanted = self.left_edge(&from.piece).await.map_err(Halt::Failed)?;
            }
            let mut piece = from.piece.clone();
            let mut budget = Budget::new();
            loop {
                if !budget.spend() {
                    return Err(Halt::Stopped(piece));
                }
                piece = match self.neighbour(&document, &piece.node, forward).await {
                    Ok(Some(next)) => next,
                    Ok(None) => return Err(Halt::End),
                    Err(e) => return Err(Halt::Failed(e)),
                };
                if self.left_edge(&piece).await.map_err(Halt::Failed)? == wanted {
                    return Ok(piece);
                }
            }
        }
        .await;
        match found {
            // NVDA reports a paragraph found this way as it reports moving the caret.
            Ok(piece) => self.arrive_by_quick_nav(&from, At { piece, offset: 0 }, Unit::Paragraph, at).await,
            Err(Halt::Stopped(piece)) => self.search_stopped(piece, at).await,
            // Nothing found: the reading stays where it was.
            Err(Halt::Failed(e)) => {
                self.browse.at = Some(from);
                self.say_document_error(e, at);
            }
            Err(Halt::End) => {
                self.browse.at = Some(from);
                let element = "vertical-paragraph";
                self.say_result(&self.msg(if forward { Message::NoNext { element } } else { Message::NoPrevious { element } }), Some(at));
            }
        }
    }

    /// The runs of a piece, each in one style and the next in another,
    /// inside its text. None for what is never read by its text.
    pub(in crate::core) async fn runs_of(&self, piece: &Loaded) -> AxResult<Vec<StyleRun>> {
        if piece.len() == 0 || piece.opaque {
            return Ok(Vec::new());
        }
        let mut runs: Vec<StyleRun> = Vec::new();
        for run in self.provider.piece_styles(&piece.node).await? {
            let (start, end) = (run.start.min(piece.len()), run.end.min(piece.len()));
            if start >= end {
                continue;
            }
            match runs.last_mut() {
                Some(last) if last.style == run.style => last.end = end,
                _ => runs.push(StyleRun { start, end, style: run.style }),
            }
        }
        Ok(runs)
    }

    /// The run after (or before) `at`: in its piece, or in the pieces that follow it.
    async fn next_run(&self, document: &NodeId, at: &RunAt, forward: bool, budget: &mut Budget) -> Result<RunAt, Halt> {
        let within = if forward { Some(at.index + 1).filter(|i| *i < at.runs.len()) } else { at.index.checked_sub(1) };
        if let Some(index) = within {
            return Ok(RunAt { index, ..at.clone() });
        }
        let mut piece = at.piece.clone();
        loop {
            if !budget.spend() {
                return Err(Halt::Stopped(piece));
            }
            piece = match self.neighbour(document, &piece.node, forward).await {
                Ok(Some(next)) => next,
                Ok(None) => return Err(Halt::End),
                Err(e) => return Err(Halt::Failed(e)),
            };
            let runs = self.runs_of(&piece).await.map_err(Halt::Failed)?;
            if !runs.is_empty() {
                let index = if forward { 0 } else { runs.len() - 1 };
                return Ok(RunAt { piece, runs: Arc::new(runs), index });
            }
        }
    }

    /// The next (or previous) text written in the style of the text the
    /// reading is on (`same`), or in another style: NVDA's same style and
    /// different style navigation. The style of the reading goes on to where
    /// it changes; from there the first run that is (or is not) in it is
    /// found, and said whole, also where it goes on into the next piece.
    pub(super) async fn style_nav(&mut self, same: bool, forward: bool, at: Instant) {
        let Some(document) = self.browse.document.clone() else { return self.say_result(&self.msg(Message::NotInDocument), Some(at)) };
        let from = match self.resolve(&document).await {
            Ok((from, _)) => from,
            Err(e) => return self.say_document_error(e, at),
        };
        let runs = match self.runs_of(&from.piece).await {
            Ok(runs) => runs,
            Err(AxError::NotSupported) => return self.say_result(&self.msg(Message::NotSupportedInDocument), Some(at)),
            Err(e) => return self.say_document_error(e, at),
        };
        let element = if same { "same-style" } else { "different-style" };
        // Nothing found: the reading stays where it was.
        let none = |core: &mut Self, from: At| {
            core.browse.at = Some(from);
            core.say_result(&core.msg(if forward { Message::NoNext { element } } else { Message::NoPrevious { element } }), Some(at));
        };
        // Forward from the end of the text there is nothing to start from, as in NVDA.
        let offset = if forward { from.offset } else { from.offset.min(from.piece.len().saturating_sub(1)) };
        let Some(index) = runs.iter().position(|r| r.start <= offset && offset < r.end) else { return none(self, from) };
        let initial = runs[index].style.clone();
        let mut walk = RunAt { piece: from.piece.clone(), runs: Arc::new(runs), index };
        let mut budget = Budget::new();
        let found = async {
            // Past the text in the style the reading is in, then on to the first that is (or is not) in it.
            let mut passed = false;
            loop {
                walk = self.next_run(&document, &walk, forward, &mut budget).await?;
                let alike = walk.run().style == initial;
                passed |= !alike;
                if passed && alike == same {
                    return Ok(walk);
                }
            }
        }
        .await;
        let found = match found {
            Ok(found) => found,
            Err(Halt::End) => return none(self, from),
            Err(Halt::Stopped(piece)) => return self.search_stopped(piece, at).await,
            Err(Halt::Failed(e)) => {
                self.browse.at = Some(from);
                return self.say_document_error(e, at);
            }
        };
        // Said whole: on into the pieces that follow it (or come before it) while the style stays.
        let style = found.run().style.clone();
        let mut parts = vec![found.clone()];
        let mut edge = found.clone();
        while let Ok(further) = self.next_run(&document, &edge, forward, &mut budget).await {
            if further.run().style != style {
                break;
            }
            parts.push(further.clone());
            edge = further;
        }
        if !forward {
            parts.reverse();
        }
        let start = &parts[0];
        let to = At { offset: start.run().start, piece: start.piece.clone() };
        // NVDA reports text found by its style as it reports moving the
        // caret: the containers left and entered come first, and a piece of
        // another kind than text says what it is before its text. It moves
        // there as quick navigation does: focus mode is not switched on.
        let mut fragments: Vec<Fragment> = self.containers_moved(Some(&from), &to, Unit::Line).await;
        let mut said = Vec::new();
        let mut came_from = &from.piece.node;
        for part in &parts {
            let run = part.run();
            if part.piece.node != *came_from && !doc::is_plain(part.piece.subject.role()) {
                said.extend(self.what_it_is_first(&part.piece.subject));
            }
            said.extend(self.in_line(&part.piece, Range { start: run.start, end: run.end }, doc::Came::Moving));
            came_from = &part.piece.node;
        }
        if said.is_empty() {
            said.push(Fragment::Message(self.msg(Message::Blank)));
        }
        fragments.extend(said);
        if self.browse.selection.take().is_some() {
            fragments.push(Fragment::Message(self.msg(Message::SelectionRemoved)));
        }
        let node = to.piece.object_at(to.offset);
        self.say(Presentation { fragments }, Some(node), Some(at), Some(COMMAND_GROUP), Priority::Interrupt, false);
        self.place(to).await;
    }
}
