//! What is chosen from: a combo box and a list box are read as what is
//! chosen in them, never as all they offer (NVDA's rule). Browsers give all
//! of it as their text, and all of it is inside them.

use super::pieces::Around;
use super::*;

/// Items of a list looked at for the chosen one, where the list does not tell it itself.
const MAX_ITEMS_ASKED: usize = 64;

/// What a combo box is chosen from: the list, tree or grid it opens, or an
/// item of one.
pub(in crate::provider) fn is_chosen_from(role: u32) -> bool {
    use raw::*;
    matches!(role, MENU | MENU_ITEM | LIST | LIST_BOX | LIST_ITEM | TREE | TREE_ITEM | TREE_TABLE | TABLE)
}

/// What a combo box says itself that is chosen in it, as the attribute
/// `valuetext`. Firefox, since version 162, has no list in one that is
/// closed, and nothing else tells it.
pub(in crate::provider) fn chosen_as_said(attributes: &HashMap<String, String>) -> Option<String> {
    attributes.get("valuetext").map(|words| words.trim().to_string()).filter(|words| !words.is_empty())
}

impl AtspiProvider {
    /// The item chosen in a combo box or a list box, the first of several:
    /// as it says itself, or as its items say of themselves.
    async fn chosen_in(&self, n: &NodeId) -> Option<NodeId> {
        if let Ok(Some(item)) = self.selection_within(n).await {
            return Some(item);
        }
        let mut level = vec![n.clone()];
        // The items of a closed combo box are in the menu inside it.
        for _ in 0..2 {
            let found = join_all(level.iter().map(|n| self.children(n))).await;
            let items: Vec<NodeId> = found.into_iter().filter_map(Result::ok).flatten().take(MAX_ITEMS_ASKED).collect();
            let states = join_all(items.iter().map(|item| self.states(item))).await;
            if let Some(chosen) = states.iter().position(|s| s.as_ref().is_ok_and(|s| s.contains(State::Selected))) {
                return items.into_iter().nth(chosen);
            }
            level = items;
        }
        None
    }

    /// What an item is called, or the text of it when it is called nothing.
    async fn item_words(&self, item: &NodeId) -> String {
        match self.called(item).await {
            Ok(name) if !name.trim().is_empty() => name.trim().to_string(),
            _ => self.text_of(item, 1).await.unwrap_or_default().trim().to_string(),
        }
    }

    /// What a combo box shows that has no text but that of its list: what is
    /// chosen in it, or with nothing chosen what it is called.
    pub(super) async fn combo_box_words(&self, n: &NodeId) -> String {
        if let Some(words) = self.attributes(n).await.ok().as_ref().and_then(chosen_as_said) {
            return words;
        }
        if let Some(item) = self.chosen_in(n).await {
            let words = self.item_words(&item).await;
            if !words.is_empty() {
                return words;
            }
        }
        self.called(n).await.unwrap_or_default().trim().to_string()
    }

    /// What a list box is read as: the item chosen in it, and with none
    /// chosen its first, as NVDA has it (`getSelectedItem`). An empty one is
    /// what it is called.
    pub(super) async fn list_box_words(&self, n: &NodeId) -> String {
        let item = match self.chosen_in(n).await {
            Some(item) => Some(item),
            None => self.child_at(n, 0).await.ok().flatten(),
        };
        if let Some(item) = item {
            let words = self.item_words(&item).await;
            if !words.is_empty() {
                return words;
            }
        }
        self.called(n).await.unwrap_or_default().trim().to_string()
    }

    /// The same as the text of a list box in a piece, where one that has
    /// nothing to say keeps its place (see `keeps_a_place`).
    pub(super) async fn list_box_text(&self, n: &NodeId, depth: usize, around: Around) -> Vec<char> {
        let mut chars: Vec<char> = self.list_box_words(n).await.chars().collect();
        if depth > 0 && chars.is_empty() && around.keeps(raw::LIST_BOX) {
            chars.push(OBJECT_CHAR);
        }
        chars
    }
}
