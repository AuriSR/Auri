//! Where focus is: reading the object an application reports as focused,
//! deciding what the user is on, and following the windows that are entered
//! and left.

use super::*;
use futures_util::future::join_all;

#[path = "focus_resolve.rs"]
mod resolve;
#[path = "rows.rs"]
mod rows;
pub(super) use resolve::{context_of, resolve_focus};
pub(super) use rows::{is_cell, DialogText, LastCell, RowReading};

/// How long a window of GTK 4 that had nothing with the focus is given to be filled.
const FILLED_AFTER: Duration = Duration::from_millis(1200);

/// How the object the application reported relates to what is presented.
pub(super) struct Reported {
    pub(super) node: NodeId,
    pub(super) on_item: bool,
    pub(super) nests_selection: bool,
    /// The item was named by the container as its active descendant (as
    /// opposed to being found as its selected child).
    pub(super) by_descendant: bool,
    /// The text of the container goes on being followed: it is a text field
    /// that keeps the focus while it points at an item.
    pub(super) keep_text: bool,
}

impl Reported {
    /// What the application reported is what was resolved from it.
    pub(super) fn resolved(node: NodeId, on_item: bool, nests_selection: bool) -> Self {
        Reported { node, on_item, nests_selection, by_descendant: false, keep_text: false }
    }
}

pub(super) enum Outcome {
    Ready {
        subject: Box<Snapshot>,
        ancestors: Vec<Snapshot>,
        text: Option<FocusText>,
        /// The subject is an item selected inside the object that was asked for.
        on_item: bool,
        nests_selection: bool,
    },
    Unreadable,
    Gone,
    Unresponsive,
}

