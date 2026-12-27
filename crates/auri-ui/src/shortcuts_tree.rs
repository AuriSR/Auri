//! The tree of the window of input gestures, as NVDA's: the categories,
//! the commands of each by their names, and the keys of each command.
//!
//! It is a list of rows that says it is a tree: each row is an item of the
//! tree with its level, its place among the items beside it, and whether it
//! is open, and the rows of what is closed are not there. Up and Down go
//! from row to row, Right opens an item (and goes into it when it is open),
//! Left closes it (and goes to the item it is in when it is closed), a
//! letter goes to the next item that starts with it, as in a tree of
//! Windows that NVDA's dialog is.

use super::Win;
use auri_i18n::Ui;
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::rc::Rc;

/// An item of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Node {
    Category(String),
    Command(String),
    /// The `index`th key of a command, in the order Auri gives them.
    Gesture { command: String, index: usize },
    /// The key that is being entered for a command.
    Pending(String),
}

/// A row as it is shown.
struct Shown {
    node: Node,
    level: i32,
    label: String,
    /// `None` for an item that holds nothing.
    open: Option<bool>,
}

impl Node {
    /// The command an item is of, or is.
    pub(crate) fn command(&self) -> Option<&str> {
        match self {
            Node::Category(_) => None,
            Node::Command(c) | Node::Pending(c) | Node::Gesture { command: c, .. } => Some(c),
        }
    }

    fn parent(&self, win: &Win) -> Option<Node> {
        match self {
            Node::Category(_) => None,
            Node::Command(c) => win.commands.borrow().iter().find(|k| k.id == *c).map(|k| Node::Category(k.category.clone())),
            Node::Gesture { command, .. } | Node::Pending(command) => Some(Node::Command(command.clone())),
        }
    }
}

impl Win {
    /// The items to show, in order: what the filter leaves, open where it is open.
    fn visible(&self) -> Vec<Shown> {
        let language = self.ctx.language.get();
        let low = |text: &str| auri_i18n::lowercase(language, text);
        let words: Vec<String> = low(self.filter.text().as_str()).split_whitespace().map(str::to_string).collect();
        let filtering = !words.is_empty();
        let commands = self.commands.borrow();
        let bindings = self.bindings.borrow();
        let pending = self.pending.borrow().clone();
        let mut categories: Vec<(String, String)> = self.categories.borrow().iter().map(|c| (c.id.clone(), c.label.clone())).collect();
        categories.sort_by_key(|(_, label)| low(label));
        let mut out = Vec::new();
        for (id, label) in categories {
            let mut listed: Vec<&auri_protocol::KeymapCommand> = commands
                .iter()
                .filter(|c| c.category == id && c.listed)
                .filter(|c| {
                    let text = low(&c.name);
                    words.iter().all(|w| text.contains(w.as_str()))
                })
                .collect();
            if listed.is_empty() {
                continue;
            }
            listed.sort_by_key(|c| low(&c.name));
            // A filter opens every category it leaves something in, as NVDA's does.
            let open = filtering || self.open_categories.borrow().contains(&id);
            out.push(Shown { node: Node::Category(id.clone()), level: 1, label, open: Some(open) });
            if !open {
                continue;
            }
            for command in listed {
                let keys: Vec<&auri_protocol::BindingInfo> = bindings.iter().filter(|b| b.command == command.id).collect();
                let entering = pending.as_deref() == Some(command.id.as_str());
                let open = entering || self.open_commands.borrow().contains(&command.id);
                let holds = !keys.is_empty() || entering;
                out.push(Shown { node: Node::Command(command.id.clone()), level: 2, label: command.name.clone(), open: holds.then_some(open) });
                if !(open && holds) {
                    continue;
                }
                for (index, binding) in keys.iter().enumerate() {
                    out.push(Shown { node: Node::Gesture { command: command.id.clone(), index }, level: 3, label: self.display(binding), open: None });
                }
                if entering {
                    out.push(Shown { node: Node::Pending(command.id.clone()), level: 3, label: self.ctx.text(Ui::EnterGesture), open: None });
                }
            }
        }
        out
    }

