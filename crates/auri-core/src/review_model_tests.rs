use super::*;

fn node(n: u32) -> NodeId {
    NodeId::new(":1.1", format!("/n/{n}"), 0)
}

fn name(n: u32, text: &str, rect: (i32, i32, i32, i32)) -> Piece {
    Piece {
        node: node(n),
        role: Role::Label,
        kind: Kind::Name,
        chars: text.chars().collect(),
        rect: Rect::new(rect.0, rect.1, rect.2, rect.3),
        row: 0,
        exact: false,
    }
}

fn text(n: u32, start: i32, text: &str, row: u32, rect: (i32, i32, i32, i32)) -> Piece {
    let end = start + text.chars().count() as i32 + 1;
    Piece { kind: Kind::Text { start, end }, row, exact: true, ..name(n, text, rect) }
}

fn model(pieces: Vec<Piece>) -> Model {
    Model { root: node(0), root_rect: None, lines: cluster(pieces), partial: false, parents: HashMap::new() }
}

fn lines(m: &Model) -> Vec<String> {
    m.lines.iter().map(Line::text).collect()
}

#[test]
fn pieces_that_overlap_with_close_middles_are_one_line_from_left_to_right() {
    // A label and a taller button beside it, found in the other order; a third thing lower down.
    let m = model(vec![name(2, "Save", (100, 8, 60, 30)), name(1, "Name:", (10, 12, 50, 20)), name(3, "Status", (10, 60, 50, 20))]);
    assert_eq!(lines(&m), ["Name: Save", "Status"]);
}

#[test]
fn pieces_whose_middles_are_far_apart_are_two_lines_even_when_they_overlap() {
    // A tall panel name beside a small label at its top: they overlap, but their middles are 40 pixels apart.
    let m = model(vec![name(1, "Options", (0, 0, 80, 100)), name(2, "Fast", (100, 0, 40, 20))]);
    assert_eq!(lines(&m), ["Options", "Fast"]);
    // Exactly five pixels apart is still one line; six is not.
    assert_eq!(lines(&model(vec![name(1, "a", (0, 0, 10, 20)), name(2, "b", (20, 5, 10, 20))])), ["a b"]);
    assert_eq!(lines(&model(vec![name(1, "a", (0, 0, 10, 20)), name(2, "b", (20, 6, 10, 20))])), ["a", "b"]);
}

#[test]
fn two_lines_of_one_object_are_never_one_line_and_a_scroll_bar_stands_alone() {
    // Lines of text without places of their own: thin bands in the object's rectangle.
    let bands = (0..4).map(|i| Piece { exact: false, ..text(1, i * 4, &format!("l{i}"), i as u32, (0, i, 100, 1)) }).collect();
    assert_eq!(lines(&model(bands)), ["l0", "l1", "l2", "l3"]);
    let bar = Piece { role: Role::ScrollBar, kind: Kind::Value, ..name(2, "scroll bar 40", (200, 0, 10, 100)) };
    assert_eq!(lines(&model(vec![name(1, "text", (0, 40, 100, 20)), bar])), ["text", "scroll bar 40"]);
}

#[test]
fn a_word_is_a_run_of_characters_with_the_white_space_after_it() {
    let words = |t: &str| name(1, t, (0, 0, 1, 1)).words();
    assert_eq!(words("foo bar,  baz"), [(0, 4), (4, 6), (10, 3)]);
    assert_eq!(words("  lead"), [(2, 4)], "white space at the start belongs to no word");
    assert_eq!(words("   "), [(0, 3)], "a piece without a word is one word");
    assert_eq!(words(""), [(0, 0)]);
}

fn two_lines() -> Model {
    model(vec![text(1, 0, "$ echo hi", 0, (0, 0, 90, 10)), text(1, 10, "hi", 1, (0, 10, 20, 10)), name(2, "Close", (0, 40, 50, 20))])
}

#[test]
fn movement_by_word_and_character_crosses_pieces_and_lines_and_stops_at_the_edges() {
    let m = two_lines();
    let mut at = m.home();
    let mut words = vec![m.word_text(at)];
    while let Some(next) = m.next_word(at) {
        at = next;
        words.push(m.word_text(at));
    }
    assert_eq!(words, ["$ ", "echo ", "hi", "hi", "Close"]);
    assert_eq!(m.next_word(at), None, "nothing after the last word");
    assert_eq!(m.next_line(at), None);
    // Backwards by character from the first character of the last line: the last character of the line before.
    let back = m.previous_character(Position { line: 2, ..Default::default() }).unwrap();
    assert_eq!((back.line, m.character(back)), (1, Some('i')));
    assert_eq!(m.previous_character(m.home()), None);
    assert_eq!(m.previous_word(m.home()), None);
    assert_eq!(m.previous_line(m.home()), None);
    // The end of a line and of the window are their last characters.
    assert_eq!(m.character(m.line_end(m.home())), Some('i'));
    assert_eq!(m.character(m.end()), Some('e'));
    assert_eq!(m.line_text(m.end()), "Close");
}

#[test]
fn a_position_knows_its_place_in_the_text_of_its_object() {
    let m = two_lines();
    let echo = m.next_word(m.home()).unwrap();
    assert_eq!(m.text_offset(Position { character: 2, ..echo }), Some(4));
    assert_eq!(m.text_offset(m.end()), None, "a name is no text");
    assert!(m.holds(echo) && !m.holds(Position { word: 9, ..echo }) && !m.holds(Position { line: 7, ..Default::default() }));
}

