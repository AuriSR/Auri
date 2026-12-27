//! What a terminal does not say because the user asked it not to.
//!
//! Until the prompt: a key silences what the command goes on writing. Auri
//! speaks again by itself once the shell waits for a command, or once
//! something is asked, and says how the command ended: the last line it
//! wrote, and the prompt.
//!
//! A quiet region: some lines of the terminal, where they are on its screen,
//! that change without a word (a clock, a status line). A key reads them.

use super::*;
use auri_i18n::{terminal_text, TerminalMessage};
use auri_terminal::{asks, prompts};

/// How long a line that ends as a question does stands before it is one.
const STANDS: Duration = Duration::from_millis(1200);
/// Terminals whose quiet regions are kept.
const MOST: usize = 32;
/// Characters before the line of the caret that tell whether anything was written since.
const ABOVE: usize = 2000;

/// Silence until the prompt, in one terminal.
struct Until {
    node: NodeId,
    /// The line the caret was on when Enter was pressed last, or when the
    /// silence began, and what stood above it. What was typed last may not
    /// have been seen by then.
    line: String,
    above: Vec<char>,
    /// The silence began while a command ran.
    during: bool,
    /// A command runs, or did since.
    ran: bool,
    /// A program that draws the screen was in front already.
    drew: bool,
    /// The line the caret is on, since when.
    stands: Option<(String, Tick)>,
}

#[derive(Default)]
pub(in crate::core) struct Quiet {
    until: Option<Until>,
    /// The quiet regions of each terminal: the first and the last line of each.
    regions: HashMap<NodeId, Vec<(usize, usize)>>,
}

/// The line the caret is on, up to the caret, and what follows it there.
fn at_caret(screen: &[char], caret: i32) -> (String, String) {
    let caret = (caret.max(0) as usize).min(screen.len());
    let line = line_around(screen, caret);
    (screen[line.start..caret].iter().collect(), screen[caret..line.end].iter().collect())
}

/// The end of what stands above the line the caret is on.
fn above(screen: &[char], caret: i32) -> &[char] {
    let start = line_around(screen, caret.max(0) as usize).start;
    &screen[start.saturating_sub(ABOVE)..start]
}

impl Until {
    /// True while nothing was written since the silence began or Enter was
    /// pressed: the line that stands there is no end of a command. The
    /// shell may show only now what was typed on it.
    fn stood(&self, line: &str, above: &[char]) -> bool {
        self.above == above && (self.line == line || (!self.during && line.starts_with(&self.line)))
    }

    /// True when Enter ran nothing: all that came is the same prompt again.
    fn ran_nothing(&self, line: &str, above: &[char]) -> bool {
        let written = above.strip_suffix(&['\n']).unwrap_or(above);
        let start = line_around(written, written.len()).start;
        let last: String = written[start..].iter().collect();
        let same = last.trim() == line.trim() && self.line.trim() == line.trim();
        !self.during && same && (self.above.ends_with(&written[..start]) || written[..start].ends_with(&self.above))
    }
}

impl<P: Provider> Core<P> {
    fn say_quiet(&mut self, message: TerminalMessage, at: Instant) {
        self.say_result(&terminal_text(self.cfg.language, message), Some(at));
    }

    /// The commands about what a terminal does not say. False for any other.
    pub(in crate::core) async fn terminal_quiet_command(&mut self, id: &str, at: Instant) -> bool {
        if !["terminal.quiet-until-prompt", "terminal.quiet-region", "terminal.read-region"].contains(&id) {
            return false;
        }
        let node = self.text.as_ref().map(|t| t.node.clone()).filter(|_| self.terminal.is_some());
        let Some(node) = node else {
            self.say_quiet(TerminalMessage::NotInTerminal, at);
            return true;
        };
        match id {
            "terminal.quiet-until-prompt" => self.toggle_quiet_until_prompt(node, at),
            "terminal.quiet-region" => self.toggle_quiet_region(&node, at).await,
            _ => self.read_quiet_regions(&node, at).await,
        }
        true
    }

