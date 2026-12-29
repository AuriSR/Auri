//! LibreOffice: what its spreadsheets, text documents and presentations need
//! beyond what every application gets. The behavior is NVDA's (its soffice
//! module and its Document Formatting settings) where NVDA has it, and
//! Orca's (its soffice script) where NVDA has nothing; each place says
//! which. LibreOffice is never asked what heads a cell of a spreadsheet:
//! that question makes it end itself (see the provider).

use super::*;
use crate::KeyCause;
use auri_ax::{DocumentPlace, OfficeKind};
use auri_i18n::OfficeMessage;
use auri_rules::{Fragment, StateWord};

#[path = "office_browse.rs"]
mod browsing;
#[path = "office_cell.rs"]
mod cell;
use cell::is_input_line;
#[path = "office_elements.rs"]
mod elements;
pub(in crate::core) use elements::Placed;
#[path = "office_format.rs"]
mod format;
#[path = "office_keys.rs"]
mod keys;
#[path = "office_groups.rs"]
mod groups;
#[path = "office_nav.rs"]
mod nav;
#[path = "office_places.rs"]
mod places;
#[path = "office_select.rs"]
mod select;
#[path = "office_sheet.rs"]
mod sheet;
#[path = "office_spell.rs"]
mod spell;
#[path = "office_text.rs"]
mod text;

/// The office document `subject` is, or is in.
pub(super) fn office_document<'a>(subject: &'a Snapshot, ancestors: &'a [Snapshot]) -> Option<&'a Snapshot> {
    std::iter::once(subject).chain(ancestors).find(|s| s.office_kind.is_some())
}

/// True for a cell of a spreadsheet of LibreOffice.
pub(super) fn is_sheet_cell(subject: &Snapshot, ancestors: &[Snapshot]) -> bool {
    subject.libreoffice
        && focus::is_cell(subject)
        && office_document(subject, ancestors).is_some_and(|d| d.office_kind == Some(OfficeKind::Spreadsheet))
}

/// What was read, before it is presented, of an object of an office document.
pub(super) enum OfficeReading {
    Sheet(sheet::SheetReading),
    Hop(text::HopReading),
    /// The line a spreadsheet's cell is edited in took the focus.
    Edit {
        node: NodeId,
        /// The spreadsheet.
        document: NodeId,
        typing: bool,
    },
    /// A presentation, with the slide it shows.
    Slide {
        node: NodeId,
        place: DocumentPlace,
    },
    /// A shape of a slide, with the text in it.
    Shape {
        node: NodeId,
        content: String,
    },
    /// The sheet took the focus back after a cell was edited: its current
    /// cell, which it names next, is what is said.
    SheetBack {
        node: NodeId,
    },
}

impl OfficeReading {
    fn node(&self) -> &NodeId {
        match self {
            OfficeReading::Sheet(r) => &r.node,
            OfficeReading::Hop(r) => &r.node,
            OfficeReading::Edit { node, .. }
            | OfficeReading::Slide { node, .. }
            | OfficeReading::Shape { node, .. }
            | OfficeReading::SheetBack { node } => node,
        }
    }
}

/// How the text of an object presented by the office part is added.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Spoken {
    /// As for any object: the line at its caret is said with it.
    Normal,
    /// Its text is followed, and what is said of it was said already.
    Silently,
    /// Its text is not followed: a cell of a spreadsheet is not edited where it is.
    NotFollowed,
}

/// What the office part keeps between one event and the next.
#[derive(Default)]
pub(super) struct Office {
    /// What was read for the object about to be presented; taken when it is.
    pub(super) reading: Option<OfficeReading>,
    sheet: sheet::SheetState,
    selection: select::SelectionState,
    text: text::TextState,
    format: format::FormatState,
    keys: keys::KeyState,
    spell: spell::SpellState,
    pub(super) browsing: browsing::BrowsingState,
    nav: nav::NavState,
    /// The slide said last, of which presentation.
    slide: Option<(NodeId, Option<String>)>,
    /// The spreadsheet a cell of which is being edited: the sheet that
    /// takes the focus back is not entered anew (Orca sets the focus
    /// silently then). Forgotten when the focus leaves the document.
    editing: Option<NodeId>,
    typing: cell::CellTyping,
}

impl<P: Provider> Core<P> {
    /// One of the office part's messages, in Auri's language.
    pub(super) fn office_msg(&self, message: OfficeMessage) -> String {
        auri_i18n::office_text(self.cfg.language, &message)
    }

