//! Programs that draw the terminal's screen themselves: an editor, a file
//! manager, a dialog, a list to choose from.
//!
//! From what is seen of the terminal (`terminal_sight.rs`) it is told where
//! the user is and what that is (the row a bar is on, a button, a box to
//! tick, in which dialog or menu), and that is said as the focus of a window
//! is said, with the same words and settings. What is not found to be any
//! of that is left to what reads a terminal's lines (`terminal.rs`).

use super::sight::Sight;
use super::*;
use auri_ax::State;
use auri_rules::{present, present_change, Context, Fragment, Reason};
use auri_terminal::{Element, Event, Front, Key, Rows, Tracker, Unit};

/// What is known of the program in the terminal that has focus.
#[derive(Default)]
pub(super) struct Tui {
    tracker: Tracker,
    pub(super) sight: Sight,
    /// What the user was last said to be in.
    chain: Vec<NodeId>,
    since: Option<Instant>,
    /// Another program just came in front, and what it shows was not looked at yet.
    came: bool,
}

impl Tui {
    fn now(&mut self) -> Duration {
        self.since.get_or_insert_with(Instant::now).elapsed()
    }
}

/// The object of the terminal's program that `element` is, for what says objects.
fn object(terminal: &NodeId, element: &Element) -> Snapshot {
    let node = NodeId { app: terminal.app.clone(), path: format!("{}#{}", terminal.path, element.key).into(), generation: terminal.generation };
    let mut states = element.states.with(State::Enabled).with(State::Visible).with(State::Showing);
    if !matches!(element.role, Role::Dialog | Role::Panel | Role::Menu | Role::MenuBar) {
        states = states.with(State::Focusable).with(State::Focused);
    }
    Snapshot {
        node: Some(node),
        role: Some(element.role),
        name: element.name.clone(),
        description: if element.role == Role::Dialog { element.text.clone() } else { String::new() },
        states,
        level: element.level,
        position: element.position,
        value: element.percent.map(|percent| auri_ax::Value { current: percent, minimum: 0.0, maximum: 100.0, text: None }),
        ..Default::default()
    }
}

impl<P: Provider> Core<P> {
    /// A key went to the terminal's program.
    pub(super) fn tui_key(&mut self) {
        let Some(cause) = self.last_key.map(|k| k.cause) else { return };
        let Some(terminal) = self.terminal.as_mut() else { return };
        let key = match cause {
            KeyCause::Typing => Key::Typing(None),
            KeyCause::Enter => Key::Enter,
            KeyCause::Focus => Key::Tab,
            KeyCause::Move { .. } => Key::Move,
            KeyCause::Backspace => Key::Erase,
            KeyCause::Delete => Key::Delete,
            KeyCause::Paste => Key::Paste,
            _ => Key::Other,
        };
        let now = terminal.tui.now();
        terminal.tui.tracker.key(key, now);
    }

    /// The user is in no terminal any more: what was seen of it is kept.
    pub(crate) fn leave_terminal(&mut self) {
        let Some(mut terminal) = self.terminal.take() else { return };
        if let Some(node) = self.text.as_ref().map(|t| t.node.clone()) {
            terminal.tui.sight.in_dialog = terminal.tui.tracker.told().is_some_and(|path| path.iter().any(|e| e.role == Role::Dialog));
            self.keep_sight(&node, terminal.tui.sight);
        }
    }

    /// True while the line of a terminal that got the focus was not said,
    /// because the user left it in a dialog.
    pub(crate) fn terminal_line_waits(&self) -> bool {
        self.terminal.as_ref().is_some_and(|t| t.tui.sight.in_dialog)
    }

    /// It was looked at: the line is said now, if there is no dialog any more.
    pub(super) fn terminal_line_waited(&mut self, node: &NodeId) {
        let Some(terminal) = self.terminal.as_mut() else { return };
        if std::mem::take(&mut terminal.tui.sight.in_dialog) && terminal.tui.tracker.told().is_none() {
            let line = auri_terminal::clean(&self.terminal_line().unwrap_or_default());
            self.say_terminal(node, if line.is_empty() { self.msg(Message::Blank) } else { line });
        }
    }