    /// Show the items as they are now, with `keep` chosen (or what holds it,
    /// when it is no longer shown), and the focus on it when `focus`. The
    /// rows of items that stay are kept: the one that has the focus keeps it,
    /// and says what changed of it (that it is open).
    pub(crate) fn rebuild(&self, keep: Option<Node>, focus: bool) {
        let shown = self.visible();
        let old: Vec<(Node, gtk::ListBoxRow)> = std::mem::take(&mut *self.rows.borrow_mut());
        let stays = |node: &Node| shown.iter().any(|s| s.node == *node);
        for (node, row) in &old {
            if !stays(node) {
                self.tree.remove(row);
            }
        }
        let mut rows = Vec::with_capacity(shown.len());
        for (i, item) in shown.iter().enumerate() {
            // Its place among the items beside it: those of its level since the item above it.
            let start = shown[..i].iter().rposition(|s| s.level < item.level).map_or(0, |p| p + 1);
            let end = shown[i..].iter().position(|s| s.level < item.level).map_or(shown.len(), |p| i + p);
            let siblings: Vec<usize> = (start..end).filter(|j| shown[*j].level == item.level).collect();
            let place = siblings.iter().position(|j| *j == i).unwrap_or(0) + 1;
            let row = match old.iter().find(|(n, _)| *n == item.node) {
                Some((_, row)) => row.clone(),
                None => {
                    let row = gtk::ListBoxRow::builder().accessible_role(gtk::AccessibleRole::TreeItem).build();
                    let margin = 8 + 24 * (item.level - 1);
                    row.set_child(Some(&gtk::Label::builder().xalign(0.0).margin_start(margin).margin_end(8).margin_top(3).margin_bottom(3).build()));
                    self.tree.insert(&row, i as i32);
                    row
                }
            };
            if let Some(label) = row.child().and_downcast::<gtk::Label>() {
                if label.label() != item.label {
                    label.set_label(&item.label);
                }
            }
            row.update_property(&[gtk::accessible::Property::Label(&item.label), gtk::accessible::Property::Level(item.level)]);
            row.update_relation(&[gtk::accessible::Relation::PosInSet(place as i32), gtk::accessible::Relation::SetSize(siblings.len() as i32)]);
            match item.open {
                Some(open) => row.update_state(&[gtk::accessible::State::Expanded(Some(open))]),
                None => row.reset_state(gtk::AccessibleState::Expanded),
            }
            rows.push((item.node.clone(), row));
        }
        let nodes: Vec<Node> = shown.into_iter().map(|s| s.node).collect();
        *self.rows.borrow_mut() = rows;
        // What is kept, or what holds it, or the first item.
        let mut wanted = keep;
        let index = loop {
            match &wanted {
                Some(node) => match nodes.iter().position(|n| n == node) {
                    Some(i) => break Some(i),
                    None => wanted = node.parent(self),
                },
                None => break (!nodes.is_empty()).then_some(0),
            }
        };
        *self.nodes.borrow_mut() = nodes;
        if let Some(row) = index.and_then(|i| self.tree.row_at_index(i as i32)) {
            if self.tree.selected_row().as_ref() != Some(&row) {
                self.tree.select_row(Some(&row));
            }
            if focus && !row.has_focus() {
                row.grab_focus();
            }
        }
        self.refresh_buttons();
    }

    /// The item that is chosen.
    pub(crate) fn chosen(&self) -> Option<Node> {
        let index = self.tree.selected_row()?.index();
        self.nodes.borrow().get(usize::try_from(index).ok()?).cloned()
    }

    /// Add, Change and Remove as NVDA has them: Add on a command or a key,
    /// Change and Remove on a key, none while a key is being entered.
    pub(crate) fn refresh_buttons(&self) {
        let chosen = self.chosen();
        let entering = self.pending.borrow().is_some();
        let on_key = matches!(chosen, Some(Node::Gesture { .. }));
        self.add.set_sensitive(!entering && matches!(chosen, Some(Node::Command(_) | Node::Gesture { .. })));
        self.change.set_sensitive(!entering && on_key);
        self.remove.set_sensitive(!entering && on_key);
    }

    /// Show `node`, opening what holds it, and put the focus on it.
    pub(crate) fn focus_node(&self, node: Node) {
        let mut up = node.parent(self);
        while let Some(holder) = up {
            match &holder {
                Node::Category(c) => {
                    self.open_categories.borrow_mut().insert(c.clone());
                }
                Node::Command(c) => {
                    self.open_commands.borrow_mut().insert(c.clone());
                }
                _ => {}
            }
            up = holder.parent(self);
        }
        self.rebuild(Some(node), true);
    }

    fn set_open(&self, node: &Node, open: bool) {
        match node {
            Node::Category(c) => {
                let mut set = self.open_categories.borrow_mut();
                if open { set.insert(c.clone()) } else { set.remove(c) };
            }
            Node::Command(c) => {
                let mut set = self.open_commands.borrow_mut();
                if open { set.insert(c.clone()) } else { set.remove(c) };
            }
            _ => {}
        }
    }

    /// A key pressed in the tree. `Stop` for what the tree did with it.
    pub(crate) fn tree_key(self: &Rc<Self>, key: gdk::Key) -> glib::Propagation {
        let Some(node) = self.chosen() else { return glib::Propagation::Proceed };
        let index = self.tree.selected_row().map_or(0, |r| r.index().max(0) as usize);
        let shown = self.visible();
        let open = shown.iter().find(|s| s.node == node).and_then(|s| s.open);
        let filtering = !self.filter.text().trim().is_empty();
        match key {
            gdk::Key::Right | gdk::Key::KP_Right => {
                match open {
                    // Closed: it opens.
                    Some(false) => {
                        self.set_open(&node, true);
                        self.rebuild(Some(node), true);
                    }
                    // Open: into what it holds.
                    Some(true) => {
                        if let Some(row) = self.tree.row_at_index(index as i32 + 1) {
                            self.tree.select_row(Some(&row));
                            row.grab_focus();
                        }
                    }
                    None => {}
                }
                glib::Propagation::Stop
            }
            gdk::Key::Left | gdk::Key::KP_Left => {
                // Open (and not held open by the filter): it closes. Otherwise to what holds it.
                if open == Some(true) && !(filtering && matches!(node, Node::Category(_))) && !matches!(node, Node::Pending(_)) {
                    self.set_open(&node, false);
                    self.rebuild(Some(node), true);
                } else if let Some(parent) = node.parent(self) {
                    self.rebuild(Some(parent), true);
                }
                glib::Propagation::Stop
            }
            other => {
                // A letter: the next item that starts with it, around the end.
                let Some(typed) = other.to_unicode().filter(|c| c.is_alphanumeric()) else { return glib::Propagation::Proceed };
                let language = self.ctx.language.get();
                let typed = auri_i18n::lowercase(language, &typed.to_string());
                let count = shown.len();
                let found = (1..=count).map(|n| (index + n) % count).find(|i| auri_i18n::lowercase(language, &shown[*i].label).starts_with(&typed));
                if let Some(row) = found.and_then(|i| self.tree.row_at_index(i as i32)) {
                    self.tree.select_row(Some(&row));
                    row.grab_focus();
                }
                glib::Propagation::Stop
            }
        }
    }
}
