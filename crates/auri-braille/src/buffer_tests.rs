//! The window over the regions, as NVDA moves it, in computer braille so
//! that a cell is a character and the text shown is what is checked.
use super::*;

fn region(text: &str, tag: u32) -> Region<u32> {
    Region::new(text, tag)
}

fn buffer(size: usize, regions: Vec<Region<u32>>) -> Buffer<u32> {
    let mut b = Buffer::new(size, Options::default());
    b.set(regions, &Translator::computer_braille());
    b
}

#[test]
fn the_window_breaks_at_a_space_and_moves_a_window_at_a_time() {
    let mut b = buffer(10, vec![region("one two three four five", 0)]);
    assert_eq!(b.window_text(), "one two ");
    assert!(b.forward());
    assert_eq!(b.window_text(), "three four");
    assert!(b.forward());
    assert_eq!(b.window_text(), " five");
    assert!(!b.forward(), "at the end, the next line is the region's to give");
    assert!(b.back());
    assert_eq!(b.window_text(), "three four");
    assert!(b.back());
    assert_eq!(b.window_text(), "one two ");
    assert!(!b.back());
    // A word longer than the display is cut, and shown to go on.
    let mut b = buffer(4, vec![region("abcdefgh", 0)]);
    assert_eq!((b.window_text().as_str(), b.window().0[3]), ("abc", CONTINUATION_SHAPE));
    assert!(b.forward());
    assert_eq!(b.window_text(), "def");
    assert!(b.forward());
    assert_eq!(b.window_text(), "gh");
    assert!(b.back());
    assert_eq!(b.window_text(), "def");
}

#[test]
fn the_focus_is_at_the_left_filled_back_with_its_context_as_far_as_what_changed() {
    let regions = || vec![region("Notes wnd ", 1), region("Save dlg ", 2), region("OK btn", 3)];
    // The focus held at the left: only it, the context before it a pan back.
    let mut held = regions();
    held[2].hard_left = true;
    let mut b = buffer(20, held);
    b.focus(2);
    assert_eq!(b.window_text(), "OK btn");
    assert!(b.back());
    assert_eq!(b.window_text(), "Notes wnd Save dlg ");
    // The dialog is new: it is held at the left, the focus after it.
    let mut changed = regions();
    changed[1].hard_left = true;
    let mut b = buffer(20, changed);
    b.focus(2);
    assert_eq!(b.window_text(), "Save dlg OK btn");
    // Nothing held: filled as far back as there is room.
    let mut b = Buffer::new(20, Options { hold_changed_context: false, ..Options::default() });
    b.set(regions(), &Translator::computer_braille());
    b.focus(2);
    assert_eq!(b.window_text(), "wnd Save dlg OK btn");
    b.resize(40);
    b.focus(2);
    assert_eq!(b.window_text(), "Notes wnd Save dlg OK btn");
}

#[test]
fn the_cursor_and_the_selection_are_shown_and_brought_into_the_window() {
    let mut line = region("first second third", 9);
    line.cursor = Some(14);
    line.selection = Some(6..12);
    let mut b = buffer(10, vec![region("Name edt ", 1), line]);
    b.focus(1);
    b.scroll_to_cursor(1);
    assert_eq!(b.window_text(), "third");
    assert_eq!(b.window().1, Some(1));
    b.back();
    assert_eq!(b.window_text(), "second ");
    let (cells, cursor) = b.window();
    assert_eq!(cursor, None);
    assert!(cells[..6].iter().all(|c| c & SELECTION_SHAPE == SELECTION_SHAPE));
    assert_eq!(cells[6] & SELECTION_SHAPE, 0);
    // The cursor after the last character is shown there.
    let mut end = region("ab", 0);
    end.cursor = Some(2);
    let b = buffer(10, vec![end]);
    assert_eq!(b.window().1, Some(2));
}

#[test]
fn a_routing_key_gives_the_region_and_the_character_it_is_over() {
    let mut b = buffer(20, vec![region("Name edt ", 1), region("hello", 2)]);
    b.focus(0);
    assert_eq!(b.route(0), Some(Routed { region: 0, tag: &1, char: 0 }));
    assert_eq!(b.route(11), Some(Routed { region: 1, tag: &2, char: 2 }));
    assert_eq!(b.route(14), Some(Routed { region: 1, tag: &2, char: 4 }), "past the text: its last character, as NVDA's");
    assert_eq!(buffer(20, Vec::new()).route(3), None, "no text at all");
}

#[test]
fn a_line_that_is_not_the_first_hides_the_regions_before_it() {
    let mut line = region("second line", 2);
    line.hides_previous = true;
    line.cursor = Some(0);
    let mut b = buffer(20, vec![region("Notes edt ", 1), line]);
    b.focus(1);
    assert_eq!(b.window_text(), "second line");
    assert_eq!(b.route(0).map(|r| r.region), Some(1));
    assert_eq!(b.window().1, Some(0));
}