impl<P: Provider> Core<P> {
    pub(super) async fn on_focus(&mut self, node: NodeId, arrival: Instant, forced: bool) {
        if !forced && self.queue.has_pending_focus() {
            self.cell_line_passed(&node, arrival);
            self.skip("focus event superseded by a newer one", Some(node));
            return;
        }
        let same = self.tracker.reported.as_ref() == Some(&node);
        if same && self.tracker.on_item {
            // Toolkits repeat the focus of a container whenever the item in it changes.
            self.skip("focus report of a container whose item is being presented", Some(node));
            return;
        }
        if same && self.tracker.last_focus_at.is_some_and(|t| t.elapsed() < self.cfg.duplicate_window) {
            self.skip("duplicate focus event for the same object", Some(node));
            return;
        }
        // What has the focus and was said, reported again by its toolkit
        // while its window was not left (a menu said with its window, its
        // item reported again once the window manager made the window
        // active): not said again, as NVDA and Orca pass over a focus
        // report of the object that has the focus. A window returned to is
        // said again.
        if !forced && same && !self.tracker.on_item && !self.tracker.window_left && self.tracker.presented.is_some() {
            self.skip("focus report of what has the focus already", Some(node));
            return;
        }
        let mut watch = self.queue.focus_watch();
        watch.borrow_and_update();
        let job = resolve_focus(self.provider.clone(), node.clone(), self.cfg.unreadable_retries, self.cfg.retry_delay);
        let outcome = tokio::select! {
            biased;
            _ = superseded(&mut watch, &node) => None,
            o = job => Some(o),
        };
        // Commit point: nothing above changed state; everything below is synchronous.
        match outcome {
            None => {
                self.cell_line_passed(&node, arrival);
                self.skip("focus event superseded while its object was being read", Some(node))
            }
            // While one of Auri's keys holds the keyboard, some applications
            // (Firefox) move focus to the frame of their window and back.
            Some(Outcome::Ready { subject, .. })
                if self.own_key_caused(arrival) && matches!(subject.role(), Role::Panel | Role::Filler | Role::Window) =>
            {
                self.skip("focus on a window's frame caused by Auri's own key", Some(node))
            }
            // GNOME Shell gives the focus to a window for a moment while it
            // goes to a workspace without one. The window says it all, and
            // that it lost the focus again came before it was read. Not on X11,
            // where it is also reported lost while a program holds the keyboard:
            // Auri itself, as it waits for the keys of a new shortcut.
            Some(Outcome::Ready { subject, .. })
                if !forced
                    && self.cfg.wayland
                    && !subject.states.contains(auri_ax::State::Focused)
                    && self.queue.any_pending(|kind| matches!(kind, EventKind::FocusLost(lost) if *lost == node)) =>
            {
                self.skip("focus that was lost before it was said", Some(node))
            }
            Some(Outcome::Ready { subject, ancestors, text, on_item, nests_selection }) => {
                // LibreOffice gives the focus to what holds the focus last,
                // after a dialog closes and after its Name Box: its root
                // pane. Orca passes over a focus report of what the focus
                // is inside of; so does Auri, for LibreOffice.
                // LibreOffice reports the focus again, of what holds it (its
                // root pane, which leads back to it), after one of Auri's keys
                // held the keyboard: what has the focus is not said again.
                if self.sheet_reported_again(&subject) {
                    return self.skip("focus report of the sheet the user is in (LibreOffice)", Some(node));
                }
                // So does WebKitGTK, of the box around a page, and an edited page of itself.
                let leads_back = (subject.libreoffice || subject.edited_page || subject.toolkit == auri_ax::Toolkit::WebKitGtk)
                    && self.tracker.reported.as_ref() != Some(&node);
                if leads_back && self.tracker.focus.as_ref() == Some(subject.id()) {
                    return self.skip("focus report that leads back to what has the focus", Some(node));
                }
                if self.tracker.chain.contains(&node) && self.tracker.focus.as_ref() != Some(&node) && resolve::is_root_pane(&subject, &ancestors) {
                    return self.skip("focus report of what holds the focus (LibreOffice)", Some(node));
                }
                if self.keyboard_is_beside(&subject, &ancestors).await {
                    return self.skip("focus report of a page beside what has the focus", Some(node));
                }
                if self.cell_line_reported(&node, &subject, &ancestors, arrival).await {
                    return;
                }
                // One toolkit reports, on every move along a row, that the
                // cell that was left has gained focus (and names the cell
                // that was come to through the table). As Orca does, a focus
                // report is not taken from a cell that says it has no focus,
                // while focus is in its table already. Cells of documents
                // are not known to do this and are left alone.
                let in_same_table = subject.parent.as_ref().is_some_and(|table| self.tracker.chain.contains(table));
                let in_document = ancestors.iter().any(|a| a.role() == Role::Document);
                if is_cell(&subject) && in_same_table && !in_document && !subject.states.contains(auri_ax::State::Focused) {
                    return self.skip("focus report of a cell that does not have focus", Some(node));
                }
                // The application's own dictionary and profile are in force
                // before anything of it is read or said: how its rows and
                // cells are read is the profile's (NVDA switches profiles
                // before the focus is presented). A newer focus elsewhere
                // follows its own application again.
                self.follow_application(&node).await;
                // What the dialog says and the row of the cell are read
                // while newer focus still ends the wait; nothing is kept of
                // them unless this focus is presented.
                let read = async {
                    tokio::join!(
                        self.read_new_dialog(&subject, &ancestors),
                        self.read_row(&subject, &ancestors),
                        self.read_office(&subject, &ancestors, text.as_ref(), arrival)
                    )
                };
                let read = tokio::select! {
                    biased;
                    _ = superseded(&mut watch, &node) => None,
                    read = read => Some(read),
                };
                let Some((dialog, row, office)) = read else {
                    return self.skip("focus event superseded while its object was being read", Some(node));
                };
                let Some(row) = row else {
                    if self.tracker.focus.is_some() {
                        return self.skip("the cell that was presented, reported again", Some(node));
                    }
                    self.office.reading = office;
                    return self.commit_focus(*subject, ancestors, text, arrival, Reason::Focus, Reported::resolved(node, on_item, nests_selection));
                };
                self.office.reading = office;
                self.dialog_text = dialog;
                self.row_reading = row;
                self.commit_focus(*subject, ancestors, text, arrival, Reason::Focus, Reported::resolved(node, on_item, nests_selection))
            }
            Some(Outcome::Unreadable) => {
                self.focus_went_elsewhere(&node);
                self.skip("focused object could not be read", Some(node))
            }
            Some(Outcome::Gone) => {
                if self.tracker.reported.as_ref() == Some(&node) {
                    self.lose_focused_object(None);
                }
                // Focus is somewhere Auri cannot read: the old text field no longer has it.
                self.drop_text();
                self.focus_went_elsewhere(&node);
                self.skip("focused object disappeared", Some(node));
            }
            Some(Outcome::Unresponsive) => {
                self.focus_went_elsewhere(&node);
                self.notice_unresponsive(&node).await;
                self.await_answer(&node, EventKind::FocusGained);
            }
        }
    }

