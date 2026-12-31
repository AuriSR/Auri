use crate::Role;

/// States Auri uses, with their bit positions in the platform state set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum State {
    Active = 1,
    Busy = 3,
    Checked = 4,
    Collapsed = 5,
    Defunct = 6,
    Editable = 7,
    Enabled = 8,
    Expandable = 9,
    Expanded = 10,
    Focusable = 11,
    Focused = 12,
    Modal = 16,
    MultiLine = 17,
    Pressed = 20,
    Selectable = 22,
    Selected = 23,
    Sensitive = 24,
    Showing = 25,
    SingleLine = 26,
    Visible = 30,
    /// Its children are made when they are asked for (a long list, a table):
    /// asking for all of them may make thousands, and freeze the application.
    ManagesDescendants = 31,
    Indeterminate = 32,
    Required = 33,
    InvalidEntry = 36,
    /// It completes what is typed into it (a field with suggestions).
    SupportsAutocompletion = 37,
    Visited = 40,
    Checkable = 41,
    HasPopup = 42,
    ReadOnly = 43,
}

/// Every state above, for a log.
const STATES: [State; 29] = {
    use State::*;
    [
        Active,
        Busy,
        Checked,
        Collapsed,
        Defunct,
        Editable,
        Enabled,
        Expandable,
        Expanded,
        Focusable,
        Focused,
        Modal,
        MultiLine,
        Pressed,
        Selectable,
        Selected,
        Sensitive,
        Showing,
        SingleLine,
        Visible,
        ManagesDescendants,
        Indeterminate,
        Required,
        InvalidEntry,
        SupportsAutocompletion,
        Visited,
        Checkable,
        HasPopup,
        ReadOnly,
    ]
};

/// An immutable set of states.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct StateSet(u64);

/// By their names; those Auri has none for, by their numbers.
impl std::fmt::Debug for StateSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut set = f.debug_set();
        for bit in (0..64).filter(|bit| self.0 & (1 << bit) != 0) {
            match STATES.iter().find(|s| **s as u8 == bit) {
                Some(state) => set.entry(state),
                None => set.entry(&bit),
            };
        }
        set.finish()
    }
}

impl StateSet {
    pub const EMPTY: StateSet = StateSet(0);

    /// Build from the platform's array of 32-bit words (low word first).
    pub fn from_words(words: &[u32]) -> Self {
        let lo = words.first().copied().unwrap_or(0) as u64;
        let hi = words.get(1).copied().unwrap_or(0) as u64;
        StateSet(lo | (hi << 32))
    }

    pub fn of(states: &[State]) -> Self {
        StateSet(states.iter().fold(0, |acc, s| acc | (1u64 << (*s as u8))))
    }

    pub fn contains(self, s: State) -> bool {
        self.0 & (1u64 << (s as u8)) != 0
    }

    #[must_use]
    pub fn with(self, s: State) -> Self {
        StateSet(self.0 | (1u64 << (s as u8)))
    }

    #[must_use]
    pub fn without(self, s: State) -> Self {
        StateSet(self.0 & !(1u64 << (s as u8)))
    }

    pub fn bits(self) -> u64 {
        self.0
    }

    /// The states in Auri's one vocabulary, for an object of this role.
    /// Toolkits report the same condition with different states; rules never
    /// see the difference.
    #[must_use]
    pub fn normalized(self, role: Role) -> Self {
        match role {
            // A toggle button that is on is "pressed". GTK 3, and web switches
            // exposed as toggle buttons, report it as "checked".
            Role::ToggleButton if self.contains(State::Checked) => self.with(State::Pressed),
            _ => self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Role;

    #[test]
    fn words_map_to_bits() {
        // focused (12) and showing (25) in the low word, required (33) in the high word
        let s = StateSet::from_words(&[(1 << 12) | (1 << 25), 1 << 1]);
        assert!(s.contains(State::Focused));
        assert!(s.contains(State::Showing));
        assert!(s.contains(State::Required));
        assert!(!s.contains(State::Checked));
    }

    #[test]
    fn a_checked_toggle_button_is_pressed() {
        // GTK 3 and web switches report a toggle button that is on as "checked".
        let s = StateSet::of(&[State::Checked]).normalized(Role::ToggleButton);
        assert!(s.contains(State::Pressed));
        assert!(!StateSet::EMPTY.normalized(Role::ToggleButton).contains(State::Pressed));
        // For every other role the states are left as reported.
        assert!(!StateSet::of(&[State::Checked]).normalized(Role::CheckBox).contains(State::Pressed));
    }

    #[test]
    fn with_and_without() {
        let s = StateSet::EMPTY.with(State::Checked);
        assert!(s.contains(State::Checked));
        assert!(!s.without(State::Checked).contains(State::Checked));
    }
}
