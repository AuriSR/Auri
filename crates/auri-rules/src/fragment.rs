use crate::Cue;
use auri_ax::{PagePart, Role};

/// A state as it is announced. Polarity is part of the word: "checked" and
/// "not checked" are different announcements chosen by the role's rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StateWord {
    Unavailable,
    Checked,
    NotChecked,
    PartiallyChecked,
    Pressed,
    NotPressed,
    On,
    Off,
    Selected,
    NotSelected,
    Expanded,
    Collapsed,
    Required,
    Invalid,
    ReadOnly,
    HasPopup,
    /// A menu item that opens another menu.
    Submenu,
    Visited,
    MultiLine,
    /// The current one, as a page says (NVDA's `isCurrent`).
    CurrentPage,
    CurrentStep,
    CurrentLocation,
    CurrentDate,
    CurrentTime,
    Current,
    SortedAscending,
    SortedDescending,
    Sorted,
    HasDetails,
    HasComment,
    HasFootnote,
    /// A cell of a spreadsheet whose value is worked out by a formula.
    HasFormula,
}

impl StateWord {
    /// What a page says of an object beyond its states (that it is the
    /// current one, how it sorts, that it has details): said after its
    /// role, as NVDA says it, also for a link, whose states come before.
    pub fn of_the_page(self) -> bool {
        use StateWord::*;
        matches!(
            self,
            CurrentPage | CurrentStep | CurrentLocation | CurrentDate | CurrentTime | Current | SortedAscending | SortedDescending | Sorted | HasDetails | HasComment | HasFootnote
        )
    }

    pub fn of_current(current: auri_ax::Current) -> StateWord {
        use auri_ax::Current::*;
        match current {
            Page => StateWord::CurrentPage,
            Step => StateWord::CurrentStep,
            Location => StateWord::CurrentLocation,
            Date => StateWord::CurrentDate,
            Time => StateWord::CurrentTime,
            Item => StateWord::Current,
        }
    }

    pub fn of_sort(sort: auri_ax::Sort) -> StateWord {
        match sort {
            auri_ax::Sort::Ascending => StateWord::SortedAscending,
            auri_ax::Sort::Descending => StateWord::SortedDescending,
            auri_ax::Sort::Other => StateWord::Sorted,
        }
    }

    pub fn of_details(details: auri_ax::Details) -> StateWord {
        match details {
            auri_ax::Details::Plain => StateWord::HasDetails,
            auri_ax::Details::Comment => StateWord::HasComment,
            auri_ax::Details::Footnote => StateWord::HasFootnote,
        }
    }
}

/// One typed piece of a presentation. Speech, braille, and automation render
/// the same fragments, so the channels always agree on content.
#[derive(Clone, Debug, PartialEq)]
pub enum Fragment {
    /// A container that was newly entered, outermost first. `part`: what a
    /// landmark is (its kind, or a region), said in place of its role.
    Context {
        name: String,
        role: Role,
        part: Option<PagePart>,
    },
    /// The subject's name.
    Name(String),
    /// The subject is interactive and has no name.
    Unlabeled,
    Role(Role),
    /// What the page calls the subject in place of its role
    /// (`aria-roledescription`), said where the role would be.
    RoleText(String),
    /// The role of a landmark of a kind, or of a region, in the words that
    /// say what it is: "main landmark", "navigation landmark", "region".
    Landmark(PagePart),
    Value(String),
    State(StateWord),
    Description(String),
    /// One-based position in set.
    Position {
        index: u32,
        total: u32,
    },
    Level(u32),
    /// The key that operates the subject, modifiers in lower case: `"control+N"`.
    Shortcut(String),
    /// A message from Auri itself.
    Message(String),
    /// Text of the page in which a phrase is in another language than the
    /// rest: said without a break, each part (where it starts and ends, in
    /// bytes) in its own language.
    Phrases(String, Vec<(std::ops::Range<usize>, String)>),
    /// A sentence of its own between the context and the subject: what a
    /// dialog says when it opens.
    Statement(String),
    /// A sound; said in its words when it cannot be heard.
    Cue(Cue),
    /// What the page says is wrong with what was entered into the subject:
    /// the last thing said of it, as NVDA says it.
    ErrorMessage(String),
    /// What the page says from here on, up to the next mark, is in this
    /// language (a tag such as `en` or `en-US`; `None`: in no language of
    /// its own). Only the page's words take it (names, text, values): the
    /// roles, states and other words of Auri's own stay in the voice set,
    /// as NVDA speaks what it says of a field in the default language.
    Language(Option<String>),
    /// A short pause between what comes before it and what comes after:
    /// the two are spoken apart, each ending where it ends, as NVDA's
    /// chunks of speech are (an indentation and the line it begins).
    /// Written as two spaces between them, as NVDA's tests show chunks.
    Pause,
}

/// The ordered fragments produced for one subject.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Presentation {
    pub fragments: Vec<Fragment>,
}

impl Presentation {
    pub fn message(text: impl Into<String>) -> Self {
        Presentation { fragments: vec![Fragment::Message(text.into())] }
    }

    pub fn is_empty(&self) -> bool {
        self.fragments.is_empty()
    }
}
