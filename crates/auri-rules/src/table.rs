//! The generic role table: which fragments a role presents and how.
//!
//! This is data. Changing how a role is announced means changing a row.

use crate::StateWord;
use auri_ax::{Role, State, StateSet};

/// Whether the role word is spoken when the object is the subject.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleWord {
    Always,
    /// Only when the object has no name (the role is then the only identity).
    WhenUnnamed,
    Never,
}

/// Whether an ancestor with this role is announced when newly entered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextPolicy {
    /// Carries meaning on its own: announced even when unnamed.
    Always,
    /// Announced only when it has a name.
    WhenNamed,
    Never,
}

/// How one state is announced for a role.
#[derive(Clone, Copy, Debug)]
pub struct StateRule {
    pub state: State,
    /// Word when the state is present.
    pub on: Option<StateWord>,
    /// Word when it is absent; `None` when absence is not informative.
    pub off: Option<StateWord>,
}

const fn pos(state: State, on: StateWord) -> StateRule {
    StateRule { state, on: Some(on), off: None }
}
const fn both(state: State, on: StateWord, off: StateWord) -> StateRule {
    StateRule { state, on: Some(on), off: Some(off) }
}

#[derive(Clone, Copy, Debug)]
pub struct RoleRule {
    pub role_word: RoleWord,
    pub value: bool,
    /// Announced in this order, after the states common to every role.
    pub states: &'static [StateRule],
    pub context: ContextPolicy,
    pub position: bool,
    pub level: bool,
}

const DEFAULT: RoleRule =
    RoleRule { role_word: RoleWord::Never, value: false, states: &[], context: ContextPolicy::Never, position: false, level: false };

const CHECKED: &[StateRule] = &[both(State::Checked, StateWord::Checked, StateWord::NotChecked)];
/// Pages have check boxes that show something and cannot be changed (NVDA says so of these and of fields only).
const CHECK_BOX: &[StateRule] =
    &[both(State::Checked, StateWord::Checked, StateWord::NotChecked), pos(State::ReadOnly, StateWord::ReadOnly)];
const PRESSED: &[StateRule] = &[both(State::Pressed, StateWord::Pressed, StateWord::NotPressed)];
const SWITCH: &[StateRule] = &[both(State::Checked, StateWord::On, StateWord::Off)];
const BUTTON: &[StateRule] = &[pos(State::HasPopup, StateWord::HasPopup)];
const EXPANDABLE: &[StateRule] = &[];
const ENTRY: &[StateRule] = &[
    pos(State::Required, StateWord::Required),
    pos(State::InvalidEntry, StateWord::Invalid),
    pos(State::ReadOnly, StateWord::ReadOnly),
    pos(State::MultiLine, StateWord::MultiLine),
];
const LINK: &[StateRule] = &[pos(State::Visited, StateWord::Visited)];
const MENU_ITEM: &[StateRule] = &[pos(State::Checked, StateWord::Checked), pos(State::HasPopup, StateWord::Submenu)];
/// A menu item that can be checked: "not checked" is what tells the user so.
const CHECKABLE_MENU_ITEM: &[StateRule] =
    &[both(State::Checked, StateWord::Checked, StateWord::NotChecked), pos(State::HasPopup, StateWord::Submenu)];
const TAB: &[StateRule] = &[pos(State::Selected, StateWord::Selected)];