#[test]
fn the_caret_of_an_object_is_found_in_the_piece_and_the_word_it_is_in() {
    let m = two_lines();
    // Offset 4 is the "h" of "echo" in the first line.
    let at = m.locate(&node(1), Some(4)).unwrap();
    assert_eq!((at.line, m.word_text(at), m.character(at)), (0, "echo ".to_string(), Some('h')));
    // Offset 11 is in the second line; one after all the text is in its last word.
    assert_eq!(m.locate(&node(1), Some(11)).map(|p| (p.line, m.character(p))), Some((1, Some('i'))));
    assert_eq!(m.locate(&node(1), Some(99)).map(|p| p.line), Some(1));
    assert_eq!(m.locate(&node(2), None).map(|p| p.line), Some(2));
    assert_eq!(m.locate(&node(9), None), None);
}

#[test]
fn an_object_that_shows_nothing_itself_is_found_through_what_is_around_it() {
    let mut m = two_lines();
    // 5 is inside 2 (a label inside the button); 6 holds 1.
    m.parents.insert(node(5), node(2));
    m.parents.insert(node(1), node(6));
    assert_eq!(m.locate(&node(5), None).map(|p| p.line), Some(2), "through what it is inside of");
    assert_eq!(m.locate(&node(6), None).map(|p| p.line), Some(0), "through what is inside it");
}

#[test]
fn above_and_below_keep_the_column() {
    // Ten pixels a character: "world" starts at x 60 in the first line.
    let m = model(vec![
        text(1, 0, "hello world", 0, (0, 0, 110, 10)),
        text(1, 12, "ab cd efgh ij", 1, (0, 10, 130, 10)),
        text(1, 26, "x", 2, (0, 20, 10, 10)),
    ]);
    let world = m.next_word(m.home()).unwrap();
    let below = m.vertically(world, true).unwrap();
    assert_eq!((below.line, m.word_text(below), m.character(below)), (1, "efgh ".to_string(), Some('e')));
    // A shorter line: its last character.
    let last = m.vertically(below, true).unwrap();
    assert_eq!((last.line, m.character(last)), (2, Some('x')));
    assert_eq!(m.vertically(last, true), None);
    assert_eq!(m.vertically(world, false), None);
    assert_eq!(m.vertically(below, false).map(|p| m.word_text(p)), Some("world".to_string()));
}

#[test]
fn a_line_is_mapped_back_to_its_pieces() {
    let m = model(vec![name(1, "ab", (0, 0, 20, 10)), name(2, "cd ef", (30, 0, 50, 10))]);
    let (chars, places) = m.line_map(0);
    assert_eq!(chars.iter().collect::<String>(), "ab cd ef");
    assert_eq!(places[2], None);
    assert_eq!(places[6], Some((1, 3)));
    assert_eq!(m.word_text(m.place_of(0, 1, 3)), "ef");
    assert_eq!(m.word_text(m.place_of(0, 1, 1)), "cd ");
    // A character inside a word is that character, not the start of its word.
    assert_eq!(m.character(m.place_of(0, 1, 1)), Some('d'));
    assert_eq!(m.place_of(0, 1, 4).character, 1);
}

#[test]
fn a_character_of_a_text_is_found_wherever_its_line_went() {
    // The text scrolled by one line: what was the first line is gone, the others moved up.
    let m = model(vec![text(1, 10, "hi there", 0, (0, 0, 80, 10)), text(1, 19, "$ ", 1, (0, 10, 20, 10))]);
    let at = m.showing(&node(1), 13).unwrap();
    assert_eq!((at.line, m.word_text(at), m.character(at)), (0, "there".to_string(), Some('t')));
    assert_eq!(m.showing(&node(1), 19).map(|p| p.line), Some(1));
    assert_eq!(m.showing(&node(1), 2), None, "a line no longer shown");
    assert_eq!(m.showing(&node(2), 13), None);
}

#[test]
fn the_character_nearest_a_point_is_on_its_line_and_in_its_piece() {
    let m = model(vec![text(1, 0, "Name:", 0, (10, 10, 50, 20)), text(2, 0, "Ada Lovelace", 0, (70, 10, 120, 20)), text(3, 0, "Save", 0, (10, 100, 40, 20))]);
    // In "Ada Lovelace": each character 10 pixels wide, the fifth is the L.
    let at = m.nearest(115, 15).unwrap();
    assert_eq!((at.line, at.piece), (0, 1));
    assert_eq!(m.character(at), Some('L'));
    // Between the lines: the nearest one; left of everything: the first character.
    let at = m.nearest(0, 90).unwrap();
    assert_eq!((at.line, at.piece, m.character(at)), (1, 0, Some('S')));
    // Past the end of a piece: its last character.
    assert_eq!(m.character(m.nearest(400, 12).unwrap()), Some('e'));
    assert!(model(Vec::new()).nearest(0, 0).is_none());
}

#[test]
fn the_text_between_two_places_holds_both_characters_whichever_comes_first() {
    let m = model(vec![name(1, "Name:", (10, 12, 50, 20)), text(2, 0, "Ada Lovelace", 0, (70, 12, 120, 20)), text(3, 0, "born 1815", 0, (10, 60, 90, 20))]);
    // From the "L" of Lovelace to the "1" of 1815, and back.
    let lovelace = m.place_of(0, 1, 4);
    let year = m.place_of(1, 0, 5);
    assert_eq!(m.text_between(lovelace, year), "Lovelace\nborn 1");
    assert_eq!(m.text_between(year, lovelace), "Lovelace\nborn 1");
    // One character; a whole line with the label beside the text.
    assert_eq!(m.text_between(lovelace, lovelace), "L");
    assert_eq!(m.text_between(m.home(), m.line_end(m.home())), "Name: Ada Lovelace");
}
