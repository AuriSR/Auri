//! Keys of browse mode that are the page's after all, passed on to it as
//! the Windows screen reader passes them (its `browseMode.py`): the keys of
//! the context menu and Control+Enter and its kind, which go to what the
//! reading is on; Alt+Down and Alt+Up on a control that opens; Tab past the
//! last element (in `nav`); and the next key, whatever Auri would do with it.
//!
//! The input layer took the key for Auri; it is asked to pass it on, which
//! it does once the key is up (see [`KeyPass`]).

use super::*;

/// A menu that comes on screen this soon after a key was passed on to the
/// page is what the key opened.
const OPENED_BY_KEY: Duration = Duration::from_secs(2);

/// How long the application is given to move its focus to a control
/// before the key that opens or closes the control is passed on to it.
const FOCUS_SETTLES: Duration = Duration::from_millis(100);

/// Whether focus is given to this object before a key is passed on to it:
/// it takes focus, and is no application or embedded object, which focus
/// would take out of the document.
fn may_take_focus(subject: &Snapshot) -> bool {
    subject.states.contains(State::Focusable)
        && !matches!(subject.role(), Role::Application | Role::Dialog | Role::Document)
        && !subject.role().is_embedded_application()
}

/// Whether the control is collapsed: it says so, or it can be expanded and
/// is not (as the states of the accessibility interface of the Windows
/// screen reader are derived).
fn collapsed(subject: &Snapshot) -> bool {
    let states = subject.states;
    states.contains(State::Collapsed) || (states.contains(State::Expandable) && !states.contains(State::Expanded))
}

/// Whether the control takes Alt+Up and Alt+Down itself (opening and
/// closing it, going through its suggestions): one of the roles that always
/// get focus mode, or something that is collapsed, expanded, completes what
/// is typed, or has a popup.
fn takes_alt_arrows(subject: &Snapshot) -> bool {
    use Role::*;
    let role = matches!(
        subject.role(),
        ComboBox
            | Entry
            | PasswordEntry
            | List
            | ListItem
            | Slider
            | TabList
            | MenuBar
            | Menu
            | Tree
            | TreeItem
            | SpinButton
            | Cell
            | RowHeader
            | ColumnHeader
            | Unknown(90)
    );
    role || collapsed(subject) || [State::Expanded, State::SupportsAutocompletion, State::HasPopup].into_iter().any(|s| subject.states.contains(s))
}

impl<P: Provider> Core<P> {
    /// Pass the key that ran the command at `at` on to the application.
    pub(in crate::core) fn pass_key(&self, at: Instant) {
        if let Some(pass) = &self.pass {
            pass(KeyPass::Taken { at });
        }
    }

    /// The object at the reading that takes focus: what the reading is on,
    /// or the nearest object around it in the document that does. `None`
    /// when that is the document itself.
    async fn focusable_at_reading(&self) -> Result<Option<Snapshot>, AxError> {
        let (Some(document), Some(cursor)) = (self.browse.document.as_ref(), self.browse.cursor.as_ref()) else { return Ok(None) };
        if cursor == document {
            return Ok(None);
        }
        let subject = self.provider.snapshot(cursor).await?;
        // Sent to a heading or a cell as a whole: what it starts with (see `at_start_of`).
        if let Some((_, _, read)) = self.at_start_of(cursor, &subject).await.filter(|(_, _, read)| may_take_focus(read)) {
            return Ok(Some(read));
        }
        if may_take_focus(&subject) {
            return Ok(Some(subject));
        }
        let ancestors = self.provider.ancestors(cursor).await?;
        Ok(ancestors.into_iter().take_while(|a| a.node.as_ref() != Some(document) && a.role() != Role::Document).find(may_take_focus))
    }

    /// Ask the application to give `node` focus before something is done to
    /// it there (activated, or a key passed on). Its focus report is Auri's
    /// own doing: it is not said again, and the mode stays; what was done
    /// to it is told from how it was before (`before`). False when it did
    /// not take the focus.
    pub(in crate::core) async fn focus_before_acting(&mut self, node: &NodeId, before: Snapshot) -> bool {
        if !self.provider.grab_focus(node).await.unwrap_or(false) {
            return false;
        }
        // Its changes are wanted from now on: the one the key or the
        // activation makes may be reported before its focus is.
        self.provider.watch_changes(Some(node));
        self.browse.asked_focus = Some((node.clone(), Tick::now()));
        self.browse.before_activation = Some((node.clone(), before));
        true
    }

