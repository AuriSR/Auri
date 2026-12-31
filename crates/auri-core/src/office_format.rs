//! How text is formatted, said as NVDA's Document Formatting settings say
//! it: where the caret comes to text formatted otherwise than the text it
//! came from, only what changed and only what the settings ask for; and
//! all of it on request (NVDA+F). The formatting last said is kept for
//! the document, not for one paragraph: LibreOffice makes every paragraph
//! an object of its own, and NVDA, for which the document is one object,
//! says nothing new where a paragraph begins.

use super::*;
use auri_ax::{Alignment, DocumentPlace, LineSpacing, TextFormat, TextPosition};
use auri_i18n::{Align, Position};

#[derive(Default)]
pub(super) struct FormatState {
    /// The formatting last said, and of which document (or text).
    pub(super) last: Option<(NodeId, TextFormat)>,
    /// Where in which document the caret was last said to be.
    pub(super) place: Option<(NodeId, DocumentPlace)>,
}

/// A length in millimetres, in the centimetres NVDA says it in.
fn centimetres(mm: f32) -> f32 {
    mm / 10.0
}

impl<P: Provider> Core<P> {
    /// True when anything the settings ask for is read from the formatting.
    pub(in crate::core) fn formatting_wanted(&self) -> bool {
        let f = &self.cfg.formatting;
        f.font_name
            || f.font_size
            || f.font_attributes
            || f.superscripts
            || f.colors
            || f.style
            || f.spelling_errors
            || f.alignment
            || f.line_spacing
            || f.paragraph_indentation
            || f.links
    }

