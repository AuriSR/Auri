//! What toolkits tell about an object only when they are asked: the key
//! that operates it, where it stands among its like, how deep it is in a
//! tree, whether the list it is in lets several be selected, what an empty
//! field shows in place of text, and where a link leads. Asked for the
//! object the user comes to, not for every object that is read on the way.

use super::*;

/// Children of a parent that are looked at to count the like of an object.
const MAX_SIBLINGS: usize = 64;
/// The same in a menu, which holds its hidden items as well.
const MAX_IN_MENU: usize = 128;
/// Rows of a tree that are looked at to tell which stand beside a row.
const MAX_ROWS: i32 = 128;
/// How long that may take: the row is said without its place rather than late.
const ROWS_WITHIN: Duration = Duration::from_millis(60);
/// Levels of a tree that are climbed.
const MAX_TREE_DEPTH: u32 = 16;
/// Relation type "node child of".
const RELATION_NODE_CHILD_OF: u32 = 7;
/// Platform state "multi selectable".
const STATE_MULTISELECTABLE: u32 = 18;

/// The key that operates an object, from what a toolkit says of it:
/// `"n;<Alt>f:n;<Control>n"` (a mnemonic, the way through the menus, an
/// accelerator), `"<Alt>d"`, `"Ctrl+N"`, `"Alt+F"`. Modifiers in lower
/// case and in one spelling, joined by `+`: `"control+N"`. An accelerator
/// counts before a mnemonic; a bare mnemonic is pressed with Alt outside a menu.
fn shortcut_of(binding: &str, in_menu: bool) -> Option<String> {
    let parts: Vec<&str> = binding.split(';').map(str::trim).collect();
    let (chosen, bare_mnemonic) = match parts.as_slice() {
        [_, _, accelerator, ..] if !accelerator.is_empty() => (*accelerator, false),
        [mnemonic, ..] if !mnemonic.is_empty() => (*mnemonic, parts.len() > 1 || mnemonic.chars().count() == 1),
        _ => return None,
    };
    let mut modifiers: Vec<&str> = Vec::new();
    let mut key = String::new();
    let mut rest = chosen;
    // `<Control><Shift>n`
    while let Some(tagged) = rest.strip_prefix('<') {
        let (name, after) = tagged.split_once('>')?;
        modifiers.push(name);
        rest = after;
    }
    // `Ctrl+Shift+N`; a lone `+` is the key itself.
    let mut pieces: Vec<&str> = rest.split('+').collect();
    if rest.ends_with('+') && rest.len() > 1 {
        pieces.truncate(pieces.len().saturating_sub(2));
        key.push('+');
    } else if let Some(last) = pieces.pop() {
        key.push_str(last.trim());
    }
    modifiers.extend(pieces.into_iter().map(str::trim).filter(|p| !p.is_empty()));
    if key.is_empty() {
        return None;
    }
    let mut said: Vec<String> = Vec::new();
    for modifier in modifiers {
        let known = match modifier.to_ascii_lowercase().as_str() {
            "control" | "ctrl" | "primary" => "control",
            "alt" | "mod1" => "alt",
            "shift" => "shift",
            "super" | "meta" | "mod4" => "super",
            _ => return None,
        };
        if !said.iter().any(|m| m == known) {
            said.push(known.to_string());
        }
    }
    if said.is_empty() && bare_mnemonic && !in_menu {
        said.push("alt".to_string());
    }
    // A key without a modifier operates nothing from elsewhere, except in
    // a menu that is open (one toolkit names the arrow that opens a list).
    if said.is_empty() && !in_menu {
        return None;
    }
    said.push(if key.chars().count() == 1 { key.to_uppercase() } else { key });
    Some(said.join("+"))
}

impl AtspiProvider {
    /// The value of a slider, spin button, progress bar or scroll bar. With
    /// the words the application gives for it, when it gives any: what a web
    /// page says a value means ("1 minute 5 seconds of 3 minutes", "Medium")
    /// arrives as the attribute `valuetext`, what a toolkit says as the text
    /// of the value.
    pub(in crate::provider) async fn value(&self, n: &NodeId, attributes: &HashMap<String, String>) -> Option<Value> {
        let c = &self.caller;
        let (cur, min, max, text) = tokio::join!(
            c.property(&n.app, &n.path, IFACE_VALUE, "CurrentValue"),
            c.property(&n.app, &n.path, IFACE_VALUE, "MinimumValue"),
            c.property(&n.app, &n.path, IFACE_VALUE, "MaximumValue"),
            c.property(&n.app, &n.path, IFACE_VALUE, "Text"),
        );
        let num = |v: Result<zbus::OwnedVariant, AxError>| v.ok().and_then(|v| f64::try_from(v).ok());
        let words = |s: String| Some(s.trim().to_string()).filter(|s| !s.is_empty());
        let text = attributes.get("valuetext").cloned().and_then(words).or_else(|| text.ok().and_then(|v| String::try_from(v).ok()).and_then(words));
        Some(Value { current: num(cur)?, minimum: num(min).unwrap_or(0.0), maximum: num(max).unwrap_or(0.0), text })
    }

