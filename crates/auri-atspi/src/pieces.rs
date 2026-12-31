//! A piece of a document as text: the text of the object with the text of
//! the objects inside it in place, and where each of those objects is.
//!
//! Browsers give the text of an object with one placeholder character for
//! each object inside it; which object stands behind a placeholder is asked
//! through the hypertext interface. A piece is put together from that, a few
//! levels deep and bounded in length, and its white space is made regular:
//! what the application breaks into lines stays broken, everything else is
//! one space.

use super::*;
use auri_ax::{Inline, PieceText, TextStyle, OBJECT_CHAR};
use styles::Asked;

#[path = "styles.rs"]
mod styles;

/// Characters of text read from one object of a piece.
const MAX_PIECE_TEXT: i32 = 200_000;
/// Characters of one piece.
const MAX_PIECE_CHARS: usize = 400_000;
/// Objects inside one object that are looked at.
const MAX_INSIDE: usize = 256;
/// Objects inside a piece that are told to the reader.
const MAX_INLINE: usize = 256;
/// Levels climbed when looking for the piece an object is in.
const MAX_CLIMB: usize = 32;
/// Controls that keep a place in the text of a piece when they have
/// neither text nor name: they are said by what they are.
const PLACED_WHEN_EMPTY: [u32; 13] = [
    raw::CHECK_BOX,
    raw::RADIO_BUTTON,
    raw::ENTRY,
    raw::COMBO_BOX,
    raw::LIST_BOX,
    raw::SLIDER,
    raw::SPIN_BUTTON,
    raw::TOGGLE_BUTTON,
    raw::SWITCH,
    raw::PUSH_BUTTON,
    // The bar of a page that is loading is seldom called anything.
    raw::PROGRESS_BAR,
    // Nor is a meter.
    raw::LEVEL_BAR,
    raw::PASSWORD_TEXT,
];
/// What keeps a place as well in a line of a block that has no word of its
/// own: there each object is read by itself where the screen layout is off,
/// and said by what it is (a link around a picture nobody described, such a
/// picture). Among words it is passed over.
const PLACED_IN_A_BARE_LINE: [u32; 6] = [raw::LINK, raw::IMAGE, raw::MENU_ITEM, raw::CHECK_MENU_ITEM, raw::RADIO_MENU_ITEM, raw::PAGE_TAB];

/// Whether an object of this role keeps a place in the text of a piece when
/// it has neither text nor name. `bare`: nothing it stands in there has a
/// word of its own.
pub(super) fn keeps_a_place(role: u32, bare: bool) -> bool {
    PLACED_WHEN_EMPTY.contains(&role) || (bare && PLACED_IN_A_BARE_LINE.contains(&role))
}

/// What the objects around an object in a piece say of how it is read.
#[derive(Clone, Copy)]
pub(super) struct Around {
    /// Nothing it stands in there has a word of its own (see [`keeps_a_place`]).
    bare: bool,
    /// It is inside a combo box.
    combo_box: bool,
}

impl Around {
    /// Nothing is around the piece itself.
    pub(super) const PIECE: Around = Around { bare: true, combo_box: false };

    /// Whether an object of this role keeps its place here (see [`keeps_a_place`]).
    pub(super) fn keeps(self, role: u32) -> bool {
        keeps_a_place(role, self.bare)
    }
}

#[path = "pieces_text.rs"]
mod text;
use text::*;

impl AtspiProvider {
    /// The text of the object itself, placeholders included, up to the
    /// length of a piece, and whether there is more of it than that.
    async fn long_text(&self, n: &NodeId) -> Option<(String, bool)> {
        self.whole_text(n, MAX_PIECE_TEXT as usize).await
    }

    /// What an object is called as its text.
    async fn named(&self, n: &NodeId) -> Raw {
        Raw { chars: self.called(n).await.unwrap_or_default().trim().chars().collect(), ..Raw::default() }
    }

    /// The name of an object as its text, and for a link with none a name
    /// made from where it leads, as NVDA names it.
    async fn named_link(&self, n: &NodeId, role: u32) -> Raw {
        let named = self.named(n).await;
        if !named.chars.is_empty() || role != raw::LINK {
            return named;
        }
        Raw { chars: self.name_from_address(n).await.chars().collect(), ..Raw::default() }
    }