    fn toggle_quiet_until_prompt(&mut self, node: NodeId, at: Instant) {
        if self.terminal_quiet.until.take().is_some_and(|until| until.node == node) {
            return self.say_quiet(TerminalMessage::Quiet { on: false }, at);
        }
        let Some(terminal) = self.terminal.as_ref() else { return };
        let screen = terminal.screen.as_deref().unwrap_or_default();
        let (line, above) = (at_caret(screen, terminal.caret).0, above(screen, terminal.caret).to_vec());
        let front = terminal.tui.sight.front.as_ref();
        // The shell waits: what the next command writes is not said.
        let waits = match front {
            Some(front) if front.shell => front.raw,
            Some(front) => front.relays() && prompts(&line),
            None => self.prompts.get(&node).is_some_and(|prompt| line.starts_with(prompt.as_str())),
        };
        let drew = terminal.tui.sight.draws();
        self.terminal_quiet.until = Some(Until { node, line, above, during: !waits, ran: !waits, drew, stands: None });
        self.say_quiet(TerminalMessage::Quiet { on: true }, at);
    }

    /// A key went to the terminal: Enter runs the command that is to be silent.
    pub(super) fn terminal_quiet_key(&mut self) {
        if !matches!(self.terminal_cause(), Some(KeyCause::Enter)) {
            return;
        }
        let Some(terminal) = self.terminal.as_ref() else { return };
        let Some(until) = self.terminal_quiet.until.as_mut() else { return };
        let screen = terminal.screen.as_deref().unwrap_or_default();
        if self.text.as_ref().is_some_and(|text| text.node == until.node) {
            until.ran = true;
            (until.line, until.above) = (at_caret(screen, terminal.caret).0, above(screen, terminal.caret).to_vec());
        }
    }

    /// True while what a command writes in this terminal is not said.
    pub(super) fn terminal_quieted(&self, node: &NodeId) -> bool {
        let draws = self.terminal.as_ref().is_some_and(|t| t.tui.sight.draws());
        self.terminal_quiet.until.as_ref().is_some_and(|until| until.ran && until.node == *node && (until.drew || !draws))
    }

    /// The terminal was looked at. True when the silence is over with what
    /// it shows now: how the command ended, or what is asked, was said.
    pub(super) fn terminal_quiet_ends(&mut self, node: &NodeId, screen: &[char], caret: i32) -> bool {
        // Another program took the screen: it is read as it always is.
        let draws = self.terminal.as_ref().is_some_and(|t| t.tui.sight.draws());
        self.terminal_quiet.until.take_if(|until| until.ran && until.node == *node && !until.drew && draws);
        if !self.terminal_quieted(node) {
            return false;
        }
        let front = self.terminal.as_ref().and_then(|t| t.tui.sight.front.clone());
        let known = self.prompts.get(node).cloned();
        let Some(until) = self.terminal_quiet.until.as_mut() else { return false };
        let (line, rest) = at_caret(screen, caret);
        if line.trim().is_empty() || !rest.trim().is_empty() || until.stood(&line, above(screen, caret)) {
            until.stands = None;
            return false;
        }
        let since = match &until.stands {
            Some((stood, since)) if *stood == line => *since,
            _ => until.stands.insert((line.clone(), Tick::now())).1,
        };
        let stands = since.elapsed() >= STANDS;
        let prompt = known.is_some_and(|prompt| line == prompt);
        let waits = match &front {
            Some(front) if front.shell => front.raw || prompt,
            // Of another computer only the text is known.
            Some(front) if front.relays() => prompts(&line),
            Some(_) => false,
            None => prompt || prompts(&line),
        };
        // A password is asked for: the terminal does not show what is typed.
        let secret = front.as_ref().is_some_and(|front| !front.shell && !front.raw && !front.echo);
        if !waits && !secret && !asks(&line, stands) {
            // What may be a question is looked at again.
            if let Some(terminal) = self.terminal.as_mut().filter(|_| !stands) {
                terminal.next_look = terminal.next_look.map(|next| next.min(since + STANDS));
            }
            return false;
        }
        if waits && until.ran_nothing(&line, above(screen, caret)) {
            // It waits for the next command.
            (until.ran, until.stands) = (false, None);
            return false;
        }
        self.terminal_quiet.until = None;
        // What the command said it was doing is over with it.
        if let Some(terminal) = self.terminal.as_mut() {
            terminal.over = Default::default();
        }
        let start = line_around(screen, caret.max(0) as usize).start;
        let written: String = screen[..start.saturating_sub(1)].iter().collect();
        // The last thing it wrote, when the shell waits; a question is said alone.
        let last = written.lines().rev().map(str::trim).find(|line| !line.is_empty()).filter(|_| waits);
        let said = [last.unwrap_or_default(), line.trim()].join(" ").trim().to_string();
        self.say_terminal(node, said);
        true
    }