    /// Fill in what was not read with the object itself. Everything under
    /// one deadline; what cannot be had in time is left out.
    pub(in crate::provider) async fn with_details(&self, mut s: Snapshot) -> Snapshot {
        let Some(node) = s.node.clone() else { return s };
        let role = s.role();
        use Role::*;
        let in_menu = matches!(role, MenuItem | CheckMenuItem | RadioMenuItem | Menu);
        let keyed = in_menu || matches!(role, Button | ToggleButton | CheckBox | RadioButton | Tab | Link | Entry | ComboBox);
        let counted = s.position.is_none() && matches!(role, ListItem | MenuItem | CheckMenuItem | RadioMenuItem | TreeItem | Tab | RadioButton);
        let in_tree = s.level.is_none() && matches!(role, TreeItem | Cell);
        let selectable = s.states.contains(State::Selectable) && matches!(role, ListItem | TreeItem | Cell);
        let c = &self.caller;
        let work = async {
            tokio::join!(
                self.attributes(&node),
                async {
                    if keyed {
                        c.call::<_, String>(&node.app, &node.path, IFACE_ACTION, "GetKeyBinding", &(0i32,)).await.ok()
                    } else {
                        None
                    }
                },
                async {
                    if counted {
                        self.place_among_siblings(&node, s.parent.as_ref(), role).await
                    } else if role == Cell && s.position.is_none() {
                        tokio::time::timeout(ROWS_WITHIN, self.place_of_row(&node)).await.ok().flatten()
                    } else {
                        None
                    }
                },
                async {
                    if in_tree {
                        self.tree_level(&node).await
                    } else {
                        None
                    }
                },
                async {
                    match s.parent.as_ref().filter(|_| selectable) {
                        Some(parent) => c
                            .call::<_, Vec<u32>>(&parent.app, &parent.path, IFACE_ACCESSIBLE, "GetState", &())
                            .await
                            .is_ok_and(|words| words.first().is_some_and(|low| low & (1 << STATE_MULTISELECTABLE) != 0)),
                        None => false,
                    }
                },
            )
        };
        let Ok((attributes, binding, place, level, several)) = tokio::time::timeout(c.timeout, work).await else { return s };
        let attributes = attributes.unwrap_or_default();
        let words = |text: &String| Some(text.trim().to_string()).filter(|t| !t.is_empty());
        s.shortcut =
            attributes.get("keyshortcuts").and_then(|k| shortcut_of(k, in_menu)).or_else(|| binding.as_deref().and_then(|b| shortcut_of(b, in_menu)));
        s.placeholder = attributes.get("placeholder-text").and_then(words).or_else(|| attributes.get("placeholder").and_then(words));
        s.position = s.position.or(place);
        s.level = s.level.or(level);
        s.in_multiselect |= several;
        s
    }

    /// The one-based place of `node` among the children of its parent that
    /// are of its kind, and how many of them there are. In a menu only the
    /// items that are shown count. `parent` is what the object said its
    /// parent is when it was read; asked for only when that is not known.
    pub(in crate::provider) async fn place_among_siblings(&self, node: &NodeId, parent: Option<&NodeId>, role: Role) -> Option<(u32, u32)> {
        let parent = match parent {
            Some(parent) => parent.clone(),
            None => self.parent_of(node).await.ok()??,
        };
        let count = self.caller.property(&parent.app, &parent.path, IFACE_ACCESSIBLE, "ChildCount").await.ok()?;
        let kind = |r: Role| {
            use Role::*;
            match r {
                MenuItem | CheckMenuItem | RadioMenuItem | Menu => MenuItem,
                other => other,
            }
        };
        let in_menu = kind(role) == Role::MenuItem;
        // A long list is not counted through: its items are asked for one by one.
        if usize::try_from(i32::try_from(count).ok()?).ok()? > if in_menu { MAX_IN_MENU } else { MAX_SIBLINGS } {
            return None;
        }
        let siblings = self.children(&parent).await.ok()?;
        let roles = join_all(siblings.iter().map(|sibling| self.raw_role(sibling))).await;
        let mut alike: Vec<&NodeId> = siblings
            .iter()
            .zip(roles)
            // The items of an icon view have the role of a picture (see `icons`).
            .filter(|(_, r)| r.as_ref().is_ok_and(|r| kind(Role::from_atspi(*r, false)) == kind(role) || (role == Role::ListItem && *r == raw::ICON)))
            .map(|(n, _)| n)
            .collect();
        if in_menu {
            // Programs keep items in a menu that they show only at times. The item the user is at is shown, whatever it says.
            let states = join_all(alike.iter().map(|item| self.live_states(item))).await;
            let shown = |item: &NodeId, states: AxResult<StateSet>| item == node || states.is_ok_and(|s| s.contains(State::Visible));
            alike = alike.into_iter().zip(states).filter_map(|(item, states)| shown(item, states).then_some(item)).collect();
        }
        let index = alike.iter().position(|n| *n == node)?;
        (alike.len() > 1).then_some((index as u32 + 1, alike.len() as u32))
    }