    /// The text of an object with the text of the objects inside it.
    /// `styled`: how each character is written is asked as well. `around`: what it stands
    /// in, inside the piece; the piece itself is asked with [`Around::PIECE`].
    /// `budget`: what the read of the piece may still read.
    fn raw_text<'a>(
        &'a self,
        n: &'a NodeId,
        depth: usize,
        styled: Option<Asked>,
        around: Around,
        budget: &'a Budget,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Raw> + Send + 'a>> {
        Box::pin(async move {
            let role = self.raw_role(n).await;
            // What a combo box is chosen from is laid out in its menu, not in
            // the line. How it is displayed is asked with the rest of the
            // attributes, once (see `walk_memo`).
            let block = !around.combo_box && matches!(role, Ok(role) if self.shown_as_block(n, role).await);
            Raw { block, ..self.raw_text_as(n, role, depth, styled, around, budget).await }
        })
    }

    /// The same for an object whose role was asked for already (`role`).
    fn raw_text_as<'a>(
        &'a self,
        n: &'a NodeId,
        role: AxResult<u32>,
        depth: usize,
        styled: Option<Asked>,
        around: Around,
        budget: &'a Budget,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Raw> + Send + 'a>> {
        Box::pin(async move {
            // Answers from the copy of a page, or told before in the same
            // walk, never wait: the deadline around the read of the piece
            // is given its chance to end it all the same.
            tokio::task::consume_budget().await;
            let role = match role {
                // An application that does not answer for an object of the
                // piece has not answered for the piece.
                Err(AxError::Unresponsive) => return Raw { failed: Some(AxError::Unresponsive), ..Raw::default() },
                // What does not say what it is may be a password field:
                // never its content.
                Err(_) => return self.named(n).await,
                Ok(role) => role,
            };
            // What a combo box is chosen from is no text of the page, open or
            // closed: the combo box is one thing to read, and shows what is
            // chosen or typed (NVDA's rule). Chromium gives the text of all
            // it offers as its own, which made a line of each item.
            if around.combo_box && chosen::is_chosen_from(role) {
                return Raw { role: Some(role), ..Raw::default() };
            }
            // A list box is read as the item chosen in it.
            if role == raw::LIST_BOX {
                return Raw { chars: self.list_box_text(n, depth, around).await, role: Some(role), ..Raw::default() };
            }
            // A formula is one object in the text, whatever it is made of:
            // what it says is made from its MathML. As a piece of its own it
            // is what is inside it. One the page gives no MathML for (a
            // picture, a word of its own) is read like any other object.
            if role == raw::MATH {
                match self.mathml(n).await {
                    Ok(Some(math)) => {
                        let facts = vec![(n.clone(), inline_names::Told { math: Some(math), ..Default::default() })];
                        let inside = if depth == 0 { vec![(0, 1, n.clone(), Some(role), 0)] } else { Vec::new() };
                        return Raw { chars: vec![OBJECT_CHAR], inside, role: Some(role), facts, ..Raw::default() };
                    }
                    Err(AxError::Unresponsive) => return Raw { failed: Some(AxError::Unresponsive), ..Raw::default() },
                    _ => {}
                }
            }
            // Never the content of a password field, wherever it sits. What
            // the attributes of an object inside say of it is asked beside.
            let (text, told) = tokio::join!(
                async {
                    match role {
                        raw::PASSWORD_TEXT => None,
                        _ => self.long_text(n).await,
                    }
                },
                async {
                    match depth {
                        0 => inline_names::Told::default(),
                        _ => self.told_inside(n, role).await,
                    }
                },
            );
            let role = if told.marked { styles::MARK } else { role };
            let facts = if told.says_more() { vec![(n.clone(), told.clone())] } else { Vec::new() };
            // A link or a button the page names itself is that name, not what it holds (NVDA's rule).
            if told.explicit_name {
                let named = self.named(n).await;
                if !named.chars.is_empty() {
                    return Raw { role: Some(role), facts, ..named };
                }
            }
            let Some((text, more)) = text else {
                let mut named = Raw { role: Some(role), facts, ..self.named_link(n, role).await };
                // A control inside a piece that has neither text nor name
                // (a check box next to the words that go with it) keeps a
                // place: without one the reader would pass it unseen.
                if depth > 0 && named.chars.is_empty() && around.keeps(role) {
                    named.chars.push(OBJECT_CHAR);
                }
                return named;
            };
            budget.add_text(&text);
            // What a mark holds is marked, and so is everything inside it.
            let styled = styled.map(|asked| asked.inside(role));
            let placeholders = text.chars().filter(|c| *c == OBJECT_CHAR).count();
            // What is inside something read as a whole, or stands among
            // words, is part of that.
            let whole = read_as_a_whole(role);
            let inside = Around {
                bare: around.bare && !whole && !text.chars().any(|c| c != OBJECT_CHAR && !c.is_whitespace()),
                combo_box: around.combo_box || role == raw::COMBO_BOX,
            };
            // The runs of its own text are asked along with the objects inside it.
            let (own, objects) = tokio::join!(
                async {
                    match styled {
                        // Which languages it is in is no reason to read it late, or not at all.
                        Some(Asked::Languages) => {
                            let languages = self.char_styles(n, &text, Asked::Languages);
                            tokio::time::timeout(styles::LANGUAGES_WITHIN, languages).await.ok().and_then(Result::ok).map(Ok)
                        }
                        Some(asked) => Some(self.char_styles(n, &text, asked).await),
                        None => None,
                    }
                },
                join_all((0..placeholders.min(MAX_INSIDE)).map(|i| self.embedded(n, i as i32))),
            );
            // Never an object read already in this piece (one that names
            // itself), nor more objects than one piece reads, nor more once
            // the piece holds as much text as it may: the text ends there.
            let objects: Vec<Option<NodeId>> = budget.followed(objects);
            // All of them at once: one after the other, a paragraph of many
            // links would take a deadline each. Below the last level that is
            // looked into, an object is what it is called.
            let texts = join_all(objects.iter().map(|object| async move {
                match object {
                    Some(o) if depth >= MAX_TEXT_DEPTH => Some(self.named(o).await),
                    Some(o) => Some(self.raw_text(o, depth + 1, styled, inside, budget).await),
                    None => None,
                }
            }))
            .await;
            let inner: Vec<(Option<NodeId>, Option<Raw>)> = objects.into_iter().zip(texts).collect();
            let written = match &own {
                Some(Ok(own)) => styles::assembled(&text, own, &inner),
                _ => Vec::new(),
            };
            let mut raw = Raw { role: Some(role), ..assemble(&text, more, inner) };
            raw.facts.extend(facts.iter().cloned());
            match own {
                Some(Ok(_)) => {
                    raw.styles = written;
                    raw.styles.truncate(raw.chars.len());
                }
                // How the piece itself is written cannot be had: that is
                // told, not guessed. An object inside it is written as its
                // placeholder is (its styles stay empty), unless its
                // application did not answer.
                Some(Err(e)) if depth == 0 || matches!(e, AxError::Unresponsive) => raw.failed = raw.failed.take().or(Some(e)),
                _ => {}
            }
            // Something read as a whole with nothing in it that reads (a
            // link around a picture nobody described) is what it is called,
            // and keeps a place as one without text does. A link that is a
            // piece of its own (one the page lays out as a block) is called
            // so too, by where it leads where nothing names it, and so is any
            // other but a field, whose text is what is typed into it.
            if (depth > 0 || picture_names::called_when_blank(role)) && whole && raw.failed.is_none() && !raw.cut && is_blank(&raw.chars) {
                let mut named = self.named_link(n, role).await;
                if depth > 0 && named.chars.is_empty() && around.keeps(role) {
                    named.chars.push(OBJECT_CHAR);
                }
                if depth > 0 || !named.chars.is_empty() {
                    raw = Raw { role: Some(role), facts: facts.clone(), ..named };
                }
            }
            // A box around nothing but pictures nobody described is what the
            // page calls it, when it calls it anything (see `picture_names`).
            if picture_names::takes_its_words(role) && raw.failed.is_none() && !raw.cut && only_pictures(&raw) {
                let named = self.named(n).await;
                if !named.chars.is_empty() && !are_icons(&named.chars) {
                    return Raw { role: Some(role), facts, ..named };
                }
            }
            // Nor does one read that holds nothing but pictures of a font
            // of icons: it is what it is called in words, if in any.
            if whole && raw.failed.is_none() && !raw.cut && are_icons(&raw.chars) {
                let named = self.named(n).await;
                if !named.chars.is_empty() && !are_icons(&named.chars) {
                    // Written as the picture is.
                    let styles = raw.styles.first().map_or_else(Vec::new, |style| vec![style.clone(); named.chars.len()]);
                    raw = Raw { role: Some(role), facts: facts.clone(), styles, ..named };
                }
            }
            raw
        })
    }

