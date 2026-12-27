//! The objects of Windows programs, as their host reads them (`wine/access.c`
//! and `wine_access.rs`), made Auri's own: roles, states and values as the
//! accessibility bus gives them, so that everything said of them is said
//! as of any application.

use crate::wine_access::{node, parts, Ask, Reader, WineAccess};
use auri_ax::{AxError, AxResult, NodeId, Outline, Rect, Role, Snapshot, State, StateSet, TextSpan, TextState, TextUnit, Value};

/// Ancestors above this many are not looked for.
const MOST_ANCESTORS: usize = 32;
/// Objects looked at, at most, in looking for one of a role.
const MOST_LOOKED_AT: usize = 300;
/// Group boxes and panes within each other, at most, whose text is a dialog's; the objects read for it, at most,
/// its longest text, and how long it may take to read (as of the bus's dialogs, `auri-atspi` names.rs).
const MOST_DIALOG_DEPTH: usize = 8;
const MOST_DIALOG_OBJECTS: usize = 200;
const MOST_DIALOG_CHARS: usize = 1000;
const DIALOG_WITHIN: std::time::Duration = std::time::Duration::from_secs(3);
/// The objects inside one that an outline lists; past these, it says it has more.
const MOST_OUTLINED: usize = 512;

/// The host's roles (`enum access_role` in `wine/access.h`).
pub(crate) fn role(code: u8) -> Role {
    match code {
        2 => Role::Window,
        3 => Role::Dialog,
        4 => Role::Button,
        5 => Role::CheckBox,
        6 => Role::RadioButton,
        7 => Role::Grouping,
        8 => Role::Label,
        9 => Role::Entry,
        10 => Role::PasswordEntry,
        11 => Role::List,
        12 => Role::ListItem,
        13 => Role::ComboBox,
        14 => Role::Tree,
        15 => Role::TreeItem,
        16 => Role::TabList,
        17 => Role::Tab,
        18 => Role::Slider,
        19 => Role::ProgressBar,
        20 => Role::SpinButton,
        21 => Role::ScrollBar,
        22 => Role::StatusBar,
        23 => Role::ToolBar,
        24 => Role::Link,
        25 => Role::Image,
        26 => Role::MenuBar,
        27 => Role::Menu,
        28 => Role::MenuItem,
        29 => Role::CheckMenuItem,
        30 => Role::RadioMenuItem,
        31 => Role::Separator,
        32 => Role::Tooltip,
        33 => Role::Notification,
        34 => Role::Table,
        35 => Role::ColumnHeader,
        36 => Role::RowHeader,
        37 => Role::Cell,
        38 => Role::Document,
        39 => Role::Alert,
        40 => Role::Application,
        // Of IAccessible2's.
        41 => Role::Heading,
        42 => Role::Paragraph,
        43 => Role::Section,
        44 => Role::Landmark,
        45 => Role::Form,
        46 => Role::ToggleButton,
        47 => Role::LevelBar,
        48 => Role::Insertion,
        49 => Role::Deletion,
        50 => Role::Mark,
        _ => Role::Panel,
    }
}

/// The host's states (`STATE_*` in `wine/access.h`), as the accessibility bus says them.
pub fn states(bits: u32) -> StateSet {
    let has = |bit: u32| bits & bit != 0;
    let mut set = StateSet::EMPTY;
    let mut add = |state: State, on: bool| {
        if on {
            set = set.with(state);
        }
    };
    add(State::Focused, has(0x1));
    add(State::Focusable, has(0x2));
    add(State::Selected, has(0x4));
    add(State::Selectable, has(0x8));
    add(State::Checked, has(0x10));
    add(State::Indeterminate, has(0x20));
    add(State::Pressed, has(0x40));
    add(State::Enabled, !has(0x80));
    add(State::Sensitive, !has(0x80));
    add(State::ReadOnly, has(0x100));
    add(State::Expanded, has(0x200));
    add(State::Expandable, has(0x200 | 0x400));
    add(State::Collapsed, has(0x400));
    add(State::MultiLine, has(0x800));
    add(State::Showing, !has(0x1000));
    add(State::Visible, !has(0x1000));
    add(State::HasPopup, has(0x8000));
    add(State::Editable, has(0x10000));
    add(State::Checkable, has(0x20000));
    add(State::Required, has(0x40000));
    add(State::InvalidEntry, has(0x80000));
    add(State::Visited, has(0x100000));
    set
}

