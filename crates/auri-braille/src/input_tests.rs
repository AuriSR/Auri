use super::*;

fn installed() -> bool {
    std::path::Path::new("/usr/share/liblouis/tables/en-ueb-g2.ctb").exists()
}

const FIELD: Context = Context { text: true, protected: false, speak_typed: true };
const PAGE: Context = Context { text: false, protected: false, speak_typed: true };

// The cells of en-ueb: a, b, h, i, t, g, r, the number sign, the capital sign.
const A: u8 = 0x01;
const B: u8 = 0x03;
const H: u8 = 0x13;
const I: u8 = 0x0A;
const T: u8 = 0x1E;
const G: u8 = 0x1B;
const R: u8 = 0x17;
const NUMBER: u8 = 0x3C;
const CAPITAL: u8 = 0x20;

fn typed(text: &str) -> Action {
    Action::Type { text: text.into(), echo: true }
}

fn press(key: &str, modifiers: &[Modifier]) -> Action {
    Action::Press { key: key.into(), modifiers: modifiers.to_vec() }
}

fn input(table: &str) -> Input {
    Input::new(BackTranslator::new(table))
}

#[test]
fn uncontracted_cells_type_their_characters_at_once() {
    if !installed() {
        return;
    }
    let now = Instant::now();
    let mut i = input("en-ueb-g1.ctb");
    assert_eq!(i.cell(H, &FIELD, now), [typed("h")]);
    assert_eq!(i.cell(I, &FIELD, now), [typed("i")]);
    // A capital sign makes nothing yet: it is said by its dots and shown at the cursor.
    assert_eq!(i.cell(CAPITAL, &FIELD, now), [Action::SayDots(CAPITAL)]);
    assert_eq!(i.untranslated(false), (vec![CAPITAL], 1));
    assert_eq!(i.cell(A, &FIELD, now), [typed("A")]);
    assert_eq!(i.untranslated(false), (vec![], 0));
    assert_eq!(i.cell(0, &FIELD, now), [typed(" ")]);
    assert!(!i.pending());
    assert_eq!(dot_numbers(CAPITAL), "6");
    assert_eq!(dot_numbers(NUMBER), "3 4 5 6");
}

#[test]
fn a_contracted_word_is_typed_when_it_ends_and_guessed_meanwhile() {
    if !installed() {
        return;
    }
    let now = Instant::now();
    let mut i = input("en-ueb-g2.ctb");
    assert_eq!(i.cell(T, &FIELD, now), [Action::SayGuess("t".into())]);
    assert_eq!(i.cell(G, &FIELD, now), [Action::SayGuess("g".into())]);
    // A word that goes on is read letter by letter (NVDA's "alw" says a, l, w).
    assert_eq!(i.cell(R, &FIELD, now), [Action::SayGuess("r".into())]);
    assert_eq!(i.untranslated(false).0, [T, G, R]);
    assert_eq!(i.cell(0, &FIELD, now), [Action::Type { text: "together ".into(), echo: false }]);
    assert!(!i.pending());
    // Hidden: stars, and the cells shown full.
    let hidden = Context { protected: true, ..FIELD };
    assert_eq!(i.cell(T, &hidden, now), [Action::SayProtected]);
    assert_eq!(i.untranslated(true).0, [0xFF]);
}

#[test]
fn where_nothing_is_typed_into_a_character_is_a_key() {
    if !installed() {
        return;
    }
    let now = Instant::now();
    // Browse mode's letters: H moves by heading.
    let mut i = input("en-ueb-g2.ctb");
    assert_eq!(i.cell(H, &PAGE, now), [press("h", &[])]);
    assert!(!i.pending());
    // With Control held for it, a shortcut, in a field too; the modifier goes with it.
    assert_eq!(i.toggle(&[Modifier::Control], &FIELD, now), [Action::Modifier(Modifier::Control, true)]);
    assert_eq!(i.cell(A, &FIELD, now), [press("a", &[Modifier::Control])]);
    assert!(i.modifiers().is_empty());
    // Toggled twice: let go.
    i.toggle(&[Modifier::Alt, Modifier::Shift], &FIELD, now);
    assert_eq!(i.toggle(&[Modifier::Alt], &FIELD, now), [Action::Modifier(Modifier::Alt, false)]);
    assert_eq!(i.modifiers().iter().copied().collect::<Vec<_>>(), [Modifier::Shift]);
    // Modifiers the display holds for a cell are for that cell only; with the space bar alone, a shortcut with Space.
    let mut i = input("en-ueb-g1.ctb");
    assert_eq!(i.cell_with(B, &[Modifier::Alt], &FIELD, now), [press("b", &[Modifier::Alt])]);
    assert_eq!(i.cell_with(0, &[Modifier::Control], &FIELD, now), [press("space", &[Modifier::Control])]);
    assert!(i.modifiers().is_empty());
}

