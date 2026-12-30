//! Reading the object an application reported as focused: the object, what
//! is above it, and what it stands for when it takes the focus for
//! something else (the button of a combo box, a list for its selected row).

use super::*;

/// Read the focused object and its ancestors.
///
/// A target that cannot be read yet is read again a few times; if it stays
/// unreadable or is gone, focus is re-resolved through the active window.
/// So is what is not ready yet (see [`awaits_its_content`] and
/// [`awaits_its_document`]), which is then said as it is. Bounded by the provider's deadlines;
/// cancelled by dropping the future.
pub(in crate::core) async fn resolve_focus<P: Provider>(provider: Arc<P>, node: NodeId, retries: u32, retry_delay: Duration) -> Outcome {
    let mut gone = false;
    for attempt in 0..=retries {
        match provider.snapshot(&node).await {
            Ok(s) if (awaits_its_content(&s) || awaits_its_document(&s)) && attempt < retries.min(CONTENT_RETRIES) => tokio::time::sleep(retry_delay).await,
            Ok(s) if !s.is_unreadable() => return with_ancestors(&*provider, s).await,
            Err(AxError::Unresponsive) => return Outcome::Unresponsive,
            Err(AxError::Gone) => {
                gone = true;
                break;
            }
            Ok(_) | Err(_) => {
                if attempt < retries {
                    tokio::time::sleep(retry_delay).await;
                }
            }
        }
    }
    if let Ok(Some(window)) = provider.active_window().await {
        if let Ok(Some(focused)) = provider.focused_within(&window).await {
            if focused != node {
                match provider.snapshot(&focused).await {
                    Ok(s) if !s.is_unreadable() => return with_ancestors(&*provider, s).await,
                    Err(AxError::Unresponsive) => return Outcome::Unresponsive,
                    _ => {}
                }
            }
        }
    }
    if gone {
        Outcome::Gone
    } else {
        Outcome::Unreadable
    }
}

/// How often an item that has none of its words yet is read again.
const CONTENT_RETRIES: u32 = 2;

/// True for an item of a list, a tree or a table that has no name and
/// nothing inside it. Observed with GTK 4.24: a row that a list has just
/// made (Page Down brings one that was not on screen) takes the focus
/// before the label that names it is in it, and has it a moment later.
/// Read at once, it would be said as an item without a name. Not waited
/// for in the toolkits known to fill an item before it takes the focus:
/// there an item without words is an empty one, a cell of a table with
/// nothing in it, and the wait would hold every move to one.
fn awaits_its_content(s: &Snapshot) -> bool {
    matches!(s.toolkit, auri_ax::Toolkit::Gtk4 | auri_ax::Toolkit::WebKitGtk | auri_ax::Toolkit::Other)
        && matches!(s.role(), Role::ListItem | Role::TreeItem | Role::Cell)
        && s.name.trim().is_empty()
        && s.child_count == 0
}

/// True for a text of GTK 4 that nothing can be typed into. An editor may
/// still be loading its document: GNOME Text Editor gives the focus to a text
/// that is read only until then, 40 ms, and it would be said as text and not
/// as something to write in.
fn awaits_its_document(s: &Snapshot) -> bool {
    use auri_ax::State;
    s.toolkit == auri_ax::Toolkit::Gtk4 && s.role() == Role::Text && s.states.contains(State::MultiLine) && s.states.contains(State::ReadOnly)
}

