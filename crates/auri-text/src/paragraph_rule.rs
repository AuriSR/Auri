//! What makes a paragraph a paragraph of text: NVDA's rule for its text
//! paragraph navigation (P), `DEFAULT_TEXT_PARAGRAPH_REGEX` of its default
//! configuration, written out by hand because the expression looks behind
//! and ahead, which Rust's regular expressions do not.
//!
//! NVDA's expression has three alternatives, and a paragraph is text when
//! any of them is found anywhere in it:
//!
//! 1. a letter before (a word character that is no digit), an optional
//!    closing quote or bracket, one to three periods or ellipses, an
//!    optional closing quote or bracket, any number of references in the
//!    manner of Wikipedia ("[3]"), and then a blank, a line break or the end;
//! 2. a question mark or an exclamation mark;
//! 3. one of the full-width marks of Chinese and Japanese: ．！？：；
//!
//! NVDA's expression runs under Python, whose word characters are letters,
//! numbers and the underscore, and whose digits are the decimal digits. The
//! digits here are every numeric character: a period after a superscript
//! number or a fraction does not end a sentence here, where it does in NVDA.

/// Closing quotes and brackets that may stand on either side of the period.
fn is_quote(c: char) -> bool {
    matches!(c, '"' | '”' | '»' | ')')
}

/// What may follow the end of a sentence: a blank, a line break, the end.
fn ends_sentence(next: Option<&char>) -> bool {
    next.is_none_or(|c| matches!(c, '\r' | '\n' | ' ' | '\u{a0}'))
}

/// A word character that is no digit, as NVDA's look behind asks.
fn is_letter_before(c: char) -> bool {
    (c.is_alphanumeric() || c == '_') && !c.is_numeric()
}

/// The length of the references in the manner of Wikipedia at the start of
/// `text` ("[3][12]"): as many as there are, whole ones only.
fn references(text: &[char]) -> usize {
    let mut at = 0;
    while text.get(at) == Some(&'[') {
        let digits = text[at + 1..].iter().take_while(|c| c.is_numeric()).count();
        if digits == 0 || text.get(at + 1 + digits) != Some(&']') {
            break;
        }
        at += digits + 2;
    }
    at
}

/// True when a sentence ends at `start`, which follows a letter: NVDA's
/// first alternative, with every way its optional parts may be taken.
fn sentence_ends_at(text: &[char], start: usize) -> bool {
    let opening = if text.get(start).is_some_and(|c| is_quote(*c)) { vec![1, 0] } else { vec![0] };
    for quote in opening {
        let periods = text[start + quote..].iter().take(3).take_while(|c| matches!(c, '.' | '…')).count();
        for count in (1..=periods).rev() {
            let after = start + quote + count;
            let closing = if text.get(after).is_some_and(|c| is_quote(*c)) { vec![1, 0] } else { vec![0] };
            for quote in closing {
                let rest = after + quote;
                // More references than are there can never be taken, and fewer
                // leave a bracket next, which ends no sentence.
                let end = rest + references(&text[rest..]);
                if ends_sentence(text.get(end)) {
                    return true;
                }
            }
        }
    }
    false
}

/// True when `text` is a paragraph of text by NVDA's rule: it has the end of
/// a sentence in it.
pub fn is_text_paragraph(text: &[char]) -> bool {
    text.iter().enumerate().any(|(i, c)| {
        matches!(c, '?' | '!' | '．' | '！' | '？' | '：' | '；') || (i > 0 && is_letter_before(text[i - 1]) && sentence_ends_at(text, i))
    })
}

#[cfg(test)]
mod tests {
    use super::is_text_paragraph;

    fn text(s: &str) -> bool {
        is_text_paragraph(&s.chars().collect::<Vec<_>>())
    }

    #[test]
    fn the_paragraphs_of_nvdas_own_test_that_are_no_text() {
        for s in ["Header", "Liberal MP: 1904–1908", ".", "…", "5.", "test....", "a.b", ""] {
            assert!(!text(s), "{s}");
        }
    }

    #[test]
    fn the_paragraphs_of_nvdas_own_test_that_are_text() {
        for s in [
            "Hello, world!",
            "He replied, \"That's wonderful.\"",
            "He replied, \"That's wonderful\".",
            "He replied, \"That's wonderful.\"[4]",
            "Предложение по-русски.",
            "我不会说中文！",
            "Bye-bye, world!",
        ] {
            assert!(text(s), "{s}");
        }
    }

    #[test]
    fn a_sentence_ends_before_a_blank_a_line_break_or_the_end() {
        assert!(text("Auri reads the screen. It speaks."));
        assert!(text("One line.\nAnother"));
        assert!(text("Wait\u{a0}… then.\u{a0}more"));
        assert!(text("It ended..."));
        assert!(text("It ended… "));
        assert!(!text("example.com"));
        assert!(!text("Version 2.5"));
        assert!(!text("Too many dots.... here"));
    }

    #[test]
    fn quotes_brackets_and_references_may_stand_around_the_period() {
        assert!(text("(as he said.) Then"));
        assert!(text("«Fin»."));
        assert!(text("Churchill.[3][12] More"));
        assert!(!text("Churchill.[3]x"));
        assert!(!text("Churchill.[a] More"));
        assert!(!text("Churchill.[3"));
    }

    #[test]
    fn question_and_exclamation_marks_and_the_full_width_marks_need_nothing_else() {
        assert!(text("Really?"));
        assert!(text("1?"));
        assert!(text("x!y"));
        for mark in ['．', '！', '？', '：', '；'] {
            assert!(text(&format!("2{mark}3")), "{mark}");
        }
        assert!(!text("Ratio: 3:4; done"));
    }

    #[test]
    fn the_word_before_the_period_is_a_letter_not_a_digit_or_a_mark() {
        assert!(text("snake_case."));
        assert!(!text("2026."));
        assert!(!text("- ."));
    }
}