    pub(in crate::provider) async fn flat_piece(&self, n: &NodeId) -> AxResult<PieceText> {
        walk_memo::remembering(self.flat_piece_asked(n, None)).await
    }

    /// The same with the languages its parts are in.
    pub(in crate::provider) async fn flat_piece_with_languages(&self, n: &NodeId) -> AxResult<PieceText> {
        walk_memo::remembering(self.flat_piece_asked(n, Some(Asked::Languages))).await
    }

    /// How the block of the run `n` is laid out is asked now, once: its
    /// text and every object in it ask for it again, all at the same time,
    /// and are answered from what this one was told (see `walk_memo`).
    async fn block_asked(&self, n: &NodeId) {
        if let Some((block, _)) = run_of(n) {
            let _ = self.layout_of(&block).await;
        }
    }

    async fn flat_piece_asked(&self, n: &NodeId, written: Option<Asked>) -> AxResult<PieceText> {
        self.block_asked(n).await;
        // An object that is gone is said to be gone, not read as nothing.
        let role = self.raw_role(n).await?;
        // A list one reads through is its items, each a piece of its own.
        if role == raw::LIST {
            return Ok(PieceText::default());
        }
        // A piece that cannot be put together in time is not read as
        // nothing either: the reader says that the application is slow.
        let budget = Budget::of(n, MAX_PIECE_CHARS);
        let raw = tokio::time::timeout(self.caller.timeout * WALK_DEADLINES, self.raw_text_as(n, Ok(role), 0, written, Around::PIECE, &budget))
            .await
            .map_err(|_| AxError::Unresponsive)?;
        if let Some(e) = raw.failed {
            return Err(e);
        }
        let (text, map) = regular(&raw.chars, &raw.edges);
        let languages = styles::languages(&raw, &map, text.len());
        let placed = placed(raw.inside, &map, raw.chars.len());
        let told = join_all(placed.iter().map(|(_, _, o, role, _)| self.told(o, *role))).await;
        let mut inline = inline_of(placed, told)?;
        for (node, facts) in raw.facts {
            for object in inline.iter_mut().filter(|i| i.node == node) {
                (object.current, object.details, object.math) = (facts.current, facts.details, facts.math.clone());
                (object.description, object.level) = (facts.description.clone(), facts.level);
            }
        }
        // Called a formula, without the MathML of one: its text is all it is.
        for object in inline.iter_mut().filter(|i| i.role == auri_ax::Role::Math && i.math.is_none()) {
            object.role = auri_ax::Role::Unknown(raw::MATH);
        }
        Ok(PieceText { text: text.into_iter().collect(), inline, truncated: raw.cut, languages })
    }