/// The generic rule for a role.
pub fn rule_for(role: Role) -> RoleRule {
    use ContextPolicy as C;
    use Role::*;
    use RoleWord as W;
    match role {
        Button => RoleRule { role_word: W::Always, states: BUTTON, ..DEFAULT },
        ToggleButton => RoleRule { role_word: W::Always, states: PRESSED, ..DEFAULT },
        CheckBox => RoleRule { role_word: W::Always, states: CHECK_BOX, ..DEFAULT },
        RadioButton => RoleRule { role_word: W::Always, states: CHECKED, position: true, ..DEFAULT },
        Switch => RoleRule { role_word: W::Always, states: SWITCH, ..DEFAULT },
        Slider | SpinButton | ProgressBar | LevelBar | ScrollBar => RoleRule { role_word: W::Always, value: true, ..DEFAULT },
        ComboBox => RoleRule { role_word: W::Always, value: true, states: EXPANDABLE, ..DEFAULT },
        Entry | PasswordEntry => RoleRule { role_word: W::Always, states: ENTRY, ..DEFAULT },
        Link => RoleRule { role_word: W::Always, states: LINK, ..DEFAULT },
        Heading => RoleRule { role_word: W::Always, level: true, ..DEFAULT },
        Tab => RoleRule { role_word: W::Always, states: TAB, position: true, ..DEFAULT },
        MenuItem => RoleRule { role_word: W::WhenUnnamed, states: MENU_ITEM, position: true, ..DEFAULT },
        CheckMenuItem | RadioMenuItem => RoleRule { role_word: W::WhenUnnamed, states: CHECKABLE_MENU_ITEM, position: true, ..DEFAULT },
        ListItem => RoleRule { role_word: W::WhenUnnamed, position: true, ..DEFAULT },
        TreeItem => RoleRule { role_word: W::WhenUnnamed, position: true, level: true, ..DEFAULT },
        Cell => RoleRule { role_word: W::Never, ..DEFAULT },
        Text | Label | Paragraph => RoleRule { role_word: W::Never, ..DEFAULT },
        // Said where the text starts in a line of a document (see the core).
        Insertion | Deletion | Mark => RoleRule { role_word: W::Never, ..DEFAULT },
        // Its role is said where the user is sent to it, never as it is read (NVDA).
        Math => RoleRule { role_word: W::Always, ..DEFAULT },
        Image => RoleRule { role_word: W::Always, ..DEFAULT },
        Terminal => RoleRule { role_word: W::Always, ..DEFAULT },
        Window => RoleRule { role_word: W::Always, context: C::WhenNamed, ..DEFAULT },
        Dialog | Alert => RoleRule { role_word: W::Always, context: C::Always, ..DEFAULT },
        Menu | MenuBar | List | Tree | Table | TabList | ToolBar | Landmark => RoleRule { role_word: W::Always, context: C::Always, ..DEFAULT },
        // Every web page wraps its fields in a form; only a named one tells the user something.
        Grouping | Panel | StatusBar | Document | Section | Form => RoleRule { role_word: W::Always, context: C::WhenNamed, ..DEFAULT },
        Application | Filler | Separator | ColumnHeader | RowHeader | Tooltip | Notification => DEFAULT,
        Pager => RoleRule { role_word: W::Always, ..DEFAULT },
        Unknown(_) => RoleRule { role_word: W::WhenUnnamed, ..DEFAULT },
    }
}

/// States for a role in announcement order: availability first, then the
/// role's own states, then expansion.
pub fn state_words(role: Role, rule: &RoleRule, states: StateSet) -> Vec<StateWord> {
    let mut out = Vec::new();
    let interactive = !matches!(rule.context, ContextPolicy::Always | ContextPolicy::WhenNamed)
        && !matches!(
            role,
            Role::Text | Role::Label | Role::Paragraph | Role::Application | Role::Filler | Role::Unknown(_) | Role::Insertion | Role::Deletion | Role::Mark
        );
    // "Unavailable" is always spoken for a control that is not sensitive.
    if interactive && !states.contains(State::Sensitive) && !states.contains(State::Enabled) {
        out.push(StateWord::Unavailable);
    }
    let expands = states.contains(State::Expandable) || states.contains(State::Expanded);
    for r in rule.states {
        // A toggle button that opens something is pressed exactly when it is
        // expanded: saying both says the same thing twice.
        if r.state == State::Pressed && expands && role == Role::ToggleButton {
            continue;
        }
        // "not checked" for a radio button or check box is informative; an
        // indeterminate check box is announced as partially checked instead.
        if r.state == State::Checked && states.contains(State::Indeterminate) && matches!(role, Role::CheckBox) {
            out.push(StateWord::PartiallyChecked);
            continue;
        }
        match (states.contains(r.state), r.on, r.off) {
            (true, Some(w), _) => out.push(w),
            (false, _, Some(w)) => out.push(w),
            // Checkable by its state rather than by its role: then "not checked" is informative too.
            (false, _, None) if r.state == State::Checked && states.contains(State::Checkable) => out.push(StateWord::NotChecked),
            _ => {}
        }
    }
    if expands {
        out.push(if states.contains(State::Expanded) { StateWord::Expanded } else { StateWord::Collapsed });
    }
    out
}

/// Whether a state is announced by itself when it changes on the object the
/// user is on. The others describe the object and are said with it.
pub fn announced_as_change(word: StateWord) -> bool {
    use StateWord::*;
    matches!(
        word,
        Unavailable
            | Checked
            | NotChecked
            | PartiallyChecked
            | Pressed
            | NotPressed
            | On
            | Off
            | Selected
            | NotSelected
            | Expanded
            | Collapsed
            | Invalid
    )
}
