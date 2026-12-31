use crate::NodeId;
use std::sync::Arc;
use std::time::Instant;

/// The text a change put into an object or took out of it, as the platform told it.
/// It may be the content of a password field: it is never printed.
#[derive(Clone, PartialEq, Eq)]
pub struct ChangedText(String);

impl ChangedText {
    /// No more than this many characters are carried.
    pub const MAX_CHARS: usize = 64;

    /// `text`, when it is `length` characters and short enough to carry.
    pub fn new(text: &str, length: i32) -> Option<ChangedText> {
        let length = usize::try_from(length).ok().filter(|n| (1..=Self::MAX_CHARS).contains(n))?;
        (text.chars().take(Self::MAX_CHARS + 1).count() == length).then(|| ChangedText(text.to_string()))
    }

    pub fn text(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for ChangedText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ChangedText(…)")
    }
}

/// A normalized accessibility event.
#[derive(Clone, Debug)]
pub struct AxEvent {
    pub kind: EventKind,
    /// When the platform layer received the event.
    pub arrival: Instant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventKind {
    FocusGained(NodeId),
    FocusLost(NodeId),
    WindowActivated(NodeId),
    WindowDeactivated(NodeId),
    /// The caret of a watched text object moved to this character offset.
    CaretMoved {
        node: NodeId,
        offset: i32,
    },
    /// Text was inserted into a watched object. Whoever needs it reads the
    /// object: applications put real password content into these
    /// notifications. A short insertion is carried all the same, for an
    /// object that no longer holds it when it is read (an online editor
    /// empties the box it takes keys in at once); it is never shown in a
    /// log (see [`ChangedText`]), and never said of a hidden field.
    TextInserted {
        node: NodeId,
        start: i32,
        length: i32,
        inserted: Option<ChangedText>,
    },
    /// Text was removed from a watched object. What was removed can no
    /// longer be read from the object, so a short removal is carried, when
    /// the platform told it; it is never shown in a log (see [`ChangedText`]).
    TextDeleted {
        node: NodeId,
        start: i32,
        length: i32,
        removed: Option<ChangedText>,
    },
    /// The selection of a watched text object changed.
    SelectionChanged(NodeId),
    /// The text of an object that is not the watched one changed, or its
    /// caret moved, while typing is watched ([`crate::Provider::watch_typing`]).
    /// Nothing of the text is carried: whoever needs it asks what the object is.
    TextElsewhere(NodeId),
    /// A state, the value, the name, or the description of a watched object
    /// changed. Which one, and to what, is deliberately not part of the event:
    /// applications report changes out of order, repeat them, and report the
    /// current state as if it were new. Whoever presents the change reads the
    /// object and compares.
    Changed(NodeId),
    /// The item the user is on inside a container changed, while focus stays
    /// on the container (`node`). Delivered for the application of the
    /// watched object only.
    ActiveDescendantChanged {
        node: NodeId,
        child: NodeId,
    },
    /// The selected children of a container changed (not a text selection).
    /// Delivered for the application of the watched object only.
    SelectedChildrenChanged(NodeId),
    /// The application asked for `text` to be said (a toolkit's "announce"
    /// call), or a live region of the web page browse mode is in changed and
    /// says `text` (read by the platform from the browser's report of the
    /// change, as NVDA reads it). The one event that carries text: neither
    /// can be read back from an object later. Delivered for the application
    /// of the watched object only. `assertive`: to be said before other
    /// things that wait.
    Announcement {
        node: NodeId,
        text: String,
        assertive: bool,
        /// Said by a live region of a page, not asked for by the
        /// application: dynamic content, which NVDA's "Report dynamic
        /// content changes" switches off.
        live: bool,
    },
    /// The application asked for what is being said to end (what it has said
    /// next takes its place). Delivered for the application in front only.
    StopSpeech(NodeId),
    /// An alert, a notification or a menu came on screen. Delivered for
    /// objects of those roles only, of any application.
    Appeared(NodeId),
    /// A window of the program that shows the desktop's notifications came
    /// on screen: a notification, whatever its role (its popups are frames
    /// of labels). Delivered for any application.
    Notified(NodeId),
    /// The value of a progress bar changed. Delivered for progress bars of
    /// the application of the watched object only, and not for every step.
    ProgressChanged(NodeId),
    /// The browser put its caret on an object of a page: a link to a place
    /// in the same page was followed, a script moved it, the browser's find
    /// bar found a match. Delivered for the application whose page browse
    /// mode is in, or was in last, and not for the watched text object;
    /// whether the object is in that page is for the receiver to find out.
    PageCaretMoved {
        node: NodeId,
        offset: i32,
    },
    /// A document finished loading. Delivered for every document of every
    /// application that says so; whether it matters is for the receiver to
    /// decide (the report may come before the focus that makes the
    /// application the user's).
    DocumentLoaded(NodeId),
    /// A toggle button of the application being watched for them went on or
    /// off (see [`crate::Provider::watch_toggles`]). Whether it went on is
    /// carried: the button may be gone by the time it would be read.
    Toggled {
        node: NodeId,
        on: bool,
    },
    /// The object reported itself defunct.
    Defunct(NodeId),
    /// The application's connection left the bus: all its nodes are invalid.
    ApplicationGone(Arc<str>),
    /// The platform connection was lost; every node is invalid. Another is
    /// made as soon as the platform takes one.
    Disconnected,
    /// The platform connection was made again after it was lost: nothing is
    /// known of what is on it until it is asked.
    Reconnected,
}

/// What happened, to be put into a log: without the text an application asked to be said.
pub struct WithoutText<'a>(&'a EventKind);

impl std::fmt::Debug for WithoutText<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            EventKind::Announcement { node, text, assertive, live } => {
                write!(f, "Announcement({node:?}, {} characters, assertive: {assertive}, live: {live})", text.chars().count())
            }
            kind => write!(f, "{kind:?}"),
        }
    }
}

impl EventKind {
    pub fn without_text(&self) -> WithoutText<'_> {
        WithoutText(self)
    }
}

impl AxEvent {
    pub fn now(kind: EventKind) -> Self {
        AxEvent { kind, arrival: Instant::now() }
    }
}

#[cfg(test)]
mod tests {
    use super::{ChangedText, EventKind};
    use crate::NodeId;

    #[test]
    fn a_log_tells_what_happened_and_not_what_an_application_said() {
        let node = NodeId::new(":1.7", "/a/3", 0);
        let said = EventKind::Announcement { node: node.clone(), text: "your code is 1234".into(), assertive: true, live: false };
        assert_eq!(format!("{:?}", said.without_text()), "Announcement(:1.7#3, 17 characters, assertive: true, live: false)");
        let typed = EventKind::TextInserted { node, start: 0, length: 6, inserted: ChangedText::new("secret", 6) };
        assert!(!format!("{:?}", typed.without_text()).contains("secret"));
    }

    #[test]
    fn a_removal_is_carried_when_short_and_whole_and_never_printed() {
        assert_eq!(ChangedText::new("ç", 1).map(|r| r.text().to_string()).as_deref(), Some("ç"));
        assert_eq!(ChangedText::new("ab", 1), None, "not the length the event tells");
        assert_eq!(ChangedText::new("", 0), None);
        assert_eq!(ChangedText::new(&"a".repeat(65), 65), None, "too long to carry");
        assert_eq!(format!("{:?}", ChangedText::new("secret", 6)), "Some(ChangedText(…))");
    }
}
