//! Tests of how the text of a piece is put together.

use super::*;

fn run(text: &str) -> (String, Vec<usize>) {
    let raw: Vec<char> = text.chars().collect();
    let (out, map) = regular(&raw, &[]);
    (out.into_iter().collect(), map)
}

fn object(n: u32) -> NodeId {
    NodeId { app: ":1.1".into(), path: format!("/o/{n}").into(), generation: 0 }
}

fn words(text: &str) -> Raw {
    Raw { chars: text.chars().collect(), ..Raw::default() }
}

fn text_of(raw: &Raw) -> String {
    raw.chars.iter().collect()
}

#[test]
fn white_space_becomes_regular_and_places_follow() {
    let (text, map) = run("  Read \t the\u{a0}manual  ");
    assert_eq!(text, "Read the manual");
    // "manual" starts at character 13 of the input and at 9 of the text.
    assert_eq!(map[13], 9);
    assert_eq!(*map.last().unwrap(), 15);
}

#[test]
fn lines_the_application_breaks_stay_broken_and_blank_lines_stay() {
    let (text, map) = run("one \n\n two\nthree\n");
    assert_eq!(text, "one\n\ntwo\nthree");
    // The blanks around the breaks are gone; each break is a character.
    assert_eq!(map, [0, 1, 2, 3, 3, 4, 5, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 14]);
    // Blank lines before the first words, after the last, and alone.
    assert_eq!(run("\none").0, "\none");
    assert_eq!(run("one\n\n").0, "one\n\n");
    assert_eq!(run(" \n ").0, "\n");
    assert_eq!(run("  ").0, "");
}

#[test]
fn a_block_inside_a_link_is_a_line_of_it() {
    let block = |text: &str| Some(Raw { block: true, ..words(text) });
    // <a><h3>Title</h3><p>What it is</p> more</a>
    let raw = assemble("\u{fffc}\u{fffc} more", false, [(Some(object(1)), block("Title")), (Some(object(2)), block("What it is"))]);
    let (text, map) = regular(&raw.chars, &raw.edges);
    assert_eq!(text.iter().collect::<String>(), "Title\nWhat it is\nmore");
    let places = placed(raw.inside.clone(), &map, raw.chars.len());
    assert_eq!(places.iter().map(|(a, b, ..)| (*a, *b)).collect::<Vec<_>>(), [(0, 6), (6, 17)]);
    // A character of the text is found again in what the application has;
    // the end of a line around a block is where the next character is.
    assert_eq!(raw_index(&raw.chars, &map, 6, text.len()), 5);
    assert_eq!(raw_index(&raw.chars, &map, 5, text.len()), 5);
    // Two blocks one inside the other, one that ends in a break, an empty
    // one: no line without anything in it but the one the page breaks.
    let inner = assemble("\u{fffc}", false, [(Some(object(3)), block("One\n"))]);
    let raw = assemble("\u{fffc}\u{fffc}\ntwo", false, [(Some(object(1)), Some(Raw { block: true, ..inner })), (Some(object(2)), block(""))]);
    assert_eq!(regular(&raw.chars, &raw.edges).0.iter().collect::<String>(), "One\n\ntwo");
}

#[test]
fn objects_stand_where_their_placeholders_are() {
    let raw = assemble("Read \u{fffc} and \u{fffc}.", false, [(Some(object(1)), Some(words("the manual"))), (Some(object(2)), Some(words("ask")))]);
    assert_eq!(text_of(&raw), "Read the manual and ask.");
    assert_eq!(raw.inside, [(5, 15, object(1), None, 0), (20, 23, object(2), None, 0)]);
    assert!(!raw.cut);
}

#[test]
fn what_is_inside_an_object_inside_moves_with_it_and_so_does_its_role() {
    // The role asked while the text was put together goes with each object.
    let mut link = Raw { role: Some(raw::LINK), ..words("see the note") };
    link.inside.push((8, 12, object(2), Some(raw::IMAGE), 0));
    let raw = assemble("So \u{fffc}", false, [(Some(object(1)), Some(link))]);
    assert_eq!(raw.inside, [(3, 15, object(1), Some(raw::LINK), 1), (11, 15, object(2), Some(raw::IMAGE), 0)]);
}

#[test]
fn an_object_the_application_did_not_answer_for_leaves_the_piece_unanswered() {
    let silent = Raw { failed: Some(AxError::Unresponsive), ..Raw::default() };
    let raw = assemble("a\u{fffc}b\u{fffc}", false, [(Some(object(1)), Some(words("X"))), (Some(object(2)), Some(silent))]);
    assert_eq!(raw.failed, Some(AxError::Unresponsive));
    assert_eq!(assemble("a\u{fffc}", false, [(Some(object(1)), Some(words("X")))]).failed, None);
}

#[test]
fn an_object_that_is_not_handed_out_is_passed_over() {
    let raw = assemble("a\u{fffc}b\u{fffc}c", false, [(None, None), (Some(object(2)), Some(words("X")))]);
    assert_eq!(text_of(&raw), "abXc");
    assert_eq!(raw.inside, [(2, 3, object(2), None, 0)]);
    assert!(!raw.cut);
}

