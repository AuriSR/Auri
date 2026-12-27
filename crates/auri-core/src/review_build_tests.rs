//! Tests of what is left out of a picture of a window as said twice, and of
//! looking at a window: what is found in which order, the bounds of the
//! look, and an application that does not answer.
use super::*;
use auri_ax::OBJECT_CHAR;
use auri_testkit::MockProvider;

const APP: &str = ":1.1";

fn node(n: u32) -> NodeId {
    NodeId::new(APP, format!("/n/{n}"), 0)
}

/// An object of the mock at a place in its window.
fn put(p: &MockProvider, n: u32, parent: u32, role: Role, name: &str, rect: (i32, i32, i32, i32)) -> NodeId {
    let id = p.add(node(n), Some(&node(parent)), role, name, &[]);
    p.set_rect(&id, rect.0, rect.1, rect.2, rect.3);
    id
}

/// Text of an object of the mock, with places for its lines.
fn write(p: &MockProvider, id: &NodeId, text: &str) {
    p.set_text(id, text, 0);
    p.lay_out_text(id, 20, 8);
}

async fn picture(p: &MockProvider, root: u32) -> Result<Model, AxError> {
    let (lexicon, settings) = (Lexicon::default(), Settings::default());
    build(p, &node(root), &Wording { lexicon: &lexicon, settings: &settings }).await
}

/// Every piece of a picture, line by line: whose it is, what it is, where it is and what it says.
fn drawn(model: &Model) -> Vec<Vec<String>> {
    let piece = |p: &Piece| {
        let kind = match p.kind {
            Kind::Text { start, end } => format!("text {start}..{end} row {}{}", p.row, if p.exact { " exact" } else { "" }),
            Kind::Name => "name".to_string(),
            Kind::State => "state".to_string(),
            Kind::Value => "value".to_string(),
        };
        let r = p.rect;
        format!("{} {kind} at {},{} {}x{} [{}]", p.node.path.trim_start_matches("/n/"), r.x, r.y, r.width, r.height, p.text())
    };
    model.lines.iter().map(|line| line.pieces.iter().map(piece).collect()).collect()
}

/// A window of 400 by 300 that holds containers inside containers, text of
/// every kind, and things that are not on screen. Some objects answer more
/// slowly than the ones after them.
fn editor(p: &MockProvider) {
    p.add(node(1), None, Role::Application, "App", &[]);
    put(p, 2, 1, Role::Window, "Editor", (0, 0, 400, 300));
    // Labels in one place, some of them one and two panels deep: they are
    // read in the order they are found in. A panel is the one without a name.
    let stack = [(10, 2, ""), (11, 10, "a"), (12, 10, "b"), (13, 10, ""), (14, 13, "c"), (15, 13, "d"), (16, 13, ""), (17, 16, "e")];
    for (n, parent, name) in stack.into_iter().chain([(18, 13, "f"), (19, 13, "g"), (20, 13, "h"), (21, 10, "i"), (22, 10, "j"), (23, 10, "k")]) {
        let (role, rect) = if name.is_empty() { (Role::Panel, (0, 20, 400, 20)) } else { (Role::Label, (10, 20, 20, 18)) };
        put(p, n, parent, role, name, rect);
    }
    // A group named after its six buttons, in their order.
    put(p, 30, 2, Role::Panel, "one two three four five six", (0, 45, 400, 20));
    for (i, name) in ["one", "two", "three", "four", "five", "six"].into_iter().enumerate() {
        put(p, 31 + i as u32, 30, Role::Button, name, (60 * i as i32, 45, 50, 20));
    }
    // Text that says where its lines are, and text that does not.
    let placed = put(p, 40, 2, Role::Text, "", (10, 70, 200, 60));
    p.update(&placed, |s| s.states = s.states.with(State::MultiLine));
    write(p, &placed, "first line\nsecond line\nthird");
    let unplaced = put(p, 41, 2, Role::Text, "", (10, 135, 200, 40));
    p.update(&unplaced, |s| s.states = s.states.with(State::MultiLine));
    p.set_text(&unplaced, "alpha\nbeta", 0);
    // A labelled field of one line, and beside it text with a link standing in it.
    let label = put(p, 50, 2, Role::Label, "Name:", (10, 180, 50, 20));
    let entry = put(p, 51, 2, Role::Entry, "Name:", (70, 180, 200, 20));
    p.update(&entry, |s| s.states = s.states.with(State::Focusable).with(State::Editable));
    p.set_label_for(&label, &entry);
    p.set_text(&entry, "Ada Lovelace", 4);
    let around = put(p, 90, 2, Role::Text, "", (280, 180, 110, 20));
    write(p, &around, &format!("see {OBJECT_CHAR} here"));
    put(p, 91, 90, Role::Link, "docs", (312, 180, 8, 20));
    // A check box that stands for the label inside it; a paragraph whose six parts say all it says.
    let check = put(p, 60, 2, Role::CheckBox, "Wrap", (10, 205, 150, 20));
    p.update(&check, |s| s.states = s.states.with(State::Focusable).with(State::Checked));
    put(p, 61, 60, Role::Label, "Wrap", (30, 205, 120, 20));
    let paragraph = put(p, 80, 2, Role::Paragraph, "", (220, 205, 170, 20));
    write(p, &paragraph, "p q r s t u");
    for (i, part) in ["p ", "q ", "r ", "s ", "t ", "u"].into_iter().enumerate() {
        let id = put(p, 81 + i as u32, 80, Role::Text, "", (220 + 16 * i as i32, 205, 16, 20));
        write(p, &id, part);
    }
    // What is not showing, and what lies below the window.
    let hidden = put(p, 62, 2, Role::Label, "Hidden", (10, 230, 50, 10));
    p.update(&hidden, |s| s.states = s.states.without(State::Showing));
    put(p, 63, 2, Role::Label, "Far below", (10, 500, 50, 20));
    // A long text scrolled by fifty lines in a pane that shows three of them.
    let pane = put(p, 70, 2, Role::Panel, "", (0, 230, 400, 60));
    p.set_clips(&pane);
    let long = put(p, 71, 70, Role::Text, "", (0, 230, 400, 4000));
    write(p, &long, &(0..200).map(|i| format!("line {i}\n")).collect::<String>());
    p.scroll_text(&long, 50);
    for (n, milliseconds) in [(11, 6), (14, 5), (16, 4), (31, 3), (40, 2), (10, 1)] {
        p.set_delay(&node(n), Duration::from_millis(milliseconds));
    }
}