    /// The text of a terminal as it is judged, without what its quiet
    /// regions hold: each character of them a blank, so that every other one
    /// stays in its place; and the text and the caret in it with nothing on
    /// those lines, for what is compared line by line. The line of the caret
    /// is left as it is: that is where the user is.
    pub(super) fn without_quiet_regions(&self, node: &NodeId, text: String, caret: i32) -> (String, Option<String>, i32) {
        let Some(regions) = self.terminal_quiet.regions.get(node) else { return (text, None, caret) };
        let on = text.chars().take(caret.max(0) as usize).filter(|c| *c == '\n').count();
        let quiet = |row: usize| row != on && regions.iter().any(|(first, last)| (*first..=*last).contains(&row));
        let (mut blank, mut lines, mut before) = (Vec::new(), Vec::new(), 0);
        for (row, line) in text.split('\n').enumerate() {
            let length = line.chars().count();
            if quiet(row) {
                blank.push(" ".repeat(length));
                lines.push("");
                before += if row < on { length as i32 } else { 0 };
            } else {
                blank.push(line.to_string());
                lines.push(line);
            }
        }
        (blank.join("\n"), Some(lines.join("\n")), caret - before)
    }

    /// The line the Auri Cursor is on makes a quiet region, from the marked
    /// line on when one is marked; in a region already, it is one no longer.
    async fn toggle_quiet_region(&mut self, node: &NodeId, at: Instant) {
        if !self.review_ready(at).await {
            return;
        }
        let Ok((text, _, _, base)) = self.terminal_text(node).await else { return };
        let row_at = |offset: i32| text.chars().take((offset - base).max(0) as usize).filter(|c| *c == '\n').count();
        let Some(here) = self.review_offset_in(node).map(row_at) else {
            return self.say_quiet(TerminalMessage::NotInTerminal, at);
        };
        let marked = self.review_mark_in(node).map(row_at);
        let mut made = false;
        let kept = &mut self.terminal_quiet.regions;
        let regions = kept.entry(node.clone()).or_default();
        let message = match regions.iter().position(|(first, last)| (*first..=*last).contains(&here)) {
            Some(which) => {
                let (first, last) = regions.remove(which);
                TerminalMessage::NoLongerQuiet { first: first + 1, last: last + 1 }
            }
            None => {
                // The mark was for this, and is spent.
                let from = marked.unwrap_or(here);
                made = true;
                let region = (from.min(here), from.max(here));
                regions.retain(|(first, last)| *last < region.0 || *first > region.1);
                regions.push(region);
                regions.sort_unstable();
                TerminalMessage::QuietRegion { first: region.0 + 1, last: region.1 + 1 }
            }
        };
        if regions.is_empty() {
            kept.remove(node);
        } else if kept.len() > MOST {
            kept.retain(|of, _| of == node);
        }
        if made {
            self.review_unmark();
        }
        // What is there now is not said for having come or gone.
        if let Some(terminal) = self.terminal.as_mut() {
            terminal.screen = None;
        }
        self.say_quiet(message, at);
    }

    /// What stands in the quiet regions now.
    async fn read_quiet_regions(&mut self, node: &NodeId, at: Instant) {
        let Some(regions) = self.terminal_quiet.regions.get(node).cloned() else {
            return self.say_quiet(TerminalMessage::NoQuietRegion, at);
        };
        let text = match self.terminal_text(node).await {
            Ok((text, ..)) => text,
            Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            Err(_) => return,
        };
        let within = |row: usize| regions.iter().any(|(first, last)| (*first..=*last).contains(&row));
        let lines = text.split('\n').enumerate().filter(|(row, line)| within(*row) && !line.trim().is_empty());
        let said = lines.map(|(_, line)| line.trim()).collect::<Vec<_>>().join("\n");
        self.say_result(&if said.is_empty() { self.msg(Message::Blank) } else { said }, Some(at));
    }
}
