/// Auri's normalized roles.
///
/// Toolkits disagree on names for the same control ("push button" / "button",
/// "check box" / "checkbox", "text" / "text box" / "entry", "filler" /
/// "generic"). The platform layer maps platform role numbers into this one
/// vocabulary; rules never see toolkit role names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Application,
    Window,
    Dialog,
    Alert,
    Button,
    ToggleButton,
    CheckBox,
    RadioButton,
    Switch,
    Slider,
    SpinButton,
    ComboBox,
    /// Editable text control.
    Entry,
    /// Editable text control that the toolkit identifies as holding a secret.
    PasswordEntry,
    /// Non-editable text object.
    Text,
    Label,
    Link,
    Heading,
    List,
    ListItem,
    Menu,
    MenuBar,
    MenuItem,
    CheckMenuItem,
    RadioMenuItem,
    Tab,
    TabList,
    Tree,
    TreeItem,
    Table,
    Cell,
    ColumnHeader,
    RowHeader,
    ToolBar,
    StatusBar,
    ProgressBar,
    /// A bar that shows a level, not progress: a meter of a web page
    /// (`meter`), a level bar of a toolkit (how strong a password is).
    LevelBar,
    ScrollBar,
    Separator,
    Image,
    Document,
    Paragraph,
    Section,
    Landmark,
    Form,
    Grouping,
    /// A named or unnamed generic container (panel).
    Panel,
    /// Pure layout container with no meaning of its own.
    Filler,
    Tooltip,
    Notification,
    Terminal,
    /// Text a page marks as inserted (`ins`).
    Insertion,
    /// Text a page marks as deleted (`del`).
    Deletion,
    /// Text a page marks, highlights (`mark`).
    Mark,
    /// A formula: mathematics the page writes as MathML.
    Math,
    /// The small picture of the workspaces in a desktop's panel, to go to one of them.
    Pager,
    /// A platform role Auri does not know, with its number.
    Unknown(u32),
}

impl Role {
    /// True for the part of a web page that declares itself an application
    /// (what the platform calls an embedded component): its keys are its own.
    pub fn is_embedded_application(self) -> bool {
        matches!(self, Role::Unknown(78))
    }

    /// The role with what the states add to it: a text that takes the focus and says it is read only is a field, as
    /// one to type into is. Toolkits take "editable" away from such a field, and nothing else tells it from text that
    /// is no field.
    #[must_use]
    pub fn with_states(self, states: crate::StateSet) -> Role {
        use crate::State;
        match self {
            Role::Text if states.contains(State::ReadOnly) && states.contains(State::Focusable) => Role::Entry,
            role => role,
        }
    }

    /// Map a platform (AT-SPI) role number. `editable` distinguishes editable
    /// from read-only text objects, which share one platform role.
    pub fn from_atspi(raw: u32, editable: bool) -> Role {
        use Role::*;
        match raw {
            2 => Alert,
            7 => CheckBox,
            8 => CheckMenuItem,
            10 | 57 => ColumnHeader,
            11 => ComboBox,
            16 | 19 | 9 | 22 => Dialog,
            20 | 46 | 68 | 85 | 86 => Filler,
            23 | 69 | 28 => Window,
            26 | 27 => Image,
            29 | 1 | 81 => Label,
            31 | 98 => List,
            32 => ListItem,
            33 | 41 => Menu,
            34 => MenuBar,
            35 | 59 => MenuItem,
            37 => Tab,
            38 => TabList,
            39 | 30 | 36 | 49 | 53 | 17 => Panel,
            40 => PasswordEntry,
            42 => ProgressBar,
            103 => LevelBar,
            43 | 129 => Button,
            44 => RadioButton,
            45 => RadioMenuItem,
            47 | 58 => RowHeader,
            48 => ScrollBar,
            50 => Separator,
            51 => Slider,
            52 => SpinButton,
            54 => StatusBar,
            55 | 66 => Table,
            56 => Cell,
            60 => Terminal,
            61 | 79 | 77 | 76 => {
                if editable {
                    Entry
                } else {
                    Text
                }
            }
            62 => ToggleButton,
            63 => ToolBar,
            64 => Tooltip,
            65 => Tree,
            73 => Paragraph,
            75 => Application,
            82 | 92 | 93 | 94 | 95 | 96 => Document,
            83 => Heading,
            87 => Form,
            88 => Link,
            91 => TreeItem,
            99 => Grouping,
            101 => Notification,
            // A message bar inside a window: an alert that stays.
            102 => Alert,
            110 => Landmark,
            113 => Math,
            116 => Text,
            125 => Deletion,
            126 => Insertion,
            127 => Mark,
            130 => Switch,
            other => Unknown(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolkit_variants_normalize() {
        assert_eq!(Role::from_atspi(43, false), Role::Button);
        assert_eq!(Role::from_atspi(61, true), Role::Entry);
        assert_eq!(Role::from_atspi(79, true), Role::Entry);
        assert_eq!(Role::from_atspi(61, false), Role::Text);
        assert_eq!(Role::from_atspi(40, true), Role::PasswordEntry);
        assert_eq!(Role::from_atspi(9999, false), Role::Unknown(9999));
    }

    #[test]
    fn a_text_that_takes_the_focus_and_is_read_only_is_a_field() {
        use crate::{State, StateSet};
        let role = |states: &[State]| Role::Text.with_states(StateSet::of(states));
        assert_eq!(role(&[State::ReadOnly, State::Focusable]), Role::Entry);
        assert_eq!((role(&[State::ReadOnly]), role(&[State::Focusable])), (Role::Text, Role::Text));
        assert_eq!(Role::Label.with_states(StateSet::of(&[State::ReadOnly, State::Focusable])), Role::Label);
    }
}