/// A snapshot as the host lays it out (`put_snapshot` in `wine/access.c`).
pub fn snapshot(node: NodeId, body: &[u8]) -> Option<Snapshot> {
    let mut r = Reader(body);
    let role = role(r.u8()?);
    let bits = r.u32()?;
    let (position, count, level, has_range) = (r.u32()?, r.u32()?, r.u16()?, r.u8()? != 0);
    let (current, minimum, maximum) = (r.i32()?, r.i32()?, r.i32()?);
    let area = Rect { x: r.i32()?, y: r.i32()?, width: r.i32()?, height: r.i32()? };
    let (children, top_level) = (r.i32()?, r.u8()? != 0);
    let (name, value, description, shortcut, _kind) = (r.text()?, r.text()?, r.text()?, r.text()?, r.text()?);
    let _ = area;
    let parent = r.object().filter(|&(window, _)| window != 0).and_then(|o| beside(&node, o));
    // What IAccessible2 says besides, after the parent (none from a host before it read IAccessible2).
    let attributes = r.text().unwrap_or_default();
    let value = if has_range {
        Some(Value { current: current.into(), minimum: minimum.into(), maximum: maximum.into(), text: None })
    } else if !value.trim().is_empty() {
        Some(Value { current: 0.0, minimum: 0.0, maximum: 0.0, text: Some(value) })
    } else {
        None
    };
    let read = Snapshot {
        node: Some(node),
        role: Some(role),
        name,
        description,
        states: states(bits).normalized(role),
        value,
        level: (level > 0).then_some(u32::from(level)),
        position: (position > 0 && count > 0).then_some((position, count)),
        child_count: children,
        parent,
        top_level,
        shortcut: (!shortcut.is_empty()).then_some(shortcut),
        ..Snapshot::default()
    };
    let read = crate::wine_ia2::with_attributes(read, &attributes);
    Some(Snapshot { protection: protection(read.role()), ..read })
}

/// A password field is marked so, as the bus marks its own (`auri-atspi` provider.rs): what is typed in it is never said.
pub fn protection(role: Role) -> auri_ax::Protection {
    if role == Role::PasswordEntry { auri_ax::Protection::Protected } else { auri_ax::Protection::None }
}

/// Where an object is on the screen, as the host says it.
fn area(body: &[u8]) -> Option<Rect> {
    let mut r = Reader(body.get(1 + 4 + 4 + 4 + 2 + 1 + 12..)?);
    Some(Rect { x: r.i32()?, y: r.i32()?, width: r.i32()?, height: r.i32()? })
}

/// An object of the same link and process as `of`.
fn beside(of: &NodeId, (window, item): (u64, i64)) -> Option<NodeId> {
    let (link, pid, ..) = parts(of)?;
    // An object of a page's copy, named by its record: the copy's own name for it, as in what the host tells.
    let (window, item) = crate::wine_document::copied_object(window, item).unwrap_or((window, item));
    Some(node(link, pid, window, item))
}

impl WineAccess {
    pub async fn snapshot(&self, node: &NodeId) -> AxResult<Snapshot> {
        let body = self.ask(node, Ask::Read).await?;
        snapshot(node.clone(), &body).ok_or_else(|| AxError::Application("a snapshot the host laid out wrongly".into()))
    }

    pub async fn location(&self, node: &NodeId) -> AxResult<Option<Rect>> {
        Ok(area(&self.ask(node, Ask::Read).await?).filter(|r| r.width > 0 && r.height > 0))
    }

