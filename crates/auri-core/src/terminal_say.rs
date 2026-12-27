//! What is said of a terminal's text: a character that was typed, and the
//! character, the word or the line the caret came to.

use super::screen::line_around;
use super::*;
use auri_text::layout::word_around;

/// True for a prompt that ends where a word ends: a line that begins with
/// it begins with the prompt, not with a part of a word typed after it.
fn ends_a_word(prompt: &str) -> bool {
    prompt.ends_with(|c: char| c.is_whitespace() || "$#>%:❯›»→)]".contains(c))
}

impl<P: Provider> Core<P> {
    /// The echo of what was typed: each of its characters.
    pub(super) fn say_typed(&mut self, node: &NodeId, text: &str) {
        let names: Vec<String> = text.chars().map(|c| self.char_name(c)).collect();
        self.say_terminal(node, names.join(", "));
    }

    /// Up or Down came to a line: said whole, or, when it is the line the
    /// shell waits on, what is typed there without the prompt before it (a
    /// line of the history recalled), as NVDA says the change of a console.
    pub(super) fn terminal_line_moved(&mut self, node: &NodeId, screen: &[char], caret: i32) {
        let line = line_around(screen, caret.max(0) as usize);
        let text: String = screen[line.start..line.end].iter().collect();
        // The shell waits on the last line that holds anything: a line of an
        // editor or a pager that begins as the prompt does is said whole.
        let last = screen[line.end..].iter().all(|c| c.is_whitespace());
        let prompt = self.prompts.get(node).filter(|p| last && ends_a_word(p));
        let typed = prompt.and_then(|prompt| text.strip_prefix(prompt.as_str()));
        match typed {
            Some(typed) if typed.trim().is_empty() => self.say_terminal(node, self.msg(Message::Blank)),
            Some(typed) => self.say_terminal(node, typed.trim().to_string()),
            None => self.terminal_caret_moved(node, screen, usize::MAX, caret, MoveUnit::Line),
        }
    }

    pub(super) fn say_terminal(&mut self, node: &NodeId, text: String) {
        let keep = self.last_said.take();
        self.say(Presentation::message(text), Some(node.clone()), None, Some(TEXT_GROUP), Priority::Normal, false);
        self.last_said = keep;
    }

    /// The caret of a terminal was found somewhere else: the character, the
    /// word or the line it came to, by the key that moved it. Up and Down say
    /// the line only when the caret came to another one; the page keys say nothing.
    pub(super) fn terminal_caret_moved(&mut self, node: &NodeId, screen: &[char], from: usize, to: i32, unit: MoveUnit) {
        let to = to.max(0) as usize;
        let said = match unit {
            MoveUnit::Character | MoveUnit::LineEdge => match screen.get(to) {
                Some(c) if *c != '\n' => self.char_moved_onto(*c),
                _ => self.msg(Message::Blank),
            },
            MoveUnit::Word => {
                let word = word_around(screen, to);
                let word: String = screen[word.start.min(screen.len())..word.end.min(screen.len())].iter().collect();
                self.word_said(if word.trim().is_empty() { "" } else { &word })
            }
            MoveUnit::Line | MoveUnit::Paragraph | MoveUnit::DocumentEdge => {
                let line = line_around(screen, to);
                if from != usize::MAX && line == line_around(screen, from) {
                    return;
                }
                let text: String = screen[line.start..line.end].iter().collect();
                let said = if text.trim().is_empty() { self.msg(Message::Blank) } else { text.trim().to_string() };
                return self.say_terminal_line(node, &text, said, unit != MoveUnit::Paragraph);
            }
            MoveUnit::Page => return,
        };
        self.say_terminal(node, said);
    }

    /// The line the caret of a terminal is on, from what was last seen of it
    /// (for one that reports nothing and may not answer for lines).
    pub(in crate::core) fn terminal_line(&self) -> Option<String> {
        let terminal = self.terminal.as_ref()?;
        let screen = terminal.screen.as_ref()?;
        let line = line_around(screen, terminal.caret.max(0) as usize);
        Some(screen[line.start..line.end].iter().collect())
    }
}