#[test]
fn an_object_that_is_gone_is_left_out_and_an_unanswered_one_is_not_passed_over() {
    let placed = || vec![(0, 4, object(1), Some(raw::LINK), 0), (5, 9, object(2), Some(raw::IMAGE), 0), (10, 12, object(3), None, 0)];
    let told = vec![(Ok(raw::LINK), Ok(StateSet::default())), (Ok(raw::IMAGE), Ok(StateSet::default())), (Err(AxError::Gone), Err(AxError::Gone))];
    let inline = inline_of(placed(), told).expect("answered");
    assert_eq!(inline.iter().map(|i| i.role).collect::<Vec<_>>(), [Role::Link, Role::Image]);
    let told = vec![
        (Ok(raw::LINK), Ok(StateSet::default())),
        (Ok(raw::IMAGE), Err(AxError::Unresponsive)),
        (Ok(raw::IMAGE), Ok(StateSet::default())),
    ];
    assert_eq!(inline_of(placed(), told), Err(AxError::Unresponsive));
}

#[test]
fn text_that_is_not_whole_says_so() {
    // The text was longer than what was read of it.
    assert!(assemble("abc", true, []).cut);
    // More objects than are looked at: it ends before the first hole.
    let raw = assemble("a\u{fffc}b\u{fffc}c", false, [(Some(object(1)), Some(words("X")))]);
    assert_eq!(text_of(&raw), "aXb");
    assert!(raw.cut);
    // What is cut inside is cut.
    let inner = Raw { cut: true, ..words("X") };
    assert!(assemble("\u{fffc}", false, [(Some(object(1)), Some(inner))]).cut);
    // Longer than a piece may be.
    let long = "x".repeat(MAX_PIECE_CHARS + 10);
    let raw = assemble(&long, false, []);
    assert_eq!(raw.chars.len(), MAX_PIECE_CHARS);
    assert!(raw.cut);
}

#[test]
fn places_follow_the_white_space_and_empty_ones_go() {
    // "  \u{fffc}  word": an object of nothing but spaces, then a word.
    let raw = assemble("\u{fffc} \u{fffc}", false, [(Some(object(1)), Some(words("  "))), (Some(object(2)), Some(words(" word ")))]);
    let (text, map) = regular(&raw.chars, &raw.edges);
    assert_eq!(text.iter().collect::<String>(), "word");
    assert_eq!(placed(raw.inside, &map, raw.chars.len()), [(0, 4, object(2), None, 0)]);
}

#[test]
fn what_keeps_a_place_without_text_or_name() {
    // A control anywhere, the bar of a loading page and a password field among them.
    for role in [raw::CHECK_BOX, raw::PUSH_BUTTON, raw::SLIDER, raw::PROGRESS_BAR, raw::PASSWORD_TEXT] {
        assert!(keeps_a_place(role, false) && keeps_a_place(role, true));
    }
    // A link and a picture only in a line without words, where each was read by itself.
    for role in [raw::LINK, raw::IMAGE, raw::MENU_ITEM] {
        assert!(keeps_a_place(role, true) && !keeps_a_place(role, false));
    }
    // What is no control and says nothing by what it is keeps none.
    assert!(!keeps_a_place(raw::SECTION, true) && !keeps_a_place(raw::STATIC, true));
    assert!(is_blank(&[]) && is_blank(&[' ', '\u{a0}', '\n']) && !is_blank(&[OBJECT_CHAR]) && !is_blank(&['a']));
}

#[test]
fn an_object_that_reads_as_nothing_is_still_one_character_of_the_text_around_it() {
    let piece = object(9);
    let nothing = || Some(Raw::default());
    // What is chosen, the list it is chosen from (not read), and a mark.
    let raw = assemble("June\u{fffc}!", false, [(Some(object(1)), nothing())]);
    assert_eq!(text_of(&raw), "June!");
    let own = |raw: &Raw, at: usize, towards_end: bool| own_offset(&raw.inside, &piece, at, true, towards_end);
    assert_eq!(own(&raw, 3, false), (piece.clone(), 3));
    assert_eq!(own(&raw, 4, false), (piece.clone(), 5));
    // A range that ends before it does not take it in; one that ends after the mark does.
    assert_eq!(own(&raw, 4, true), (piece.clone(), 4));
    assert_eq!(own(&raw, 5, true), (piece.clone(), 6));
    // Right after an object that reads.
    let raw = assemble("\u{fffc}\u{fffc}!", false, [(Some(object(1)), Some(words("Kon"))), (Some(object(2)), nothing())]);
    assert_eq!(text_of(&raw), "Kon!");
    assert_eq!(own(&raw, 1, false), (object(1), 1));
    assert_eq!(own(&raw, 3, false), (piece.clone(), 2));
    // One at the end of an object inside is a character of that object, not of what is around it.
    let inner = assemble("x\u{fffc}", false, [(Some(object(2)), nothing())]);
    let raw = assemble("a\u{fffc}b", false, [(Some(object(1)), Some(inner))]);
    assert_eq!(text_of(&raw), "axb");
    assert_eq!(own(&raw, 2, false), (piece.clone(), 2));
}

#[test]
fn the_end_of_a_text_is_past_the_blank_lines_that_were_kept() {
    let end = |raw: &str| {
        let raw: Vec<char> = raw.chars().collect();
        let (text, map) = regular(&raw, &[]);
        raw_index(&raw, &map, text.len(), text.len())
    };
    // Kept: the blank lines after the last words, and those alone.
    assert_eq!(end("one\n\n"), 5);
    assert_eq!(end("one \n\n  "), 6);
    assert_eq!(end("\n"), 1);
    assert_eq!(end(" \n "), 2);
    // Left out: the one break that ends the last line, and blanks.
    assert_eq!(end("one\n"), 3);
    assert_eq!(end("one  "), 3);
    assert_eq!(end("  "), 0);
}