    pub(super) fn commit_focus(
        &mut self,
        subject: Snapshot,
        ancestors: Vec<Snapshot>,
        text: Option<FocusText>,
        arrival: Instant,
        reason: Reason,
        reported: Reported,
    ) {
        let id = subject.id().clone();
        tracing::debug!(node = ?id, role = ?subject.role(), states = ?subject.states, toolkit = ?subject.toolkit, quirks = ?subject.quirks, above = ancestors.len(), "focus");
        let place = browse::Place::of(&subject, &ancestors);
        let was_in = self.document_here();
        // A document inside the page being read (a frame's, which loaded another page) given the focus in browse
        // mode: nothing is said and the reading stays where it is, as the Windows screen reader ignores the focus on
        // a document that is not edited.
        let inner_document = subject.role() == Role::Document
            && !subject.states.contains(auri_ax::State::Editable)
            && !place.is_document(&id)
            && place.document().is_some()
            && place.document() == self.browse.document.as_ref()
            && self.in_browse_mode();
        let mut presentation = {
            let previous_level = self.tracker.presented.as_ref().and_then(auri_rules::tree_level);
            let ctx = Context { ancestors: &ancestors, previous_chain: &self.tracker.chain, previous_level };
            present(&subject, reason, &ctx, &self.cfg.settings)
        };
        // A dialog that focus is entering says what it is there to say:
        // after its name, before what has focus in it.
        if let Some(DialogText { dialog, said, spelling }) = self.dialog_text.take() {
            self.dialog_text_said(&dialog, spelling);
            self.dialog_said = Some(dialog.clone());
            self.braille_dialog(&dialog, &said);
            let statement = auri_rules::Fragment::Statement(said);
            if dialog == id {
                presentation.fragments.push(statement);
            } else {
                let after = presentation
                    .fragments
                    .iter()
                    .rposition(|f| matches!(f, auri_rules::Fragment::Context { role: Role::Dialog | Role::Alert, .. }))
                    .map_or(0, |i| i + 1);
                presentation.fragments.insert(after, statement);
            }
        }
        // A cell of a table: where the user is in it is remembered, and the
        // row or the heading read for it is said in place of its own name.
        // The cell itself keeps its name, so that a later change of it is
        // told from what it really was.
        self.last_cell = None;
        if let Some(row) = self.row_reading.take().filter(|row| row.node == id) {
            self.last_cell = Some(LastCell { place: row.place, name: subject.name.trim().to_string(), at: Tick::now() });
            use auri_rules::Fragment;
            if row.along_the_row {
                presentation.fragments.retain(|f| !matches!(f, Fragment::Position { .. }));
            }
            if let Some(said) = row.said {
                match presentation.fragments.iter_mut().find(|f| matches!(f, Fragment::Name(_) | Fragment::Unlabeled)) {
                    Some(name) => *name = Fragment::Name(said),
                    None => {
                        let after = presentation.fragments.iter().rposition(|f| matches!(f, Fragment::Context { .. } | Fragment::Statement(_)));
                        presentation.fragments.insert(after.map_or(0, |i| i + 1), Fragment::Name(said));
                    }
                }
            }
        }
        match self.present_office(&subject, &ancestors, text.as_ref(), &mut presentation) {
            _ if reported.keep_text => {}
            office::Spoken::Normal => self.adopt_text_indented(&subject, &ancestors, text, &mut presentation),
            office::Spoken::Silently => self.adopt_text(&subject, text, &mut Presentation::default()),
            office::Spoken::NotFollowed => self.adopt_text(&subject, None, &mut presentation),
        }
        // Text of an office document of LibreOffice says its formatting and its page as the caret moves.
        if let Some(t) = self.text.as_mut().filter(|t| t.node == id && subject.libreoffice) {
            t.document = office::office_document(&subject, &ancestors).and_then(|d| d.node.clone());
        }
        self.office_placed(&subject, &ancestors);
        // The key that operates it comes last, after what a field holds.
        if let Some(at) = presentation.fragments.iter().position(|f| matches!(f, auri_rules::Fragment::Shortcut(_))) {
            let keys = presentation.fragments.remove(at);
            presentation.fragments.push(keys);
        }
        let mut chain = Vec::with_capacity(ancestors.len() + 1);
        chain.push(id.clone());
        chain.extend(ancestors.iter().filter_map(|a| a.node.clone()));
        let roles = std::iter::once(subject.role()).chain(ancestors.iter().filter(|a| a.node.is_some()).map(Snapshot::role));
        self.say_offers(&subject, &mut presentation);
        self.leave_actions_of_another(&id);
        self.review_focus_in(chain.iter().zip(roles));
        if self.pending_window.as_ref().is_some_and(|p| chain.contains(&p.0)) {
            self.pending_window = None;
        }
        // The window focus is in: a later change of its title is said.
        let window = ancestors.iter().rfind(|a| matches!(a.role(), Role::Window | Role::Dialog)).filter(|a| a.top_level);
        match window.and_then(|w| Some((w.node.clone()?, w.name.trim().to_string()))) {
            Some((node, title)) if self.window_title.as_ref().map(|(known, _)| known) != Some(&node) => {
                self.provider.watch_window(Some(&node));
                self.window_title = Some((node, title));
            }
            Some(_) => {}
            None => {
                self.provider.watch_window(None);
                self.window_title = None;
            }
        }
        // Focus that left the dialog whose text was said: the dialog says
        // it again when focus comes back, unless it only went to something
        // the dialog opened (an item of a list or a menu of its own).
        let of_the_dialog =
            matches!(subject.role(), Role::MenuItem | Role::CheckMenuItem | Role::RadioMenuItem | Role::ListItem | Role::Menu | Role::List);
        if self.dialog_said.as_ref().is_some_and(|dialog| !chain.contains(dialog) && !(dialog.app == id.app && of_the_dialog)) {
            self.dialog_said = None;
        }
        // Focus arrived: the window being left either holds it (it was not
        // left after all) or was replaced by the one that does.
        self.leaving = None;
        self.plain_window = None;
        self.provider.watch_changes(Some(&id));
        // Focus that Auri sent to what it was about to activate: what the
        // activation changed is told from how the object was before.
        let activated = self.before_activation(&id).map(|before| present_change(&before, &subject, &self.cfg.settings)).filter(|p| !p.is_empty());
        let opener = drop_down::opener(&subject, &ancestors, &reported.node);
        // A list a program opens beside what the user is on and gives the focus (the completions of a code
        // editor) is in a window with no name that is never the active one: the user has not left the window
        // they were in, which is not said anew when the list is gone.
        let beside = window.is_some_and(|w| w.role() == Role::Window && w.name.trim().is_empty() && !w.states.contains(auri_ax::State::Active))
            && !self.tracker.window_left
            && self.tracker.chain.iter().any(|n| n.app == id.app);
        if beside {
            for above in std::mem::take(&mut self.tracker.chain) {
                if !chain.contains(&above) {
                    chain.push(above);
                }
            }
        }
        self.tracker = Tracker {
            focus: Some(id.clone()),
            reported: Some(reported.node),
            on_item: reported.on_item,
            item_by_descendant: reported.on_item && reported.by_descendant,
            nests_selection: reported.nests_selection,
            chain,
            last_focus_at: Some(Tick::now()),
            window_left: false,
            told_elsewhere: false,
            presented: Some(subject),
            opener,
        };
        self.braille_focus_committed(&ancestors);
        // What changed on the object that was left is no longer news.
        let stale: Vec<u64> = [self.change_before.take(), self.change_said.take()].into_iter().flatten().collect();
        if !stale.is_empty() {
            self.speech.cancel(stale);
        }
        // Back in a page from a window of Auri's own: said as the Windows screen reader says it.
        let office = self.office_text_here().cloned();
        self.back_from_own_window(&id, place.document().or(office.as_ref()), was_in.as_ref(), &mut presentation);
        // Focus that Auri asked for by moving there was said when it moved.
        let own = self.own_focus(&id);
        if own || self.said_before_focus(&id) {
            self.skip("focus that followed Auri's own movement in the document", Some(id.clone()));
            if let Some(change) = activated {
                self.change_said = self.say(change, Some(id.clone()), Some(arrival), Some(CHANGE_GROUP), Priority::Normal, false);
            }
        } else if inner_document {
            self.skip("focus on a document inside the one being read", Some(id.clone()));
        } else if place.is_document(&id) && self.browse.document.as_ref() == Some(&id) && self.in_browse_mode() {
            // The document itself while it is read (a link to a place in the
            // page was followed): nothing is said (NVDA).
            self.skip("focus on the document that is being read", Some(id.clone()));
        } else {
            self.say_indented_focus(presentation, &id, arrival);
        }
        // An item inside the control that has focus (a suggestion of a search
        // field, a row of a list) is not where the keys go: the control is.
        // The mode stays as the control set it.
        // Outside documents there is no mode to keep: the keys are given back.
        if inner_document {
            self.browse.focused = Some(id.clone());
        } else if !self.tracker.on_item || !place.in_document() {
            self.focus_placed(&id, place, own);
        } else {
            self.apply_layers();
        }
        self.tell_office_mode();
    }

