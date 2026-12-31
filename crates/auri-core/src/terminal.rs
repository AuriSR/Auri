//! Terminals: saying what a command writes, what is typed, and where the
//! caret goes.
//!
//! The behavior follows Orca, which does this better than the Windows screen
//! reader does. What the terminal writes is told from what the user types
//! by the kind of the last key and by the text itself: after Enter or Tab
//! what appears is said; a single typed character is echoed; text of more
//! than one character after a typing key is said (a completion); text that
//! ends where the caret is, is said after any other key. Pasted text is
//! not. A key keeps explaining what the terminal writes until the next key:
//! a command may take its time. Output is queued, never cut off by more
//! output; any key silences it.
//!
//! A line of the history that Up or Down recalls is said without the
//! prompt before it: what was typed, as NVDA says the change of a console.
//!
//! One thing follows NVDA instead: a key that moves the caret where the
//! caret cannot go (Home where the input begins, Right at the end of the
//! line) says what is at the caret once the caret had its time to move,
//! so that the key is not met with silence.
//!
//! What changed is never taken from what a terminal reports: terminals
//! differ in that, and one leaves out part of what it wrote. A report is
//! a reason to look at the terminal, and what it shows is compared with
//! what it showed before. A terminal that reports nothing is looked at
//! shortly after every key, and a few times a second while it has focus.

use super::*;
use crate::{KeyCause, MoveUnit};

/// How often a terminal that reports nothing is looked at while it has focus.
const POLL: Duration = Duration::from_millis(250);
/// How soon after a key it is looked at.
const POLL_AFTER_KEY: Duration = Duration::from_millis(60);
/// How long after a key that moves the caret the caret may take to move.
/// If it has not moved by then (Home where the input begins, Right at the
/// end of the line), what is at the caret is said all the same, as NVDA
/// says it after its own wait of the same length.
const EDGE_WAIT: Duration = Duration::from_millis(100);
/// The same on another computer: the key has to go there and what it does has to come back.
const FAR_EDGE_WAIT: Duration = Duration::from_millis(300);
/// How soon a terminal is looked at again after it reported a change.
const LOOK_AGAIN: Duration = Duration::from_millis(120);
/// Looks after a key at a program that draws the screen, [`LOOK_AGAIN`] apart.
const LOOKS_AFTER_KEY: u8 = 3;
/// A program is looked at once it wrote nothing for this long, but not
/// later than [`DRAWN_AT_LATEST`] after it began: what it draws in pieces is
/// one change.
const DRAWN: Duration = Duration::from_millis(30);
const DRAWN_AT_LATEST: Duration = Duration::from_millis(150);
/// How long a program that draws the screen is given to draw it as it comes in front.
const CAME: Duration = Duration::from_millis(80);
/// Characters of a terminal's text that are read when looking at it.
const MAX_SCREEN: i32 = 40_000;
/// Characters of what a terminal wrote that are said at once.
const MAX_OUTPUT: usize = 4000;
/// How often a terminal is looked at that has shown nothing new for a
/// while, or that reports its changes itself (it may not report all).
const SLOW_POLL: Duration = Duration::from_secs(1);
/// Looks without anything new after which the clock slows down.
const QUIET_LOOKS: u32 = 20;
/// The longest wait before a terminal that did not answer is asked again.
const MAX_BACKOFF: Duration = Duration::from_secs(8);