    /// Where the character `offset` of the text of `piece` (as `flat_piece`
    /// gives it, or its end) is in the objects of the application: the
    /// object whose own text holds it and the offset there, a placeholder
    /// counting one. `deep`: in the innermost object inside the piece that
    /// holds it (a link, for a character of its text); otherwise in the
    /// piece's own object, where what lies inside an object of it is at
    /// that object's placeholder, or past it for the end of a range
    /// (`towards_end`). A run's place is in its block.
    pub(in crate::provider) async fn text_point(&self, piece: &NodeId, offset: usize, deep: bool, towards_end: bool) -> AxResult<(NodeId, i32)> {
        walk_memo::remembering(self.text_point_asked(piece, offset, deep, towards_end)).await
    }

    async fn text_point_asked(&self, piece: &NodeId, offset: usize, deep: bool, towards_end: bool) -> AxResult<(NodeId, i32)> {
        let role = self.raw_role(piece).await?;
        let budget = Budget::of(piece, MAX_PIECE_CHARS);
        let raw = tokio::time::timeout(self.caller.timeout * WALK_DEADLINES, self.raw_text_as(piece, Ok(role), 0, None, Around::PIECE, &budget))
            .await
            .map_err(|_| AxError::Unresponsive)?;
        if let Some(e) = raw.failed {
            return Err(e);
        }
        let (text, map) = regular(&raw.chars, &raw.edges);
        let at = raw_index(&raw.chars, &map, offset, text.len());
        let (object, own) = own_offset(&raw.inside, piece, at, deep, towards_end);
        let own = i32::try_from(own).map_err(|_| AxError::Gone)?;
        // A run's offsets are those of its block, from where the run starts.
        match run_of(&object) {
            Some(_) => {
                let (block, start, ..) = self.run_part(&object).await.ok_or(AxError::Gone)?;
                Ok((block, own + i32::try_from(start).map_err(|_| AxError::Gone)?))
            }
            None => Ok((object, own)),
        }
    }