async fn with_ancestors<P: Provider>(provider: &P, mut subject: Snapshot) -> Outcome {
    // Most objects that take focus are what the user is on, whatever is
    // above them: what is above them, their details and their text are then
    // three questions that do not wait for one another.
    if !may_stand_for_another(&subject) {
        let (ancestors, detailed, text) =
            tokio::join!(context_of(provider, &subject), provider.details(subject.clone()), read_focus_text(provider, &subject));
        return match ancestors {
            Ok(ancestors) => {
                let nests_selection = detailed.role() == Role::ComboBox;
                Outcome::Ready { subject: Box::new(detailed), ancestors, text, on_item: false, nests_selection }
            }
            Err(e) => e,
        };
    }
    let mut ancestors = match context_of(provider, &subject).await {
        Ok(a) => a,
        Err(e) => return e,
    };
    // In some toolkits the part of a combo box that takes focus is a button
    // inside it, directly or wrapped in a container. The user is on the combo box.
    if subject.role() == Role::ToggleButton {
        let combo = ancestors.iter().take(COMBO_BUTTON_DEPTH).position(|a| a.role() == Role::ComboBox);
        if let Some(i) = combo.filter(|i| ancestors[..*i].iter().all(is_bare_container)) {
            subject = ancestors.remove(i);
            ancestors.drain(..i);
        }
    }
    let bare = is_bare_container(&subject);
    // A list, tree or table of an application that keeps the focus itself:
    // the user is on the row that is selected in it, when one is (as Orca
    // presents it). Not in a document: there the control that has focus
    // sets the mode, and says where the user is in it by itself.
    // A sheet of a spreadsheet of LibreOffice takes the focus for its cells,
    // and says which one is current only when it changes: it is the one
    // selected (asked of the sheet alone, never of its million cells).
    let sheet = subject.libreoffice && subject.role() == Role::Table && in_spreadsheet(&ancestors);
    let holds_rows =
        (matches!(subject.role(), Role::List | Role::Tree | Role::Table) && !ancestors.iter().any(|a| a.role() == Role::Document)) || sheet;
    if bare || holds_rows {
        // A container without a name of its own that takes focus on behalf of
        // what is selected inside it (a strip of tabs): the user is on that
        // item, which may be kept a few levels inside. A table is only asked
        // what it says is selected: its cells may be very many.
        // A sheet counts as selected only the cells marked: its current
        // cell is the one its window's Name Box names.
        let window = ancestors.iter().find(|a| a.role() == Role::Window).and_then(|w| w.node.clone());
        let cursor = match window.filter(|_| sheet) {
            Some(window) => provider.sheet_cursor(&window, subject.id()).await.ok().flatten(),
            None => None,
        };
        let selected = match cursor {
            Some(cell) => Ok(Some(cell)),
            None if bare => provider.selected_child(subject.id()).await,
            None => provider.selected_row(subject.id()).await,
        };
        match selected {
            Ok(Some(item)) => {
                if let Ok(selected) = provider.snapshot(&item).await {
                    if !selected.is_unreadable() {
                        let (detailed, ancestors) = tokio::join!(provider.details(selected.clone()), context_of(provider, &selected));
                        return match ancestors {
                            Ok(ancestors) => {
                                Outcome::Ready { subject: Box::new(detailed), ancestors, text: None, on_item: true, nests_selection: bare }
                            }
                            Err(e) => e,
                        };
                    }
                }
            }
            Err(AxError::Unresponsive) => return Outcome::Unresponsive,
            Ok(None) | Err(_) => {}
        }
    }
    // LibreOffice gives the focus last to the root pane of its window (the
    // panel called as the window is), after a dialog closed and after its
    // Name Box: the user is on what has the focus inside it.
    // A box of WebKitGTK has the focus for the page in it, a message read or written.
    if is_root_pane(&subject, &ancestors) || (bare && !subject.libreoffice) {
        if let Ok(Some(inner)) = provider.caret_holder(subject.id()).await {
            if inner != *subject.id() {
                if let Ok(found) = provider.snapshot(&inner).await {
                    if !found.is_unreadable() {
                        return Box::pin(with_ancestors(provider, found)).await;
                    }
                }
            }
        }
    }
    // A cell of a spreadsheet of LibreOffice is edited in a line of its
    // own, which takes the focus (a panel named for the cell, "Cell A8"):
    // the user is on its paragraph, which has the text, called by the cell.
    // A shape in a sheet is a panel too, called otherwise. The box around the
    // window's input line stands for its paragraph in the same way.
    let cell_line = in_spreadsheet(&ancestors) && names_a_cell(&subject.name);
    let input_line = || subject.child_count == 1 && ancestors.iter().any(|a| a.role() == Role::ToolBar);
    if subject.libreoffice && subject.role() == Role::Panel && (cell_line || input_line()) {
        if let Ok(Some(line)) = provider.find_role(subject.id(), Role::Paragraph).await {
            if let Ok(mut paragraph) = provider.snapshot(&line).await {
                if !paragraph.is_unreadable() && paragraph.states.contains(auri_ax::State::Editable) {
                    if paragraph.name.trim().is_empty() {
                        paragraph.name = subject.name.clone();
                    }
                    let (ancestors, text) = tokio::join!(context_of(provider, &paragraph), read_focus_text(provider, &paragraph));
                    return match ancestors {
                        Ok(ancestors) => Outcome::Ready { subject: Box::new(paragraph), ancestors, text, on_item: false, nests_selection: false },
                        Err(e) => e,
                    };
                }
            }
        }
    }
    let nests_selection = bare || subject.role() == Role::ComboBox;
    let (detailed, text) = tokio::join!(provider.details(subject.clone()), read_focus_text(provider, &subject));
    Outcome::Ready { subject: Box::new(detailed), ancestors, text, on_item: false, nests_selection }
}