/// The terminal that has focus.
#[derive(Default)]
pub(super) struct Terminal {
    /// It reports changes of its text itself: it is never looked at by the clock.
    eventful: bool,
    /// What it showed when it was last looked at, and where its caret was.
    screen: Option<Vec<char>>,
    caret: i32,
    next_look: Option<Tick>,
    /// A look is due because of a key or a report: something may be said
    /// shortly, and Auri is not settled until it was.
    soon: bool,
    /// Looks in a row that found nothing new.
    quiet: u32,
    /// How long to wait after it did not answer; doubled every time.
    backoff: Option<Duration>,
    /// A key that moves the caret went to it, and the caret has not been
    /// seen to move since.
    edge: Option<Edge>,
    /// The program in it, when it draws the screen itself.
    tui: tui::Tui,
    /// How many more looks a key asked for: what a program draws with
    /// colours alone is reported by no terminal.
    more: u8,
    /// What is followed of the lines a command writes over.
    over: over::Over,
    /// Since when a program that draws the screen has been drawing.
    drawing: Option<Tick>,
    /// How many columns it has, when the system says so.
    columns: Option<usize>,
    /// It shows nothing of the line that is typed now (a password).
    hides: bool,
    /// Enter was pressed, and the line it was pressed on is not seen done with yet.
    entered: bool,
}

/// Terminals whose prompt is kept at most.
const MAX_PROMPTS: usize = 32;

/// A key that moves the caret by `unit`, pressed with the caret at `caret`:
/// what is at the caret is said at `due` if it is still there.
#[derive(Clone, Copy)]
struct Edge {
    due: Tick,
    unit: MoveUnit,
    caret: i32,
}

#[path = "terminal_progress.rs"]
mod over;
#[path = "terminal_quiet.rs"]
mod quiet;
#[path = "terminal_say.rs"]
mod say;
#[path = "terminal_screen.rs"]
mod screen;
#[path = "terminal_sight.rs"]
mod sight;
#[path = "terminal_table.rs"]
mod tables;
#[path = "terminal_tui.rs"]
mod tui;
#[path = "terminal_typed.rs"]
mod typed;
pub(super) use quiet::Quiet;
pub(super) use sight::Sight;
pub(super) use tables::Tables;
use screen::{difference, is_noise, line_around, row_of};

impl<P: Provider> Core<P> {
    /// Focus arrived on a terminal (or left it). What it shows now is what
    /// later looks are compared with.
    pub(super) fn track_terminal(&mut self, terminal: Option<&NodeId>) {
        self.leave_terminal();
        let Some(node) = terminal else { return };
        let mut terminal = Terminal { next_look: Some(Tick::now()), ..Default::default() };
        terminal.tui.sight = self.kept_sight(node);
        self.terminal = Some(terminal);
    }

    /// When the terminal is to be looked at next.
    pub(super) fn terminal_deadline(&self) -> Option<Tick> {
        self.terminal.as_ref().and_then(|t| [t.next_look, t.edge.map(|e| e.due)].into_iter().flatten().min())
    }

    /// A key that goes to the application was pressed: a terminal that
    /// reports nothing is looked at soon.
    pub(super) fn terminal_key(&mut self) {
        // Left, Right, Home, End and the word keys: what they come to is said
        // even when the caret does not move.
        let unit = match self.last_key.map(|k| k.cause) {
            Some(KeyCause::Move { unit: unit @ (MoveUnit::Character | MoveUnit::Word | MoveUnit::LineEdge), .. }) => Some(unit),
            _ => None,
        };
        if let Some(terminal) = self.terminal.as_mut() {
            let far = terminal.tui.sight.front.as_ref().is_some_and(|front| front.relays());
            let wait = if far { FAR_EDGE_WAIT } else { EDGE_WAIT };
            terminal.edge = unit.map(|unit| Edge { due: Tick::now() + wait, unit, caret: terminal.caret });
            terminal.quiet = 0;
            terminal.backoff = None;
            terminal.entered = self.last_key.is_some_and(|k| k.cause == KeyCause::Enter);
            let draws = terminal.tui.sight.draws();
            terminal.more = if draws { LOOKS_AFTER_KEY } else { 0 };
            if !terminal.eventful || draws {
                terminal.next_look = Some(Tick::now() + POLL_AFTER_KEY);
                terminal.soon = true;
            }
        }
        self.tui_key();
        self.terminal_table_key();
        self.terminal_quiet_key();
    }