    /// The one-based place of the row of `cell` in a list of GTK 3, which
    /// gives lists and trees as tables, and the number of rows. In a tree,
    /// whose table goes on through every branch that is open: its place
    /// among the rows of the same branch.
    async fn place_of_row(&self, cell: &NodeId) -> Option<(u32, u32)> {
        if self.known_application(&cell.app)?.toolkit != Toolkit::Gtk3 {
            return None;
        }
        let found = self.cell_around(cell, true).await.ok()??;
        let (role, size) = tokio::join!(self.raw_role(&found.table), self.size_of_table(&found.table));
        let rows = size.ok()?.0;
        let place = |index: usize, total: usize| Some((u32::try_from(index).ok()? + 1, u32::try_from(total).ok()?));
        match role.ok()? {
            raw::TABLE => place(usize::try_from(found.row).ok()?, usize::try_from(rows).ok()?),
            raw::TREE_TABLE if rows <= MAX_ROWS => {
                let branch = self.above_in_tree(cell).await.ok()??;
                let (table, column) = (&found.table, found.column);
                let beside = join_all((0..rows).map(|row| async move {
                    let other = self.cell_in(table, row, column).await.ok()??;
                    self.above_in_tree(&other).await.ok()?
                }));
                let beside: Vec<bool> = beside.await.into_iter().map(|above| above.as_ref() == Some(&branch)).collect();
                let index = beside.iter().take(usize::try_from(found.row).ok()?).filter(|b| **b).count();
                place(index, beside.iter().filter(|b| **b).count())
            }
            _ => None,
        }
    }

    /// What `node` says it is a child of in its tree: the row above it, or the tree.
    async fn above_in_tree(&self, node: &NodeId) -> AxResult<Option<NodeId>> {
        let relations: Vec<(u32, Vec<ObjRef>)> = self.caller.call(&node.app, &node.path, IFACE_ACCESSIBLE, "GetRelationSet", &()).await?;
        let above = relations.iter().find(|(kind, _)| *kind == RELATION_NODE_CHILD_OF).and_then(|(_, targets)| targets.first());
        Ok(above.and_then(|above| self.node_of(above)))
    }

    /// How deep `node` is in its tree, counted from one, by what it says it
    /// is a child of. `None` when it says nothing of the kind.
    async fn tree_level(&self, node: &NodeId) -> Option<u32> {
        let mut level = 0;
        let mut at = node.clone();
        for _ in 0..MAX_TREE_DEPTH {
            let Some(above) = self.above_in_tree(&at).await.ok()? else { break };
            level += 1;
            // What a top row is the child of is the tree itself.
            if !matches!(self.raw_role(&above).await.ok()?, raw::TABLE_CELL | raw::TREE_ITEM) {
                break;
            }
            at = above;
        }
        (level > 0).then_some(level)
    }
}

#[cfg(test)]
mod tests {
    use super::shortcut_of;

    #[test]
    fn the_key_of_an_object_in_one_spelling() {
        let key = |binding: &str, in_menu: bool| shortcut_of(binding, in_menu);
        // A menu item: the accelerator counts before the mnemonic.
        assert_eq!(key("n;<Alt>f:n;<Control>n", true).as_deref(), Some("control+N"));
        assert_eq!(key("o;<Alt>f:o;", true).as_deref(), Some("O"));
        assert_eq!(key("<Control><Shift>s", true).as_deref(), Some("control+shift+S"));
        // A button: its mnemonic is pressed with Alt.
        assert_eq!(key("<Alt>d", false).as_deref(), Some("alt+D"));
        assert_eq!(key("d", false).as_deref(), Some("alt+D"));
        // The other spelling.
        assert_eq!(key("Ctrl+N", true).as_deref(), Some("control+N"));
        assert_eq!(key("Alt+F", false).as_deref(), Some("alt+F"));
        assert_eq!(key("Control+F5", false).as_deref(), Some("control+F5"));
        assert_eq!(key("Ctrl++", false).as_deref(), Some("control++"));
        // Nothing, or nothing known.
        assert_eq!(key("", false), None);
        assert_eq!(key(";;", true), None);
        assert_eq!(key("<Hyper>x", false), None);
        assert_eq!(key("Down", false), None);
    }
}
