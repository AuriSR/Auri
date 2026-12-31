//! What the mock tells of web content beyond its tree: the actions of an
//! object, tables that only lay a page out, how the text of a piece is
//! written, and which parts of a page are landmarks to the reader.
//!
//! An object has actions only when a test gives it some; its first action
//! is what a click does. The text of a piece is written in one plain style
//! unless a test says otherwise.

use super::*;
use auri_ax::{Rect, StyleRun, TextStyle};

#[derive(Default)]
pub(crate) struct Web {
    /// The names of the actions of objects, in order.
    actions: HashMap<NodeId, Vec<String>>,
    /// Tables that are there to lay the page out.
    pub(crate) layout: Vec<NodeId>,
    /// How the text of pieces is written: (start, end, style).
    styles: HashMap<NodeId, Vec<(usize, usize, TextStyle)>>,
    /// The objects whose long description was shown, in order.
    long_descriptions: Vec<NodeId>,
    /// The objects asked whether their first action is a click, in order.
    pub(crate) clicks_asked: Vec<NodeId>,
    /// The objects asked which table cell they are in, in order.
    pub(crate) cells_asked: Vec<NodeId>,
    /// How many times the address of a document was asked for.
    pub(crate) addresses_asked: usize,
    /// The selections shown as the application's own, oldest first: from
    /// where to where; `None` took it away.
    pub(crate) shown: Vec<Option<(auri_ax::TextPlace, auri_ax::TextPlace)>>,
    /// The application takes no selection from a screen reader.
    pub(crate) no_selection: bool,
    /// The languages objects are said to be in; those inside them are in it too.
    languages: HashMap<NodeId, String>,
    /// The languages parts of the text of pieces are said to be in.
    pub(crate) phrases: HashMap<NodeId, Vec<(usize, usize, String)>>,
    /// The objects asked for their language, in order.
    pub(crate) languages_asked: Vec<NodeId>,
    /// What holds the details of objects, as its text.
    details: HashMap<NodeId, String>,
}

/// The roles whose objects are plainly clickable or never are, which the
/// clickable elements of a document leave out, as the platform provider
/// leaves them out: links, buttons, boxes, menu items, tabs, sliders,
/// fields, documents and the frames of documents.
const NOT_CLICKABLE: [Role; 16] = [
    Role::Link,
    Role::Button,
    Role::CheckBox,
    Role::RadioButton,
    Role::ToggleButton,
    Role::Switch,
    Role::MenuItem,
    Role::CheckMenuItem,
    Role::RadioMenuItem,
    Role::Tab,
    Role::Slider,
    Role::Document,
    Role::Entry,
    Role::PasswordEntry,
    Role::ComboBox,
    Role::Window,
];

impl Web {
    /// True when the object is what a click does something with, and says so.
    pub(crate) fn clickable(&self, id: &NodeId) -> bool {
        self.actions.get(id).and_then(|a| a.first()).is_some_and(|a| a == "click")
    }

    /// True when the object is one of the clickable elements of a document:
    /// it says a click does something with it, and is of no role that is
    /// plainly clickable or never is.
    pub(crate) fn clickable_element(&self, id: &NodeId, role: Role) -> bool {
        self.clickable(id) && !NOT_CLICKABLE.contains(&role)
    }
}

/// Whether an object is a landmark to the reader, as the platform provider
/// tells it: a landmark, unless it is a region without a name or is read as
/// a part of another kind; a form the page marks as a landmark of its kind.
pub(crate) fn is_landmark(s: &Snapshot) -> bool {
    use auri_ax::PagePart::*;
    match s.page_part {
        Some(Region) => s.role() == Role::Landmark && !s.name.trim().is_empty(),
        Some(BlockQuote | Article | Figure | Caption) => false,
        Some(Form) if s.role() == Role::Form => true,
        _ => s.role() == Role::Landmark,
    }
}

impl MockProvider {
    /// Give an object actions, by their names: the first is what a click does.
    pub fn set_actions(&self, id: &NodeId, names: &[&str]) {
        self.lock().web.actions.insert(id.clone(), names.iter().map(|n| n.to_string()).collect());
    }

    /// The table is there only to lay the page out, as the browser judges
    /// it, and says so of itself as the browser does.
    pub fn set_layout_table(&self, table: &NodeId) {
        self.lock().web.layout.push(table.clone());
        self.update(table, |s| s.page_part = Some(auri_ax::PagePart::LayoutTable));
    }

    /// The text of a piece is written in these styles: runs of characters of
    /// its content, one after the other.
    pub fn set_styles(&self, piece: &NodeId, runs: &[(usize, usize, TextStyle)]) {
        self.lock().web.styles.insert(piece.clone(), runs.to_vec());
    }

    /// The objects whose long description was shown, in order.
    pub fn long_descriptions_shown(&self) -> Vec<NodeId> {
        self.lock().web.long_descriptions.clone()
    }

    /// The objects asked whether their first action is a click, in order.
    pub fn clicks_asked(&self) -> Vec<NodeId> {
        self.lock().web.clicks_asked.clone()
    }

    /// The objects asked which table cell they are in, in order.
    pub fn cells_asked(&self) -> Vec<NodeId> {
        self.lock().web.cells_asked.clone()
    }

    /// How many times the address of a document was asked for.
    pub fn addresses_asked(&self) -> usize {
        self.lock().web.addresses_asked
    }