#[tokio::test(start_paused = true)]
async fn a_window_of_containers_in_containers_and_text_gives_its_pieces_in_the_order_of_the_window() {
    let p = MockProvider::new();
    editor(&p);
    let Ok(model) = picture(&p, 2).await else { panic!("the window was not looked at") };
    let label = |n: u32, name: &str| format!("{n} name at 10,20 20x18 [{name}]");
    let button = |n: u32, x: i32, name: &str| format!("{n} name at {x},45 50x20 [{name}]");
    let part = |n: u32, x: i32, text: &str| format!("{n} text 0..{} row 1 exact at {x},205 {}x20 [{text}]", text.len(), 8 * text.len());
    let expected = [
        vec!["2 name at 0,0 400x300 [Editor]".to_string()],
        "abcdefghijk".chars().zip([11, 12, 14, 15, 17, 18, 19, 20, 21, 22, 23]).map(|(name, n)| label(n, &name.to_string())).collect(),
        ["one", "two", "three", "four", "five", "six"].into_iter().zip(0..).map(|(name, i)| button(31 + i as u32, 60 * i, name)).collect(),
        vec!["40 text 0..11 row 1 exact at 10,70 80x20 [first line]".to_string()],
        vec!["40 text 11..23 row 2 exact at 10,90 88x20 [second line]".to_string()],
        vec!["40 text 23..28 row 3 exact at 10,110 40x20 [third]".to_string()],
        vec!["41 text 0..6 row 0 at 10,135 200x20 [alpha]".to_string()],
        vec!["41 text 6..10 row 1 at 10,155 200x20 [beta]".to_string()],
        vec![
            "50 name at 10,180 50x20 [Name:]".to_string(),
            "51 text 0..12 row 0 at 70,180 200x20 [Ada Lovelace]".to_string(),
            "90 text 0..4 row 1 exact at 280,180 32x20 [see ]".to_string(),
            "91 name at 312,180 8x20 [docs]".to_string(),
            "90 text 5..10 row 1 exact at 320,180 40x20 [ here]".to_string(),
        ],
        ["60 state at 10,205 150x20 [checked]".to_string(), "60 name at 10,205 150x20 [Wrap]".to_string()]
            .into_iter()
            .chain(["p ", "q ", "r ", "s ", "t ", "u"].into_iter().zip(0..).map(|(text, i)| part(81 + i as u32, 220 + 16 * i, text)))
            .collect(),
        vec!["71 text 390..398 row 2 exact at 0,230 56x20 [line 50]".to_string()],
        vec!["71 text 398..406 row 3 exact at 0,250 56x20 [line 51]".to_string()],
        vec!["71 text 406..414 row 4 exact at 0,270 56x20 [line 52]".to_string()],
    ];
    assert_eq!(drawn(&model), expected);
    assert!(!model.partial);
    // What each object is inside of, for all that were asked about and those that were not on screen.
    assert_eq!(model.parents.len(), 39);
    for (inside, of) in [(17, 16), (16, 13), (13, 10), (10, 2), (91, 90), (86, 80), (71, 70), (62, 2), (63, 2)] {
        assert_eq!(model.parents.get(&node(inside)), Some(&node(of)));
    }
    assert_eq!(model.parents.get(&node(61)), None, "what is inside a control that stands for it is not looked at");
    assert_eq!(p.outline_calls(), 40, "each object once");
}

