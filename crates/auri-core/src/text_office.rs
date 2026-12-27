//! Text of an office document of LibreOffice, as the caret moves: the page
//! and the formatting that changed where the caret came, said before what
//! the key moved by (NVDA's Document Formatting settings), and a line read
//! with the formatting that changes inside it (formatting after the cursor).

use super::*;

/// Runs of formatting a line is read in, at most, when formatting after
/// the cursor is said.
const MAX_LINE_RUNS: usize = 32;

impl<P: Provider> Core<P> {
    /// What changed of the page and the formatting where the caret is, in
    /// an office document (see the office part). Nothing elsewhere.
    pub(super) async fn office_moved(&mut self, node: &NodeId, caret: i32) -> Vec<String> {
        let Some(document) = self.text.as_ref().and_then(|t| t.document.clone()) else { return Vec::new() };
        let f = &self.cfg.formatting;
        let place = async {
            if f.pages || f.line_numbers {
                self.provider.document_place(&document).await.ok()
            } else {
                None
            }
        };
        let format = async {
            if self.formatting_wanted() {
                self.provider.text_format(node, caret).await.ok()
            } else {
                None
            }
        };
        let (place, format) = tokio::join!(place, format);
        let mut words = place.map(|p| self.place_came(&document, p)).unwrap_or_default();
        if let Some(format) = format {
            words.extend(self.formatting_came(&document, format));
        }
        words
    }

    /// A line read with the formatting that changes inside it said where it
    /// changes (NVDA's "report formatting changes after the cursor").
    pub(super) async fn say_line_by_runs(&mut self, node: &NodeId, line: &TextSpan, arrival: Option<Instant>) {
        let Some(document) = self.text.as_ref().and_then(|t| t.document.clone()) else { return };
        let text = line_text(line);
        let end = line.start + text.chars().count() as i32;
        let mut said = self.office_moved(node, line.start).await;
        // A line: its indentation after the formatting at its start, before its text.
        let formatted = said.len();
        let indent = self.caret_indent(text);
        let mut at = line.start;
        for _ in 0..MAX_LINE_RUNS {
            if at >= end {
                break;
            }
            let Ok(format) = self.provider.text_format(node, at).await else { break };
            let to = if format.end > at { format.end.min(end) } else { end };
            if at > line.start {
                said.extend(self.formatting_came(&document, format));
            }
            let part = slice(text, (at - line.start) as usize, (to - line.start) as usize);
            let part = self.office_line(node, at, part).await.trim().to_string();
            if !part.is_empty() {
                said.push(part);
            }
            at = to;
        }
        // A line of more runs than are asked for: the rest is said as it is.
        if at < end {
            let rest = slice(text, (at - line.start) as usize, (end - line.start) as usize);
            let rest = self.office_line(node, at, rest).await.trim().to_string();
            if !rest.is_empty() {
                said.push(rest);
            }
        }
        // What the line says after its indentation; nothing of it, nor of
        // its formatting: blank (its indentation is no text).
        let mut after = said.split_off(formatted);
        if formatted == 0 && after.is_empty() {
            after.push(self.msg(Message::Blank));
        }
        self.indent_tone(indent.tone, Some(node), arrival);
        self.say_line_text(line_indent::indented(said, indent.words, after), arrival);
    }
}