    /// Focus goes to the object at the reading that takes it, when it does
    /// not have it already. Returns that object, as it was, and whether
    /// focus was asked to move to it.
    async fn focus_reading_object(&mut self) -> Option<(Snapshot, bool)> {
        let subject = self.focusable_at_reading().await.ok().flatten()?;
        let node = subject.node.clone()?;
        let moved = self.tracker.focus.as_ref() != Some(&node) && self.focus_before_acting(&node, subject.clone()).await;
        Some((subject, moved))
    }

    /// Control+Enter, Shift+Enter, Alt+Enter, the Applications key, Shift+F10
    /// in browse mode: what the reading is on gets the focus, and the key
    /// goes on to it.
    pub(in crate::core) async fn pass_through(&mut self, at: Instant) {
        self.focus_reading_object().await;
        self.pass_key(at);
        self.browse.passed = Some(Tick::now());
    }

    /// A menu came on screen. When a key just passed on to the page opened
    /// it outside the page (Firefox's context menu, of which it reports
    /// nothing else until an item is chosen), it is the focus, and the keys
    /// are its own: as Orca has it for that browser. Chromium's is found
    /// when its window is activated (`on_window_timer`).
    pub(in crate::core) async fn menu_appeared(&mut self, menu: NodeId, arrival: Instant) {
        let opened = self.browse.passed.is_some_and(|at| at.elapsed() < OPENED_BY_KEY);
        let ours = self.browse.document.as_ref().is_some_and(|d| d.app == menu.app);
        if !opened || !ours {
            return;
        }
        let Ok(ancestors) = self.provider.ancestors(&menu).await else { return };
        if !ancestors.iter().any(|a| a.role() == Role::Document) {
            self.browse.passed = None;
            self.on_focus(menu, arrival, true).await;
        }
    }

    /// True when `window`, which came up with nothing in it focused, may be
    /// a menu that a key just opened from the page: it is of the page's
    /// application, and a moment ago Auri passed a key on to the page or a
    /// key went to the application itself (in focus mode). Any other window
    /// that comes up with a menu in it is nothing to do with the page.
    pub(in crate::core) fn opened_by_key(&self, window: &NodeId) -> bool {
        let ours = self.browse.document.as_ref().is_some_and(|d| d.app == window.app);
        let passed = self.browse.passed.is_some_and(|at| at.elapsed() < OPENED_BY_KEY);
        let pressed = self.last_key.as_ref().is_some_and(|key| key.pressed.elapsed() < OPENED_BY_KEY);
        ours && (passed || pressed)
    }

    /// Alt+Down and Alt+Up in browse mode on a control that takes them
    /// itself: it gets the focus, the application is given a moment to move
    /// it, and the key goes on to the control. A control that was collapsed
    /// is open now: focus mode, until focus comes back to it in the
    /// document (it closed again). Otherwise the mode stays browse mode.
    /// False when the reading is on no such control: the key is the
    /// sentence's then.
    pub(in crate::core) async fn expand_or_collapse_at_reading(&mut self, at: Instant) -> bool {
        if !self.in_browse_mode() {
            return false;
        }
        let Ok(Some(control)) = self.focusable_at_reading().await else { return false };
        if !takes_alt_arrows(&control) {
            return false;
        }
        let node = control.id().clone();
        if self.tracker.focus.as_ref() != Some(&node) && self.focus_before_acting(&node, control.clone()).await {
            tokio::time::sleep(FOCUS_SETTLES).await;
        }
        self.pass_key(at);
        let Some(app) = self.browse.app.clone() else { return true };
        if collapsed(&control) {
            let mode = self.browse.modes.entry(app).or_default();
            if !mode.focus_mode {
                mode.focus_mode = true;
                self.browse.stale = true;
                self.apply_layers();
                self.report_mode_result(true, at);
            }
            // Its list is outside the document, or inside the control:
            // focus coming back to the control means that it closed.
            self.browse.expanded = Some(node);
        }
        true
    }

    /// Focus came to `node` in the document. True when that is the control
    /// opened with Alt+Down, come back to: it closed again. Focus on what
    /// is inside the control (its open list) keeps it in mind, and so does
    /// the report of the focus Auri gave the control itself; focus anywhere
    /// else forgets it.
    pub(in crate::core) fn closed_again(&mut self, node: &NodeId, own: bool) -> bool {
        let Some(expanded) = self.browse.expanded.clone() else { return false };
        if (own && *node == expanded) || (*node != expanded && self.tracker.chain.contains(&expanded)) {
            return false;
        }
        self.browse.expanded = None;
        *node == expanded
    }

    /// Auri+F2: the next key the user presses goes to the application.
    pub(in crate::core) fn pass_next_key(&mut self, at: Instant) {
        let Some(pass) = &self.pass else { return self.say_result(&self.msg(Message::CommandNotAvailable), Some(at)) };
        pass(KeyPass::Next);
        self.say_result(&self.msg(Message::PassNextKey), Some(at));
    }
}