#[tokio::test(start_paused = true)]
async fn an_object_with_more_inside_it_than_may_be_looked_at_is_asked_for_no_more_than_that() {
    let p = MockProvider::new();
    p.add(node(1), None, Role::Application, "App", &[]);
    put(&p, 2, 1, Role::Window, "", (0, 0, 400, 300));
    put(&p, 3, 2, Role::Panel, "", (0, 0, 400, 300));
    for n in 0..MAX_NODES as u32 + 200 {
        put(&p, 10 + n, 3, Role::Label, &format!("item {n}"), (0, (n as i32 % 15) * 20, 50, 18));
    }
    let Ok(model) = picture(&p, 2).await else { panic!("the window was not looked at") };
    assert!(model.partial);
    // The window, the panel, and labels until the bound is reached: the last
    // of them are fewer than are asked at once.
    assert_eq!((MAX_NODES - 2) % AT_ONCE, 2);
    assert_eq!(p.outline_calls(), MAX_NODES as u64);
    let shown: Vec<String> = model.lines.iter().flat_map(|l| &l.pieces).map(Piece::text).collect();
    assert_eq!(shown.len(), MAX_NODES - 2);
    assert!(shown.contains(&format!("item {}", MAX_NODES - 3)) && !shown.contains(&format!("item {}", MAX_NODES - 2)), "the first of them");
}

#[tokio::test(start_paused = true)]
async fn an_application_that_does_not_answer_ends_the_look_where_it_is_come_to() {
    const OTHER: &str = ":1.2";
    let p = MockProvider::new();
    p.add(node(1), None, Role::Application, "App", &[]);
    put(&p, 2, 1, Role::Window, "Host", (0, 0, 400, 300));
    // A panel of three labels, then what another application shows in the window, then a label.
    put(&p, 3, 2, Role::Panel, "", (0, 0, 400, 100));
    for n in 4..7 {
        put(&p, n, 3, Role::Label, "inside", (0, 20 * n as i32, 50, 18));
    }
    let plug = p.add(NodeId::new(OTHER, "/n/7", 0), Some(&node(2)), Role::Panel, "Plug", &[]);
    p.set_rect(&plug, 0, 150, 400, 50);
    put(&p, 8, 2, Role::Label, "after", (0, 200, 50, 18));
    let Ok(model) = picture(&p, 2).await else { panic!("the window was not looked at") };
    assert_eq!(model.lines.iter().map(|line| line.text()).collect::<Vec<_>>(), ["Host", "inside", "inside", "inside", "Plug", "after"]);

    p.set_unresponsive(OTHER, true);
    let (asked, started) = (p.outline_calls(), Tick::now());
    assert_eq!(picture(&p, 2).await.err(), Some(AxError::Unresponsive));
    // The window; what is inside it, asked together; and the labels of the
    // panel, which come before the application that does not answer.
    assert_eq!(p.outline_calls() - asked, 7);
    assert!(started.elapsed() < Duration::from_secs(1), "one deadline: {:?}", started.elapsed());

    // The application of the window itself: nothing inside it is asked.
    p.set_unresponsive(APP, true);
    let asked = p.outline_calls();
    assert_eq!(picture(&p, 2).await.err(), Some(AxError::Unresponsive));
    assert_eq!(p.outline_calls() - asked, 1);
}

#[tokio::test(start_paused = true)]
async fn each_line_of_a_text_is_asked_for_once_and_at_most_one_that_is_not_shown() {
    let p = MockProvider::new();
    p.add(node(1), None, Role::Application, "App", &[]);
    put(&p, 2, 1, Role::Window, "", (0, 0, 400, 300));
    // Five lines, all of them on screen: the last one is known to be the last.
    let whole = put(&p, 3, 2, Role::Text, "", (0, 0, 400, 100));
    write(&p, &whole, "one\ntwo\nthree\nfour\nfive");
    let Ok(model) = picture(&p, 2).await else { panic!("the window was not looked at") };
    assert_eq!(model.lines.iter().map(|line| line.text()).collect::<Vec<_>>(), ["one", "two", "three", "four", "five"]);
    assert_eq!(p.text_reads(), 5);

    // Two hundred lines scrolled by fifty in a pane that shows three: the
    // first line, the three that show, the one under them, and the one that
    // was asked for together with where that one is.
    p.set_gone(&whole);
    let pane = put(&p, 4, 2, Role::Panel, "", (0, 100, 400, 60));
    p.set_clips(&pane);
    let long = put(&p, 5, 4, Role::Text, "", (0, 100, 400, 4000));
    write(&p, &long, &(0..200).map(|i| format!("line {i}\n")).collect::<String>());
    p.scroll_text(&long, 50);
    let asked = p.text_reads();
    let Ok(model) = picture(&p, 2).await else { panic!("the window was not looked at") };
    assert_eq!(model.lines.iter().map(|line| line.text()).collect::<Vec<_>>(), ["line 50", "line 51", "line 52"]);
    assert_eq!(p.text_reads() - asked, 6);
}

