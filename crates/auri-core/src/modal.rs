//! Auri's own list of the elements of a document, and looking for text,
//! spoken.
//!
//! The established Windows screen reader shows both as dialogs, and so does
//! Auri where its interface can show a window. Where it cannot (`windows`
//! says when), both are spoken: while one is open every key that moves or
//! types is Auri's, and none reaches the page.
//!
//! The list holds the elements of one kind — links, headings, form fields,
//! buttons, landmarks. Up and Down move through it, Left and Right change
//! the kind, typing narrows it to what contains the typed text. Enter
//! activates a link or a button and moves to anything else; Shift+Enter
//! only moves; Escape closes.
//!
//! Looking for text asks for it, takes what is typed, and on Enter moves to
//! the next place the text occurs, upper and lower case alike (see `find`).

use super::*;
use auri_ax::Target;
use auri_rules::Fragment;
use find::MAX_SEARCHED;

/// Elements listed at most.
const MAX_LISTED: usize = 500;
/// Items the page keys move by.
const PAGE_ITEMS: usize = 10;
/// How long naming the elements of a list may take.
const LIST_BUDGET: Duration = Duration::from_millis(1500);
/// Elements named at once. Naming one is up to seven questions at once to
/// the application, and more than a few together are more than a slow one
/// answers within one deadline.
const NAMED_AT_ONCE: usize = 4;

/// The kinds of element the list shows, in the order Left and Right go
/// through them. Their names are those of the control protocol.
pub(super) const KINDS: [(&str, Target); 7] = [
    ("link", Target::Link),
    ("heading", Target::Heading(None)),
    ("form-field", Target::FormField),
    ("button", Target::Button),
    ("landmark", Target::Landmark),
    ("annotation", Target::Annotation),
    ("error", Target::Error),
];

/// The kinds of a page, and those of a text document of an office program:
/// NVDA lists other kinds in Word than on a page, too.
pub(super) const PAGE_KINDS: [&str; 5] = ["link", "heading", "form-field", "button", "landmark"];
pub(super) const OFFICE_KINDS: [&str; 4] = ["link", "heading", "annotation", "error"];

pub(super) enum Modal {
    Elements(ElementsList),
    /// What a notification offers to do.
    Actions(super::notification_actions::ActionsList),
    /// The text typed so far, whether to look forward, and whether the
    /// text is looked for in the window under review rather than in a document.
    Find(String, bool, bool),
}

pub(super) struct ElementsList {
    kind: usize,
    pub(super) items: Vec<Item>,
    /// The items that contain what was typed, by their place in `items`.
    shown: Vec<usize>,
    /// The item the list is on, by its place in `shown`.
    pub(super) current: usize,
    typed: String,
    /// The document holds more of the kind than are listed.
    pub(super) more: bool,
}

impl ElementsList {
    pub(super) fn new(kind: usize, items: Vec<Item>, current: usize, more: bool) -> ElementsList {
        let shown = (0..items.len()).collect();
        ElementsList { kind, items, shown, current, typed: String::new(), more }
    }
}

pub(super) struct Item {
    pub(super) node: NodeId,
    /// Where in an office document; there `node` is the paragraph it stands in.
    pub(super) placed: super::office::Placed,
    pub(super) label: String,
    pub(super) level: Option<u32>,
}

/// One letter for every way of writing it, so that looking for text does
/// not depend on capitals, nor on which of the Turkish letters i was typed.
pub(super) fn fold(c: char) -> char {
    match c {
        'ı' | 'I' | 'İ' => 'i',
        other => other.to_lowercase().next().unwrap_or(other),
    }
}

pub(super) fn folded(text: &str) -> Vec<char> {
    text.chars().map(fold).collect()
}

