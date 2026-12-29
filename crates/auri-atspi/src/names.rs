//! Names, labels, and selections that have to be put together from more than
//! one object: an item named by the label inside it, a combo box that shows
//! its choice somewhere in its content, a tab strip that keeps its selection
//! in a nested container. Every search here is bounded in depth and width.

#[path = "icons.rs"]
mod icons;
#[path = "mail_list.rs"]
mod mail_list;

use super::*;

/// Longest label or content-derived name, in characters.
const MAX_LABEL_CHARS: i32 = 200;
/// How deep, and how wide, the content of an object is searched for its
/// name. Four levels, as NVDA looks: GTK 3 keeps the label of a place in a
/// file chooser's side bar four levels inside its row.
pub(super) const CONTENT_DEPTH: usize = 4;
const MAX_CONTENT_NODES: usize = 12;
/// A combo box shows its selection inside nested containers in one toolkit.
const COMBO_CONTENT_DEPTH: usize = 8;
/// How far inside a control the container that keeps its selection is looked for.
const SELECTION_DEPTH: usize = 3;
const MAX_SELECTION_NODES: usize = 8;
/// Children looked at when a container counts a selection it does not hand out.
const MAX_SELECTION_SCAN: usize = 32;

/// Roles whose name is their content when the application gives them none.
pub(super) fn named_by_content(role: Role) -> bool {
    use Role::*;
    matches!(role, ListItem | MenuItem | CheckMenuItem | RadioMenuItem | TreeItem | Tab | Cell | ColumnHeader | RowHeader | Button | Link | StatusBar)
}

/// The names found inside an object, in order, each with whether what it
/// names is shown: those shown, or all of them when none is, a name said
/// twice in a row only once.
pub(super) fn shown_names(parts: Vec<(String, bool)>) -> Vec<String> {
    let any_shown = parts.iter().any(|(_, shown)| *shown);
    let mut names: Vec<String> = Vec::new();
    for (name, shown) in parts {
        if (shown || !any_shown) && names.last() != Some(&name) {
            names.push(name);
        }
    }
    names
}