    /// Focus is nowhere Auri knows (its window was left, or its application is gone).
    pub(super) fn forget_focus(&mut self) {
        self.tracker = Tracker::default();
        self.office.browsing.left();
        self.provider.watch_changes(None);
        self.focus_left();
    }

    /// Every object Auri knew of is gone: the platform connection was lost,
    /// or made again.
    pub(super) fn forget_everything(&mut self) {
        self.forget_focus();
        self.drop_text();
        self.pending_window = None;
        self.leaving = None;
        self.dialog_said = None;
        self.dialog_text = None;
        self.unresponsive_noticed.clear();
    }

    /// The focused object is gone; the window and containers it was in are
    /// not. The changes of `watched` are listened to from now on.
    pub(super) fn lose_focused_object(&mut self, watched: Option<&NodeId>) {
        self.tracker.focus = None;
        self.tracker.reported = None;
        self.tracker.on_item = false;
        self.tracker.item_by_descendant = false;
        self.tracker.presented = None;
        self.tracker.opener = None;
        self.provider.watch_changes(watched);
        self.apply_layers();
    }

    /// The window reported as left was neither entered again nor given focus: the user left it.
    pub(super) fn on_leave_timer(&mut self) {
        let Some((window, _, reported)) = self.leaving.take() else { return };
        // The report may have come before the key thread said that a key of
        // Auri's held the keyboard. Looked at again now, it was that key's
        // doing. When it arrived is what tells, however late this is.
        if self.own_key_caused(reported) {
            // So it was not left, and what has the focus in it is not said anew when its toolkit reports that again.
            self.tracker.window_left &= !self.tracker.chain.contains(&window);
            return self.skip("window report caused by Auri's own key", Some(window));
        }
        if self.tracker.chain.contains(&window) {
            // Returning to this window later starts again from the window.
            self.forget_focus();
            // Whatever happens in it from now on is not what the user is typing into.
            self.drop_text();
            self.look_where_the_user_went();
        }
    }

