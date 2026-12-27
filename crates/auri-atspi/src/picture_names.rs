//! What holds nothing but pictures nobody described is read by its own
//! words, where the page gives it any: a box one can click around the
//! drawing of a clipboard, called "Copy code". NVDA renders the name of such
//! a box where nothing useful is inside it (`nodeHasUsefulContent`), and Orca
//! takes the description of an object without a name for its name. Read by
//! what is inside it, all there is to hear is "image".

use super::*;

/// Objects inside a box that are looked at: what is drawn around one
/// picture is a few, and anything larger is read by what it holds.
const MAX_PARTS: usize = 8;

/// What only holds what is in it, and is said by its own words when that is
/// nothing to hear. Not a list, a table or a landmark: those say what they are.
pub(super) fn takes_its_words(role: u32) -> bool {
    use raw::*;
    matches!(
        role,
        SECTION
            | PARAGRAPH
            | PANEL
            | GROUPING
            | FILLER
            | LIST_ITEM
            | TREE_ITEM
            | STATIC
            | LABEL
            | BLOCK_QUOTE
            | CAPTION
            | TABLE_CELL
            | COLUMN_HEADER
            | ROW_HEADER
            | TABLE_COLUMN_HEADER
            | TABLE_ROW_HEADER
    )
}

/// Whether an object of this role with nothing to read in it is called what
/// the page calls it. Not a field: its text is what is typed into it.
pub(super) fn called_when_blank(role: u32) -> bool {
    takes_its_words(role) || (read_as_a_whole(role) && !matches!(role, raw::ENTRY | raw::SPIN_BUTTON | raw::PASSWORD_TEXT))
}

/// Neither a word nor an object in this text that the reader would miss.
fn says_nothing(text: &str) -> bool {
    let own: String = text.chars().filter(|c| *c != OBJECT_CHAR).collect();
    own.trim().is_empty() || auri_ax::only_icons(&own)
}

impl AtspiProvider {
    /// Whether `n`, of this role and without a word of its own, is read by
    /// what it is called and not by what it holds. What is asked to know is
    /// what the walk asks next anyway (see `walk_memo`); its words last.
    pub(super) async fn stands_for_its_pictures(&self, n: &NodeId, role: u32) -> bool {
        if !takes_its_words(role) {
            return false;
        }
        let Some(parts) = self.only_pictures_in(n).await else { return false };
        // One inside it that is called something is read by that.
        let called = join_all(std::iter::once(n).chain(&parts).map(|o| self.called(o))).await;
        let mut called = called.iter().map(|c| c.as_ref().is_ok_and(|c| !c.trim().is_empty()));
        called.next().unwrap_or(false) && !called.any(|c| c)
    }

    /// The pictures inside `n` and the boxes around them, when there is
    /// nothing else in it.
    async fn only_pictures_in(&self, n: &NodeId) -> Option<Vec<NodeId>> {
        let mut parts = Vec::new();
        let mut level = vec![n.clone()];
        for _ in 0..=MAX_TEXT_DEPTH {
            for holder in &level {
                if self.listed_count(holder).await.ok()? > MAX_PARTS {
                    return None;
                }
            }
            let inside = join_all(level.iter().map(|n| self.children(n))).await;
            let inside: Vec<NodeId> = inside.into_iter().collect::<AxResult<Vec<_>>>().ok()?.concat();
            if inside.is_empty() {
                return Some(parts);
            }
            if parts.len() + inside.len() > MAX_PARTS {
                return None;
            }
            let roles = join_all(inside.iter().map(|o| self.raw_role(o))).await;
            if !roles.iter().all(|r| r.as_ref().is_ok_and(|r| *r == raw::IMAGE || takes_its_words(*r))) {
                return None;
            }
            let texts = join_all(inside.iter().map(|o| self.whole_text(o, MAX_TEXT as usize))).await;
            if !texts.iter().flatten().all(|(text, _)| says_nothing(text)) {
                return None;
            }
            parts.extend(inside.iter().cloned());
            level = inside;
        }
        None
    }

    /// Whether anything above `from` may be read by its own words because it
    /// holds only pictures: not where `from` has words, or is a control.
    /// Asked once for all of what is above it.
    pub(super) async fn may_be_a_picture(&self, from: &NodeId) -> bool {
        let (role, text) = tokio::join!(self.raw_role(from), self.whole_text(from, MAX_TEXT as usize));
        role.is_ok_and(|r| r == raw::IMAGE || takes_its_words(r)) && text.is_none_or(|(text, _)| says_nothing(&text))
    }
}
