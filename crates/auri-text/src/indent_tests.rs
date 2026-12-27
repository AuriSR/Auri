//! NVDA's indentation, against the cases its code gives (worked examples
//! of its `getIndentationSpeech` and system tests).

use super::*;

#[test]
fn indentation_is_the_white_space_a_line_begins_with_and_nothing_after() {
    assert_eq!(indentation("    foo"), "    ");
    assert_eq!(indentation("\tfoo  bar  "), "\t", "white space after the first character is the text's");
    assert_eq!(indentation("foo"), "");
    assert_eq!(indentation(""), "");
    // A line of white space only is all indentation; the line break ends it.
    assert_eq!(indentation("    "), "    ");
    assert_eq!(indentation("    \n"), "    ");
    assert_eq!(indentation("\t\r\n"), "\t");
    // A form feed and a vertical tab are content.
    assert_eq!(indentation("  \u{c}x"), "  ");
    assert_eq!(indentation("\u{b}  x"), "");
    // Every other white space is indentation, as Python's \s has it.
    for c in ['\u{a0}', '\u{1680}', '\u{2003}', '\u{200a}', '\u{2028}', '\u{2029}', '\u{202f}', '\u{205f}', '\u{3000}', '\u{1c}', '\u{1f}', '\u{85}']
    {
        assert!(is_indentation(c), "{:#x}", c as u32);
    }
    for c in ['\r', '\n', '\u{b}', '\u{c}', '\u{200b}', '\u{feff}', '\u{180e}', 'a', '\u{fffc}'] {
        assert!(!is_indentation(c), "{:#x}", c as u32);
    }
    // Written as it is: an NBSP stays one.
    assert_eq!(indentation("\u{a0}\u{a0}x"), "\u{a0}\u{a0}");
}

#[test]
fn an_object_in_the_indentation_does_not_end_it_and_both_sides_add_up() {
    assert_eq!(indentation("  \u{fffc}  foo"), "    ");
    assert_eq!(indentation("\u{fffc}\tfoo"), "\t");
    assert!(matches!(indentation("  foo"), Cow::Borrowed(_)), "nothing made when no object is in it");
}

#[test]
fn a_blank_line_is_one_of_line_breaks_only_not_one_of_spaces() {
    assert!(is_blank_line(""));
    assert!(is_blank_line("\n"));
    assert!(is_blank_line("\r\n"));
    assert!(is_blank_line("\u{fffc}"), "only an object: no text");
    assert!(!is_blank_line("    "));
    assert!(!is_blank_line("    \n"));
    assert!(!is_blank_line("\t"));
    assert!(!is_blank_line("\u{c}"), "a form feed is not blank");
    assert!(!is_blank_line("def foo"));
}

#[test]
fn indentation_is_said_run_by_run_of_one_character() {
    assert_eq!(runs(""), []);
    assert_eq!(runs(" "), [(' ', 1)]);
    assert_eq!(runs("    "), [(' ', 4)]);
    assert_eq!(runs("\t"), [('\t', 1)]);
    assert_eq!(runs("\t\t"), [('\t', 2)]);
    assert_eq!(runs("  \t  "), [(' ', 2), ('\t', 1), (' ', 2)]);
    assert_eq!(runs("\t    "), [('\t', 1), (' ', 4)]);
    assert_eq!(runs("    \t"), [(' ', 4), ('\t', 1)]);
    // NBSP is a space when it is said, and joins the spaces around it.
    assert_eq!(runs("\u{a0}\u{a0}"), [(' ', 2)]);
    assert_eq!(runs(" \u{a0} "), [(' ', 3)]);
    assert_eq!(runs("  \u{2003}"), [(' ', 2), ('\u{2003}', 1)]);
    assert_eq!(runs(&" ".repeat(73)), [(' ', 73)]);
}

#[test]
fn a_tab_is_four_quarter_tones_and_every_other_character_one() {
    assert_eq!(quarter_tones(""), 0);
    assert_eq!(quarter_tones(" "), 1);
    assert_eq!(quarter_tones("    "), 4);
    assert_eq!(quarter_tones("\t"), 4);
    assert_eq!(quarter_tones("\t\t"), 8);
    assert_eq!(quarter_tones("  \t  "), 8);
    assert_eq!(quarter_tones("\u{a0}\u{a0}"), 2);
    assert_eq!(quarter_tones(" \u{a0} "), 3);
    assert_eq!(quarter_tones("\u{2003}\u{3000}"), 2, "a character without a name still raises the tone");
    assert_eq!(quarter_tones(&"\t".repeat(18)), 72);
}

#[test]
fn the_tone_rises_a_quarter_tone_a_space_from_220_hz_up_to_72() {
    let hz = |n: usize| pitch(n).map(|p| (p * 1000.0).round() / 1000.0);
    // NVDA's pitches: 220 · 2^(n/24).
    for (n, expected) in [
        (0, 220.0),
        (1, 226.446),
        (2, 233.082),
        (3, 239.912),
        (4, 246.942),
        (8, 277.183),
        (12, 311.127),
        (16, 349.228),
        (20, 391.995),
        (24, 440.0),
        (36, 622.254),
        (48, 880.0),
        (60, 1244.508),
        (72, 1760.0),
    ] {
        assert_eq!(hz(n), Some(expected), "{n} quarter tones");
    }
    assert_eq!(pitch(73), None, "deeper than 72: no tone, words instead");
    assert_eq!(pitch(quarter_tones(&"\t".repeat(19))), None);
    assert_eq!(pitch(quarter_tones(&" ".repeat(72))), Some(1760.0));
}
