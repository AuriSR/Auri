//! Lists gone through by the first letters of their items: the children of one object, each saying its name.

use crate::MockProvider;
use auri_ax::{AxError, AxResult, ItemList, NodeId, Went};
use std::collections::HashSet;

#[derive(Default)]
pub(crate) struct Items {
    /// The item the application has its keyboard on, once a test or Auri has put it on one.
    keyboard: Option<NodeId>,
    /// Items the application filters out: they take no focus.
    hidden: HashSet<NodeId>,
    /// Items that do not answer.
    silent: HashSet<NodeId>,
    asked: usize,
    /// The application does not say that an item has the focus.
    quiet: bool,
}

impl MockProvider {
    /// The application has its keyboard on `node` now, whatever Auri heard of it.
    pub fn keyboard_goes_to(&self, node: &NodeId) {
        self.lock().items.keyboard = Some(node.clone());
    }

    /// The item with the keyboard, as Auri or a test put it there.
    pub fn keyboard_item(&self) -> Option<NodeId> {
        self.lock().items.keyboard.clone()
    }

    pub fn say_nothing_of_items(&self) {
        self.lock().items.quiet = true;
    }

    pub fn hide_item(&self, node: &NodeId) {
        self.lock().items.hidden.insert(node.clone());
    }

    pub fn silence_item(&self, node: &NodeId) {
        self.lock().items.silent.insert(node.clone());
    }

    /// How many items were asked for their text since the last call.
    pub fn items_asked(&self) -> usize {
        std::mem::take(&mut self.lock().items.asked)
    }

    pub(crate) fn item_list_of(&self, item: &NodeId) -> AxResult<Option<ItemList>> {
        let (siblings, list) = self.children_of_parent(item)?;
        let at = siblings.iter().position(|s| s == item).map(|at| at as i32);
        Ok(Some(ItemList { list, count: siblings.len() as i32, at, column: None }))
    }

    pub(crate) fn item_texts_of(&self, list: &ItemList, places: &[i32]) -> Vec<Option<String>> {
        let items = self.all_children(&list.list).unwrap_or_default();
        let mut g = self.lock();
        g.items.asked += places.len();
        let text = |place: &i32| {
            let item = items.get(*place as usize)?;
            (!g.items.silent.contains(item)).then(|| g.nodes.get(item).map(|n| n.snapshot.name.clone()).unwrap_or_default())
        };
        places.iter().map(text).collect()
    }

    pub(crate) fn item_has_the_keyboard(&self, list: &ItemList, place: Option<i32>) -> AxResult<bool> {
        let items = self.all_children(&list.list)?;
        let item = place.and_then(|place| items.get(place as usize));
        Ok(self.lock().items.keyboard.as_ref().is_none_or(|k| Some(k) == item))
    }

    pub(crate) fn item_gone_to(&self, list: &ItemList, place: i32) -> AxResult<Went> {
        let item = self.all_children(&list.list)?.get(place as usize).cloned();
        let mut g = self.lock();
        if g.refuses_focus {
            return Err(AxError::NotSupported);
        }
        let Some(item) = item.filter(|item| !g.items.hidden.contains(item)) else { return Ok(Went::Nowhere) };
        g.items.keyboard = Some(item.clone());
        Ok(if g.items.quiet { Went::Untold(item) } else { Went::There })
    }
}