    /// The selections shown as the application's own, oldest first: from
    /// where to where in the text of pieces; `None` took the selection away.
    pub fn selections_shown(&self) -> Vec<Option<(auri_ax::TextPlace, auri_ax::TextPlace)>> {
        self.lock().web.shown.clone()
    }

    /// The application takes no selection from a screen reader (or takes one again).
    pub fn set_no_selection(&self, none: bool) {
        self.lock().web.no_selection = none;
    }

    pub(crate) fn selection_shown(&self, _document: &NodeId, selected: Option<(&auri_ax::TextPlace, &auri_ax::TextPlace)>) -> AxResult<()> {
        let mut g = self.lock();
        if g.web.no_selection {
            return Err(AxError::NotSupported);
        }
        g.web.shown.push(selected.map(|(a, b)| (a.clone(), b.clone())));
        Ok(())
    }

    pub(crate) fn first_action_clicks(&self, id: &NodeId) -> AxResult<bool> {
        let mut g = self.lock();
        if g.unresponsive_apps.contains(&id.app) {
            return Err(AxError::Unresponsive);
        }
        g.web.clicks_asked.push(id.clone());
        Ok(g.web.clickable(id))
    }

    /// `id` and what is inside it say what they say in `language`, as a
    /// page's element with `lang` and what it holds.
    pub fn set_language(&self, id: &NodeId, language: &str) {
        self.lock().web.languages.insert(id.clone(), language.to_string());
    }

    /// The text of the piece `id` is in `language` from `start` to `end`.
    pub fn set_phrase_language(&self, id: &NodeId, start: usize, end: usize, language: &str) {
        self.lock().web.phrases.entry(id.clone()).or_default().push((start, end, language.to_string()));
    }

    /// What holds the details of `id` says `text`.
    pub fn set_details_text(&self, id: &NodeId, text: &str) {
        self.lock().web.details.insert(id.clone(), text.to_string());
    }

    /// The details of `id` or of the nearest object it is inside that has some.
    pub(crate) fn details_of(&self, id: &NodeId) -> AxResult<Option<String>> {
        let g = self.lock();
        let mut at = Some(id.clone());
        while let Some(cur) = at {
            if let Some(text) = g.web.details.get(&cur) {
                return Ok(Some(text.clone()));
            }
            at = g.nodes.get(&cur).and_then(|n| n.parent.clone());
        }
        Ok(None)
    }

    /// The objects asked for their language, in order.
    pub fn languages_asked(&self) -> Vec<NodeId> {
        self.lock().web.languages_asked.clone()
    }

    /// The language of `id`: its own, or that of the nearest object it is inside of that has one.
    pub(crate) fn language_of(&self, id: &NodeId) -> AxResult<Option<String>> {
        let mut g = self.lock();
        if g.unresponsive_apps.contains(&id.app) {
            return Err(AxError::Unresponsive);
        }
        g.nodes.get(id).filter(|n| !n.gone).ok_or(AxError::Gone)?;
        g.web.languages_asked.push(id.clone());
        let mut at = Some(id.clone());
        while let Some(cur) = at {
            if let Some(language) = g.web.languages.get(&cur) {
                return Ok(Some(language.clone()));
            }
            at = g.nodes.get(&cur).and_then(|n| n.parent.clone());
        }
        Ok(None)
    }

    pub(crate) fn location_of(&self, id: &NodeId) -> AxResult<Option<Rect>> {
        let g = self.lock();
        if g.unresponsive_apps.contains(&id.app) {
            return Err(AxError::Unresponsive);
        }
        g.nodes.get(id).filter(|n| !n.gone).ok_or(AxError::Gone)?;
        Ok(g.geometry.rect(id).filter(Rect::has_area))
    }

    pub(crate) fn styles_of(&self, piece: &NodeId) -> AxResult<Vec<StyleRun>> {
        let g = self.lock();
        if g.unresponsive_apps.contains(&piece.app) {
            return Err(AxError::Unresponsive);
        }
        let n = g.nodes.get(piece).filter(|n| !n.gone).ok_or(AxError::Gone)?;
        Ok(match g.web.styles.get(piece) {
            Some(runs) => runs.iter().map(|(start, end, style)| StyleRun { start: *start, end: *end, style: style.clone() }).collect(),
            None => {
                let length = g.content.get(piece).map_or_else(|| n.snapshot.name.chars().count(), |c| c.chars().count());
                vec![StyleRun { start: 0, end: length, style: TextStyle::default() }]
            }
        })
    }

    /// The object, or the nearest one it is inside, that offers to show a long description.
    pub(crate) fn show_long_description(&self, id: &NodeId) -> AxResult<bool> {
        let mut g = self.lock();
        if g.unresponsive_apps.contains(&id.app) {
            return Err(AxError::Unresponsive);
        }
        let mut cur = Some(id.clone());
        for _ in 0..64 {
            let Some(c) = cur else { break };
            if g.web.actions.get(&c).is_some_and(|a| a.iter().any(|a| a == "showlongdesc")) {
                g.web.long_descriptions.push(c);
                return Ok(true);
            }
            if g.nodes.get(&c).is_some_and(|n| n.snapshot.role() == Role::Document) {
                break;
            }
            cur = g.nodes.get(&c).and_then(|n| n.parent.clone());
        }
        Ok(false)
    }
}