    /// Read what the office part says of `subject`, before it is presented:
    /// nothing is kept here; `present_office` takes it when it is presented.
    pub(super) async fn read_office(
        &self,
        subject: &Snapshot,
        ancestors: &[Snapshot],
        text: Option<&FocusText>,
        arrival: Instant,
    ) -> Option<OfficeReading> {
        if !subject.libreoffice {
            return None;
        }
        let typing = matches!(self.cause(arrival), Some(KeyCause::Typing | KeyCause::Backspace | KeyCause::Delete | KeyCause::Paste));
        let Some(document) = office_document(subject, ancestors) else {
            // A cell can be edited in the input line, too.
            let sheet = self.in_spreadsheet().filter(|_| is_input_line(subject, ancestors))?;
            return Some(OfficeReading::Edit { node: subject.id().clone(), document: sheet.clone(), typing });
        };
        match (document.office_kind?, subject.role()) {
            (OfficeKind::Spreadsheet, _) if focus::is_cell(subject) => self.read_sheet_cell(subject, ancestors).await.map(OfficeReading::Sheet),
            // The sheet takes the focus back after a cell was edited, or
            // reports it again while the user is in it (after one of Auri's
            // keys held the keyboard): its current cell is what is said, as
            // it names it next (Orca sets the focus silently then).
            (OfficeKind::Spreadsheet, Role::Table) if self.office.editing.as_ref() == Some(document.id()) => {
                Some(OfficeReading::SheetBack { node: subject.id().clone() })
            }
            (OfficeKind::Spreadsheet, Role::Paragraph) => {
                Some(OfficeReading::Edit { node: subject.id().clone(), document: document.id().clone(), typing })
            }
            (OfficeKind::Text | OfficeKind::Presentation, Role::Paragraph | Role::Heading) => {
                self.read_hop(subject, ancestors, document, text, arrival).await.map(OfficeReading::Hop)
            }
            (OfficeKind::Presentation, _) if subject.id() == document.id() => {
                let place = self.provider.slide_place(subject.id()).await.ok()?;
                Some(OfficeReading::Slide { node: subject.id().clone(), place })
            }
            (OfficeKind::Presentation, Role::Panel) => {
                let content = self.provider.inner_text(subject.id()).await.unwrap_or_default().trim().to_string();
                (!content.is_empty()).then(|| OfficeReading::Shape { node: subject.id().clone(), content })
            }
            _ => None,
        }
    }

    /// Present `subject` as the office part read it, in `presentation`
    /// (which holds what is said of it as of any object). How its text is
    /// then added is said by what this returns.
    pub(super) fn present_office(
        &mut self,
        subject: &Snapshot,
        ancestors: &[Snapshot],
        text: Option<&FocusText>,
        presentation: &mut Presentation,
    ) -> Spoken {
        let id = subject.id();
        let document = office_document(subject, ancestors).and_then(|d| d.node.clone());
        if self.office.editing.is_some() && self.office.editing != document {
            self.office.editing = None;
        }
        self.cell_line_settled();
        let Some(reading) = self.office.reading.take().filter(|r| r.node() == id) else {
            // Focus elsewhere: what was known of a sheet's selection, of a
            // table of a text, goes with it.
            if !subject.libreoffice {
                self.office.text = text::TextState::default();
            }
            return Spoken::Normal;
        };
        match reading {
            OfficeReading::Sheet(r) => {
                self.office.typing.sheet = document;
                if self.office.editing.take().is_some() {
                    presentation.fragments.retain(|f| !matches!(f, Fragment::Context { role: Role::Table | Role::Document, .. }));
                }
                self.present_sheet_cell(subject, r, presentation);
                Spoken::NotFollowed
            }
            OfficeReading::Hop(r) => self.present_hop(subject, ancestors, r, text, presentation),
            // Typing into a cell moves the focus to the line it is edited in:
            // what is typed is said, and nothing else (Orca follows the edit
            // the same way, and says nothing of the line).
            OfficeReading::Edit { typing: true, document, .. } => {
                presentation.fragments.clear();
                self.office.editing = Some(document);
                // The keys that started the edit typed before the line could
                // be followed: their characters are echoed from the line.
                let typed = self.typed_before_followed(text);
                if self.cfg.echo_characters && !typed.is_empty() {
                    let names: Vec<String> = typed.chars().map(|c| self.char_name(c)).collect();
                    presentation.fragments.push(Fragment::Name(names.join(", ")));
                }
                Spoken::Silently
            }
            OfficeReading::Edit { typing: false, document, .. } => {
                self.office.editing = Some(document);
                self.cell_line_at(text.map_or(0, |t| t.state.caret));
                Spoken::Normal
            }
            OfficeReading::SheetBack { .. } => {
                presentation.fragments.clear();
                Spoken::NotFollowed
            }
            OfficeReading::Slide { node, place } => {
                presentation.fragments.extend(self.slide_words(&node, &place).into_iter().map(Fragment::Message));
                Spoken::Normal
            }
            OfficeReading::Shape { content, .. } => {
                // A shape is called by what it shows; its own name (the
                // kind of shape) and its role go after that.
                presentation.fragments.retain(|f| !matches!(f, Fragment::Role(Role::Panel)));
                let at = presentation.fragments.iter().position(|f| matches!(f, Fragment::Name(_))).unwrap_or(presentation.fragments.len());
                presentation.fragments.insert(at, Fragment::Value(content));
                Spoken::Normal
            }
        }
    }