/// The name of an element as the list holds it: on one line, its words
/// parted by single spaces, and without the control characters a page can
/// put in text, which say nothing and would take room on the line of the
/// protocol that gives the list to the window.
pub(super) fn one_line(name: &str) -> String {
    let words: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Where `needle` (folded) occurs in `text` from `from` on, or last before
/// `before`, upper and lower case alike.
pub(super) fn occurrence(text: &[char], needle: &[char], from: usize, before: Option<usize>) -> Option<usize> {
    find::occurrence_of(text, needle, from, before, false)
}

impl<P: Provider> Core<P> {
    /// The elements of one kind, named. Bounded in number and in time.
    /// With `true`: there are more than were listed.
    async fn list_elements(&mut self, document: &NodeId, kind: usize) -> Result<(Vec<Item>, bool), AxError> {
        let (_, target) = KINDS[kind];
        let found = self.provider.find_all(document, target).await?;
        let deadline = Tick::now() + LIST_BUDGET;
        let mut items = Vec::new();
        let mut more = found.len() > MAX_LISTED;
        let found: Vec<NodeId> = found.into_iter().take(MAX_LISTED).collect();
        // Naming one element is a few questions to the application, and one
        // element after the other a long list would take all the time there
        // is: a few are named at once, in the order of the document.
        for together in found.chunks(NAMED_AT_ONCE) {
            if Tick::now() >= deadline {
                more = true;
                break;
            }
            let named = futures_util::future::join_all(together.iter().map(|node| self.named_element(node, target))).await;
            items.extend(named.into_iter().flatten());
        }
        Ok((items, more))
    }

    /// One element of the list with what it is called there. `None` for
    /// one that cannot be read or has nothing to be called by.
    async fn named_element(&self, node: &NodeId, target: Target) -> Option<Item> {
        // A link is named by its text; anything else also by what it is.
        let (label, level) = if target == Target::Link {
            (self.provider.reading_text(node).await.unwrap_or_default(), None)
        } else {
            let mut subject = self.provider.snapshot(node).await.ok()?;
            // Nothing is read from what is protected, nor the mask of a
            // field that hides what was typed.
            if subject.name.trim().is_empty() && !doc::is_protected(&subject) {
                let text = self.provider.reading_text(node).await.unwrap_or_default();
                if doc::may_be_said(&subject, &text) {
                    subject.name = text;
                }
            }
            let level = subject.level.filter(|_| subject.role() == Role::Heading);
            if subject.role() == Role::Heading {
                (subject.name, level)
            } else {
                (render_speech(&present(&subject, Reason::Query, &Context::default(), &self.cfg.settings), &self.lexicon), None)
            }
        };
        let label = one_line(&label);
        (!label.is_empty()).then(|| Item { node: node.clone(), placed: Default::default(), label, level })
    }

    /// The command: open the list of elements, on the kind listed last. A
    /// window of Auri's interface where one can be shown; spoken otherwise.
    pub(super) async fn open_elements_list(&mut self, at: Instant) {
        let Some(document) = self.document_here() else { return self.say_result(&self.msg(Message::NotInDocument), Some(at)) };
        // The window says itself what it is when it has the focus.
        if !self.open_own_window(document.clone(), windows::Opened::Elements) {
            self.speak_elements_list(document, at).await;
        }
    }

    /// Open the spoken list of elements of `document`.
    pub(super) async fn speak_elements_list(&mut self, document: NodeId, at: Instant) {
        let kind = self.kind_listed();
        let list = match self.elements_of(&document, kind).await {
            Ok(list) => list,
            Err(e) => return self.say_document_error(e, at),
        };
        let mut parts = vec![self.msg(Message::ElementsList)];
        parts.extend(self.describe_list(&list, true));
        self.browse.modal = Some(Modal::Elements(list));
        self.apply_layers();
        self.say_result(&parts.join(". "), Some(at));
    }

    /// The kinds of element the document the user is in has.
    pub(super) fn kinds_here(&self) -> &'static [&'static str] {
        let window = self.browse.window.as_ref().is_some_and(|w| w.office.is_some());
        if self.browse.document.is_none() && (window || self.office_text_here().is_some()) {
            &OFFICE_KINDS
        } else {
            &PAGE_KINDS
        }
    }

    /// The kind the list opens on: the one listed last, or links where the
    /// document has none of that kind.
    pub(super) fn kind_listed(&self) -> usize {
        let last = self.browse.listed.min(KINDS.len() - 1);
        if self.kinds_here().contains(&KINDS[last].0) { last } else { 0 }
    }

    pub(super) async fn elements_of(&mut self, document: &NodeId, kind: usize) -> Result<ElementsList, AxError> {
        // In an office document: around the caret, or where it was when the
        // window that shows the list was opened.
        let caret = match self.browse.window.as_ref().filter(|w| w.document == *document && w.office.is_some()) {
            Some(window) => window.office.clone(),
            None if self.browse.document.is_none() && self.office_text_here() == Some(document) => self.office_caret(),
            None => None,
        };
        if let Some(caret) = caret {
            return self.office_elements(kind, caret).await;
        }
        let (items, more) = self.list_elements(document, kind).await?;
        // Start on the element the reading is on, or on the one before it.
        let nodes: Vec<NodeId> = items.iter().map(|i| i.node.clone()).collect();
        let near = match self.browse.cursor.as_ref().and_then(|c| nodes.iter().position(|n| n == c)) {
            Some(on) => Some(on),
            None => match self.pick(document, &nodes, false).await? {
                Some(before) => nodes.iter().position(|n| *n == before),
                None => None,
            },
        };
        Ok(ElementsList::new(kind, items, near.unwrap_or(0), more))
    }

    /// What is said of the list: its kind and size (on request), and the item it is on.
    fn describe_list(&self, list: &ElementsList, with_kind: bool) -> Vec<String> {
        let mut parts = Vec::new();
        if with_kind {
            parts.push(self.msg(Message::ElementsKind { kind: KINDS[list.kind].0, count: list.shown.len() }));
            if list.more {
                parts.push(self.msg(Message::MoreNotListed));
            }
        }
        match list.shown.get(list.current).and_then(|i| list.items.get(*i)) {
            Some(item) => {
                let mut fragments = vec![Fragment::Message(item.label.clone())];
                fragments.extend(item.level.map(Fragment::Level));
                fragments.push(Fragment::Position { index: list.current as u32 + 1, total: list.shown.len() as u32 });
                parts.push(render_speech(&Presentation { fragments }, &self.lexicon));
            }
            None if !with_kind => parts.push(self.msg(Message::NoItems)),
            None => {}
        }
        parts
    }

    /// A key of the open list or prompt.
    pub(super) async fn modal_command(&mut self, id: &str, at: Instant) {
        let Some(modal) = self.browse.modal.take() else { return };
        match modal {
            Modal::Find(text, forward, review) => match id {
                "modal.accept" => {
                    self.apply_layers();
                    let text = text.trim().to_string();
                    if text.is_empty() {
                        return self.closed(review, at).await;
                    }
                    if review {
                        self.browse.searched = Some(text);
                        self.review_command(if forward { "review.find-next" } else { "review.find-previous" }, 1, at).await;
                    } else {
                        // Spoken, there is no box to tick: capitals do not count.
                        self.find_text(text, false, forward, at).await;
                    }
                }
                "modal.erase" => {
                    let mut text = text;
                    let removed = text.pop();
                    self.browse.modal = Some(Modal::Find(text, forward, review));
                    let said = removed.map_or_else(|| self.msg(Message::Blank), |c| self.char_name(c));
                    self.say_result(&said, Some(at));
                }
                "modal.cancel" => {
                    self.apply_layers();
                    self.closed(review, at).await;
                }
                _ => self.browse.modal = Some(Modal::Find(text, forward, review)),
            },
            Modal::Actions(list) => self.actions_command(list, id, at).await,
            Modal::Elements(mut list) => {
                let last = list.shown.len().saturating_sub(1);
                match id {
                    "modal.next" => list.current = (list.current + 1).min(last),
                    "modal.previous" => list.current = list.current.saturating_sub(1),
                    "modal.first" => list.current = 0,
                    "modal.last" => list.current = last,
                    "modal.erase" => {
                        list.typed.pop();
                        self.narrow(&mut list);
                    }
                    "modal.next-kind" | "modal.previous-kind" => {
                        let Some(document) = self.document_here() else { return self.apply_layers() };
                        let kinds = self.kinds_here();
                        let step = if id == "modal.next-kind" { 1 } else { kinds.len() - 1 };
                        let shown = kinds.iter().position(|k| *k == KINDS[list.kind].0).unwrap_or(0);
                        let next = kinds[(shown + step) % kinds.len()];
                        let kind = KINDS.iter().position(|(k, _)| *k == next).unwrap_or(0);
                        self.browse.listed = kind;
                        match self.elements_of(&document, kind).await {
                            Ok(other) => {
                                let said = self.describe_list(&other, true).join(". ");
                                self.browse.modal = Some(Modal::Elements(other));
                                self.say_result(&said, Some(at));
                            }
                            // The list stays as it was: the other kind could not be had.
                            Err(e) => {
                                self.browse.modal = Some(Modal::Elements(list));
                                self.say_document_error(e, at);
                            }
                        }
                        return;
                    }
                    "modal.accept" | "modal.move" => {
                        self.apply_layers();
                        let Some(item) = list.shown.get(list.current).and_then(|i| list.items.get(*i)) else { return self.closed(false, at).await };
                        let activates = id == "modal.accept" && matches!(KINDS[list.kind].1, Target::Link | Target::Button);
                        return self.go_to_element(item.node.clone(), item.placed, activates, at).await;
                    }
                    "modal.cancel" => {
                        self.apply_layers();
                        return self.closed(false, at).await;
                    }
                    "modal.page-down" => list.current = (list.current + PAGE_ITEMS).min(last),
                    "modal.page-up" => list.current = list.current.saturating_sub(PAGE_ITEMS),
                    _ => {}
                }
                let said = self.describe_list(&list, false).join(". ");
                self.browse.modal = Some(Modal::Elements(list));
                self.say_result(&said, Some(at));
            }
        }
    }

    /// A list or a prompt was closed without going anywhere: the user is
    /// back in the document, and hears the line the reading is on. After
    /// the prompt of flat review: the word the review is on.
    async fn closed(&mut self, review: bool, at: Instant) {
        if review {
            return self.review_find_closed(at);
        }
        if self.browse.document.is_none() {
            return self.read_line(1, at).await;
        }
        self.read_document_line(1, at).await;
    }

    /// Keep the items that contain what was typed.
    fn narrow(&self, list: &mut ElementsList) {
        let typed = folded(&list.typed);
        list.shown =
            (0..list.items.len()).filter(|i| typed.is_empty() || occurrence(&folded(&list.items[*i].label), &typed, 0, None).is_some()).collect();
        list.current = 0;
    }

    /// A key that types was pressed while Auri held such keys for itself.
    /// In browse mode it is simply kept from the page; in a list or a prompt
    /// it is what is being typed.
    pub(super) fn on_typed(&mut self, character: char, at: Instant) {
        match self.browse.modal.take() {
            Some(Modal::Find(mut text, forward, review)) => {
                if text.chars().count() < MAX_SEARCHED {
                    text.push(character);
                }
                self.browse.modal = Some(Modal::Find(text, forward, review));
                self.say_result(&self.char_name(character), Some(at));
            }
            Some(Modal::Actions(list)) => self.action_by_letter(list, character, at),
            Some(Modal::Elements(mut list)) => {
                if list.typed.chars().count() < MAX_SEARCHED {
                    list.typed.push(character);
                }
                self.narrow(&mut list);
                let said = self.describe_list(&list, false).join(". ");
                self.browse.modal = Some(Modal::Elements(list));
                self.say_result(&said, Some(at));
            }
            None => {}
        }
    }

    /// The command: ask for the text to look for, in a window of Auri's
    /// interface where one can be shown; spoken otherwise.
    pub(super) fn open_find(&mut self, forward: bool, at: Instant) {
        let Some(document) = self.document_here() else { return self.say_result(&self.msg(Message::NotInDocument), Some(at)) };
        if !self.open_own_window(document, windows::Opened::Find { forward }) {
            self.speak_find_prompt(forward, at);
        }
    }

    /// Ask for the text to look for, spoken.
    pub(super) fn speak_find_prompt(&mut self, forward: bool, at: Instant) {
        self.browse.modal = Some(Modal::Find(String::new(), forward, false));
        self.apply_layers();
        self.say_result(&self.msg(Message::FindPrompt), Some(at));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_found_whatever_its_capitals() {
        let text: Vec<char> = "Visit İstanbul and ISTANBUL again".chars().collect();
        let needle = folded("istanbul");
        assert_eq!(occurrence(&text, &needle, 0, None), Some(6));
        assert_eq!(occurrence(&text, &needle, 7, None), Some(19));
        assert_eq!(occurrence(&text, &needle, 20, None), None);
        // Backwards: the last one that ends at or before a place.
        assert_eq!(occurrence(&text, &needle, 0, Some(text.len())), Some(19));
        assert_eq!(occurrence(&text, &needle, 0, Some(26)), Some(6));
        assert_eq!(occurrence(&text, &needle, 0, Some(5)), None);
        assert_eq!(occurrence(&text, &folded(""), 0, None), None);
    }

    #[test]
    fn a_name_in_the_list_is_one_line_without_control_characters() {
        assert_eq!(one_line("  Read\tthe\n manual \u{1}now\u{7f}"), "Read the manual now");
        assert_eq!(one_line("\u{0}\u{1b}"), "");
    }

    #[test]
    fn the_kinds_are_those_of_the_protocol_and_only_links_and_buttons_are_pressed() {
        assert_eq!(KINDS.map(|(kind, _)| kind), auri_protocol::ELEMENT_KINDS);
        assert!(PAGE_KINDS.iter().chain(&OFFICE_KINDS).all(|kind| auri_protocol::ELEMENT_KINDS.contains(kind)));
        for (kind, target) in KINDS {
            let pressed = matches!(target, Target::Link | Target::Button);
            assert_eq!(auri_protocol::ACTIVATED_KINDS.contains(&kind), pressed, "{kind}");
        }
    }
}