/// The words of a label from its text: what stands in it for an object (the
/// combo box of `<label>City <select>`, which it labels) is no word of it.
fn label_words(text: &str) -> String {
    text.replace(auri_ax::OBJECT_CHAR, " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Objects of a dialog looked at for what it says.
const MAX_DIALOG_NODES: usize = 200;
/// Levels of a dialog looked into.
const MAX_DIALOG_DEPTH: usize = 8;
/// Longest text of a dialog that is handed on, in characters.
const MAX_DIALOG_CHARS: usize = 1000;
/// Relation type "label for".
const RELATION_LABEL_FOR: u32 = 1;

impl AtspiProvider {
    /// Make of `s` the item it is to the user, where a program's own view
    /// gives its items another role.
    pub(super) async fn item_of_a_view(&self, node: &NodeId, raw_role: u32, s: &mut Snapshot) {
        match raw_role {
            super::document::raw::ICON => self.icon_item(node, s).await,
            super::document::raw::TABLE if s.toolkit == Toolkit::Gtk4 => self.icon_view(node, s).await,
            super::document::raw::TABLE_CELL => self.mail_item(node, s).await,
            _ => self.shell_object(node, raw_role, s).await,
        }
    }

    /// The text of the labels in a dialog that label nothing: what the
    /// dialog is there to say. Controls are not looked into, and a label
    /// that names a control is said with that control, not here. Nor is the
    /// title a toolkit draws in the dialog itself: it is the dialog's name,
    /// which is said before.
    pub(super) async fn unrelated_labels(&self, dialog: &NodeId) -> AxResult<String> {
        // Platform roles: label, static text, paragraph, heading, caption, text.
        const TEXT: u32 = 61;
        const WORDING: [u32; 6] = [29, 116, 73, 83, 81, TEXT];
        // Containers that only group: looked into. Anything else is a control.
        const GROUPING: [u32; 13] = [16, 2, 20, 39, 46, 49, 85, 86, 99, 23, 69, 53, 38];
        let walk = async {
            // Each with where it stands (the index of every object above it
            // in its parent): the levels are read one after the other, and
            // what was found is put in the order of the dialog at the end.
            let mut parts: Vec<(Vec<usize>, String)> = Vec::new();
            let mut level: Vec<(Vec<usize>, NodeId)> = vec![(Vec::new(), dialog.clone())];
            let mut seen = 0usize;
            let title = self.name(dialog).await.unwrap_or_default();
            for _ in 0..MAX_DIALOG_DEPTH {
                let listed = join_all(level.iter().map(|(_, parent)| self.children(parent))).await;
                let children: Vec<(Vec<usize>, NodeId)> = level
                    .iter()
                    .zip(listed)
                    .filter_map(|((place, _), children)| Some((place, children.ok()?)))
                    .flat_map(|(place, children)| {
                        children.into_iter().enumerate().map(move |(index, child)| {
                            let mut at = place.clone();
                            at.push(index);
                            (at, child)
                        })
                    })
                    .collect();
                seen += children.len();
                if children.is_empty() || seen > MAX_DIALOG_NODES {
                    break;
                }
                let facts = join_all(children.iter().map(|(_, c)| async move {
                    tokio::join!(
                        self.caller.call::<_, u32>(&c.app, &c.path, IFACE_ACCESSIBLE, "GetRole", &()),
                        self.live_states(c),
                        self.caller.call::<_, Vec<(u32, Vec<ObjRef>)>>(&c.app, &c.path, IFACE_ACCESSIBLE, "GetRelationSet", &()),
                    )
                }))
                .await;
                level = Vec::new();
                for ((place, child), (role, states, relations)) in children.into_iter().zip(facts) {
                    let (Ok(role), Ok(states)) = (role, states) else { continue };
                    if !states.contains(State::Showing) {
                        continue;
                    }
                    // One toolkit says of the labels of a message box that they
                    // take focus: a label is wording all the same, unless it is edited.
                    // As NVDA's: a read-only text of several lines is read by
                    // moving into it, not with the dialog.
                    let read_into = role == TEXT && states.contains(State::MultiLine);
                    if WORDING.contains(&role) && !states.contains(State::Editable) && !read_into {
                        let labels_something =
                            relations.is_ok_and(|r| r.iter().any(|(kind, targets)| *kind == RELATION_LABEL_FOR && !targets.is_empty()));
                        if !labels_something {
                            if let Some(text) = self.wording(&child).await.filter(|text| text != title.trim()) {
                                parts.push((place, text));
                            }
                        }
                    } else if GROUPING.contains(&role) {
                        level.push((place, child));
                    }
                }
                if level.is_empty() {
                    break;
                }
            }
            parts.sort_by(|a, b| a.0.cmp(&b.0));
            parts.into_iter().map(|(_, text)| text).collect::<Vec<_>>().join(" ").chars().take(MAX_DIALOG_CHARS).collect::<String>()
        };
        match tokio::time::timeout(self.caller.timeout * WALK_DEADLINES, walk).await {
            Ok(text) => Ok(text),
            Err(_) => Ok(String::new()),
        }
    }

    /// What a label or a paragraph of a dialog says: its name, or its text
    /// with the text of what is inside it (a sentence with a link in it) in
    /// place. Never the content of something protected: `text_of` sees to that.
    async fn wording(&self, label: &NodeId) -> Option<String> {
        let named = self.name(label).await.ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let text = match named {
            Some(name) => name,
            None => self.text_of(label, 1).await.ok()?,
        };
        let text: String =
            text.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| *c != auri_ax::OBJECT_CHAR).take(MAX_DIALOG_CHARS).collect();
        (!text.is_empty()).then_some(text)
    }

    /// Names of the objects that label `n`, joined.
    pub(super) async fn label_from_relations(&self, n: &NodeId) -> Option<String> {
        self.words_of_relation(n, RELATION_LABELLED_BY).await
    }

    /// The words of what `n` is related to in the way `kind`, joined.
    pub(super) async fn words_of_relation(&self, n: &NodeId, kind: u32) -> Option<String> {
        let rels: Vec<(u32, Vec<ObjRef>)> = self.caller.call(&n.app, &n.path, IFACE_ACCESSIBLE, "GetRelationSet", &()).await.ok()?;
        let targets: Vec<NodeId> =
            rels.iter().filter(|(t, _)| *t == kind).flat_map(|(_, v)| v.iter()).filter_map(|r| self.node_of(r)).take(3).collect();
        let names = join_all(targets.iter().map(|t| self.label_text(t))).await;
        let joined = names.into_iter().flatten().collect::<Vec<_>>().join(" ");
        (!joined.is_empty()).then_some(joined)
    }

    /// What the page says is wrong with what was entered into `n`, when
    /// `invalid` (the first target of its error-message relation that says
    /// anything, as NVDA reads `aria-errormessage`), and that it has
    /// details (a details relation), of the kind the page names in
    /// `details-roles`: a comment, a footnote, or details of no kind. One
    /// question, and one for each target read.
    pub(super) async fn page_relations(&self, n: &NodeId, invalid: bool, attributes: &HashMap<String, String>) -> (Option<String>, Option<auri_ax::Details>) {
        let Ok(rels) = self.caller.call::<_, Vec<(u32, Vec<ObjRef>)>>(&n.app, &n.path, IFACE_ACCESSIBLE, "GetRelationSet", &()).await else {
            return (None, None);
        };
        let targets = |kind: u32| rels.iter().filter(|(t, _)| *t == kind).flat_map(|(_, v)| v.iter()).filter_map(|r| self.node_of(r)).take(3).collect::<Vec<_>>();
        let mut error = None;
        if invalid {
            for target in targets(RELATION_ERROR_MESSAGE) {
                if let Some(text) = self.label_text(&target).await {
                    error = Some(text);
                    break;
                }
            }
        }
        let held = targets(RELATION_DETAILS);
        let details = match (held.first(), attributes.get("details-roles")) {
            (None, _) => None,
            // Chromium names the roles of what holds the details.
            (Some(_), Some(roles)) => Some(details_kind(Some(roles))),
            // Firefox does not: the role of what holds them tells.
            (Some(holder), None) => Some(match self.raw_role(holder).await {
                Ok(97) => auri_ax::Details::Comment,
                Ok(124) => auri_ax::Details::Footnote,
                _ => auri_ax::Details::Plain,
            }),
        };
        (error, details)
    }

    /// The text of what holds the details of `n`, or of the nearest object
    /// of its document around it that has details. Bounded in levels and
    /// in time; an application that does not answer is not answering.
    pub(super) async fn text_of_details(&self, n: &NodeId) -> AxResult<Option<String>> {
        let climb = async {
            let mut cur = n.clone();
            for _ in 0..MAX_DETAILS_CLIMB {
                let (rels, role, parent) = tokio::join!(
                    self.caller.call::<_, Vec<(u32, Vec<ObjRef>)>>(&cur.app, &cur.path, IFACE_ACCESSIBLE, "GetRelationSet", &()),
                    self.raw_role(&cur),
                    self.parent_of(&cur),
                );
                if let Err(AxError::Unresponsive) = rels {
                    return Err(AxError::Unresponsive);
                }
                let held: Vec<NodeId> =
                    rels.unwrap_or_default().iter().filter(|(t, _)| *t == RELATION_DETAILS).flat_map(|(_, v)| v.iter()).filter_map(|r| self.node_of(r)).take(3).collect();
                for holder in held {
                    let text = self.page_content(&holder).await;
                    if !text.trim().is_empty() {
                        return Ok(Some(text.trim().to_string()));
                    }
                }
                // What cannot be read is not said to have no details.
                if let Err(e @ (AxError::Gone | AxError::Unresponsive)) = role {
                    return Err(e);
                }
                // Not past the document.
                if matches!(role, Ok(82 | 95) | Err(_)) {
                    return Ok(None);
                }
                match parent? {
                    Some(parent) => cur = parent,
                    None => return Ok(None),
                }
            }
            Ok(None)
        };
        tokio::time::timeout(self.caller.timeout * 2, climb).await.map_err(|_| AxError::Unresponsive)?
    }

    /// What a labelling object says: its name, or — when it has none — the
    /// text it shows. Never the text of something that can be edited.
    pub(super) async fn label_text(&self, label: &NodeId) -> Option<String> {
        let name = self.name(label).await.ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        if name.is_some() {
            return name;
        }
        // Observed with GTK 4.24 menus: the label of an item has no name and
        // an invalid role, and carries the wording in its text.
        if self.states(label).await.ok()?.contains(State::Editable) {
            return None;
        }
        let text: String = self.caller.call(&label.app, &label.path, IFACE_TEXT, "GetText", &(0i32, MAX_LABEL_CHARS)).await.ok()?;
        Some(label_words(&text)).filter(|s| !s.is_empty())
    }

    /// A name made of the names of what is inside `n`, for objects that are
    /// named by their content (an item whose text is a child label). Bounded
    /// in depth and in the number of objects asked. A name equal to `ignore`
    /// does not count: it is the container's own name handed down.
    ///
    /// What is inside and not shown (the spinner and the unmount button GTK
    /// 3 keeps hidden in each place of a file chooser's side bar) is left
    /// out, unless nothing named inside is shown: the item of a closed
    /// menu shows nothing, and is still named by what is in it. A name said
    /// twice in a row is said once, as NVDA reads the text inside an item
    /// (a file manager repeats a place's name in two cells of its row).
    pub(super) async fn name_from_content(&self, n: &NodeId, max_depth: usize, ignore: &str) -> Option<String> {
        let named = self.named_inside(n, max_depth, ignore).await;
        self.joined_names(named).await
    }

    /// The objects inside `n` that say a name, with it (see [`Self::name_from_content`]).
    async fn named_inside(&self, n: &NodeId, max_depth: usize, ignore: &str) -> Vec<(NodeId, String)> {
        let mut level = vec![n.clone()];
        let mut named: Vec<(NodeId, String)> = Vec::new();
        let mut asked = 0usize;
        for _ in 0..max_depth {
            let children: Vec<NodeId> =
                join_all(level.iter().map(|p| self.children(p))).await.into_iter().filter_map(Result::ok).flatten().take(MAX_CONTENT_NODES).collect();
            asked += children.len();
            if children.is_empty() || asked > MAX_CONTENT_NODES * 2 {
                break;
            }
            let names = join_all(children.iter().map(|c| self.name(c))).await;
            level = Vec::new();
            for (child, name) in children.into_iter().zip(names) {
                match name.ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && s != ignore) {
                    Some(name) => named.push((child, name)),
                    None => level.push(child),
                }
            }
            if level.is_empty() {
                break;
            }
        }
        named
    }

    /// The names of those that are shown, or of all when none is.
    async fn joined_names(&self, named: Vec<(NodeId, String)>) -> Option<String> {
        let states = join_all(named.iter().map(|(child, _)| self.live_states(child))).await;
        // What cannot say its states is taken as shown.
        let parts: Vec<(String, bool)> =
            named.into_iter().zip(states).map(|((_, name), states)| (name, states.map_or(true, |s| s.contains(State::Showing)))).collect();
        let joined: String = shown_names(parts).join(" ").chars().take(MAX_LABEL_CHARS as usize).collect();
        (!joined.is_empty()).then_some(joined)
    }

    /// The first selected child of `n` itself, when it keeps a selection.
    pub(super) async fn own_selection(&self, n: &NodeId) -> AxResult<Option<NodeId>> {
        let (count, told) = self.told_selection(n).await?;
        if told.is_some() || count <= 0 {
            return Ok(told);
        }
        // Observed with GTK 4.24 tab strips: a selection is counted, and the
        // selected child is not handed out. Its state still says which it is.
        let children: Vec<NodeId> = self.children(n).await?.into_iter().take(MAX_SELECTION_SCAN).collect();
        let states = join_all(children.iter().map(|c| self.states(c))).await;
        Ok(children.into_iter().zip(states).find(|(_, s)| s.as_ref().is_ok_and(|s| s.contains(State::Selected))).map(|(c, _)| c))
    }

    /// How many children `n` says are selected, and the first of them as it
    /// tells it. None of its children is asked for: a table may hold very many.
    pub(super) async fn told_selection(&self, n: &NodeId) -> AxResult<(i32, Option<NodeId>)> {
        let count = self.caller.property(&n.app, &n.path, IFACE_SELECTION, "NSelectedChildren").await?;
        let count = i32::try_from(count).unwrap_or(0);
        if count <= 0 {
            return Ok((0, None));
        }
        let child: AxResult<ObjRef> = self.caller.call(&n.app, &n.path, IFACE_SELECTION, "GetSelectedChild", &(0i32,)).await;
        Ok((count, child.ok().and_then(|c| self.node_of(&c))))
    }

    /// The name of the item that opens a menu, for a menu without a name.
    pub(super) async fn opener_name(&self, parent: &NodeId) -> Option<String> {
        let (role, name) = tokio::join!(self.caller.call::<_, u32>(&parent.app, &parent.path, IFACE_ACCESSIBLE, "GetRole", &()), self.name(parent));
        let role = Role::from_atspi(role.ok()?, false);
        let name = name.ok()?.trim().to_string();
        (matches!(role, Role::MenuItem | Role::Menu) && !name.is_empty()).then_some(name)
    }

    /// What a combo box currently shows, when its name does not say it: the
    /// name of its selected item, or the text displayed inside it.
    pub(super) async fn combo_value(&self, n: &NodeId, name: &str) -> Option<String> {
        if let Ok(Some(item)) = self.selection_within(n).await {
            let own = self.name(&item).await.ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
            if let Some(v) = match own {
                Some(v) => Some(v),
                None => self.name_from_content(&item, CONTENT_DEPTH, "").await,
            } {
                return Some(v);
            }
        }
        // With nothing chosen, what there is to choose from is no value of it.
        let mut named = self.named_inside(n, COMBO_CONTENT_DEPTH, name).await;
        if named.len() > 1 {
            let roles = join_all(named.iter().map(|(inside, _)| self.raw_role(inside))).await;
            let (offered, shown): (Vec<_>, Vec<_>) =
                named.into_iter().zip(roles).partition(|(_, role)| matches!(role, Ok(role) if document::chosen::is_chosen_from(*role)));
            let states = join_all(offered.iter().map(|((item, _), _)| self.states(item))).await;
            // The list did not tell what is chosen in it, but an item may.
            if let Some(chosen) = states.iter().position(|s| s.as_ref().is_ok_and(|s| s.contains(State::Selected))) {
                return offered.into_iter().nth(chosen).map(|((_, name), _)| name);
            }
            named = shown.into_iter().map(|(inside, _)| inside).collect();
        }
        self.joined_names(named).await
    }

    /// The first selected child of `node`, or of a container nested a few
    /// levels inside it when `node` itself keeps no selection.
    pub(super) async fn selection_within(&self, node: &NodeId) -> AxResult<Option<NodeId>> {
        if let Some(message) = self.chosen_message(node).await {
            return Ok(Some(message));
        }
        let mut level = vec![node.clone()];
        for depth in 0..=SELECTION_DEPTH {
            let found = join_all(level.iter().map(|n| self.own_selection(n))).await;
            for r in found {
                match r {
                    Ok(Some(child)) => return Ok(Some(child)),
                    // Only the object asked about decides that the application is not there.
                    Err(e @ (AxError::Gone | AxError::Unresponsive)) if depth == 0 => return Err(e),
                    Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                    Ok(None) | Err(_) => {}
                }
            }
            if depth == SELECTION_DEPTH {
                break;
            }
            level = join_all(level.iter().map(|n| self.children(n)))
                .await
                .into_iter()
                .filter_map(Result::ok)
                .flat_map(|c| c.into_iter().take(4))
                .take(MAX_SELECTION_NODES)
                .collect();
            if level.is_empty() {
                break;
            }
        }
        Ok(None)
    }
}
/// The kind of details by the roles the page gives what holds them, as
/// NVDA says "has comment" and "has foot note" for those, and "has
/// details" for any other.
/// The objects above one asked for details, at most.
const MAX_DETAILS_CLIMB: usize = 8;