    /// Look at what the terminal shows beside its text (from the character
    /// `base` on, with its caret). `before`: the program that was in front
    /// just before the text was read; `since`: when it began to draw. True when
    /// what it shows now is not to be read as lines. `None` when a program
    /// that draws the screen just came in front, or went, or a key came in
    /// between: it is looked at again in a moment.
    pub(super) async fn tui_look(
        &mut self,
        node: &NodeId,
        before: Option<TerminalFront>,
        since: Tick,
        (text, base, caret): (&str, i32, i32),
    ) -> Option<bool> {
        if !self.cfg.terminal_programs {
            return Some(false);
        }
        let after = self.terminal_program(node).await;
        let terminal = self.terminal.as_mut()?;
        terminal.columns = after.as_ref().map(|a| usize::from(a.columns)).filter(|columns| *columns > 0);
        let size = after.as_ref().map(|a| (a.columns, a.rows));
        let draws = |front: &Option<Front>| front.as_ref().filter(|f| f.draws()).map(|f| f.name.clone());
        let (before, after) = (before.map(|b| b.front), after.map(|a| a.front));
        // Whole lines are taken, and not shown: what is typed until the next Enter comes to stand nowhere.
        let hides = after.as_ref().is_some_and(|front| !front.raw && !front.echo);
        if std::mem::replace(&mut terminal.hides, hides) && hides {
            self.typed_keys.forget();
        }
        let was = draws(&terminal.tui.sight.front);
        let known = terminal.tui.sight.front.is_some();
        let changing = known && (draws(&before) != draws(&after) || was != draws(&after));
        if changing && !std::mem::replace(&mut terminal.tui.came, true) {
            terminal.next_look = Some(Tick::now() + CAME);
            terminal.soon = true;
            return None;
        }
        terminal.tui.came = false;
        let mut sight = std::mem::take(&mut terminal.tui.sight);
        sight.front = after;
        let seen = self.glimpse(node, &mut sight, text, base, caret.max(0) as usize, size).await;
        // A key was pressed while this was asked for: what is seen may be what
        // that key did, and is judged once the key is known.
        let overtaken = sight.draws() && self.input.as_ref().is_some_and(|keys| !keys.is_empty());
        // The program went on drawing meanwhile: what is seen may be half of it.
        let drawing = sight.draws() && self.terminal_reports_wait(node);
        let terminal = self.terminal.as_mut()?;
        terminal.tui.sight = sight;
        if overtaken || (drawing && since.elapsed() < DRAWN_AT_LATEST) {
            terminal.drawing = Some(since);
            terminal.next_look = Some(Tick::now() + if overtaken { Duration::ZERO } else { DRAWN });
            terminal.soon = true;
            return None;
        }
        Some(self.tui_frame(node, seen))
    }

    /// The terminal reported a change right after Backspace or Delete. Where
    /// its text alone tells what the key took it is said now: how the
    /// program draws the rest is looked at once it is done with it.
    pub(super) async fn tui_erased(&mut self, node: &NodeId) {
        let takes = matches!(self.last_key.map(|k| k.cause), Some(KeyCause::Backspace | KeyCause::Delete));
        let columns = self.terminal.as_ref().and_then(|t| t.columns);
        let waits = self.terminal_reports_wait(node) || self.input.as_ref().is_some_and(|keys| !keys.is_empty());
        if !takes || columns.is_none() || waits || self.review_over_terminal() {
            return;
        }
        let Ok((text, caret, _, _)) = self.terminal_text(node).await else { return };
        let (text, _, _) = self.without_quiet_regions(node, text, caret);
        let Some(tui) = self.terminal.as_mut().map(|t| &mut t.tui) else { return };
        let Some(shown) = tui.tracker.last().map(|frame| frame.lines.len()) else { return };
        let (rows, now) = (Rows::of(&text, caret.max(0) as usize, columns).last(shown), tui.now());
        if let Some(event) = tui.tracker.erased_ahead(&rows, now) {
            tracing::debug!("what a key took away is said before the program is done drawing");
            self.tui_event(node, event);
        }
    }

    /// Judge what is seen of the terminal now. True when it is not to be
    /// read as lines: it was said here, or is nothing to say.
    pub(super) fn tui_frame(&mut self, node: &NodeId, seen: auri_terminal::Glimpse) -> bool {
        let Some(terminal) = self.terminal.as_mut() else { return false };
        let now = terminal.tui.now();
        if let Some(front) = &seen.front {
            terminal.tui.tracker.program(&front.name);
        }
        let frame = terminal.tui.sight.outside.frame(seen);
        // Never what is shown: only how the program has the screen.
        tracing::debug!(alternate = ?frame.alternate, cursor = ?frame.cursor, visible = frame.cursor_visible, styled = frame.styled, rows = frame.lines.len(), columns = frame.columns, "a terminal is looked at");
        let verdict = terminal.tui.tracker.frame(frame, now);
        tracing::debug!(lines = verdict.lines, events = verdict.events.len(), front = ?terminal.tui.sight.front, "what it shows was judged");
        if terminal.tui.tracker.told().is_none() {
            terminal.tui.chain.clear();
        }
        if !verdict.lines {
            // The program has them, whether it shows them or not.
            self.typed_keys.forget();
        }
        if !verdict.events.is_empty() && !self.review_over_terminal() {
            // Characters typed almost at once are said together: each alone would cut off the one before.
            let typed: String = verdict.events.iter().filter_map(|event| if let Event::Typed(c) = event { Some(*c) } else { None }).collect();
            if !typed.is_empty() && self.cfg.echo_characters {
                self.say_typed(node, &typed);
            }
            for event in verdict.events {
                self.tui_event(node, event);
            }
        }
        !verdict.lines
    }

