//! A login screen on which every field is hidden (`PlatformConfig::hide_fields`).
//!
//! GNOME Shell shows a password when it is asked to, and from then on its
//! field is as the one for the user name is: the role of a text, and a text
//! with every character in it. Nothing an object says of itself tells the
//! two apart. So what stands in any field is kept back there: no question
//! for it leaves Auri, whoever asks, what the reports of edits bring along
//! is dropped, and to the rest of Auri each field is a hidden one. How many
//! characters it has and where the caret is are still told.

use crate::calls::Caller;
use crate::wire::*;
use auri_ax::{Protection, Snapshot, State, StateSet};

/// Raw roles of a field whatever its states say (one that is not editable
/// while the password is checked): the text of a password, a text, an entry.
const FIELDS: [u32; 3] = [40, 61, 79];
/// What may be asked of the text of a field: nothing it answers holds a character.
const HARMLESS: [&str; 2] = ["GetNSelections", "GetSelection"];

fn is_field(role: u32, states: StateSet) -> bool {
    FIELDS.contains(&role) || states.contains(State::Editable)
}

impl Caller {
    /// Whether this question is for what stands in a field that is hidden.
    /// An object that does not say what it is counts as one.
    pub(crate) async fn keeps_back(&self, bus: &str, path: &str, iface: &str, method: &str) -> bool {
        if !self.hides_fields || iface != IFACE_TEXT || HARMLESS.contains(&method) {
            return false;
        }
        // On the heap: these would else be a part of every question, asked or
        // not, and what walks a page nests many of them on one stack.
        let asked = Box::pin(async {
            tokio::join!(
                self.exchange::<_, u32>(self.timeout, true, bus, path, IFACE_ACCESSIBLE, "GetRole", &()),
                self.exchange::<_, Vec<u32>>(self.timeout, true, bus, path, IFACE_ACCESSIBLE, "GetState", &()),
            )
        });
        match asked.await {
            (Ok(role), Ok(states)) => is_field(role, StateSet::from_words(&states)),
            _ => true,
        }
    }

    /// `subject`, of raw role `role`, as the rest of Auri is to see it.
    pub(crate) fn hide_field(&self, subject: &mut Snapshot, role: u32) {
        if self.hides_fields && is_field(role, subject.states) {
            subject.protection = Protection::Protected;
            subject.value = None;
        }
    }

    /// What a report of an edit says was put in or taken out.
    pub(crate) fn told(&self, changed: Option<auri_ax::ChangedText>) -> Option<auri_ax::ChangedText> {
        changed.filter(|_| !self.hides_fields)
    }
}
