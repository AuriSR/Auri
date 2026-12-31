use std::collections::HashMap;

use crate::{NodeId, Role, StateSet};

/// Which toolkit an application uses, as far as Auri distinguishes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Toolkit {
    Gtk3,
    Gtk4,
    Qt,
    Chromium,
    Gecko,
    /// A page of WebKitGTK, which its objects say of themselves: the program is one of GTK's.
    WebKitGtk,
    /// Swing, AWT or JavaFX, read through Auri's own agent in the program.
    Java,
    #[default]
    Other,
}

impl Toolkit {
    /// Classify from the platform's toolkit name and version strings.
    pub fn classify(name: &str, version: &str) -> Toolkit {
        match name {
            "Qt" => Toolkit::Qt,
            "Chromium" => Toolkit::Chromium,
            "Gecko" => Toolkit::Gecko,
            "GTK" => Toolkit::Gtk4,
            "gtk" | "GAIL" | "Gtk" => {
                if version.starts_with("4.") {
                    Toolkit::Gtk4
                } else {
                    Toolkit::Gtk3
                }
            }
            _ => Toolkit::Other,
        }
    }
}

/// Where an object's name came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum NameSource {
    /// The object's own accessible name.
    #[default]
    Own,
    /// Derived from the object(s) that label it.
    LabelledBy,
    /// Made of the names of what it contains.
    Content,
    /// The name of the item that opens it (a menu without a name of its own).
    Opener,
    /// The object has no name.
    None,
}

/// Whether an object's text content may be secret.
///
/// Toolkits do not reliably identify password fields by role (two of four
/// tested toolkits expose them with an ordinary text role), so an editable
/// text object is never assumed to be safe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Protection {
    /// Not a text-entry object.
    #[default]
    None,
    /// Editable text that could be a password field: content must not be
    /// presented, logged, or recorded unless a later check proves it safe.
    Possible,
    /// Identified by the toolkit as a password field.
    Protected,
}

/// A numeric value (slider, spin button, progress bar). For a combo box:
/// what it shows as its choice, in `text`, with the numbers left at zero.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Value {
    pub current: f64,
    pub minimum: f64,
    pub maximum: f64,
    /// Text the application supplies for the value, when it does.
    pub text: Option<String>,
}

/// What a page says an object is the current one of (`aria-current`), as
/// NVDA's `isCurrent` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Current {
    Page,
    Step,
    Location,
    Date,
    Time,
    /// The current one of a set, of no kind named (`true`).
    Item,
}

impl Current {
    /// From the value of the attribute; `None` for `false` and for a value
    /// of no kind known, which NVDA does not say either.
    pub fn from_attribute(value: &str) -> Option<Current> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "page" => Current::Page,
            "step" => Current::Step,
            "location" => Current::Location,
            "date" => Current::Date,
            "time" => Current::Time,
            "true" => Current::Item,
            _ => return None,
        })
    }
}

/// Whether a page wrote `description` for those who hear it (`aria-description`), as NVDA tells
/// it: Chromium says where the description is from, Firefox gives the text of the attribute.
pub fn written_to_be_heard(attributes: &HashMap<String, String>, description: &str) -> bool {
    let description = description.trim();
    !description.is_empty()
        && match attributes.get("description-from") {
            Some(from) => from == "aria-description",
            None => attributes.get("description").is_some_and(|d| d.trim() == description),
        }
}

/// How a header of a table sorts what it heads (`aria-sort`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Ascending,
    Descending,
    Other,
}

impl Sort {
    /// From the value of the attribute; `None` for `none` and for a value of
    /// no kind known.
    pub fn from_attribute(value: &str) -> Option<Sort> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "ascending" => Sort::Ascending,
            "descending" => Sort::Descending,
            "other" => Sort::Other,
            _ => return None,
        })
    }
}

/// What an object has details of (`aria-details`): by the role of what
/// holds them, as NVDA tells a comment and a footnote from other details.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Details {
    Plain,
    Comment,
    Footnote,
}