    /// What is asked of an object inside a piece to tell it. Its role was
    /// mostly asked while the text was put together (`known`).
    async fn told(&self, o: &NodeId, known: Option<u32>) -> Told {
        match known {
            Some(role) => (Ok(role), self.states(o).await),
            None => tokio::join!(self.raw_role(o), self.states(o)),
        }
    }

    /// The piece `node` is or is inside of (true), or the first piece inside
    /// it when it is something that holds pieces (false).
    pub(in crate::provider) async fn piece_around(&self, document: &NodeId, node: &NodeId) -> AxResult<(NodeId, bool)> {
        let walk = async {
            // The outermost object above that is read as one piece.
            let (lineage, ended) = self.lineage(document, node, MAX_CLIMB).await;
            // Not answered, or taken out of the page: it is no piece of this document.
            if let Some(why) = ended {
                return Err(why);
            }
            // In the text of a block that holds runs, the run is the piece.
            let outer = self.outermost_piece(node, &Self::above_in(&lineage, document)).await?;
            if let Some(piece) = self.in_its_run(outer, &lineage).await {
                return Ok((piece, true));
            }
            // Something that holds pieces and is none itself: its first one.
            // Nothing above it is one piece and it holds pieces, so the walk
            // starts inside it: neither is asked a second time.
            let inside = if node == document {
                None
            } else {
                match self.piece(node).await? {
                    Piece::Inside(children) => Some(children),
                    _ => return Ok((node.clone(), true)),
                }
            };
            if let Some(first) = self.walk_from(document, &lineage, node.clone(), true, inside, true).await? {
                // With nothing to read inside it (an empty list), the
                // search goes on past it: that is not a piece of it.
                if node == document || self.is_inside(&first, node).await {
                    return Ok((first, false));
                }
            }
            Ok((node.clone(), true))
        };
        tokio::time::timeout(self.caller.timeout * WALK_DEADLINES, walk_memo::remembering(walk)).await.map_err(|_| AxError::Unresponsive)?
    }

    /// True when `outer` is among the objects above `inner`, a bounded number of levels up.
    async fn is_inside(&self, inner: &NodeId, outer: &NodeId) -> bool {
        let mut up = inner.clone();
        for _ in 0..MAX_CLIMB {
            match self.parent_of(&up).await {
                Ok(Some(parent)) if &parent == outer => return true,
                Ok(Some(parent)) => up = parent,
                _ => return false,
            }
        }
        false
    }
}

#[cfg(test)]
#[path = "pieces_tests.rs"]
mod tests;
