//! Changes on, and inside, the object that has focus: its states, value, and
//! name; and the item that becomes active or selected inside it.
//!
//! Applications report these out of order, more than once, and for objects
//! the user is nowhere near. Two rules keep that away from the user. Whether
//! a report matters is decided from identities Auri already holds, before any
//! query. And what is said comes from reading the object and comparing it with
//! what was last said about it, never from the report itself.

use super::*;
use crate::KeyCause;

/// Longest announcement of an application that is said, in characters.
const MAX_ANNOUNCEMENT: usize = 1000;
/// The same announcement from the same application within this time is a repetition.
const REPEATED_ANNOUNCEMENT: Duration = Duration::from_millis(500);
/// The same words again within this time are one change a browser reported twice.
const REPORTED_TWICE: Duration = Duration::from_millis(20);

/// Levels between a control and the container inside it that keeps its selection.
const MAX_NESTING: usize = 3;
/// How far above a list of suggestions its window is looked for.
const MAX_TO_WINDOW: usize = 12;
/// What sets the parts of a window title apart: "Auri Settings: Speech", "notes.txt - Files".
const TITLE_SEPARATORS: [&str; 6] = [": ", " - ", " – ", " — ", " | ", " · "];

/// True when `name` is a whole part of `title`: all of it, or set apart from
/// the rest of it by a separator on each side where it has a neighbor.
/// `profile_after`: what the title adds after it in parentheses, at its end,
/// leaves it a part, as the settings window of Auri names the profile it
/// edits after the category ("Auri Settings: Speech (normal configuration)").
fn is_part_of_title(title: &str, name: &str, profile_after: bool) -> bool {
    title.match_indices(name).any(|(at, _)| {
        let (before, after) = (&title[..at], &title[at + name.len()..]);
        let after = if profile_after && after.starts_with(" (") && after.ends_with(')') { "" } else { after };
        (before.is_empty() || TITLE_SEPARATORS.iter().any(|s| before.ends_with(s)))
            && (after.is_empty() || TITLE_SEPARATORS.iter().any(|s| after.starts_with(s)))
    })
}

/// How long after a key a selection that changes in a list beside the text is a proposal for what the user
/// writes: a code editor opens its proposals a moment after the character that calls for them.
const SUGGESTS_AFTER_KEY: Duration = Duration::from_millis(1500);