/// The root pane of a window of LibreOffice: the panel called as its
/// window is, which takes the focus last after a dialog closed and after
/// the Name Box, for what holds the focus inside it.
pub(super) fn is_root_pane(subject: &Snapshot, ancestors: &[Snapshot]) -> bool {
    subject.libreoffice
        && matches!(subject.role(), Role::Filler | Role::Panel)
        && !subject.name.trim().is_empty()
        && ancestors.iter().any(|a| matches!(a.role(), Role::Window | Role::Dialog) && a.name.trim() == subject.name.trim())
}

/// True for a name that ends in the address of a cell ("Cell A8", in the
/// user's language before it).
fn names_a_cell(name: &str) -> bool {
    let Some(last) = name.split_whitespace().last() else { return false };
    let letters = last.chars().take_while(char::is_ascii_uppercase).count();
    let digits = &last[letters..];
    (1..=3).contains(&letters) && !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
}

/// True for an object that may take focus on behalf of something else: the
/// button inside a combo box, a container without a name for the item
/// selected in it, a list, tree or table for its selected row. Which it is
/// depends on what is above it, and what is asked next depends on which it is.
fn may_stand_for_another(subject: &Snapshot) -> bool {
    matches!(subject.role(), Role::ToggleButton | Role::List | Role::Tree | Role::Table)
        || is_bare_container(subject)
        || (subject.libreoffice && matches!(subject.role(), Role::Panel | Role::Filler))
}

/// The ancestors of an object that was just read (`subject`) that are context
/// for it, nearest first. `Err` only when the application does not answer.
pub(in crate::core) async fn context_of<P: Provider>(provider: &P, subject: &Snapshot) -> Result<Vec<Snapshot>, Outcome> {
    let ancestors = match provider.ancestors_of(subject).await {
        Ok(a) => a,
        Err(AxError::Unresponsive) => return Err(Outcome::Unresponsive),
        Err(_) => Vec::new(),
    };
    // A top-level window is context for what is inside it, never a parent of itself.
    Ok(ancestors.into_iter().filter(|a| a.role() != Role::Application).collect())
}

/// True when a spreadsheet document is among `ancestors`.
fn in_spreadsheet(ancestors: &[Snapshot]) -> bool {
    ancestors.iter().any(|a| a.office_kind == Some(auri_ax::OfficeKind::Spreadsheet))
}

/// How many levels above its button a combo box is looked for.
const COMBO_BUTTON_DEPTH: usize = 2;

/// A container that says nothing about itself: no name, and a role that only groups.
fn is_bare_container(s: &Snapshot) -> bool {
    s.name.trim().is_empty() && matches!(s.role(), Role::Grouping | Role::Panel | Role::Filler)
}

#[cfg(test)]
mod tests {
    use super::names_a_cell;

    #[test]
    fn the_line_a_cell_is_edited_in_is_named_for_the_cell() {
        assert!(names_a_cell("Cell A8"));
        assert!(names_a_cell("Hücre XFD1048576"));
        assert!(!names_a_cell("Shape 1"));
        assert!(!names_a_cell("Text Frame 2"));
        assert!(!names_a_cell(""));
    }
}