/// An immutable set of properties of one object, fetched together.
///
/// A snapshot never contains the text content of a text-entry object.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Snapshot {
    pub node: Option<NodeId>,
    pub role: Option<Role>,
    pub name: String,
    pub name_source: NameSource,
    pub description: String,
    /// A page that is edited as a whole, read as the one field its text is in (`webkit.rs` of the
    /// bus's provider): what has the focus is a box around it.
    pub edited_page: bool,
    /// The page wrote the description for those who hear it (`aria-description`): said wherever
    /// the object is read, not only as it gets the focus.
    pub description_for_hearing: bool,
    pub states: StateSet,
    pub value: Option<Value>,
    /// Heading or tree level, when the application declares one.
    pub level: Option<u32>,
    /// One-based position in set and set size, when declared.
    pub position: Option<(u32, u32)>,
    pub child_count: i32,
    pub parent: Option<NodeId>,
    /// A window of its own: what is above it is the application itself.
    pub top_level: bool,
    /// The key that operates it, modifiers in lower case: `"control+N"`.
    pub shortcut: Option<String>,
    /// What a field shows while nothing is typed into it.
    pub placeholder: Option<String>,
    /// It is a list, or an item of one, whose application does not go to an
    /// item by its first letters: Auri does it ([`crate::ItemList`]).
    pub searched_by_letter: bool,
    /// It is a notification in a list, whose buttons no key reaches: how many
    /// there are ([`crate::Provider::offered_actions`]).
    pub offers: Option<u32>,
    /// It is in a list or a table in which several can be selected.
    pub in_multiselect: bool,
    pub toolkit: Toolkit,
    /// A document all of whose content declares itself an application (the
    /// window of a program built like a web page).
    pub application_document: bool,
    /// A document of an office program (a spreadsheet, a text, slides): it
    /// is worked in with the program's own keys, not browsed like a page.
    pub office_document: bool,
    /// Which kind of office document it is, for one.
    pub office_kind: Option<crate::OfficeKind>,
    /// The application is LibreOffice: its spreadsheets have a million rows,
    /// and some of its answers are known to be wrong (see the provider).
    pub libreoffice: bool,
    /// The address of a cell of a spreadsheet, as the application writes
    /// it ("B3").
    pub coordinates: Option<String>,
    /// The formula the cell holds, without its `=`. LibreOffice cuts it at
    /// its first colon ("SUM(B2" for `=SUM(B2:B3)`): the input line of the
    /// window has it whole.
    pub formula: Option<String>,
    /// The comment on the cell; cut at its first colon or semicolon the
    /// same way.
    pub note: Option<String>,
    /// What a part of a web page is beyond its role, when the page says.
    pub page_part: Option<crate::PagePart>,
    /// What the page says the object is the current one of.
    pub current: Option<Current>,
    /// What the page calls the object in place of its role (`aria-roledescription`).
    pub role_description: Option<String>,
    /// How a header of a table sorts what it heads.
    pub sort: Option<Sort>,
    /// What the page says is wrong with what was entered, for an object
    /// whose entry is invalid (`aria-errormessage`).
    pub error_message: Option<String>,
    /// That the object has details, and of what kind (`aria-details`).
    pub details: Option<Details>,
    pub protection: Protection,
    /// Identifiers of quirks that modified this snapshot, for diagnostics.
    pub quirks: Vec<&'static str>,
}

impl Snapshot {
    /// The node this snapshot describes.
    ///
    /// # Panics
    /// Panics if the snapshot was built without a node, which only test
    /// builders can do before they finish.
    pub fn id(&self) -> &NodeId {
        self.node.as_ref().expect("snapshot without node")
    }

    pub fn role(&self) -> Role {
        self.role.unwrap_or(Role::Unknown(0))
    }

    /// True when the snapshot carries no usable identity: the object could
    /// not be read (yet). Observed for the first focus event of a newly
    /// opened window in one toolkit.
    pub fn is_unreadable(&self) -> bool {
        self.role.is_none() || (matches!(self.role, Some(Role::Unknown(0))) && self.name.is_empty())
    }
}