fn details_kind(roles: Option<&str>) -> auri_ax::Details {
    let roles = roles.unwrap_or_default().to_ascii_lowercase();
    let mut kinds = roles.split([' ', ',']).filter(|r| !r.is_empty());
    match kinds.next() {
        Some("comment") => auri_ax::Details::Comment,
        Some("doc-footnote" | "footnote") => auri_ax::Details::Footnote,
        _ => auri_ax::Details::Plain,
    }
}


#[cfg(test)]
mod tests {
    use super::{label_words, shown_names};

    fn parts(list: &[(&str, bool)]) -> Vec<(String, bool)> {
        list.iter().map(|(name, shown)| (name.to_string(), *shown)).collect()
    }

    #[test]
    fn what_is_hidden_inside_an_item_does_not_name_it() {
        // A place of GTK 3's file chooser side bar: its label, and a hidden spinner.
        assert_eq!(shown_names(parts(&[("Home", true), ("Spinner", false)])), ["Home"]);
        // Nothing inside is shown (an item of a closed menu): all of it names it.
        assert_eq!(shown_names(parts(&[("Recent", false), ("Spinner", false)])), ["Recent", "Spinner"]);
    }

    #[test]
    fn a_label_around_what_it_labels_is_its_words() {
        assert_eq!(label_words("City \u{fffc}"), "City");
        assert_eq!(label_words("\u{fffc} Keep me\nsigned in "), "Keep me signed in");
        assert_eq!(label_words("\u{fffc}"), "");
    }

    #[test]
    fn a_name_said_twice_in_a_row_is_said_once() {
        assert_eq!(shown_names(parts(&[("20:04", true), ("20:04", true)])), ["20:04"]);
        assert_eq!(shown_names(parts(&[("a", true), ("b", true), ("a", true)])), ["a", "b", "a"]);
    }
}