    /// True while a look at the terminal is due that a key or a report asked for.
    pub(super) fn terminal_look_due(&self) -> bool {
        self.terminal.as_ref().is_some_and(|t| t.soon || t.edge.is_some())
    }

    /// The kind of the last key, however long ago: in a terminal a key
    /// explains what is written until the next key.
    fn terminal_cause(&self) -> Option<KeyCause> {
        self.last_key.map(|k| k.cause)
    }

    /// The terminal reported that its text or its caret changed. The report
    /// is only a reason to look: terminals differ in what their reports say
    /// (one leaves the new prompt out of what it reports after a screenful),
    /// and what changed is found by comparing.
    pub(super) async fn terminal_reported(&mut self, node: &NodeId) {
        if let Some(terminal) = self.terminal.as_mut() {
            terminal.eventful = true;
            if terminal.tui.sight.draws() {
                let latest = *terminal.drawing.get_or_insert_with(Tick::now) + DRAWN_AT_LATEST;
                terminal.next_look = Some((Tick::now() + DRAWN).min(latest));
                terminal.soon = true;
                return self.tui_erased(node).await;
            }
        }
        // Several reports describe one change: the last of them looks.
        if !self.terminal_reports_wait(node) {
            return self.look_at_terminal().await;
        }
        // The report that is waiting may be one that does not look (a
        // report without a length): a look is due in any case.
        if let Some(terminal) = self.terminal.as_mut() {
            terminal.next_look = Some(Tick::now() + LOOK_AGAIN);
            terminal.soon = true;
        }
    }

    /// True when the terminal reported more than was looked at yet.
    fn terminal_reports_wait(&self, node: &NodeId) -> bool {
        self.queue.any_pending(|k| {
            matches!(k, EventKind::TextInserted { node: n, .. } | EventKind::TextDeleted { node: n, .. } | EventKind::CaretMoved { node: n, .. } if n == node)
        })
    }

    /// Say what the terminal wrote, or stay silent, by the kind of the last key.
    fn terminal_wrote(&mut self, node: &NodeId, text: &str, start: usize, caret: i32) {
        let cause = self.terminal_cause();
        let length = text.chars().count();
        let ends_at_caret = caret == (start + length) as i32;
        // Whole lines: only their line breaks stand between them and the caret.
        let lines = self.terminal.as_ref().and_then(|t| t.screen.as_ref()).and_then(|screen| screen.get(start + length..caret.max(0) as usize));
        let whole_lines = lines.is_some_and(|between| !between.is_empty() && between.iter().all(|c| *c == '\n'));
        // Never what was written: only how much, where, and after which kind of key.
        tracing::debug!(length, start, caret, ?cause, "a terminal wrote");
        if text.trim().is_empty() || is_noise(text) {
            // A typed blank is still a typed character.
            if length == 1 && matches!(cause, Some(KeyCause::Typing)) && self.cfg.echo_characters && text != "\n" {
                self.say_typed(node, text);
            }
            return;
        }
        let ahead = if ends_at_caret { self.without_typed_ahead(node, text) } else { None };
        let text = ahead.as_deref().unwrap_or(text);
        // Figures alone are what a command wrote once their line is done with; until then they may be counting.
        let told = whole_lines || text.contains('\n') || text.chars().any(|c| !c.is_ascii_digit() && !c.is_whitespace());
        let speak = match cause {
            Some(KeyCause::Paste) => false,
            // The filler lines of an editor that is redrawing itself: lines
            // that are a tilde and nothing else.
            _ if text.lines().skip(1).any(|line| line.trim_end() == "~") => false,
            Some(KeyCause::Typing) if length == 1 => {
                if self.cfg.echo_characters {
                    self.say_typed(node, text);
                }
                false
            }
            // More than was typed: a completion, or what a key of a program wrote.
            Some(KeyCause::Typing | KeyCause::Shortcut | KeyCause::Format(_)) => length > 1,
            // What a command writes, and what Tab completes: anything that is
            // more than a number ticking.
            Some(KeyCause::Enter | KeyCause::Focus) => told,
            // A command of Auri, or a key nothing is known of, while a command
            // goes on writing: also one that another program gives a terminal of its own (sudo, ssh).
            None | Some(KeyCause::Other) if self.command_runs() || whole_lines => told,
            // Up and Down: the line of the history that was recalled, or the
            // one line that scrolled into view. A screen drawn anew says nothing.
            Some(KeyCause::Move { unit: MoveUnit::Line, .. }) => !text.trim_end().contains('\n'),
            // Page Up and Page Down: the page that came into view, as a pager's Space gives it.
            Some(KeyCause::Move { unit: MoveUnit::Page, .. }) => told,
            // Anything else that ends where the caret is.
            _ => ends_at_caret,
        };
        if !speak || !self.tells_new_text() || self.terminal_quieted(node) {
            return;
        }
        let said: String = text.trim_end().chars().take(MAX_OUTPUT).collect();
        let keep = self.last_said.take();
        // Queued: more output does not cut off what is being said.
        self.say(Presentation::message(said), Some(node.clone()), None, None, Priority::Normal, false);
        // What "say again" repeats stays what was said of the focus.
        self.last_said = keep;
    }

