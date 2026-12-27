//! The tests of what the agent's tools are done with.

use super::*;
use auri_core::RecognizedWord;

fn word(text: &str, x: i32, y: i32, width: i32) -> RecognizedWord {
    RecognizedWord { text: text.into(), rect: Rect::new(x, y, width, 20) }
}

#[test]
fn a_recognized_line_is_told_with_the_point_of_its_middle_in_the_picture() {
    let lines = [vec![word("Start", 100, 200, 60), word("game", 170, 200, 50)], vec![word(" ", 0, 0, 5)]];
    // As large as the window: the middle of the line.
    assert_eq!(lines_of(&lines, 1.0), [Line { text: "Start game".into(), x: 160, y: 210 }]);
    // A picture half as large: the point in the picture, not in the window.
    assert_eq!(lines_of(&lines, 2.0), [Line { text: "Start game".into(), x: 80, y: 105 }]);
    // The buttons of a row are far apart: each is told with its own middle.
    let row = [vec![word("OK", 100, 400, 30), word("Cancel", 300, 400, 70), word("all", 380, 400, 30)]];
    assert_eq!(lines_of(&row, 1.0), [Line { text: "OK".into(), x: 115, y: 410 }, Line { text: "Cancel all".into(), x: 355, y: 410 }]);
}

#[test]
fn an_object_is_listed_as_auri_told_it_and_named_in_results_without_quotes_of_its_own() {
    let object = AgentObject {
        node: auri_ax::NodeId { app: ":1.7".into(), path: "/a".into(), generation: 0 },
        depth: 300,
        role: "button".into(),
        name: "Say \"hi\"".into(),
        value: None,
        states: vec!["focused".into()],
        secret: false,
        rect: None,
        focused: true,
    };
    let listed = element(&object);
    assert_eq!((listed.depth, listed.role.as_str(), listed.states.len()), (u8::MAX, "button", 1));
    assert!(!named(&object)[1..named(&object).len() - 10].contains('"'), "{}", named(&object));
}
