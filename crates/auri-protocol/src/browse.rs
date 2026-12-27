//! The messages of the windows of browse mode: the list of elements of a
//! page and looking for text in it. Like the configuration methods they
//! need the `configure` tier, which only Auri's own interface is granted:
//! they read the page, act in it, and the texts looked for are the user's.
//!
//! The page is the one browse mode was in when the window was asked for.
//! As everywhere in the protocol, a field that may be absent is optional
//! and a reader ignores what it does not know.

use serde::{Deserialize, Serialize};

/// The kinds of element the list holds, in the order the window shows them.
/// A document has some of them: see [`ElementsListing::kinds`].
pub const ELEMENT_KINDS: [&str; 7] = ["link", "heading", "form-field", "button", "landmark", "annotation", "error"];

/// The kinds a page has: those of a listing that does not name its own.
pub const PAGE_KINDS: [&str; 5] = ["link", "heading", "form-field", "button", "landmark"];

/// The kinds of element that are activated rather than moved to.
pub const ACTIVATED_KINDS: [&str; 2] = ["link", "button"];

/// The most characters of a text to look for: the window takes no more,
/// and Auri keeps no more of what it is given.
pub const MAX_FIND_CHARS: usize = 200;

/// `elements.list` parameters.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ElementsList {
    /// One of [`ELEMENT_KINDS`]; absent: the kind that was acted on last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

/// One element of the list.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ElementItem {
    /// What it is called in the list, in Auri's words. Taken from the page: untrusted.
    pub label: String,
    /// How deep it lies among the others: the level of a heading, the
    /// number of landmarks a landmark is in and one. Absent where the kind
    /// does not nest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
}

impl ElementItem {
    /// The bytes it takes in a listing on a line of the protocol, with the
    /// comma that parts it from the next: a label is written there with its
    /// quotes, backslashes and control characters escaped, which can make
    /// it several times longer than its text.
    pub fn encoded_len(&self) -> usize {
        serde_json::to_vec(self).map_or(usize::MAX, |encoded| encoded.len() + 1)
    }
}

/// Result of `elements.list`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ElementsListing {
    /// Names this listing for `elements.act`: only the listing given last can be acted on.
    pub listing: u64,
    /// The kind listed.
    pub kind: String,
    /// In the order of the page.
    pub items: Vec<ElementItem>,
    /// The element the reading is on, or the one before it, by its place in `items`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected: Option<usize>,
    /// The page holds more of the kind than are listed.
    #[serde(default)]
    pub more: bool,
    /// The kinds this document has, of [`ELEMENT_KINDS`]: those the window
    /// offers. Empty: those of a page ([`PAGE_KINDS`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<String>,
}

/// `elements.act` parameters: the window has closed, and Auri goes to an
/// element once the page has the focus again.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ElementsAct {
    /// The `listing` the element is from.
    pub listing: u64,
    /// Its place in the items of that listing.
    pub item: usize,
    /// Activate it, as Enter does in browse mode; otherwise only move the reading there.
    #[serde(default)]
    pub activate: bool,
}

/// Result of `find.describe`: what the window to look for text starts with.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct FindDescription {
    /// The text looked for last; empty when there is none.
    pub text: String,
    /// Whether that was looked for with capitals as they were typed.
    #[serde(default)]
    pub case_sensitive: bool,
    /// The texts looked for since Auri started, the latest first; absent
    /// when the search history is switched off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<Vec<String>>,
}

/// `find.run` parameters: the window has closed, and Auri looks for the
/// text once the page has the focus again.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct FindRun {
    /// Of a longer text the first [`MAX_FIND_CHARS`] characters are looked for.
    pub text: String,
    #[serde(default)]
    pub case_sensitive: bool,
}

/// Result of `message.describe`: NVDA's browseable message, a text shown in
/// a window of its own to be read at leisure (the destination of a link).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct MessageDescription {
    /// The title of the window.
    pub title: String,
    /// What it shows, at most `MAX_MESSAGE` characters.
    pub text: String,
}

/// The characters a message window shows at most (a destination may be a
/// whole document, as a `data:` link is): what fits on a line of the
/// control protocol, however it is escaped there.
pub const MAX_MESSAGE: usize = 16 * 1024;

/// Parameters of `message.copy`: the text of the window that asks, which
/// may not be the window shown last.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct MessageCopy {
    pub text: String,
}

/// Result of `notifications.describe`: Orca's list of the notifications
/// Auri said, the newest first, when it was asked for.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct NotificationsDescription {
    /// The title of the window: how many there are.
    pub title: String,
    pub notifications: Vec<NotificationRow>,
}

/// A notification of that list.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct NotificationRow {
    /// What it said.
    pub text: String,
    /// When it came, as said: "2 minutes ago".
    pub received: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_element_takes_on_the_line_what_it_is_written_as() {
        let items = vec![
            ElementItem { label: "Docs".into(), level: None },
            ElementItem { label: "\"quoted\" \\ \u{1}".repeat(20), level: Some(2) },
            ElementItem { label: "İstanbul".into(), level: None },
        ];
        let listing = ElementsListing { listing: 1, kind: "link".into(), items: items.clone(), selected: None, more: false, kinds: Vec::new() };
        let written = serde_json::to_string(&listing).unwrap();
        let empty = serde_json::to_string(&ElementsListing { items: Vec::new(), ..listing }).unwrap();
        // The commas: one fewer than the items.
        let counted: usize = items.iter().map(ElementItem::encoded_len).sum::<usize>() - 1;
        assert_eq!(written.len() - empty.len(), counted);
        // Escaped, the label takes more than its text.
        assert!(items[1].encoded_len() > items[1].label.len() + 100, "{}", items[1].encoded_len());
    }
}