    fn tui_event(&mut self, node: &NodeId, event: Event) {
        match event {
            Event::Focus(path) => {
                let Some((subject, around)) = path.split_last() else { return };
                let subject_object = object(node, subject);
                // Nearest first, as the ancestors of an object are given.
                let ancestors: Vec<Snapshot> = around.iter().rev().map(|element| object(node, element)).collect();
                let previous = self.terminal.as_ref().map(|t| t.tui.chain.clone()).unwrap_or_default();
                let ctx = Context { ancestors: &ancestors, previous_chain: &previous, previous_level: None };
                let mut said = present(&subject_object, Reason::Focus, &ctx, &self.cfg.settings);
                // What a dialog says is read when it comes up, after its name.
                let entered = around.iter().rev().zip(&ancestors).find(|(element, object)| {
                    element.role == Role::Dialog && !element.text.is_empty() && object.node.as_ref().is_some_and(|id| !previous.contains(id))
                });
                // Not when it only names the field the user is in: that is said with the field.
                let names = |text: &str| !subject.name.is_empty() && text.starts_with(subject.name.as_str());
                if let Some((dialog, _)) = entered.filter(|(dialog, _)| !names(&dialog.text)) {
                    let after = said.fragments.iter().rposition(|f| matches!(f, Fragment::Context { .. })).map_or(0, |at| at + 1);
                    said.fragments.insert(after, Fragment::Description(dialog.text.clone()));
                }
                // What a field holds is its text, which no object carries.
                if subject.role == Role::Entry && !subject.text.is_empty() {
                    said.fragments.push(Fragment::Value(subject.text.clone()));
                }
                if let Some(terminal) = self.terminal.as_mut() {
                    // A dialog said by itself is what the user is in when something in it is said next.
                    let itself = (subject.role == Role::Dialog).then_some(&subject_object);
                    terminal.tui.chain = itself.into_iter().chain(&ancestors).filter_map(|a| a.node.clone()).collect();
                }
                self.say(said, Some(node.clone()), None, Some(FOCUS_GROUP), Priority::Normal, false);
            }
            Event::Changed { before, after } => {
                let (was, is) = (object(node, &before), object(node, &after));
                let mut said = present_change(&was, &is, &self.cfg.settings);
                if said.is_empty() {
                    // The same place shows something else: a list that went on under its bar.
                    said = present(&is, Reason::Focus, &Context::default(), &self.cfg.settings);
                }
                self.say(said, Some(node.clone()), None, Some(FOCUS_GROUP), Priority::Normal, false);
            }
            // Silent until the prompt, or new text is not to be told.
            Event::Progress { .. } | Event::Wrote(_) if self.terminal_quieted(node) || !self.tells_new_text() => {}
            Event::Progress { name, percent } => self.terminal_progress(node, &name, percent),
            // Said before, all of them together.
            Event::Typed(_) => {}
            Event::Wrote(text) => {
                let keep = self.last_said.take();
                self.say(Presentation::message(text), Some(node.clone()), None, None, Priority::Normal, false);
                self.last_said = keep;
            }
            Event::Caret { unit, text } => {
                let blank = text.trim().is_empty();
                match unit {
                    Unit::Character => {
                        let said = match text.chars().next().filter(|c| *c != '\0') {
                            Some(c) => self.char_moved_onto(c),
                            None => self.msg(Message::Blank),
                        };
                        self.say_terminal(node, said);
                    }
                    Unit::Word if blank => self.say_terminal(node, self.msg(Message::Blank)),
                    Unit::Word => self.say_terminal(node, self.word_said(&text)),
                    Unit::Line => {
                        let said = if blank { self.msg(Message::Blank) } else { text.trim().to_string() };
                        self.say_terminal_line(node, &text, said, true);
                    }
                }
            }
        }
    }
}
