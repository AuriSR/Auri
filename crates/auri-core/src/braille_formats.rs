//! How text stands out on a display (NVDA's "Formatting display" and its
//! marks of spelling errors): bold, italic and underlined text with the
//! signs of the braille table, or a mark where it starts and ends, such as
//! "⣋⠃⣙" and "⣋⡃⣙" for bold. How a line is formatted is asked for once,
//! until its text or its formatting changes, and only while the user wants it.

use super::super::*;
use super::document::Shown;
use auri_braille::Emphasis;
use auri_control::FormattingDisplay;
use auri_text::Range;

/// The most runs of formatting a line is asked for; the rest of it is shown as it is.
const MOST_RUNS: usize = 32;
/// How long a line or a paragraph may be asked about: it is shown without its formatting rather than late.
const WITHIN: Duration = Duration::from_millis(60);
/// Around the letters of a mark (NVDA's `FormatTagDelimiter`).
const MARK_STARTS: char = '⣋';
const MARK_ENDS: char = '⣙';
/// The dot that makes the letter of what starts that of what ends.
const DOT_7: u32 = 0x40;

/// What of the text stands out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Look {
    bold: bool,
    italic: bool,
    underline: bool,
    strikethrough: bool,
    misspelt: bool,
    ungrammatical: bool,
}

/// The parts of a text that stand out, in its characters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Looks(Vec<(Range, Look)>);

impl Looks {
    fn push(&mut self, range: Range, look: Look) {
        if range.start < range.end && look != Look::default() {
            self.0.push((range, look));
        }
    }

    pub(super) fn at(&self, offset: usize) -> Look {
        self.0.iter().find(|(range, _)| (range.start..range.end).contains(&offset)).map_or(Look::default(), |(_, look)| *look)
    }
}

/// The formatting of the line of the focus last asked for: of which text, from which offset, and what it was.
pub(super) type LineLooks = (NodeId, i32, String, Looks);

impl<P: Provider> Core<P> {
    /// Whether anything of how text is formatted is shown.
    fn braille_formats_wanted(&self) -> bool {
        self.cfg.braille.formatting_display != FormattingDisplay::Off || self.cfg.braille.spelling_errors
    }

    /// How the line of the focus is formatted, as far as the user wants it shown.
    pub(super) async fn braille_line_looks(&mut self, node: &NodeId, start: i32, text: &str) -> Looks {
        if !self.braille_formats_wanted() || text.trim().is_empty() {
            return Looks::default();
        }
        if let Some((.., looks)) = self.braille.looks.as_ref().filter(|(of, from, was, _)| of == node && *from == start && was == text) {
            return looks.clone();
        }
        let (fonts, errors) = (self.cfg.braille.formatting_display != FormattingDisplay::Off, self.cfg.braille.spelling_errors);
        let end = start + text.chars().count() as i32;
        let mut looks = Looks::default();
        let ask = async {
            let mut at = start;
            for _ in 0..MOST_RUNS {
                if at >= end {
                    break;
                }
                let Ok(format) = self.provider.text_format(node, at).await else { break };
                let to = if format.end > at { format.end.min(end) } else { end };
                let look = Look {
                    bold: fonts && format.bold,
                    italic: fonts && format.italic,
                    underline: fonts && format.underline,
                    strikethrough: fonts && format.strikethrough,
                    misspelt: errors && format.spelling_error,
                    ungrammatical: errors && format.grammar_error,
                };
                looks.push(Range { start: (at - start) as usize, end: (to - start) as usize }, look);
                at = to;
            }
        };
        let _ = tokio::time::timeout(WITHIN, ask).await;
        self.braille.looks = Some((node.clone(), start, text.to_string(), looks.clone()));
        looks
    }

    /// How the piece of a document shown is formatted, asked for when
    /// another is shown. Browsers say nothing of errors there.
    pub(super) async fn braille_find_piece_looks(&mut self, piece: Option<&Arc<doc::Loaded>>) {
        let Some(piece) = piece.filter(|_| self.cfg.braille.formatting_display != FormattingDisplay::Off) else {
            self.braille.piece_looks = None;
            return;
        };
        if self.braille.piece_looks.as_ref().is_some_and(|(of, _)| Arc::ptr_eq(of, piece)) {
            return;
        }
        let runs = tokio::time::timeout(WITHIN, self.runs_of(piece)).await.ok().and_then(Result::ok).unwrap_or_default();
        let mut looks = Looks::default();
        for run in runs {
            let style = &run.style;
            let look =
                Look { bold: style.bold, italic: style.italic, underline: style.underline, strikethrough: style.strikethrough, ..Look::default() };
            looks.push(Range { start: run.start, end: run.end }, look);
        }
        self.braille.piece_looks = Some((piece.clone(), looks));
    }

    /// The formatting shown may be another now, with the same text.
    pub(in crate::core) fn braille_formatting_changed(&mut self) {
        self.braille.looks = None;
    }

    /// The mark between text that looks like `old` and text that looks like `new`; nothing where marks are not shown.
    pub(super) fn look_mark(&self, old: Look, new: Look) -> String {
        let tags = self.cfg.braille.formatting_display == FormattingDisplay::Tags;
        let changes = [
            (tags, old.bold, new.bold),
            (tags, old.italic, new.italic),
            (tags, old.underline, new.underline),
            (tags, old.strikethrough, new.strikethrough),
            (true, old.misspelt, new.misspelt),
            (true, old.ungrammatical, new.ungrammatical),
        ];
        let mut mark = String::new();
        let letters = auri_rules::braille_format_letters(&self.lexicon);
        for ((_, was, _), letter) in changes.into_iter().zip(letters).filter(|((shown, was, is), _)| *shown && was != is) {
            let ends = |c: char| char::from_u32(c as u32 | DOT_7).unwrap_or(c);
            mark.extend(letter.chars().map(|c| if was { ends(c) } else { c }));
        }
        if mark.is_empty() {
            return mark;
        }
        format!("{MARK_STARTS}{mark}{MARK_ENDS}")
    }

    /// What stands out of the characters shown, where the table has signs for it.
    pub(super) fn emphasis_of(&self, chars: &[Shown], looks: &Looks) -> Vec<(std::ops::Range<usize>, Emphasis)> {
        if self.cfg.braille.formatting_display != FormattingDisplay::Liblouis || looks.0.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<(std::ops::Range<usize>, Emphasis)> = Vec::new();
        for emphasis in [Emphasis::Bold, Emphasis::Italic, Emphasis::Underline] {
            let is = |look: Look| match emphasis {
                Emphasis::Bold => look.bold,
                Emphasis::Italic => look.italic,
                Emphasis::Underline => look.underline,
            };
            let mut from = None;
            for (at, shown) in chars.iter().enumerate() {
                let stands_out = !shown.label && is(looks.at(shown.offset));
                match (stands_out, from) {
                    (true, None) => from = Some(at),
                    (false, Some(start)) => {
                        out.push((start..at, emphasis));
                        from = None;
                    }
                    _ => {}
                }
            }
            out.extend(from.map(|start| (start..chars.len(), emphasis)));
        }
        out
    }
}