    /// The words for how `new` differs from `old` (NVDA's
    /// `getFormatFieldSpeech`), as far as the settings ask; without `old`,
    /// what `new` has that is not plain. `all` asks for everything NVDA+F
    /// reports, whatever the settings.
    pub(in crate::core) fn format_words(&self, old: Option<&TextFormat>, new: &TextFormat, all: bool) -> Vec<String> {
        let f = &self.cfg.formatting;
        let on = |setting: bool| all || setting;
        let changed = |a: &dyn Fn(&TextFormat) -> bool| old.is_none_or(a);
        let mut words = Vec::new();
        let mut say = |m: OfficeMessage| words.push(self.office_msg(m));
        if on(f.style) && changed(&|o| o.style != new.style) {
            if let Some(style) = &new.style {
                say(OfficeMessage::Style(style.clone()));
            }
        }
        if on(f.font_name) && changed(&|o| o.font != new.font) {
            if let Some(font) = &new.font {
                words.push(font.clone());
            }
        }
        let mut say = |m: OfficeMessage| words.push(self.office_msg(m));
        if on(f.font_size) && changed(&|o| o.size != new.size) {
            if let Some(size) = &new.size {
                say(OfficeMessage::FontSize(size.clone()));
            }
        }
        if on(f.colors) && changed(&|o| o.color != new.color || o.background != new.background) {
            let color = new.color.map(|c| self.color_name(c));
            let background = new.background.map(|c| self.color_name(c));
            match (color, background) {
                (Some(color), background) => say(OfficeMessage::Color { color, background }),
                (None, Some(background)) => say(OfficeMessage::Background(background)),
                (None, None) => {}
            }
        }
        if on(f.font_attributes) {
            // Without the formatting before, only what is on is said.
            let flag = |was: bool, now: bool| if old.is_some() { was != now } else { now };
            let o = old.cloned().unwrap_or_default();
            if flag(o.bold, new.bold) {
                say(OfficeMessage::Bold(new.bold));
            }
            if flag(o.italic, new.italic) {
                say(OfficeMessage::Italic(new.italic));
            }
            if flag(o.strikethrough, new.strikethrough) {
                say(OfficeMessage::Strikethrough(new.strikethrough));
            }
            if flag(o.underline, new.underline) {
                say(OfficeMessage::Underline(new.underline));
            }
        }
        if on(f.superscripts) && (old.map_or(new.position != TextPosition::Baseline, |o| o.position != new.position)) {
            say(OfficeMessage::Position(match new.position {
                TextPosition::Superscript => Position::Superscript,
                TextPosition::Subscript => Position::Subscript,
                TextPosition::Baseline => Position::Baseline,
            }));
        }
        if on(f.alignment) && changed(&|o| o.alignment != new.alignment) {
            if let Some(alignment) = new.alignment {
                say(OfficeMessage::Align(match alignment {
                    Alignment::Left => Align::Left,
                    Alignment::Center => Align::Center,
                    Alignment::Right => Align::Right,
                    Alignment::Justify => Align::Justify,
                }));
            }
        }
        if on(f.line_spacing) && changed(&|o| o.line_spacing != new.line_spacing) {
            match new.line_spacing {
                Some(LineSpacing::Proportional(p)) => say(OfficeMessage::LineSpacingPercent(p)),
                Some(LineSpacing::Points(p)) => say(OfficeMessage::LineSpacingPoints(format!("{p:.1}"))),
                None => {}
            }
        }
        if on(f.paragraph_indentation) {
            let cm = |v: Option<f32>| v.filter(|v| v.abs() >= 0.05).map(|v| self.office_msg(OfficeMessage::Centimetres(centimetres(v.abs()))));
            let differs = |a: Option<f32>, b: Option<f32>| (a.unwrap_or(0.0) - b.unwrap_or(0.0)).abs() >= 0.05;
            let o = old.cloned().unwrap_or_default();
            let first = old.is_none();
            if (first && cm(new.left_indent).is_some()) || (!first && differs(o.left_indent, new.left_indent)) {
                say(OfficeMessage::LeftIndent(cm(new.left_indent)));
            }
            if (first && cm(new.right_indent).is_some()) || (!first && differs(o.right_indent, new.right_indent)) {
                say(OfficeMessage::RightIndent(cm(new.right_indent)));
            }
            if (first && cm(new.first_line_indent).is_some()) || (!first && differs(o.first_line_indent, new.first_line_indent)) {
                // A first line that starts left of the others hangs.
                match new.first_line_indent {
                    Some(v) if v < -0.05 => say(OfficeMessage::HangingIndent(cm(Some(v)))),
                    Some(v) if v > 0.05 => say(OfficeMessage::FirstLineIndent(cm(Some(v)))),
                    _ if o.first_line_indent.is_some_and(|v| v < -0.05) => say(OfficeMessage::HangingIndent(None)),
                    _ => say(OfficeMessage::FirstLineIndent(None)),
                }
            }
        }
        if !all && f.links && old.map_or(new.link, |o| o.link != new.link) {
            say(if new.link { OfficeMessage::Link } else { OfficeMessage::OutOfLink });
        }
        if on(f.spelling_errors) && old.map_or(new.spelling_error, |o| o.spelling_error != new.spelling_error) {
            say(if new.spelling_error { OfficeMessage::SpellingError } else { OfficeMessage::OutOfSpellingError });
        }
        if on(f.spelling_errors) && old.map_or(new.grammar_error, |o| o.grammar_error != new.grammar_error) {
            say(if new.grammar_error { OfficeMessage::GrammarError } else { OfficeMessage::OutOfGrammarError });
        }
        words
    }

    /// What changed of the formatting at a place of a document since it was
    /// said last for that document, from formatting read there; and it is
    /// what was said last now.
    pub(in crate::core) fn formatting_came(&mut self, document: &NodeId, new: TextFormat) -> Vec<String> {
        let old = self.office.format.last.take().filter(|(d, _)| d == document).map(|(_, f)| f);
        // A document come to anew: what is not plain in what the caret came
        // to is said, as far as the settings ask (as NVDA says it when the
        // focus comes to a text); from here on, only what changes.
        let words = self.format_words(old.as_ref(), &new, false);
        self.office.format.last = Some((document.clone(), new));
        words
    }