fn object(n: u32, role: Role, children: &[u32]) -> Found {
    Found { outline: Outline { children: children.iter().map(|c| node(*c)).collect(), ..Outline::new(node(n), role) }, clip: EVERYWHERE }
}

fn text(n: u32, role: Role, said: &str) -> Piece {
    let end = said.chars().count() as i32;
    Piece {
        node: node(n),
        role,
        kind: Kind::Text { start: 0, end },
        chars: said.chars().collect(),
        rect: Rect::new(0, 0, 10, 10),
        row: 0,
        exact: true,
    }
}

#[test]
fn a_page_of_many_paragraphs_is_sorted_out_at_once_and_only_what_is_said_twice_goes() {
    // Paragraphs forty sections deep, each with a link inside it. Every
    // other one says only what its link says; the others say more.
    const SECTIONS: u32 = 40;
    const PARAGRAPHS: u32 = 700;
    let (mut found, mut pieces, mut parents) = (Vec::new(), Vec::new(), HashMap::new());
    for section in 0..SECTIONS {
        found.push(object(section, Role::Panel, &[section + 1]));
        pieces.push(Vec::new());
        if section > 0 {
            parents.insert(node(section), node(section - 1));
        }
    }
    for i in 0..PARAGRAPHS {
        let (paragraph, link) = (1000 + 2 * i, 1001 + 2 * i);
        parents.insert(node(paragraph), node(SECTIONS - 1));
        parents.insert(node(link), node(paragraph));
        let own = if i % 2 == 0 { format!("link {i}") } else { format!("see link {i} for more") };
        found.push(object(paragraph, Role::Paragraph, &[link]));
        pieces.push(vec![text(paragraph, Role::Paragraph, &own)]);
        found.push(object(link, Role::Link, &[]));
        pieces.push(vec![Piece { kind: Kind::Name, ..text(link, Role::Link, &format!("link {i}")) }]);
    }
    let started = std::time::Instant::now();
    let kept = without_repeats(&found, pieces, &parents);
    let took = started.elapsed();
    assert!(took < Duration::from_millis(300), "the state owner was held for {took:?}");
    assert_eq!(kept.iter().filter(|p| p.role == Role::Paragraph).count(), PARAGRAPHS as usize / 2);
    assert_eq!(kept.iter().filter(|p| p.role == Role::Link).count(), PARAGRAPHS as usize);
    assert_eq!(kept.iter().find(|p| p.role == Role::Paragraph).map(Piece::text).as_deref(), Some("see link 1 for more"));
}

#[test]
fn a_container_is_left_out_only_when_all_it_says_is_said_inside_it_and_a_label_where_it_names() {
    // A list item whose text its two parts say; a paragraph that says more than its part.
    let mut parents = HashMap::new();
    let found = vec![
        object(1, Role::ListItem, &[2, 3]),
        object(2, Role::Text, &[]),
        object(3, Role::Text, &[]),
        object(4, Role::Paragraph, &[5]),
        object(5, Role::Link, &[]),
        Found { outline: Outline { label_for: vec![node(7)], ..Outline::new(node(6), Role::Label) }, clip: EVERYWHERE },
        object(7, Role::Entry, &[]),
    ];
    for (child, parent) in [(2, 1), (3, 1), (5, 4)] {
        parents.insert(node(child), node(parent));
    }
    let pieces = vec![
        vec![text(1, Role::ListItem, "Hello world")],
        vec![text(2, Role::Text, "Hello")],
        vec![text(3, Role::Text, "world")],
        vec![text(4, Role::Paragraph, "Read the manual")],
        vec![Piece { kind: Kind::Name, ..text(5, Role::Link, "manual") }],
        vec![Piece { kind: Kind::Name, ..text(6, Role::Label, "Name:") }],
        vec![Piece { kind: Kind::Name, ..text(7, Role::Entry, "Name: edit") }],
    ];
    let kept: Vec<String> = without_repeats(&found, pieces, &parents).iter().map(Piece::text).collect();
    assert_eq!(kept, ["Hello", "world", "Read the manual", "manual", "Name: edit"]);
}