    pub(super) async fn on_window_timer(&mut self) {
        self.look_once_more().await;
        self.look_for_untold_focus().await;
        // An alert that appeared as a window of its own and got no focus.
        if let Some((alert, arrival, _)) = self.pending_alert.take_if(|a| a.2 <= Tick::now()) {
            self.on_appeared(alert, arrival, true).await;
        }
        let Some((window, _)) = self.pending_window.take_if(|p| p.1 <= Tick::now()) else { return };
        let again = self.tracker.focus.as_ref() == Some(&window);
        if self.tracker.chain.contains(&window) && !again {
            return;
        }
        match self.provider.focused_within(&window).await {
            Ok(Some(focused)) => self.on_focus(focused, Instant::now(), true).await,
            Err(AxError::Unresponsive) => {
                self.notice_unresponsive(&window).await;
                self.await_answer(&window, EventKind::WindowActivated);
            }
            Ok(None) | Err(_) if again => {}
            // Nothing in the window has focus: present the window itself.
            Ok(None) | Err(_) => {
                let arrival = Instant::now();
                match resolve_focus(self.provider.clone(), window.clone(), self.cfg.unreadable_retries, self.cfg.retry_delay).await {
                    // A popup is a window of its own to some toolkits: without a name
                    // there is nothing to say about it until something in it has focus.
                    Outcome::Ready { subject, .. } if subject.name.trim().is_empty() => {
                        // A page's context menu a key just opened (Chromium focuses nothing in it until
                        // an item is chosen) is the focus, and the keys of browse mode are the menu's.
                        let menu = if self.opened_by_key(&window) { self.provider.find_role(&window, Role::Menu).await.ok().flatten() } else { None };
                        match menu {
                            Some(menu) => self.on_focus(menu, arrival, true).await,
                            None => self.skip("activated window has no name and nothing in it has focus", Some(window)),
                        }
                    }
                    Outcome::Ready { subject, ancestors, text, on_item, nests_selection } => {
                        self.follow_application(&window).await;
                        self.dialog_text = self.read_new_dialog(&subject, &ancestors).await;
                        let filled_later = subject.toolkit == auri_ax::Toolkit::Gtk4;
                        self.commit_focus(*subject, ancestors, text, arrival, Reason::Query, Reported::resolved(window.clone(), on_item, nests_selection));
                        // GTK 4 does not tell of the focus given while a window is filled (the page of a PDF
                        // in Papers, drawn a moment after its window came): looked for once more.
                        self.pending_window = filled_later.then(|| (window, Tick::now() + FILLED_AFTER));
                    }
                    Outcome::Unresponsive => {
                        self.notice_unresponsive(&window).await;
                        self.await_answer(&window, EventKind::WindowActivated);
                    }
                    Outcome::Gone | Outcome::Unreadable => self.skip("activated window could not be read", Some(window)),
                }
            }
        }
    }
}

/// Completes when a focus-gained event for a different object arrives.
async fn superseded(watch: &mut watch::Receiver<(u64, Option<NodeId>)>, current: &NodeId) {
    loop {
        if watch.changed().await.is_err() {
            return std::future::pending().await;
        }
        if watch.borrow_and_update().1.as_ref() != Some(current) {
            return;
        }
    }
}