    /// The same, where a key of browse mode went to something: that it is a
    /// link or a misspelled word is said by what it was looked for, and what
    /// was left on the way is not said.
    pub(in crate::core) fn formatting_of_found(&mut self, document: &NodeId, new: TextFormat) -> Vec<String> {
        let mut old = self.office.format.last.take().filter(|(d, _)| d == document).map(|(_, f)| f);
        if let Some(old) = old.as_mut() {
            (old.link, old.spelling_error, old.grammar_error) = (new.link, new.spelling_error, new.grammar_error);
        }
        let told = TextFormat { link: false, spelling_error: false, grammar_error: false, ..new.clone() };
        let words = self.format_words(old.as_ref(), if old.is_some() { &new } else { &told }, false);
        self.office.format.last = Some((document.clone(), new));
        words
    }

    /// The page and line the caret is now on, where they changed since the
    /// last time and the settings ask for them (NVDA's report pages and line
    /// numbers). A document come to anew is only noted.
    pub(in crate::core) fn place_came(&mut self, document: &NodeId, place: DocumentPlace) -> Vec<String> {
        let f = &self.cfg.formatting;
        let old = self.office.format.place.take().filter(|(d, _)| d == document).map(|(_, p)| p);
        let mut words = Vec::new();
        if let Some(old) = &old {
            if f.pages && place.page.is_some() && old.page != place.page {
                words.push(self.office_msg(OfficeMessage::Page(place.page.unwrap_or(1))));
            }
            if f.line_numbers && place.line.is_some() && (old.line != place.line || old.page != place.page) {
                words.push(self.office_msg(OfficeMessage::Line(place.line.unwrap_or(1))));
            }
        }
        self.office.format.place = Some((document.clone(), place));
        words
    }

    /// How text is formatted, spoken and on the display, as NVDA's `ui.message` has it.
    pub(in crate::core) fn say_formatting(&mut self, words: Presentation, at: Instant) {
        self.braille_result(&auri_rules::render_speech(&words, &self.lexicon));
        self.say_presented_result(words, Some(at));
    }

    /// NVDA+F: how the text at the caret is formatted, all of what NVDA
    /// reports then whatever the settings say, the indentation of the
    /// caret's line first. In a cell of a spreadsheet, of what it shows; in
    /// browse mode, of the text the reading is at.
    pub(in crate::core) async fn read_formatting(&mut self, at: Instant) {
        let reading = self.browse.at.clone().filter(|_| self.in_browse_mode());
        let indentation = if reading.is_some() { Vec::new() } else { self.caret_indentation_words().await };
        let place = match self.text.as_ref() {
            Some(t) if !t.marked => Some((t.node.clone(), t.caret)),
            _ => self.tracker.focus.clone().map(|f| (f, 0)),
        };
        let (node, format) = match (reading, place) {
            (Some(at), _) => (Some(at.piece.node.clone()), self.document_format(&at).await),
            (None, Some((node, caret))) => {
                let format = braille::format_if_any(self.provider.text_format(&node, caret).await);
                (Some(node), format)
            }
            (None, None) => (None, Ok(None)),
        };
        let Ok(format) = format else { return self.unread(node) };
        let words = format.map(|f| self.format_words(None, &f, true)).unwrap_or_default();
        if indentation.is_empty() && words.is_empty() {
            return self.say_result(&self.office_msg(OfficeMessage::NoFormatting), Some(at));
        }
        // The indentation set apart by a pause, the formatting after it.
        self.say_formatting(line_indent::indented(Vec::new(), indentation, words), at);
    }

    /// The name of a color, as NVDA names it.
    fn color_name(&self, rgb: auri_ax::Rgb) -> String {
        auri_i18n::color_name(self.cfg.language, rgb)
    }
}
