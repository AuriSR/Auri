//! A pause between the pieces of what is said (NVDA's chunks of speech):
//! written as two spaces, no comma, and where the part after it starts.
use auri_ax::Role;
use auri_rules::{render_spoken, Fragment, Lexicon, Presentation, Spoken};

fn spoken(fragments: Vec<Fragment>) -> Spoken {
    render_spoken(&Presentation { fragments }, &Lexicon::default())
}

fn message(text: &str) -> Fragment {
    Fragment::Message(text.into())
}

#[test]
fn a_pause_sets_the_piece_after_it_apart_with_no_comma() {
    let said = spoken(vec![message("tab"), Fragment::Pause, message("hello")]);
    assert_eq!((said.text.as_str(), said.breaks), ("tab  hello", vec![5]));
    // Each run of an indentation apart, after the words before them joined as ever.
    let said = spoken(vec![message("line 3"), message("2 space"), Fragment::Pause, message("tab"), Fragment::Pause, message("Two")]);
    assert_eq!((said.text.as_str(), said.breaks), ("line 3, 2 space  tab  Two", vec![17, 22]));
}

#[test]
fn a_pause_with_nothing_before_or_after_it_is_nothing() {
    let said = spoken(vec![Fragment::Pause, message("4 space"), Fragment::Pause]);
    assert_eq!((said.text.as_str(), said.breaks), ("4 space", vec![]));
    let said = spoken(vec![message("a"), message("b")]);
    assert_eq!((said.text.as_str(), said.breaks), ("a, b", vec![]));
}

#[test]
fn the_part_after_a_pause_keeps_its_language_and_its_place_after_the_subject() {
    let said = spoken(vec![
        Fragment::Name("Notes".into()),
        Fragment::Role(Role::Entry),
        message("tab"),
        Fragment::Pause,
        Fragment::Language(Some("de".into())),
        Fragment::Value("Welt".into()),
        Fragment::Language(None),
    ]);
    assert_eq!(said.text, "Notes, edit, tab  Welt");
    assert_eq!(said.breaks, [18]);
    assert_eq!(said.languages, [(18..22, "de".to_string())]);
}
