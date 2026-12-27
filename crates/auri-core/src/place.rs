//! Where a focused object is, as far as documents are concerned: which
//! document counts, and whether the object is something to type into or
//! to operate with its own keys.

use super::*;

/// Where a focused object is, as far as documents are concerned.
pub(in crate::core) struct Place {
    /// What browse mode reads: the page, or a dialog in it.
    pub(super) document: Option<NodeId>,
    /// The page the document is, or is in.
    pub(super) page: Option<NodeId>,
    /// The page was still loading when it was read.
    pub(super) loading: bool,
    /// The object is something to type into or to operate with its own keys.
    pub(super) widget: bool,
    /// The object answers Escape itself (an item of a menu, a cell of a grid).
    pub(super) takes_escape: bool,
    /// The object is in a part of the page that declares itself an
    /// application (the whole window of a program built like a web page):
    /// every key is its own, and nothing is said about modes on the way in.
    pub(super) application: bool,
}

impl Place {
    pub(in crate::core) fn in_document(&self) -> bool {
        self.document.is_some()
    }

    /// The document that counts for the object, if any.
    pub(in crate::core) fn document(&self) -> Option<&NodeId> {
        self.document.as_ref()
    }

    /// True when `node` is the document itself.
    pub(in crate::core) fn is_document(&self, node: &NodeId) -> bool {
        self.document.as_ref() == Some(node)
    }

    pub(in crate::core) fn of(subject: &Snapshot, ancestors: &[Snapshot]) -> Place {
        let nowhere = Place { document: None, page: None, loading: false, widget: false, takes_escape: false, application: false };
        let chain: Vec<&Snapshot> = std::iter::once(subject).chain(ancestors).collect();
        let Some(nearest) = chain.iter().position(|s| is_page(s)) else { return nowhere };
        // A page and the documents embedded in it (frames) are read as one,
        // as the Windows screen reader reads them: the outermost document
        // counts. Not across a part that declares itself an application,
        // and not into a document that is edited as a whole.
        let mut position = nearest;
        while let Some(further) = chain[position + 1..].iter().position(|s| is_page(s)).map(|i| position + 1 + i) {
            let between = &chain[position + 1..further];
            let outer = chain[further];
            // A frame that is not on screen has nothing to be read with the keys of browse mode: an
            // application of a page keeps one as the place its keys go to (an online editor that draws its
            // own document), and what has the focus in it is a part of the application.
            let in_application = between.iter().any(|s| s.role().is_embedded_application());
            let hidden = in_application && !chain[position].states.contains(State::Showing);
            if (in_application && !hidden) || outer.states.contains(State::Editable) || (outer.application_document && !hidden) {
                break;
            }
            position = further;
        }
        let page = chain[position];
        // A dialog on the page is a document of its own, as the Windows
        // screen reader gives a dialog of a web page browse mode of its own:
        // the nearest one around the object, unless a part that declares
        // itself an application lies between it and the page.
        let dialog = chain[..position]
            .iter()
            .position(|s| is_dialog(s))
            .filter(|d| !chain[d + 1..position].iter().any(|s| s.role().is_embedded_application()));
        let (loading, page_node) = (page.states.contains(State::Busy), page.node.clone());
        // A document that is edited as a whole (the body of a message being
        // written) is a text field, not something to browse. On its own:
        // no modes there. Inside a page: a field of that page.
        if chain[nearest].states.contains(State::Editable) {
            if position == nearest {
                return nowhere;
            }
            let document = dialog.filter(|d| *d > nearest).map_or(page_node.clone(), |d| chain[d].node.clone());
            return Place { document, page: page_node, loading, widget: true, takes_escape: false, application: false };
        }
        let position = dialog.unwrap_or(position);
        let document = chain[position];
        // Position 0 is the subject itself: `position - 1` ancestors lie inside the document.
        let inside = &ancestors[..position.saturating_sub(1).min(ancestors.len())];
        // A document inside the application part is to be read again: the
        // nearest document decides, and the application part lies outside it.
        let application = inside.iter().any(|a| a.role().is_embedded_application())
            || subject.role().is_embedded_application()
            || (position == 0 && document.application_document);
        let takes_escape = application || matches!(subject.role(), Role::Menu | Role::MenuItem | Role::CheckMenuItem | Role::RadioMenuItem | Role::Cell);
        let widget = application || (position > 0 && is_widget(subject, inside, true));
        Place { document: document.node.clone(), page: page_node, loading, widget, takes_escape, application }
    }
}

/// What gets focus mode: fields to type into, and controls whose keys are
/// their own (the arrows of a slider, a menu, a tree, a tab strip).
///
/// `has_focus`: the object is where focus is, not merely where the reading is.
pub(in crate::core) fn is_widget(subject: &Snapshot, inside_document: &[Snapshot], has_focus: bool) -> bool {
    use Role::*;
    let states = &subject.states;
    if states.contains(State::Editable) {
        return true;
    }
    match subject.role() {
        ComboBox | Entry | PasswordEntry | Menu | MenuBar | MenuItem | CheckMenuItem | RadioMenuItem | Tab | Slider | SpinButton | ScrollBar
        | ToolBar | Tree | TreeItem | Terminal => return true,
        // An item of a list box takes focus; an item of a plain list does not.
        // One that has focus is an item of a list box whatever it says of itself
        // (a suggestion of a search field in one browser).
        ListItem if has_focus || states.contains(State::Focusable) => return true,
        // A cell or a row that takes focus belongs to a grid that is moved
        // through with its own keys (a list of messages, a spreadsheet in a
        // page); a cell of a table that is only read takes none.
        Cell | ColumnHeader | RowHeader | Unknown(90) if has_focus || states.contains(State::Focusable) => return true,
        // A radio button that has focus is chosen among its group with the
        // arrow keys; one the reading merely passes is not.
        RadioButton if has_focus => return true,
        // A list box that keeps the focus itself while its items become active.
        List if has_focus && states.contains(State::Focusable) => return true,
        Link => return false,
        _ => {}
    }
    // Something that opens a list of its own to move in. A button that shows
    // and hides part of the page is still a button.
    if states.contains(State::Expandable) && states.contains(State::Focusable) && !matches!(subject.role(), Button | ToggleButton) {
        return true;
    }
    inside_document.iter().any(|a| matches!(a.role(), Menu | MenuBar | ToolBar | Tree))
}

/// A dialog of a web page. Chromium reports a dialog that alerts (an
/// alert dialog) as an alert; Firefox reports it as a dialog, and an alert
/// of its pages is a message that is said, not a dialog.
fn is_dialog(s: &Snapshot) -> bool {
    s.role() == Role::Dialog || (s.role() == Role::Alert && s.toolkit == auri_ax::Toolkit::Chromium)
}

/// A document that is read with the keys of browse mode: a page, not the
/// document of an office program.
fn is_page(s: &Snapshot) -> bool {
    s.role() == Role::Document && !s.office_document
}
