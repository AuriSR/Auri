use super::*;
use crate::wine_access::node;
use crate::wine_document::parse;

fn text(out: &mut Vec<u8>, t: &str) {
    out.extend_from_slice(&(t.len() as u32).to_le_bytes());
    out.extend_from_slice(t.as_bytes());
}

/// One record as the host's walk writes it (`wine/doc.h`).
struct R<'a> {
    item: i64,
    parent: i32,
    offset: i32,
    role: u8,
    states: u32,
    level: u16,
    cell: [i32; 4],
    name: &'a str,
    value: &'a str,
    attributes: &'a str,
    text: &'a str,
    target: &'a str,
}

const NONE: R<'static> =
    R { item: 0, parent: -1, offset: -1, role: 1, states: 0, level: 0, cell: [-1; 4], name: "", value: "", attributes: "", text: "", target: "" };

fn record(out: &mut Vec<u8>, r: R) {
    out.extend_from_slice(&0x10u64.to_le_bytes());
    out.extend_from_slice(&r.item.to_le_bytes());
    out.extend_from_slice(&r.parent.to_le_bytes());
    out.extend_from_slice(&r.offset.to_le_bytes());
    out.push(r.role);
    out.extend_from_slice(&r.states.to_le_bytes());
    out.extend_from_slice(&r.level.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    r.cell.iter().for_each(|c| out.extend_from_slice(&c.to_le_bytes()));
    for t in [r.name, r.value, "", r.attributes, r.text, r.target] {
        text(out, t);
    }
}

/// A page: a heading, a navigation landmark with a link, a paragraph with a link inside its text, a field, a table.
fn page() -> Page {
    let o = OBJECT_CHAR;
    let mut b = Vec::new();
    let doc_text = format!("{o}{o}{o}{o}{o}");
    record(&mut b, R { item: 2, role: 38, name: "Fruit Shop", text: &doc_text, ..NONE }); // 0 the document
    record(&mut b, R { item: 3, parent: 0, offset: 0, role: 41, level: 1, name: "Fruit Shop", text: "Fruit Shop", ..NONE }); // 1
    record(&mut b, R { item: 4, parent: 0, offset: 1, role: 44, name: "Site", attributes: "xml-roles:navigation;", text: &o.to_string(), ..NONE }); // 2
    record(&mut b, R { item: 5, parent: 2, offset: 0, role: 24, name: "Home", text: "Home", target: "https://shop.example/", ..NONE }); // 3
    record(&mut b, R { item: 6, parent: 0, offset: 2, role: 42, text: &format!("Fresh {o} every day."), ..NONE }); // 4
    record(&mut b, R { item: 7, parent: 4, offset: 6, role: 24, name: "apples", text: "apples", target: "https://shop.example/apples", ..NONE }); // 5
    record(&mut b, R { item: 8, parent: 0, offset: 3, role: 9, states: 0x2 | 0x10000, name: "Name", text: "Ada", ..NONE }); // 6
    record(&mut b, R { item: 9, parent: 0, offset: 4, role: 34, name: "Prices", text: &o.to_string(), ..NONE }); // 7 the table
    record(&mut b, R { item: 10, parent: 7, role: 1, ..NONE }); // 8 a row
    record(&mut b, R { item: 11, parent: 8, role: 35, cell: [0, 0, 1, 1], text: "Fruit", ..NONE }); // 9
    record(&mut b, R { item: 12, parent: 8, role: 35, cell: [0, 1, 1, 1], text: "Price", ..NONE }); // 10
    record(&mut b, R { item: 13, parent: 7, role: 1, ..NONE }); // 11 a row
    record(&mut b, R { item: 14, parent: 11, role: 37, cell: [1, 0, 1, 1], text: "Apples", ..NONE }); // 12
    record(&mut b, R { item: 15, parent: 11, role: 37, cell: [1, 1, 1, 1], text: "2 euros", ..NONE }); // 13
    laid_out(parse(&b, 0, |w, i| node(1, 9, w, i)).expect("parsed"))
}

fn id(item: i64) -> NodeId {
    node(1, 9, 0x10, item)
}

#[test]
fn a_page_is_read_by_its_blocks_and_what_stands_alone() {
    let p = page();
    let stops: Vec<&NodeId> = p.stops.iter().map(|&s| &p.items[s].id).collect();
    // The heading, the landmark's line of one link, the paragraph, the field, the cells.
    assert_eq!(stops, [&id(3), &id(4), &id(6), &id(8), &id(11), &id(12), &id(14), &id(15)]);
    // A link inside the paragraph is in its piece.
    assert_eq!(p.piece[p.index[&id(7)]], Some(p.index[&id(6)]));
    assert_eq!(p.end[0], p.items.len());
}

#[test]
fn a_pieces_text_has_the_objects_inside_it_in_place() {
    let p = page();
    let paragraph = piece_text(&p, p.index[&id(6)]);
    assert_eq!(paragraph.text, "Fresh apples every day.");
    let link = &paragraph.inline[0];
    assert_eq!((link.start, link.end, link.role), (6, 12, Role::Link));
    assert_eq!(piece_text(&p, p.index[&id(4)]).text, "Home");
    assert_eq!(piece_text(&p, p.index[&id(8)]).text, "Ada");
}

#[test]
fn a_list_to_choose_from_is_read_as_the_item_chosen_in_it() {
    let o = OBJECT_CHAR;
    let with = |selected: u32| {
        let mut b = Vec::new();
        record(&mut b, R { item: 2, role: 38, name: "Shop", text: &o.to_string(), ..NONE });
        record(&mut b, R { item: 3, parent: 0, offset: 0, role: 42, text: &format!("Of {o} these"), ..NONE });
        record(&mut b, R { item: 4, parent: 1, offset: 3, role: 11, states: 0x2, name: "Fruits", text: &format!("{o}{o}"), ..NONE });
        record(&mut b, R { item: 5, parent: 2, offset: 0, role: 12, name: "Apple", text: "Apple", ..NONE });
        record(&mut b, R { item: 6, parent: 2, offset: 1, role: 12, states: selected, name: "Pear", text: "Pear", ..NONE });
        let p = laid_out(parse(&b, 0, |w, i| node(1, 9, w, i)).expect("parsed"));
        piece_text(&p, p.index[&id(3)])
    };
    let read = with(0x4);
    assert_eq!(read.text, "Of Pear these");
    assert_eq!(read.inline.iter().filter(|i| i.role == Role::List).map(|i| (i.start, i.end)).collect::<Vec<_>>(), [(3, 7)]);
    // With none chosen, its first.
    assert_eq!(with(0).text, "Of Apple these");
}

#[test]
fn elements_of_a_kind_are_found_in_order() {
    let p = page();
    assert_eq!(find_all(&p, Target::Link).unwrap(), [id(5), id(7)]);
    assert_eq!(find_all(&p, Target::Heading(Some(1))).unwrap(), [id(3)]);
    assert!(find_all(&p, Target::Heading(Some(2))).unwrap().is_empty());
    assert_eq!(find_all(&p, Target::Landmark).unwrap(), [id(4)]);
    assert_eq!(find_all(&p, Target::Edit).unwrap(), [id(8)]);
    assert_eq!(find_all(&p, Target::Table).unwrap(), [id(9)]);
    assert_eq!(find_all(&p, Target::Clickable), Err(AxError::NotSupported));
}

#[test]
fn a_cell_says_its_place_and_its_headers() {
    let p = page();
    let cell = cell_of(&p, p.index[&id(15)], false).expect("a cell");
    assert_eq!((cell.row, cell.column, cell.table.clone()), (1, 1, id(9)));
    assert_eq!(cell.column_headers, ["Price"]);
    assert!(cell.row_headers.is_empty());
    assert!(cell_of(&p, p.index[&id(6)], false).is_none());
}

#[test]
fn an_object_without_a_name_of_its_own_is_named_by_its_place() {
    let mut b = Vec::new();
    record(&mut b, R { item: 2, role: 38, text: &OBJECT_CHAR.to_string(), ..NONE });
    let mut r = Vec::new();
    record(&mut r, R { parent: 0, offset: 0, role: 8, name: "plain", ..NONE });
    // No window: the host has no name for it.
    r[..8].copy_from_slice(&0u64.to_le_bytes());
    b.extend(r);
    let p = laid_out(parse(&b, 0, |w, i| node(1, 9, w, i)).expect("parsed"));
    assert_eq!(p.items[1].id, node(1, 9, 0, -2));
    assert_eq!(snapshot_of(&p, 1).name, "plain");
}

#[test]
fn a_documents_own_words_are_a_paragraph_apart_and_unnamed_objects_are_named_by_their_copy() {
    let o = OBJECT_CHAR;
    let mut b = Vec::new();
    record(&mut b, R { item: 2, role: 38, text: &format!("Plain {o} text."), ..NONE });
    let mut r = Vec::new();
    record(&mut r, R { parent: 0, offset: 6, role: 24, name: "a link", text: "a link", target: "https://shop.example/", ..NONE });
    r[..8].copy_from_slice(&0u64.to_le_bytes());
    b.extend(r);
    let p = laid_out(parse(&b, 7, |w, i| node(1, 9, w, i)).expect("parsed"));
    // The document, the paragraph of its words, the link in them.
    assert_eq!(p.items.len(), 3);
    assert_eq!((p.items[1].role, p.items[2].parent), (Role::Paragraph, Some(1)));
    assert_eq!(p.stops, [1]);
    let piece = piece_text(&p, 1);
    assert_eq!(piece.text, "Plain a link text.");
    assert_eq!((piece.inline[0].start, piece.inline[0].end), (6, 12));
    // Another copy's unnamed objects are not this one's.
    let other = laid_out(parse(&b, 8, |w, i| node(1, 9, w, i)).expect("parsed"));
    assert_ne!(p.items[2].id, other.items[2].id);
    assert!(p.items[1..].iter().all(|i| parts_of(&i.id).2 == 0));
}

#[test]
fn an_object_named_by_its_copy_is_asked_of_the_program_by_its_record() {
    use crate::wine_document::{copy_record, COPY_TAG};
    let o = OBJECT_CHAR;
    let mut b = Vec::new();
    record(&mut b, R { item: 2, role: 38, text: &format!("{o}"), ..NONE });
    let mut r = Vec::new();
    record(&mut r, R { parent: 0, offset: 0, role: 24, name: "a link", text: "a link", ..NONE });
    r[..8].copy_from_slice(&0u64.to_le_bytes());
    b.extend(r);
    let p = parse(&b, 0x7fff_ffff, |w, i| node(1, 9, w, i)).expect("parsed");
    // The link is the copy's second record, whatever the copy's scope.
    assert_eq!(copy_record(parts_of(&p.items[1].id).3), Some(COPY_TAG | 1));
    assert_eq!(COPY_TAG as u64 >> 32, 0xc000_0000);
    // A name of the host's own is none of a copy's.
    assert_eq!(copy_record(5), None);
    assert_eq!(copy_record(0), None);
}

#[test]
fn an_object_the_host_tells_of_by_its_record_is_the_copys_own() {
    use crate::wine_document::{copied_object, copy_record, COPY_TAG};
    // The first record is the document; any other the copy's name for it, which is asked of the program as told.
    assert_eq!(copied_object(0x40, COPY_TAG), Some((0x40, 0)));
    let (window, item) = copied_object(0x40, COPY_TAG | 7).expect("an object of the copy");
    assert_eq!((window, copy_record(item)), (0, Some(COPY_TAG | 7)));
    // The same record of another document's copy is another object.
    assert_ne!(copied_object(0x41, COPY_TAG | 7), Some((window, item)));
    // A name of the host's own is no copy's.
    assert_eq!(copied_object(0x40, 5), None);
    assert_eq!(copied_object(0x40, -3), None);
}

fn parts_of(id: &NodeId) -> (u32, u32, u64, i64) {
    crate::wine_access::parts(id).expect("a Windows node")
}

#[test]
fn a_page_of_a_help_file_has_its_topic_for_address() {
    let topic = "mk:@MSITStore:Z:\\help\\shop.chm::/returns.htm";
    assert_eq!(page_address(topic).as_deref(), Some(topic));
    assert_eq!(page_address(" its:Z:\\shop.chm::/start.htm ").as_deref(), Some("its:Z:\\shop.chm::/start.htm"));
    assert_eq!(page_address("file:///Z:/page.html").as_deref(), Some("file:///Z:/page.html"));
    assert_eq!(page_address("about:blank"), None);
    assert_eq!(page_address("Fruit Shop"), None);
}

#[test]
fn the_words_of_an_object_beside_the_blocks_it_holds_are_read() {
    let o = OBJECT_CHAR;
    let mut b = Vec::new();
    // <ul><li>Fruits <a>new</a><ul><li>Apples</li></ul> and more</li></ul>
    record(&mut b, R { item: 2, role: 38, name: "Shop", text: &o.to_string(), ..NONE }); // 0 the document
    record(&mut b, R { item: 3, parent: 0, offset: 0, role: 11, text: &o.to_string(), ..NONE }); // 1 the list
    let item_text = format!("Fruits {o}{o} and more");
    record(&mut b, R { item: 4, parent: 1, offset: 0, role: 12, text: &item_text, ..NONE }); // 2 its item
    record(&mut b, R { item: 5, parent: 2, offset: 7, role: 24, name: "new", text: "new", ..NONE }); // 3 a link in its words
    record(&mut b, R { item: 6, parent: 2, offset: 8, role: 11, text: &o.to_string(), ..NONE }); // 4 the list inside
    record(&mut b, R { item: 7, parent: 4, offset: 0, role: 12, text: "Apples", ..NONE }); // 5
    let p = laid_out(parse(&b, 0, |w, i| node(1, 9, w, i)).expect("parsed"));
    let read: Vec<String> = p.stops.iter().map(|&s| piece_text(&p, s).text).collect();
    assert_eq!(read, ["Fruits new", "Apples", "and more"]);
    // The link is in the line of the words it stands in, and the runs are inside the item.
    let link = p.index[&id(5)];
    let run = p.piece[link].expect("in a piece");
    assert_eq!(p.items[run].parent, Some(p.index[&id(4)]));
    assert_eq!(piece_text(&p, run).inline[0].role, Role::Link);
    assert_eq!(p.end[0], p.items.len());
}

#[test]
fn an_object_of_the_copy_has_its_value_and_placeholder() {
    let o = OBJECT_CHAR;
    let mut b = Vec::new();
    record(&mut b, R { item: 2, role: 38, name: "Shop", text: &format!("{o}{o}"), ..NONE }); // 0 the document
    record(&mut b, R { item: 3, parent: 0, offset: 0, role: 13, name: "Fruit", value: "Apples", ..NONE });
    record(&mut b, R { item: 4, parent: 0, offset: 1, role: 9, states: 0x2, name: "Name", attributes: "placeholder:Your name;", ..NONE });
    let p = parse(&b, 0, |w, i| node(1, 9, w, i)).expect("parsed");
    let list = snapshot_of(&p, p.index[&id(3)]);
    assert_eq!(list.value.and_then(|v| v.text).as_deref(), Some("Apples"));
    let field = snapshot_of(&p, p.index[&id(4)]);
    assert_eq!(field.placeholder.as_deref(), Some("Your name"));
}

#[test]
fn a_cell_spanning_more_than_can_be_counted_is_read_without_overflow() {
    let o = OBJECT_CHAR;
    let mut b = Vec::new();
    record(&mut b, R { item: 2, role: 38, name: "Shop", text: &o.to_string(), ..NONE }); // 0 the document
    record(&mut b, R { item: 3, parent: 0, offset: 0, role: 34, text: &o.to_string(), ..NONE }); // 1 the table
    record(&mut b, R { item: 4, parent: 1, role: 1, ..NONE }); // 2 a row
    record(&mut b, R { item: 5, parent: 2, role: 35, cell: [0, 1, 1, i32::MAX], text: "Wide", ..NONE }); // 3
    record(&mut b, R { item: 6, parent: 2, role: 37, cell: [1, 1, 1, 1], text: "Apples", ..NONE }); // 4
    let p = laid_out(parse(&b, 0, |w, i| node(1, 9, w, i)).expect("parsed"));
    assert_eq!(cell_of(&p, p.index[&id(6)], true).map(|c| c.column_headers), Some(vec!["Wide".to_string()]));
}

#[test]
fn a_frame_beside_words_is_read_by_what_is_inside_it() {
    let o = OBJECT_CHAR;
    let mut b = Vec::new();
    // <body>Closed on Sunday <iframe title="Delivery">(a document with a heading)</iframe></body>
    record(&mut b, R { item: 2, role: 38, name: "Shop", text: &format!("Closed on Sunday {o}"), ..NONE }); // 0 the document
    record(&mut b, R { item: 3, parent: 0, offset: 17, role: 2, name: "Delivery", text: &o.to_string(), ..NONE }); // 1 the frame
    record(&mut b, R { item: 4, parent: 1, offset: 0, role: 38, name: "Delivery times", text: &o.to_string(), ..NONE }); // 2 its document
    record(&mut b, R { item: 5, parent: 2, offset: 0, role: 41, level: 2, text: "Delivery", ..NONE }); // 3 a heading
    let p = laid_out(parse(&b, 0, |w, i| node(1, 9, w, i)).expect("parsed"));
    let read: Vec<String> = p.stops.iter().map(|&s| piece_text(&p, s).text).collect();
    assert_eq!(read, ["Closed on Sunday", "Delivery"]);
    assert_eq!(p.piece[p.index[&id(5)]], Some(p.index[&id(5)]));
}

/// Sections with words of their own beside the section in each, `deep` within each other, as a program may write them.
fn nested(deep: i32) -> Vec<u8> {
    let words = format!("Intro {OBJECT_CHAR}");
    let mut b = Vec::new();
    for at in 0..deep {
        let offset = if at == 0 { -1 } else { 6 };
        record(&mut b, R { item: i64::from(at) + 2, parent: at - 1, offset, role: 43, text: &words, ..NONE });
    }
    b
}

#[test]
fn a_copy_deeper_than_the_host_makes_one_is_cut_there() {
    let p = parse(&nested(100_000), 0, |w, i| node(1, 9, w, i)).expect("parsed");
    assert!(p.cut);
    // The 65 levels a host makes, each with its words apart, and the document's.
    assert!(p.items.len() < 200, "{}", p.items.len());
    let whole = parse(&nested(65), 0, |w, i| node(1, 9, w, i)).expect("parsed");
    assert!(!whole.cut);
}

#[test]
fn words_beside_blocks_are_put_apart_however_deep_the_copy() {
    // Made deeper than any copy read is (`parse` cuts one), straight: no level of it may cost a frame of the stack.
    const DEEP: usize = 100_000;
    let template = parse(&nested(1), 0, |w, i| node(1, 9, w, i)).expect("parsed").items[0].clone();
    let item = |at: usize| Item {
        id: node(1, 9, 0x10, at as i64 + 2),
        parent: at.checked_sub(1),
        children: if at + 1 < DEEP { vec![at + 1] } else { Vec::new() },
        offset: (at > 0).then_some(6),
        role: Role::Section,
        text: format!("Intro {OBJECT_CHAR}").chars().collect(),
        ..template.clone()
    };
    let mut p = Page { items: (0..DEEP).map(item).collect(), ..Page::default() };
    let mut next = 1_000_000i64;
    crate::wine_runs::runs_apart(&mut p, || {
        next += 1;
        node(1, 9, 0, -next)
    });
    assert!(p.items.len() > DEEP);
}

#[test]
fn a_password_field_of_a_page_is_marked_protected_as_the_bus_marks_its_own() {
    let o = OBJECT_CHAR;
    let mut b = Vec::new();
    record(&mut b, R { item: 2, role: 38, text: &format!("{o}{o}"), ..NONE });
    record(&mut b, R { item: 3, parent: 0, offset: 0, role: 10, states: 0x2 | 0x10000, name: "PIN", ..NONE });
    record(&mut b, R { item: 4, parent: 0, offset: 1, role: 9, states: 0x2 | 0x10000, name: "Name", text: "Ada", ..NONE });
    let p = laid_out(parse(&b, 0, |w, i| node(1, 9, w, i)).expect("parsed"));
    let (pin, name) = (snapshot_of(&p, p.index[&id(3)]), snapshot_of(&p, p.index[&id(4)]));
    assert_eq!(pin.role(), Role::PasswordEntry);
    assert_eq!(pin.protection, auri_ax::Protection::Protected);
    assert_eq!(name.protection, auri_ax::Protection::None);
}