/// Where `part` stands in `all` as whole words: not inside a longer word or number.
fn whole_words_at(all: &str, part: &str) -> Option<usize> {
    all.match_indices(part).map(|(at, _)| at).find(|&at| {
        let before = all[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        let after = all[at + part.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        before && after
    })
}

impl<P: Provider> Core<P> {
    /// True when a focus report for another object is waiting: focus is about
    /// to move, and what happens to the object being left is not news. A
    /// repeated report for the object that already has focus does not count.
    fn focus_is_moving(&self) -> bool {
        let reported = self.tracker.reported.as_ref();
        self.queue.any_pending(|k| matches!(k, EventKind::FocusGained(n) if Some(n) != reported))
    }

    /// True when `subject`, reported to have the focus, is of a page shown
    /// beside what the user is on, which still has it. The page a program
    /// shows (a message, in the program's own window but of another process)
    /// says it has the focus as it is loaded, wherever the keyboard is.
    pub(super) async fn keyboard_is_beside(&self, subject: &Snapshot, ancestors: &[Snapshot]) -> bool {
        let Some(reported) = self.tracker.reported.as_ref().filter(|r| r.app != subject.id().app) else { return false };
        let same_window = ancestors.iter().any(|a| a.role() == Role::Window && a.node.as_ref().is_some_and(|w| w.app == reported.app && self.tracker.chain.contains(w)));
        same_window && self.provider.snapshot(reported).await.is_ok_and(|s| s.states.contains(auri_ax::State::Focused))
    }

    /// The application reports that something about `node` changed. Said only
    /// for the object the user is on, and only as far as it differs from what
    /// was last said about it.
    pub(super) async fn on_changed(&mut self, node: NodeId, arrival: Instant) {
        // The window the user is in was given another title: said, as Orca
        // says it. Not in a document: a page that loads is read anyway. Nor in
        // a terminal: shells write the command there as it starts and the
        // folder as it ends, and Orca says neither.
        if self.window_title.as_ref().is_some_and(|(window, _)| *window == node) && self.tracker.focus.as_ref() != Some(&node) {
            let Ok(window) = self.provider.snapshot(&node).await else { return };
            let title = window.name.trim().to_string();
            let known = self.window_title.replace((node.clone(), title.clone())).map(|(_, known)| known);
            let in_terminal = self.tracker.presented.as_ref().is_some_and(|p| p.role() == Role::Terminal);
            if !title.is_empty() && known.as_deref() != Some(title.as_str()) && self.browse.document.is_none() && !in_terminal {
                // A title that takes up the name of what the user has just
                // come to (the chosen category, the selected tab) as one of
                // its parts only says it a second time. A name that is only
                // inside a word of the title ("Run" in "Running") is not that.
                // In another program the words in parentheses are news ("Inbox (3 unread)").
                let name = self.tracker.presented.as_ref().map(|p| p.name.trim().to_string()).filter(|name| !name.is_empty());
                let repeats = match name {
                    Some(name) if is_part_of_title(&title, &name, false) => true,
                    Some(name) if is_part_of_title(&title, &name, true) => {
                        self.provider.application_name(&node).await.is_some_and(|app| app.trim() == pronounce::INTERFACE)
                    }
                    _ => false,
                };
                // Editors name a document after its first words, or mark that it was changed: the user
                // hears what they type. NVDA says no title that changes at all.
                let typed = self.text.is_some()
                    && matches!(self.cause(arrival), Some(KeyCause::Typing | KeyCause::Enter | KeyCause::Backspace | KeyCause::Delete | KeyCause::Paste));
                if repeats {
                    self.skip("the new title repeats what the user is on", Some(node));
                } else if typed {
                    self.skip("the title follows what the user types", Some(node));
                } else {
                    self.say(Presentation::message(title), Some(node), Some(arrival), None, Priority::Normal, false);
                }
            }
            return;
        }
        // Decided without asking the application: reports about other objects cost nothing.
        if self.tracker.focus.as_ref() != Some(&node) {
            return;
        }
        // A presentation of LibreOffice shows another slide.
        if self.slide_changed(&node, arrival).await {
            return;
        }
        // Several reports in a row describe one change, or several the last of
        // which is what matters: the last report reads the object.
        if self.queue.any_pending(|k| matches!(k, EventKind::Changed(n) if *n == node)) {
            return;
        }
        // Focus is about to move: what changed on the object being left is not news.
        if self.focus_is_moving() {
            return;
        }
        let mut current = match self.provider.snapshot(&node).await {
            Ok(s) if !s.is_unreadable() => s,
            Err(AxError::Unresponsive) => return self.notice_unresponsive(&node).await,
            // Gone or unreadable: the next focus event says where the user is.
            Ok(_) | Err(_) => return,
        };
        // Commit point.
        if self.focus_is_moving() {
            return;
        }
        // The focused progress bar, as NVDA's progress bar output says: its
        // tone, and its value said only when the output speaks.
        if current.role() == Role::ProgressBar {
            let output = self.cfg.progress_bars;
            if output.beeps() {
                self.on_progress(node.clone(), arrival).await;
            }
            if !output.speaks() {
                self.tracker.presented = Some(current);
                return;
            }
        }
        // A change is read without the details read when focus came: how
        // deep in a tree the object is stays known, for the row after it.
        current.level = current.level.or(self.tracker.presented.as_ref().and_then(|p| p.level));
        let Some(mut previous) = self.tracker.presented.replace(current.clone()) else { return };
        self.addons_changed(&previous, &current);
        // A terminal is described by the title of its window (VTE's), where
        // shells write the running command: no news, as the title is none.
        if current.role() == Role::Terminal {
            previous.name.clone_from(&current.name);
            previous.description.clone_from(&current.description);
        }
        let mut presentation = present_change(&previous, &current, &self.cfg.settings);
        presentation.fragments.extend(self.selection_word(&previous, &current, arrival).await);
        if presentation.is_empty() {
            return;
        }
        // A value that changes by itself (the seek bar of something that
        // is playing) is said, as the Windows screen reader says it, but
        // never by cutting itself off: the sentence being spoken is
        // finished, and the latest value comes next. A change the user's own
        // key made replaces what is being said about the one before.
        let only_value = presentation.fragments.iter().all(|f| matches!(f, auri_rules::Fragment::Value(_)));
        let priority = if only_value && self.cause(arrival).is_none() { Priority::Background } else { Priority::Normal };
        let before = self.change_said.take();
        self.change_said = self.say(presentation, Some(node), Some(arrival), Some(CHANGE_GROUP), priority, false);
        self.change_before = before.filter(|_| priority == Priority::Background);
    }

    /// The item the user is on inside the focused container changed.
    pub(super) async fn on_active_descendant(&mut self, container: NodeId, item: NodeId, arrival: Instant) {
        // Only the container the application reports as focused. No query before this.
        if !self.keeps_focus(&container) {
            // A sheet of LibreOffice may say which cell is current before
            // it is reported to have the focus, or without (Orca works
            // around the same): a sheet that says it has it takes it now.
            if self.sheet_takes_focus(&container, arrival).await {
                self.present_item(container, item, arrival, true).await;
            }
            return;
        }
        let newer = self.queue.any_pending(|k| matches!(k, EventKind::ActiveDescendantChanged { node, .. } if *node == container));
        if newer {
            return;
        }
        if self.focus_is_moving() {
            return self.cell_named_meanwhile(container, item);
        }
        self.present_item(container, item, arrival, true).await;
    }

    /// True for the container the application reports as focused, and for
    /// the table one of whose cells it reported instead: one toolkit reports
    /// the cell itself when the row changes, and names the cell through its
    /// table when the column does.
    pub(super) fn keeps_focus_of(&self, container: &NodeId) -> bool {
        self.keeps_focus(container)
    }

    fn keeps_focus(&self, container: &NodeId) -> bool {
        // The object the user is on itself, when what was reported led to it
        // (LibreOffice reports its root pane, which leads to its sheet).
        self.tracker.reported.as_ref() == Some(container)
            || self.tracker.focus.as_ref() == Some(container)
            || self.tracker.presented.as_ref().is_some_and(|s| (focus::is_cell(s) || self.tracker.on_item) && s.parent.as_ref() == Some(container))
    }

    /// The selection of a container changed. It matters when the container is
    /// the control that has focus, or keeps the selection of that control.
    pub(super) async fn on_selected_children(&mut self, source: NodeId, arrival: Instant) {
        let Some(reported) = self.tracker.reported.clone() else { return };
        // The sheet of a spreadsheet the user is in: what is selected in it is said.
        if self.sheet_selection_changed(&source, arrival).await {
            return;
        }
        if self.item_toggled(&source, arrival).await {
            return;
        }
        // A container that names its active descendant says where the user
        // is by that. Its selection is another matter (several rows may be
        // selected, and the first of them is not where the user is).
        let descendant_coming = self.queue.any_pending(|k| matches!(k, EventKind::ActiveDescendantChanged { node, .. } if *node == reported));
        if self.tracker.item_by_descendant || descendant_coming {
            return;
        }
        let direct = source == reported || self.tracker.focus.as_ref() == Some(&source);
        // Decided without a query: most controls keep no selection anywhere. A text the user writes in may
        // have a list of suggestions beside it.
        // Asked only where it may be one: in the program of the text, while its window was not left, soon
        // after a key the user pressed (the list moves by the arrows, and opens a moment after what is typed).
        let beside_text = !direct
            && !self.tracker.nests_selection
            && !self.tracker.window_left
            && self.text.as_ref().is_some_and(|t| t.node.app == source.app)
            && self.last_key.is_some_and(|k| arrival.saturating_duration_since(k.pressed) <= SUGGESTS_AFTER_KEY);
        if !direct && !self.tracker.nests_selection && !beside_text {
            return;
        }
        let newer = self.queue.any_pending(|k| matches!(k, EventKind::SelectedChildrenChanged(n) if *n == source));
        if newer || self.focus_is_moving() {
            return;
        }
        if beside_text {
            if self.suggests_beside(&source).await {
                if let Ok(Some(item)) = self.provider.selected_child(&source).await {
                    // The user stays in the text. It is still what has the focus when the list is gone
                    // (the end of a proposal is not the loss of the focus, and the next list is told too),
                    // and what is above it is not said anew.
                    let text = self.tracker.focus.clone();
                    let presented = self.tracker.presented.take();
                    let opener = self.tracker.opener.take();
                    let around_text: Vec<NodeId> = self.tracker.chain.iter().skip_while(|n| Some(*n) != text.as_ref()).cloned().collect();
                    let (on_item, nests) = (self.tracker.on_item, self.tracker.nests_selection);
                    self.present_item(reported.clone(), item, arrival, false).await;
                    for above in around_text {
                        if !self.tracker.chain.contains(&above) {
                            self.tracker.chain.push(above);
                        }
                    }
                    self.tracker.focus = text.clone();
                    self.tracker.reported = Some(reported);
                    self.tracker.presented = presented;
                    self.tracker.opener = opener;
                    self.tracker.on_item = on_item;
                    self.tracker.item_by_descendant = false;
                    self.tracker.nests_selection = nests;
                    self.provider.watch_changes(text.as_ref());
                }
            }
            return;
        }
        if !direct && !self.nested_in_focus(&source).await {
            return;
        }
        // A combo box shows what is selected as its value.
        let combo = !self.tracker.on_item && self.tracker.presented.as_ref().is_some_and(|s| s.role() == Role::ComboBox);
        if let Some(focus) = self.tracker.focus.clone().filter(|_| combo) {
            return self.on_changed(focus, arrival).await;
        }
        match self.provider.selected_child(&source).await {
            Ok(Some(item)) => self.present_item(reported, item, arrival, false).await,
            Err(AxError::Unresponsive) => self.notice_unresponsive(&source).await,
            Ok(None) | Err(_) => {}
        }
    }

    /// True for a list of suggestions shown beside the text the user writes in (the proposals of a code
    /// editor): a list or a table that shows in a window of its own which never takes the keyboard. What is
    /// chosen in it is what the arrow keys of the text choose.
    async fn suggests_beside(&self, source: &NodeId) -> bool {
        let Ok(list) = self.provider.snapshot(source).await else { return false };
        let listing = matches!(list.role(), Role::Table | Role::Tree | Role::List);
        if !listing || !list.states.contains(auri_ax::State::Showing) || list.states.contains(auri_ax::State::Focused) {
            return false;
        }
        // Up to its window: one that is not the window in front.
        let mut above = list.parent;
        for _ in 0..MAX_TO_WINDOW {
            let Some(parent) = above else { return false };
            let Ok(snapshot) = self.provider.snapshot(&parent).await else { return false };
            // A window of the desktop's, not a frame or a dialog inside a page.
            if matches!(snapshot.role(), Role::Window | Role::Dialog) && snapshot.top_level {
                return snapshot.role() == Role::Window && !snapshot.states.contains(auri_ax::State::Active);
            }
            above = snapshot.parent;
        }
        false
    }

    /// True when `source` lies a few levels inside the control that has focus.
    async fn nested_in_focus(&self, source: &NodeId) -> bool {
        let mut current = source.clone();
        for _ in 0..MAX_NESTING {
            let Ok(snapshot) = self.provider.snapshot(&current).await else { return false };
            let Some(parent) = snapshot.parent else { return false };
            if self.tracker.reported.as_ref() == Some(&parent) || self.tracker.focus.as_ref() == Some(&parent) {
                return true;
            }
            current = parent;
        }
        false
    }

    /// An application asked for something to be said. As in the screen
    /// readers this follows: it never cuts off what is being spoken; an
    /// assertive one goes ahead of what waits; the same words from the same
    /// application right after one another are said once.
    pub(super) fn on_announcement(&mut self, node: NodeId, text: &str, assertive: bool, arrival: Instant) {
        let text: String = text.trim().chars().map(|c| if c.is_control() { ' ' } else { c }).take(MAX_ANNOUNCEMENT).collect();
        if text.is_empty() {
            return;
        }
        // An application that adds several lines to what it wants said at one moment is reported line by
        // line and as the whole (an online editor says what a collaborator did and the line the caret came
        // to): each of the lines is said once.
        self.announced_together.retain(|(_, _, at)| at.elapsed() < REPORTED_TWICE);
        let together: Vec<&str> = self.announced_together.iter().filter(|(app, ..)| *app == node.app).map(|(_, said, _)| said.as_str()).collect();
        // Whole words only: "1" is no part of "10".
        let whole = text;
        if together.iter().any(|said| said.len() > whole.len() && whole_words_at(said, &whole).is_some()) {
            return self.skip("announcement said as part of another", Some(node));
        }
        let mut rest = whole.clone();
        for said in together.iter().filter(|said| said.len() < whole.len()) {
            if let Some(at) = whole_words_at(&rest, said) {
                rest.replace_range(at..at + said.len(), " ");
            }
        }
        self.announced_together.push((node.app.clone(), whole.clone(), Tick::now()));
        let text = rest.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            return self.skip("announcement said in parts", Some(node));
        }
        // A repetition is told by all that was asked to be said, not by the part of it that was new.
        let repeated =
            self.last_announcement.as_ref().is_some_and(|(app, said, at)| *app == node.app && *said == whole && at.elapsed() < REPEATED_ANNOUNCEMENT);
        // An alert that just said the same words.
        let alerted =
            self.last_alert.as_ref().is_some_and(|(app, said, at)| *app == node.app && said.contains(&text) && at.elapsed() < REPEATED_ANNOUNCEMENT);
        if alerted {
            return self.skip("announcement said by an alert", Some(node));
        }
        // Each key pressed is answered by one announcement: the same words for the next key are
        // news (keys pressed in a quick run are both there before the first answer comes).
        // A browser reports one change twice, at the same moment: that is no answer to another key.
        let at_once = self.last_announcement.as_ref().is_some_and(|(_, _, at)| at.elapsed() < REPORTED_TWICE);
        // A key pressed long ago is answered no more.
        if self.cause(arrival).is_none() {
            self.keys_unannounced = 0;
        }
        let answers_a_key = self.keys_unannounced > 0 && !(repeated && at_once);
        if !(repeated && at_once) {
            self.keys_unannounced = self.keys_unannounced.saturating_sub(1);
        }
        if repeated && !answers_a_key {
            return self.skip("announcement repeated", Some(node));
        }
        self.last_announcement = Some((node.app.clone(), whole, Tick::now()));
        let priority = if assertive { Priority::Next } else { Priority::Normal };
        self.addons_announced(&text, "live");
        self.say(Presentation::message(text), Some(node), Some(arrival), None, priority, false);
    }

    /// Present an item inside the container that keeps the focus, as focus
    /// arriving on it: from now on the user is on the item.
    pub(super) async fn present_item(&mut self, container: NodeId, item: NodeId, arrival: Instant, by_descendant: bool) {
        if self.tracker.focus.as_ref() == Some(&item) {
            return;
        }
        let read = match self.provider.snapshot(&item).await {
            Ok(s) if !s.is_unreadable() => s,
            Err(AxError::Unresponsive) => return self.notice_unresponsive(&item).await,
            Ok(_) | Err(_) => return,
        };
        // Its details and what is above it do not wait for one another.
        let (subject, ancestors) = tokio::join!(self.provider.details(read.clone()), context_of(&*self.provider, &read));
        let ancestors = match ancestors {
            Ok(a) => a,
            Err(_) => return self.notice_unresponsive(&item).await,
        };
        // The application's profile is in force before its row or cell is read.
        self.follow_application(&item).await;
        let (row, office) = tokio::join!(self.read_row(&subject, &ancestors), self.read_office(&subject, &ancestors, None, arrival));
        let Some(row) = row else {
            return self.skip("the cell that was presented, reported again", Some(item));
        };
        // Commit point. An item passed by is not said: while it was read,
        // its list reported the next one (a key held down in a long list).
        let passed = by_descendant && self.queue.any_pending(|k| matches!(k, EventKind::ActiveDescendantChanged { node, .. } if *node == container));
        if passed || !self.keeps_focus(&container) {
            return;
        }
        if self.focus_is_moving() {
            return self.cell_named_meanwhile(container, item);
        }
        self.row_reading = row;
        self.office.reading = office;
        // A list whose items the user is on while something around it has the
        // focus (Evolution's messages): that is still what has it.
        let around = self.tracker.reported.clone().filter(|_| self.tracker.on_item);
        let beside = self.tracker.presented.as_ref().is_some_and(|s| !focus::is_cell(s) && s.parent.as_ref() == Some(&container));
        let holder = around.filter(|_| by_descendant && beside && self.tracker.focus.as_ref() != Some(&container));
        let node = holder.unwrap_or(container);
        let reported = Reported {
            on_item: true,
            nests_selection: self.tracker.nests_selection,
            by_descendant,
            // A text field that points at a suggestion is still being typed into, whether
            // it says so itself or the list of suggestions does.
            keep_text: self.text.as_ref().is_some_and(|t| t.node == node),
            node,
        };
        self.commit_focus(subject, ancestors, None, arrival, Reason::Focus, reported);
    }
}

#[cfg(test)]
mod tests {
    use super::is_part_of_title;

    #[test]
    fn a_name_is_part_of_a_title_only_where_the_title_sets_it_apart() {
        for profile_after in [false, true] {
            assert!(is_part_of_title("Auri Settings: Speech", "Speech", profile_after));
            assert!(is_part_of_title("Auri Ayarları: Konuşma", "Konuşma", profile_after));
            assert!(is_part_of_title("notes.txt - Files", "notes.txt", profile_after));
            assert!(is_part_of_title("Delete", "Delete", profile_after));
            assert!(is_part_of_title("Speech: Advanced — Auri Settings", "Speech: Advanced", profile_after));
            // Only inside a word of it: the title says something else.
            assert!(!is_part_of_title("Running - project", "Run", profile_after));
            assert!(!is_part_of_title("user@host: ~/project1", "1", profile_after));
            assert!(!is_part_of_title("Files", "File", profile_after));
            assert!(!is_part_of_title("Auri Settings: Speech (normal configuration)", "normal configuration", profile_after));
            assert!(!is_part_of_title("Auri Settings: Speech (normal configuration)", "Spee", profile_after));
        }
        // The profile the settings window names after the category.
        assert!(is_part_of_title("Auri Settings: Speech (normal configuration)", "Speech", true));
        assert!(is_part_of_title("Auri Ayarları: Konuşma (Gedit)", "Konuşma", true));
        // Elsewhere, what the parentheses say is news.
        assert!(!is_part_of_title("Inbox (3 unread)", "Inbox", false));
    }
}