#[test]
fn erasing_takes_back_a_character_or_a_cell() {
    if !installed() {
        return;
    }
    let now = Instant::now();
    let mut i = input("en-ueb-g1.ctb");
    i.cell(NUMBER, &FIELD, now);
    assert_eq!(i.cell(A, &FIELD, now), [typed("1")]);
    // The digit goes with Backspace, and the number sign shows again.
    assert_eq!(i.erase(&FIELD, Some('1'), now), [press("backspace", &[])]);
    assert_eq!(i.untranslated(false), (vec![NUMBER], 1));
    // The number sign was only a cell: its dots are said, nothing is pressed.
    assert_eq!(i.erase(&FIELD, None, now), [Action::SayDots(NUMBER)]);
    assert!(!i.pending());
    // Nothing typed: Backspace.
    assert_eq!(i.erase(&FIELD, Some('x'), now), [press("backspace", &[])]);
    // The caret moved since: what was typed is dropped.
    i.cell(NUMBER, &FIELD, now);
    i.cell(A, &FIELD, now);
    assert_eq!(i.erase(&FIELD, Some('z'), now), [press("backspace", &[])]);
    assert!(!i.pending());
}

#[test]
fn enter_and_translate_end_the_word() {
    if !installed() {
        return;
    }
    let now = Instant::now();
    let mut i = input("en-ueb-g2.ctb");
    i.cell(T, &FIELD, now);
    i.cell(G, &FIELD, now);
    i.cell(R, &FIELD, now);
    assert_eq!(i.enter(&FIELD, now), [Action::Type { text: "together".into(), echo: false }, press("enter", &[])]);
    i.cell(B, &FIELD, now);
    assert_eq!(i.translate(&FIELD, now), [Action::Type { text: "but".into(), echo: false }]);
    assert!(!i.pending());
}

#[test]
fn a_caret_moved_by_another_drops_what_was_typed_and_not_one_moved_by_typing() {
    if !installed() {
        return;
    }
    let now = Instant::now();
    let mut i = input("en-ueb-g1.ctb");
    i.cell(NUMBER, &FIELD, now);
    i.cell(A, &FIELD, now);
    i.cell(NUMBER, &FIELD, now);
    i.caret_moved(now + Duration::from_millis(100));
    assert!(i.pending(), "the caret moved because a digit was typed");
    i.caret_moved(now + Duration::from_secs(1));
    assert!(!i.pending());
    i.cell(NUMBER, &FIELD, now);
    i.focus_moved();
    assert!(!i.pending());
}

#[test]
fn a_contracted_word_typed_moves_the_caret_after_the_next_word_was_begun() {
    if !installed() {
        return;
    }
    let now = Instant::now();
    let mut i = input("en-ueb-g2.ctb");
    i.cell(B, &FIELD, now);
    i.cell(0, &FIELD, now);
    i.cell(T, &FIELD, now);
    i.caret_moved(now + Duration::from_millis(50));
    assert!(i.pending(), "the caret moved because the word before was typed");
    i.cell(G, &FIELD, now);
    i.cell(R, &FIELD, now);
    assert!(matches!(&i.translate(&FIELD, now)[..], [Action::Type { text, .. }] if text == "together"));
    // The focus elsewhere meanwhile: the caret there moved by itself.
    i.cell(T, &FIELD, now);
    i.focus_moved();
    i.cell(G, &FIELD, now);
    i.caret_moved(now + Duration::from_millis(50));
    assert!(!i.pending());
}