#[test]
fn a_contracted_region_maps_its_cells_back_to_its_characters() {
    if !std::path::Path::new("/usr/share/liblouis/tables/en-ueb-g2.ctb").exists() {
        return;
    }
    let mut b = Buffer::new(40, Options::default());
    b.set(vec![region("about the blind", 0)], &Translator::new("en-ueb-g2.ctb"));
    // "about" is two cells, "the" one.
    assert_eq!(crate::translate::unicode(&b.window().0[..7]), "⠁⠃⠀⠮⠀⠃⠇");
    assert_eq!(b.route(3).map(|r| r.char), Some(6));
    assert_eq!(b.window_text(), "about the blind");
}

#[test]
fn a_display_of_several_rows_shows_the_window_row_after_row_each_broken_at_a_space() {
    let dots = |text: &str| Translator::computer_braille().translate(text, None, false).dots;
    // Two rows of ten.
    let mut b = Buffer::new(20, Options::default()).with_columns(10);
    let mut line = region("one two three four five six", 0);
    line.cursor = Some(10);
    b.set(vec![line], &Translator::computer_braille());
    assert_eq!(b.window_text(), "one two three four");
    let (cells, cursor) = b.window();
    assert_eq!(cells.len(), 20);
    // "one two " and then "three four": each row filled to its end with blank cells.
    assert_eq!(cells[..10], dots("one two   "));
    assert_eq!(cells[10..], dots("three four"));
    // The cursor (on the h of three) is on the second row, and so is a routing key over it.
    assert_eq!(cursor, Some(12));
    assert_eq!(b.route(12).map(|r| r.char), Some(10));
    // Past the text of the first row, a routing key is over its last character, as NVDA's.
    assert_eq!(b.route(9).map(|r| r.char), Some(7));
    assert!(b.forward());
    assert_eq!(b.window_text(), " five six");
    assert!(b.back());
    assert_eq!(b.window_text(), "one two three four");
}

#[test]
fn a_word_cut_at_the_edge_has_a_mark_where_the_user_wants_words_cut_and_marked() {
    let of = |wrap| {
        let mut b = Buffer::new(10, Options { wrap, ..Options::default() });
        b.set(vec![region("one two three four", 0)], &Translator::computer_braille());
        b
    };
    let mut marked = of(Wrap::Mark);
    let (cells, _) = marked.window();
    assert_eq!(marked.window_text(), "one two t");
    assert_eq!(cells[9], CONTINUATION_SHAPE);
    assert!(marked.forward());
    assert_eq!(marked.window_text(), "hree four");
    let mut cut = of(Wrap::Off);
    assert_eq!(cut.window_text(), "one two th");
    assert!(cut.forward());
    assert_eq!(cut.window_text(), "ree four");
}

#[test]
fn a_word_that_does_not_fit_is_divided_between_its_syllables_where_the_user_wants_that() {
    let of = |text: &str, size: usize, wrap| {
        let mut line = region(text, 0);
        line.language = Language::of("en");
        let mut b = Buffer::new(size, Options { wrap, ..Options::default() });
        b.set(vec![line], &Translator::computer_braille());
        b
    };
    let mut b = of("an extensive (extensive) x", 10, Wrap::Syllable);
    // "ex-ten-sive": as many syllables as fit beside the mark.
    assert_eq!((b.window_text().as_str(), b.window().0[8], b.window().0[9]), ("an exten", CONTINUATION_SHAPE, 0));
    assert!(b.forward());
    assert_eq!((b.window_text().as_str(), b.window().0[8]), ("sive (ex", CONTINUATION_SHAPE));
    assert!(b.forward());
    assert_eq!(b.window_text(), "tensive) x");
    assert!(!b.forward());
    // Back, the same windows.
    assert!(b.back());
    assert_eq!(b.window_text(), "sive (ex");
    assert!(b.back());
    assert_eq!(b.window_text(), "an exten");
    // A key over the mark is over the character before it.
    let b = of("an extensive", 10, Wrap::Syllable);
    assert_eq!(b.route(8).map(|r| r.char), Some(7));
    // In a language without patterns, and with words kept whole, it goes to the next window.
    assert_eq!(of("an extensive", 10, Wrap::Word).window_text(), "an ");
    let mut line = region("an extensive", 0);
    line.language = Language::of("en");
    line.foreign = vec![(3..12, None)];
    let mut b = Buffer::new(10, Options { wrap: Wrap::Syllable, ..Options::default() });
    b.set(vec![line], &Translator::computer_braille());
    assert_eq!(b.window_text(), "an ");
}

#[test]
fn the_end_of_a_selection_that_moves_is_brought_into_the_window() {
    for (at_end, shown) in [(true, "third"), (false, "first ")] {
        let mut line = region("first second third", 0);
        line.selection = Some(0..18);
        line.selection_moves_at_end = at_end;
        let mut b = buffer(10, vec![line]);
        b.scroll_to_cursor(0);
        assert_eq!(b.window_text(), shown);
    }
}