    /// With dynamic content changes off (NVDA+5) only what a key that moves
    /// the caret brought is said: NVDA reads the line it moves to.
    pub(super) fn tells_new_text(&self) -> bool {
        self.cfg.dynamic_content || matches!(self.terminal_cause(), Some(KeyCause::Move { .. }))
    }

    /// The text a terminal shows, the caret in it, the caret as the
    /// terminal counts it, and where that text starts.
    async fn terminal_text(&self, node: &NodeId) -> Result<(String, i32, i32, i32), AxError> {
        let length = self.provider.text_state(node).await?.length;
        // The end of it: that is where a terminal writes.
        let start = (length - MAX_SCREEN).max(0);
        let text = self.provider.text_range(node, start, length).await?;
        let caret = self.provider.text_state(node).await?.caret;
        Ok((text, caret - start, caret, start))
    }

    /// Look at the terminal: what changed since the last look is said.
    pub(super) async fn look_at_terminal(&mut self) {
        let Some(node) = self.text.as_ref().map(|t| t.node.clone()) else { return self.terminal = None };
        let Some(terminal) = self.terminal.as_mut() else { return };
        terminal.soon = false;
        terminal.next_look = None;
        let since = terminal.drawing.take().unwrap_or_else(Tick::now);
        // Which program is in front is asked before the text and after it:
        // what one leaves on the screen is not taken for what the next shows.
        let before = self.terminal_program(&node).await;
        // The text first, then where the caret is: what is written between
        // the two questions is then seen at the next look, not lost.
        let (text, caret, real_caret, base) = match self.terminal_text(&node).await {
            Ok(read) => read,
            // It does not answer: said once, and asked again after a wait
            // that grows, so that Auri is not held up by it over and over.
            Err(AxError::Unresponsive) => {
                let Some(terminal) = self.terminal.as_mut() else { return };
                let wait = terminal.backoff.map_or(SLOW_POLL, |b| (b * 2).min(MAX_BACKOFF));
                let first = terminal.backoff.replace(wait).is_none();
                terminal.next_look = Some(Tick::now() + wait);
                if first {
                    self.notice_unresponsive(&node).await;
                }
                return;
            }
            // It is gone, or is no text after all: nothing to look at.
            Err(_) => return self.terminal = None,
        };
        let (text, lines, caret_in_lines) = self.without_quiet_regions(&node, text, caret);
        let Some(drawn) = self.tui_look(&node, before, since, (&text, base, caret)).await else { return };
        let (text, caret) = (lines.unwrap_or(text), caret_in_lines);
        let new: Vec<char> = text.chars().collect();
        let cause = self.terminal_cause();
        // The prompt of the line Enter was pressed on: the next one may be another (`cd`).
        let stood_at = self.prompts.get(&node).cloned();
        let known = stood_at.is_some();
        let Some(terminal) = self.terminal.as_mut() else { return };
        terminal.backoff = None;
        let old_caret = std::mem::replace(&mut terminal.caret, caret);
        let old = terminal.screen.replace(new.clone());
        // The prompt: what is before the caret, at the end of its line, when
        // the shell waits for a command. Seen after Enter, after a key that
        // wrote a line break (Control+C), and at the first look at a
        // terminal whose prompt is not known yet: one come back to may have
        // something typed after it.
        let now_at = (caret.max(0) as usize).min(new.len());
        let line = line_around(&new, now_at);
        let wrote_line = || old.as_ref().and_then(|old| difference(old, &new)).is_some_and(|(_, _, came)| came.contains('\n'));
        let waits = (old.is_none() && !known)
            || matches!(cause, Some(KeyCause::Enter))
            || (matches!(cause, Some(KeyCause::Shortcut | KeyCause::Format(_))) && wrote_line());
        let mut prompt = None;
        // Where the system says what is in front, only a shell waits for a command.
        let shell = terminal.tui.sight.front.as_ref().is_none_or(|front| front.shell);
        if waits && shell && new[now_at..line.end].iter().all(|c| c.is_whitespace()) {
            let before: String = new[line.start..now_at].iter().collect();
            if !before.trim().is_empty() {
                prompt = Some(before);
            }
        }
        let changed = old.as_ref().is_some_and(|old| *old != new) || old_caret != caret;
        terminal.quiet = if changed { 0 } else { terminal.quiet.saturating_add(1) };
        terminal.next_look = Some(
            Tick::now()
                + match (changed, terminal.eventful) {
                    // After a report, once more a moment later: what the report left out.
                    (true, true) => LOOK_AGAIN,
                    // One that reports is still looked at now and then: it may not report everything.
                    (false, true) => SLOW_POLL,
                    (_, false) if terminal.quiet >= QUIET_LOOKS => SLOW_POLL,
                    (_, false) => POLL,
                },
        );
        terminal.soon = changed && terminal.eventful;
        if terminal.more > 0 {
            terminal.more -= 1;
            terminal.next_look = Some(Tick::now() + LOOK_AGAIN);
            terminal.soon = true;
        }
        if let Some(t) = self.text.as_mut() {
            t.caret = real_caret;
            t.line = None;
        }
        if let Some(prompt) = prompt {
            if self.prompts.len() >= MAX_PROMPTS && !self.prompts.contains_key(&node) {
                self.prompts.clear();
            }
            self.prompts.insert(node.clone(), prompt);
        }
        self.terminal_line_waited(&node);
        self.terminal_table_began(&node, &text);
        if self.terminal_quiet_ends(&node, &new, caret) {
            return;
        }
        if drawn {
            if let Some(terminal) = self.terminal.as_mut() {
                terminal.edge = None;
            }
            return;
        }
        let Some(mut old) = old else { return };
        // Under review: what it writes is not said over the review, which looks again.
        if changed && self.review_over_terminal() {
            return;
        }
        // A key that moves the caret, and the caret did not move: when the
        // wait is over, what is at it is said. When it moved, that is said below.
        let edge = self.terminal.as_mut().and_then(|t| {
            let e = t.edge?;
            if caret != old_caret || e.caret != caret {
                t.edge = None;
                return None;
            }
            (Tick::now() >= e.due).then(|| t.edge.take()).flatten()
        });
        if let Some(edge) = edge {
            if !self.review_over_terminal() {
                self.terminal_caret_moved(&node, &new, usize::MAX, caret, edge.unit);
            }
            return;
        }
        // What was typed, whatever else was drawn with it (what a shell suggests after
        // it, the position an editor shows below). A password moves no caret.
        let mut old_caret = old_caret;
        if self.terminal_typed(&node, &mut old, &mut old_caret, (&new, caret)) {
            return;
        }
        let prompts = [stood_at, self.prompts.get(&node).cloned()];
        self.command_drawn_anew(prompts, &mut old, &mut old_caret, (&new, caret));
        if self.terminal_written_over(&node, (&old, old_caret), (&new, caret)) {
            return;
        }
        let cause = self.terminal_cause();
        let (now_at, was_at) = (caret.max(0) as usize, old_caret.max(0) as usize);
        let found = difference(&old, &new);
        // Up and Down: the line the caret is on is said whole, as Orca says
        // it, when the caret came to another line or when its own line
        // changed (a line of the history recalled, also a shorter one).
        // What changed elsewhere (a pager that scrolled under its prompt)
        // is said as what was written.
        if let Some(KeyCause::Move { unit: MoveUnit::Line, .. }) = cause {
            let line = line_around(&new, now_at);
            let on_caret_line =
                found.as_ref().is_some_and(|(at, went, came)| !went.contains('\n') && !came.contains('\n') && (line.start..=line.end).contains(at));
            if row_of(&new, now_at) != row_of(&old, was_at) || on_caret_line {
                return self.terminal_line_moved(&node, &new, caret);
            }
        }
        // An editor that shows below where the caret is (a ruler) changes
        // that with every key, and the two changes are then one that spans
        // lines: what the key did is looked for on the line of the caret alone.
        let spans = found.as_ref().is_some_and(|(_, went, came)| went.contains('\n') || came.contains('\n'));
        let below = found.as_ref().is_some_and(|(at, _, _)| *at > line_around(&new, now_at).end);
        if (spans || below) && row_of(&new, now_at) == row_of(&old, was_at) {
            let (before, after) = (line_around(&old, was_at), line_around(&new, now_at));
            let (before, after) = (&old[before.start..before.end], &new[after.start..after.end]);
            match cause {
                Some(KeyCause::Move { unit: unit @ (MoveUnit::Character | MoveUnit::Word | MoveUnit::LineEdge), .. })
                    if caret != old_caret && before == after =>
                {
                    return self.terminal_caret_moved(&node, &new, was_at, caret, unit);
                }
                Some(KeyCause::Backspace) => {
                    if let Some((_, went, _)) = difference(before, after).filter(|(_, went, came)| !went.is_empty() && came.is_empty()) {
                        let said = match (went.chars().next(), went.chars().nth(1)) {
                            (Some(c), None) => self.char_name(c),
                            _ => went.trim().to_string(),
                        };
                        return self.say_terminal(&node, said);
                    }
                }
                Some(KeyCause::Delete) if before != after => {
                    return self.terminal_caret_moved(&node, &new, usize::MAX, caret, MoveUnit::Character);
                }
                _ => {}
            }
        }
        match found {
            Some((at, _, came)) if !came.is_empty() => self.terminal_wrote(&node, &came, at, caret),
            Some((_, went, _)) => {
                // Backspace says what it erased, when that was on one line.
                if matches!(cause, Some(KeyCause::Backspace)) && !went.contains('\n') && !went.is_empty() {
                    let said = match (went.chars().next(), went.chars().nth(1)) {
                        (Some(c), None) => self.char_name(c),
                        _ => went.trim().to_string(),
                    };
                    self.say_terminal(&node, said);
                } else if matches!(cause, Some(KeyCause::Delete)) {
                    // Delete says the character the caret is on afterwards.
                    self.terminal_caret_moved(&node, &new, usize::MAX, caret, MoveUnit::Character);
                }
            }
            None if caret != old_caret => {
                if let Some(KeyCause::Move { unit, .. }) = cause {
                    self.terminal_caret_moved(&node, &new, was_at, caret, unit);
                }
            }
            None => {}
        }
    }
}

#[cfg(test)]
#[path = "terminal_tests.rs"]
mod tests;