    pub async fn parent(&self, node: &NodeId) -> AxResult<Option<NodeId>> {
        // An object of a page's copy: its parent in the copy, up to the page itself.
        if let Some((page, at)) = self.copied_item(node) {
            return Ok(page.items[at].parent.map(|p| page.items[p].id.clone()));
        }
        match self.ask(node, Ask::Parent).await {
            Ok(body) => Ok(Reader(&body).object().and_then(|o| beside(node, o))),
            Err(AxError::Gone) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// What object navigation walks by: the object read, where it is, and the objects inside it (a long list's
    /// first ones, and that it has more).
    pub async fn outline(&self, node: &NodeId) -> AxResult<Outline> {
        if let Some((page, at)) = self.copied_item(node) {
            let read = crate::wine_pieces::snapshot_of(&page, at);
            let inside = &page.items[at].children;
            let role = read.role();
            return Ok(Outline {
                node: node.clone(),
                role,
                name: read.name,
                states: read.states,
                rect: None,
                children: inside.iter().take(MOST_OUTLINED).map(|&k| page.items[k].id.clone()).collect(),
                more_children: inside.len() > MOST_OUTLINED,
                has_text: matches!(role, Role::Entry | Role::PasswordEntry),
                clips: false,
                value: read.value,
                label_for: Vec::new(),
            });
        }
        let (body, children) = tokio::join!(self.ask(node, Ask::Read), self.children(node));
        let body = body?;
        let read = snapshot(node.clone(), &body).ok_or(AxError::Gone)?;
        let mut children = children.or_else(|e| if e == AxError::Unresponsive { Err(e) } else { Ok(Vec::new()) })?;
        let more_children = children.len() > MOST_OUTLINED;
        children.truncate(MOST_OUTLINED);
        let role = read.role();
        Ok(Outline {
            node: node.clone(),
            role,
            name: read.name,
            states: read.states,
            rect: area(&body).filter(|r| r.width > 0 && r.height > 0),
            children,
            more_children,
            has_text: matches!(role, Role::Entry | Role::PasswordEntry),
            clips: false,
            value: read.value,
            label_for: Vec::new(),
        })
    }

    pub async fn children(&self, node: &NodeId) -> AxResult<Vec<NodeId>> {
        // An object of a page's copy, or a page (a window that is a document) whose copy is kept: what is inside it
        // in the copy, which is all the program shows of it.
        let page_window = || parts(node).filter(|p| p.2 != 0 && p.3 == 0).and_then(|_| self.kept_item(node)).filter(|(_, at)| *at == 0);
        if let Some((page, at)) = self.copied_item(node).or_else(page_window) {
            return Ok(page.items[at].children.iter().map(|&k| page.items[k].id.clone()).collect());
        }
        let body = self.ask(node, Ask::Children).await?;
        let mut r = Reader(&body);
        let count = r.u32().unwrap_or(0);
        Ok((0..count).map_while(|_| r.object()).filter_map(|o| beside(node, o)).collect())
    }

    /// An object of a copy the host has no name of its own for (its window 0), in the copy kept of its document.
    fn copied_item(&self, node: &NodeId) -> Option<(std::sync::Arc<crate::wine_document::Page>, usize)> {
        parts(node).filter(|p| p.2 == 0).and_then(|_| self.kept_item(node))
    }

    /// Nearest first, ending with the top-level window: each read says which is next.
    pub async fn ancestors(&self, node: &NodeId, first: Option<NodeId>) -> AxResult<Vec<Snapshot>> {
        let mut found: Vec<Snapshot> = Vec::new();
        let mut next = first;
        while let Some(up) = next {
            if found.len() >= MOST_ANCESTORS || &up == node || found.iter().any(|s| s.node.as_ref() == Some(&up)) {
                break;
            }
            // An object of a document's copy the host has no name of its own for is read from the copy.
            let kept = crate::wine_access::parts(&up).filter(|p| p.2 == 0).and_then(|_| self.kept_snapshot(&up));
            let read = match kept {
                Some(kept) => Ok(kept),
                None => self.snapshot(&up).await,
            };
            let read = match read {
                Ok(read) => read,
                Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                Err(_) => break,
            };
            next = read.parent.clone();
            found.push(read);
        }
        Ok(found)
    }

    pub async fn activate(&self, node: &NodeId) -> AxResult<bool> {
        match self.ask(node, Ask::Activate).await {
            Ok(_) => Ok(true),
            Err(AxError::Gone) => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// What has the focus in the window in front, when it is of the same process as `root`.
    pub async fn focused_within(&self, root: &NodeId) -> AxResult<Option<NodeId>> {
        match self.ask(root, Ask::Focus).await {
            Ok(body) => Ok(Reader(&body).object().and_then(|o| beside(root, o))),
            Err(AxError::Gone) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// The item of a list or tree that has the focus (the one its caret is on), when `node` is that list or tree.
    pub async fn focused_item(&self, node: &NodeId) -> AxResult<Option<NodeId>> {
        let Some((_, _, window, 0)) = parts(node) else { return Ok(None) };
        let focused = self.focused_within(node).await?;
        Ok(focused.filter(|f| parts(f).is_some_and(|(_, _, w, item)| w == window && item != 0)))
    }

    pub async fn program(&self, node: &NodeId) -> Option<String> {
        let body = self.ask(node, Ask::Program).await.ok()?;
        let name = Reader(&body).text()?;
        Some(name.strip_suffix(".exe").or_else(|| name.strip_suffix(".EXE")).unwrap_or(&name).to_string())
    }

    /// The first object of `role` within `root`, looked for level by level.
    pub async fn find_role(&self, root: &NodeId, role: Role) -> AxResult<Option<NodeId>> {
        let mut next = std::collections::VecDeque::from(self.children(root).await?);
        let mut looked = 0;
        while let Some(at) = next.pop_front() {
            looked += 1;
            if looked > MOST_LOOKED_AT {
                break;
            }
            let Ok(read) = self.snapshot(&at).await else { continue };
            if read.role() == role {
                return Ok(Some(at));
            }
            if read.child_count > 0 && read.role() != Role::List && read.role() != Role::Tree {
                next.extend(self.children(&at).await.unwrap_or_default());
            }
        }
        Ok(None)
    }

    /// What a dialog says besides its controls, as NVDA reads it (`Dialog.getDialogText`): its labels that label no
    /// control (a message box's message) and its read-only fields of one line, also those in its group boxes and panes.
    /// Each object is read once, and what was read when the time is up, or the host stops answering, is said.
    pub async fn dialog_text(&self, dialog: &NodeId) -> AxResult<String> {
        let (mut said, mut seen) = (Vec::new(), std::collections::HashSet::from([dialog.clone()]));
        let read = tokio::time::timeout(DIALOG_WITHIN, self.dialog_text_in(dialog, 0, &mut said, &mut seen)).await;
        match read {
            Ok(Err(e)) if said.is_empty() => Err(e),
            _ => Ok(said.join(" ").chars().take(MOST_DIALOG_CHARS).collect()),
        }
    }

    fn dialog_text_in<'a>(
        &'a self,
        within: &'a NodeId,
        depth: usize,
        said: &'a mut Vec<String>,
        seen: &'a mut std::collections::HashSet<NodeId>,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = AxResult<()>> + Send + 'a>> {
        Box::pin(async move {
            if seen.len() >= MOST_DIALOG_OBJECTS {
                return Ok(());
            }
            let mut read = Vec::new();
            for child in self.children(within).await? {
                if seen.len() >= MOST_DIALOG_OBJECTS {
                    break;
                }
                if seen.insert(child.clone()) {
                    match self.snapshot(&child).await {
                        Ok(s) => read.push((child, s)),
                        Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                        Err(_) => {}
                    }
                }
            }
            let roles: Vec<Role> = read.iter().map(|(_, s)| s.role()).collect();
            for (i, (child, s)) in read.iter().enumerate() {
                if !s.states.contains(State::Visible) || !s.states.contains(State::Enabled) {
                    continue;
                }
                if matches!(s.role(), Role::Grouping | Role::Panel | Role::Window) {
                    if depth < MOST_DIALOG_DEPTH {
                        // A group box's description, the text first in it, is said with the group box.
                        let before = said.len();
                        self.dialog_text_in(child, depth + 1, said, seen).await?;
                        let description = s.description.trim();
                        if s.role() == Role::Grouping && !description.is_empty() && said.get(before).map(String::as_str) == Some(description) {
                            said.remove(before);
                        }
                    }
                    continue;
                }
                let field = s.role() == Role::Entry && s.states.contains(State::ReadOnly) && !s.states.contains(State::MultiLine);
                if !matches!(s.role(), Role::Label | Role::Link) && !field {
                    continue;
                }
                if dialog_text_skips(&roles, i) {
                    continue;
                }
                let name = s.name.trim();
                // The label of the control after it.
                if let Some((_, next)) = read.get(i + 1) {
                    let unnamed = matches!(next.role(), Role::Image | Role::Label | Role::Separator | Role::Window | Role::Panel | Role::Button);
                    if !name.is_empty() && !unnamed && next.name.trim() == name {
                        continue;
                    }
                }
                if !name.is_empty() {
                    said.push(name.to_string());
                }
                if field {
                    let text: String = self.text(child).await.map(|(.., text)| text.into_iter().collect()).unwrap_or_default();
                    if !text.trim().is_empty() {
                        said.push(text.trim().to_string());
                    }
                }
            }
            Ok(())
        })
    }

    /// An edit control's text, or an object's of IAccessible2's, as characters, its selection and the caret, the end
    /// of the selection that moved last (the host counts characters, as Auri does).
    async fn text(&self, node: &NodeId) -> AxResult<(u32, u32, u32, Vec<char>)> {
        let body = self.ask(node, Ask::Text).await.map_err(|e| if e == AxError::Gone { AxError::NotSupported } else { e })?;
        let mut r = Reader(&body);
        let (start, end) = (r.u32().unwrap_or(0), r.u32().unwrap_or(0));
        let text = r.text().unwrap_or_default().chars().collect();
        Ok((start, end, r.u32().unwrap_or(end), text))
    }

    pub async fn text_state(&self, node: &NodeId) -> AxResult<TextState> {
        let (start, end, caret, text) = self.text(node).await?;
        Ok(text_state_of(start, end, caret, text.len()))
    }

    pub async fn text_range(&self, node: &NodeId, start: i32, end: i32) -> AxResult<String> {
        let (_, _, _, text) = self.text(node).await?;
        Ok(slice(&text, start, end))
    }

    pub async fn text_unit(&self, node: &NodeId, offset: i32, unit: TextUnit) -> AxResult<TextSpan> {
        let (_, _, _, text) = self.text(node).await?;
        let (start, end) = match unit {
            TextUnit::Line => {
                let body = self.ask_text(node, Ask::Line, i64::from(offset.max(0)), &[]).await?;
                let mut r = Reader(&body);
                let start = r.u32().unwrap_or(0) as i32;
                (start, with_break(&text, r.u32().unwrap_or(0) as i32))
            }
            TextUnit::Paragraph => paragraph(&text, offset),
        };
        Ok(TextSpan { start, end, text: slice(&text, start, end), whole: Vec::new() })
    }

    pub async fn set_caret(&self, node: &NodeId, offset: i32) -> AxResult<()> {
        self.ask_text(node, Ask::SetCaret, i64::from(offset.max(0)), &[]).await.map(|_| ())
    }
}

/// An edit control's state from its selection, as the host gives it, in a text of `length` characters: the caret
/// where the host saw the selection move last, the selection when there is one.
fn text_state_of(start: u32, end: u32, caret: u32, length: usize) -> TextState {
    let length = i32::try_from(length).unwrap_or(i32::MAX);
    let clamp = |at: u32| i32::try_from(at).unwrap_or(i32::MAX).min(length);
    let (start, end, caret) = (clamp(start.min(end)), clamp(end.max(start)), clamp(caret));
    let caret = if caret == start { start } else { end };
    TextState { caret, length, selection: (start < end).then_some((start, end)) }
}

/// Whether the text at `i` among objects of `roles` is a group box's description, which NVDA leaves out of a
/// dialog's text: the one right after the group box, or after a picture right after it.
fn dialog_text_skips(roles: &[Role], i: usize) -> bool {
    let at = |back: usize| i.checked_sub(back).and_then(|j| roles.get(j)).copied();
    at(1) == Some(Role::Grouping) || (at(1) == Some(Role::Image) && at(2) == Some(Role::Grouping))
}

/// Part of a text, in characters.
fn slice(text: &[char], start: i32, end: i32) -> String {
    let clamp = |at: i32| (at.max(0) as usize).min(text.len());
    let (start, end) = (clamp(start), clamp(end));
    text[start..end.max(start)].iter().collect()
}

/// A line's end as an edit control gives it, before its line break, moved past the break (CR LF, or a CR or LF
/// alone): a line holds the break that ends it, as the bus's lines do, and the next starts after it.
fn with_break(text: &[char], end: i32) -> i32 {
    let mut at = (end.max(0) as usize).min(text.len());
    if text.get(at) == Some(&'\r') {
        at += 1;
    }
    if text.get(at) == Some(&'\n') {
        at += 1;
    }
    i32::try_from(at).unwrap_or(i32::MAX)
}

/// The paragraph `offset` is in: from after the line break before it to after the one that ends it (Windows ends a
/// line with CR LF), or the text's end.
fn paragraph(text: &[char], offset: i32) -> (i32, i32) {
    let at = (offset.max(0) as usize).min(text.len());
    let start = text[..at].iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1);
    let end = text[at..].iter().position(|&c| c == '\n').map_or(text.len(), |i| at + i + 1);
    (i32::try_from(start).unwrap_or(i32::MAX), i32::try_from(end).unwrap_or(i32::MAX))
}

#[cfg(test)]
#[path = "wine_objects_tests.rs"]
mod tests;