    /// The words for the slide a presentation shows, when it is another
    /// than the one said last: its name, then its title.
    fn slide_words(&mut self, document: &NodeId, place: &DocumentPlace) -> Vec<String> {
        let known = self.office.slide.as_ref().filter(|(d, _)| d == document).map(|(_, name)| name.clone());
        if known.as_ref() == Some(&place.page_name) {
            return Vec::new();
        }
        self.office.slide = Some((document.clone(), place.page_name.clone()));
        place.page_name.iter().chain(place.title.iter()).cloned().collect()
    }

    /// The presentation the user is in says something changed: the slide
    /// it shows, when it is another one (LibreOffice moves to another slide
    /// without moving the focus). True when it was that.
    pub(super) async fn slide_changed(&mut self, node: &NodeId, arrival: Instant) -> bool {
        let Some(presented) = self.tracker.presented.as_ref() else { return false };
        if !(presented.libreoffice && presented.office_kind == Some(OfficeKind::Presentation) && presented.id() == node) {
            return false;
        }
        let Ok(place) = self.provider.slide_place(node).await else { return false };
        let words = self.slide_words(node, &place);
        if words.is_empty() {
            return false;
        }
        let fragments = words.into_iter().map(Fragment::Message).collect();
        self.say(Presentation { fragments }, Some(node.clone()), Some(arrival), Some(CHANGE_GROUP), Priority::Interrupt, false);
        true
    }

    /// A focus report of the sheet the user is in, on one of its cells: it
    /// is reported again after one of Auri's keys held the keyboard, and
    /// the user is still on the cell (Orca sets the focus silently then).
    pub(super) fn sheet_reported_again(&self, subject: &Snapshot) -> bool {
        subject.libreoffice && subject.role() == Role::Table && self.office.editing.is_none() && self.in_this_sheet(subject.id())
    }

    /// True while a cell of a spreadsheet is being edited.
    pub(super) fn editing_a_cell(&self) -> bool {
        self.office.editing.is_some()
    }

    /// True when the user is on the sheet `table`, or on a cell of it.
    fn in_this_sheet(&self, table: &NodeId) -> bool {
        self.tracker.focus.as_ref() == Some(table)
            || self.tracker.presented.as_ref().is_some_and(|p| focus::is_cell(p) && p.parent.as_ref() == Some(table))
    }

    /// A sheet of a spreadsheet of LibreOffice named its current cell while
    /// the focus is not known to be in it: when the sheet has the focus,
    /// it is given it here (as a focus report would), and true is returned.
    pub(super) async fn sheet_takes_focus(&mut self, table: &NodeId, arrival: Instant) -> bool {
        // Only in LibreOffice, when the user is in it: decided without a query.
        let in_libreoffice = self.tracker.presented.as_ref().is_some_and(|p| p.libreoffice && p.id().app == table.app);
        if !in_libreoffice {
            return false;
        }
        let Ok(sheet) = self.provider.snapshot(table).await else { return false };
        if !(sheet.libreoffice && sheet.role() == Role::Table && sheet.states.contains(auri_ax::State::Focused)) {
            return false;
        }
        self.on_focus(table.clone(), arrival, true).await;
        self.keeps_focus_of(table)
    }

    /// An event of the office part's own: a button of a tool bar went on or off.
    pub(super) async fn on_toggled(&mut self, node: NodeId, on: bool, arrival: Instant) {
        self.toggle_reported(node, on, arrival).await;
    }

    /// The office part's timers, the earliest of them.
    pub(super) fn office_deadline(&self) -> Option<Tick> {
        [self.format_key_deadline(), self.spell_deadline(), self.lost_caret_deadline()].into_iter().flatten().min()
    }

    pub(super) async fn on_office_timer(&mut self) {
        self.format_key_timer().await;
        self.spell_timer().await;
        self.lost_caret_timer().await;
    }

    /// A state word for a cell of a spreadsheet, said where NVDA says it.
    fn cell_state(&self, word: StateWord) -> Fragment {
        Fragment::State(word)
    }
}
