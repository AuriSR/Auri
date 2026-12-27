//! What is a line of a page and what is in one: how the page says a thing
//! is displayed decides, as in NVDA's buffer, whatever the thing is.

use super::chosen_tests::{made, page_of, reading, Made, SELECTED};
use super::read_bounds_tests::{doc, object, PrivateBus};
use super::*;

const INLINE: &[(&str, &str)] = &[("display", "inline"), ("tag", "x")];
const INLINE_BLOCK: &[(&str, &str)] = &[("display", "inline-block"), ("tag", "x")];
const BLOCK: &[(&str, &str)] = &[("display", "block"), ("tag", "x")];
const LIST_ITEM: &[(&str, &str)] = &[("display", "list-item"), ("tag", "li")];

/// The pieces of the page, in the order the reading comes to them.
async fn pieces(p: &AtspiProvider) -> Vec<NodeId> {
    let mut out: Vec<NodeId> = Vec::new();
    while let Some(next) = p.next_piece(&doc(), out.last().unwrap_or(&doc()), true).await.unwrap() {
        assert!(out.len() < 200 && !out.contains(&next), "the walk goes round: {next:?}");
        out.push(next);
    }
    // Backwards the same, the other way round.
    let mut back = Vec::new();
    while let Some(next) = p.next_piece(&doc(), back.last().unwrap_or(&doc()), false).await.unwrap() {
        assert!(back.len() < 200);
        back.push(next);
    }
    back.reverse();
    assert_eq!(out, back, "the same pieces backwards");
    out
}

/// The text of each of the pieces of a page.
async fn read(objects: &[Made]) -> Option<Vec<String>> {
    let bus = PrivateBus::start()?;
    let p = reading(&bus, objects).await;
    let mut out = Vec::new();
    for piece in pieces(&p).await {
        out.push(p.flat_piece(&piece).await.unwrap().text);
    }
    Some(out)
}

macro_rules! assert_read {
    ($objects:expr, $expected:expr) => {
        match read(&$objects).await {
            Some(read) => assert_eq!(read, $expected),
            None => eprintln!("no dbus-daemon: not tested"),
        }
    };
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn items_of_a_list_shown_beside_each_other_are_one_line() {
    let item = |path, shown| made(path, raw::LIST_ITEM, "*").with(shown);
    let link = |path, text| made(path, raw::LINK, text).with(INLINE);
    for shown in [INLINE, INLINE_BLOCK] {
        let list =
            [made("/l", raw::LIST, "* *").with(BLOCK), item("/l/a", shown), link("/l/a/a", "Index"), item("/l/b", shown), link("/l/b/a", "News")];
        assert_read!(list, ["Index News"]);
    }
    // The blank between them is no item, though Chromium gives it an object.
    if let Some(bus) = PrivateBus::start() {
        let list = [made("/l", raw::LIST, "* *").with(BLOCK), item("/l/a", INLINE), made("/l/b", raw::STATIC, " "), item("/l/c", INLINE)];
        let p = reading(&bus, &list).await;
        assert_eq!(p.snapshot(&object("/l")).await.unwrap().child_count, 2);
    }
    let list =
        [made("/l", raw::LIST, "**").with(BLOCK), item("/l/a", LIST_ITEM), link("/l/a/a", "Index"), item("/l/b", LIST_ITEM), link("/l/b/a", "News")];
    assert_read!(list, ["Index", "News"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_is_only_written_in_another_way_stays_in_the_line() {
    // Chromium: a text of its own has no placeholder, `strong` has one, and both have the same role.
    let line = [
        made("/p", raw::PARAGRAPH, "* *").with(BLOCK),
        made("/p/a", raw::LINK, "Thumbs up").with(INLINE),
        made("/p/b", raw::STATIC, " "),
        made("/p/c", raw::STATIC, "+1").with(INLINE),
    ];
    assert_read!(line, ["Thumbs up +1"]);
    // A span with a name of its own in the page, which has the role of a section.
    let line = [
        made("/p", raw::PARAGRAPH, "* *").with(BLOCK),
        made("/p/a", raw::SECTION, "*").with(INLINE),
        made("/p/a/a", raw::LINK, "Active topics").with(INLINE),
        made("/p/b", raw::SECTION, "*").with(INLINE),
        made("/p/b/a", raw::LINK, "Unanswered topics").with(INLINE),
    ];
    assert_read!(line, ["Active topics Unanswered topics"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_heading_shown_in_a_line_is_in_it_and_a_link_laid_out_as_a_block_is_none() {
    let heading = [
        made("/d", raw::SECTION, "* by Dark").with(BLOCK),
        made("/d/h", raw::HEADING, "Games").with(&[("display", "inline"), ("level", "3"), ("tag", "h3")]),
    ];
    assert_read!(heading, ["Games by Dark"]);
    if let Some(bus) = PrivateBus::start() {
        let p = reading(&bus, &heading).await;
        let inline = p.flat_piece(&object("/d")).await.unwrap().inline;
        assert_eq!(inline.iter().map(|i| (i.role, i.level, i.start, i.end)).collect::<Vec<_>>(), [(Role::Heading, Some(3), 0, 5)]);
    }
    let link = [made("/d", raw::SECTION, "See * now").with(BLOCK), made("/d/a", raw::LINK, "this").with(BLOCK)];
    assert_read!(link, ["See", "this", "now"]);
    // Without a word of how it is displayed, a heading is a block and a link none.
    let none = [made("/d", raw::SECTION, "* see *"), made("/d/h", raw::HEADING, "Games"), made("/d/i", raw::LINK, "this")];
    assert_read!(none, ["Games", "see this"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_stands_in_a_line_and_holds_blocks_is_gone_into_unless_it_is_read_as_a_whole() {
    let holds = |path, role| {
        [
            made("/d", raw::SECTION, "* after").with(BLOCK),
            made("/d/s", role, "**").with(INLINE),
            made(path, raw::HEADING, "Title").with(BLOCK),
            made("/d/s/p", raw::PARAGRAPH, "What it is").with(BLOCK),
        ]
    };
    assert_read!(holds("/d/s/h", raw::SECTION), ["Title", "What it is", "after"]);
    // A link around a title and a text is one link, of a line for each.
    assert_read!(holds("/d/s/h", raw::LINK), ["Title\nWhat it is\nafter"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn blank_lines_of_the_page_are_lines() {
    let page = [
        made("/a", raw::SECTION, "*\n*\n\nend").with(BLOCK),
        made("/a/p", raw::PARAGRAPH, "One").with(BLOCK),
        made("/a/q", raw::PARAGRAPH, "Two\n\nthree").with(BLOCK),
        made("/b", raw::PARAGRAPH, "\n").with(BLOCK),
        made("/c", raw::PARAGRAPH, " ").with(BLOCK),
        made("/d", raw::PARAGRAPH, "Last").with(BLOCK),
    ];
    assert_read!(page, ["One", "\n", "Two\n\nthree", "\n\nend", "\n", "Last"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_line_an_object_is_in_is_the_one_the_walk_comes_to() {
    let Some(bus) = PrivateBus::start() else { return eprintln!("no dbus-daemon: not tested") };
    // A block with a paragraph, and beside it a line of a span with words of its own around a link, and a link around `code`.
    let page = [
        made("/d", raw::SECTION, "** and *").with(BLOCK),
        made("/d/p", raw::PARAGRAPH, "Above").with(BLOCK),
        made("/d/s", raw::SECTION, "by *").with(INLINE),
        made("/d/s/a", raw::LINK, "Dark").with(INLINE),
        made("/d/t", raw::LINK, "*").with(INLINE),
        made("/d/t/c", raw::STATIC, "code").with(INLINE),
        made("/e", raw::PARAGRAPH, "Below").with(BLOCK),
    ];
    let p = reading(&bus, &page).await;
    let found = pieces(&p).await;
    assert_eq!(found.len(), 3);
    assert_eq!(p.flat_piece(&found[1]).await.unwrap().text, "by Dark and code");
    for inside in ["/d/s", "/d/s/a", "/d/t", "/d/t/c"] {
        assert_eq!(p.piece_around(&doc(), &object(inside)).await.unwrap(), (found[1].clone(), true), "{inside}");
        assert_eq!(p.next_piece(&doc(), &object(inside), true).await.unwrap(), Some(object("/e")), "{inside}");
        assert_eq!(p.next_piece(&doc(), &object(inside), false).await.unwrap(), Some(object("/d/p")), "{inside}");
    }
    assert_eq!(p.piece_around(&doc(), &object("/d/p")).await.unwrap(), (object("/d/p"), true));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_label_above_a_combo_box_and_its_button_are_two_lines() {
    // "Jump to:<br><select><option>…</select> <button>Go</button>"
    let form = [
        made("/d", raw::SECTION, "*\n* *").with(BLOCK),
        made("/d/l", raw::LABEL, "Jump to:").with(INLINE),
        made("/d/s", raw::COMBO_BOX, "*").with(INLINE_BLOCK),
        made("/d/s/m", raw::MENU, "**").with(&[("display", "none"), ("tag", "div")]),
        made("/d/s/m/a", raw::MENU_ITEM, "Games").with(BLOCK).in_state(SELECTED),
        made("/d/s/m/b", raw::MENU_ITEM, "News").with(BLOCK),
        made("/d/t", raw::PUSH_BUTTON, "Go").with(INLINE_BLOCK),
    ];
    // The combo box holds its place; what is chosen in it is read from it by itself.
    assert_read!(form, ["Jump to:\n\u{fffc} Go"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_long_text_with_breaks_and_a_quote_in_it_has_no_line_more_than_the_page() {
    // A post of 40 lines as Chromium gives it: an object for each text and for each break, after a quote.
    const PATHS: [&str; 80] = {
        let mut paths = [""; 80];
        let all = "/d/000/d/001/d/002/d/003/d/004/d/005/d/006/d/007/d/008/d/009/d/010/d/011/d/012/d/013/d/014/d/015/d/016/d/017/d/018/d/019\
/d/020/d/021/d/022/d/023/d/024/d/025/d/026/d/027/d/028/d/029/d/030/d/031/d/032/d/033/d/034/d/035/d/036/d/037/d/038/d/039\
/d/040/d/041/d/042/d/043/d/044/d/045/d/046/d/047/d/048/d/049/d/050/d/051/d/052/d/053/d/054/d/055/d/056/d/057/d/058/d/059\
/d/060/d/061/d/062/d/063/d/064/d/065/d/066/d/067/d/068/d/069/d/070/d/071/d/072/d/073/d/074/d/075/d/076/d/077/d/078/d/079";
        let mut i = 0;
        while i < 80 {
            paths[i] = all.split_at(i * 6).1.split_at(6).0;
            i += 1;
        }
        paths
    };
    let mut page =
        vec![made("/d", raw::SECTION, &format!("*{}", "Line\n".repeat(40))).with(BLOCK), made("/d/q", raw::BLOCK_QUOTE, "Quoted").with(BLOCK)];
    page.extend(PATHS.iter().enumerate().map(|(i, path)| made(path, raw::STATIC, if i % 2 == 0 { "Line" } else { "\n" })));
    let Some(read) = read(&page).await else { return eprintln!("no dbus-daemon: not tested") };
    let lines: Vec<&str> = read.iter().flat_map(|piece| piece.split('\n')).collect();
    assert_eq!(lines, [vec!["Quoted"], vec!["Line"; 40]].concat());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_link_of_a_very_long_row_is_read() {
    // More links than one piece reads: the row goes on in the next one, and nothing is left out.
    let Some(bus) = PrivateBus::start() else { return eprintln!("no dbus-daemon: not tested") };
    let mut row = vec![made("/r", raw::SECTION, Box::leak("* ".repeat(300).into_boxed_str())).with(BLOCK)];
    for i in 0..300 {
        let path: &'static str = Box::leak(format!("/r/l{i:03}").into_boxed_str());
        row.push(made(path, raw::LINK, Box::leak(format!("L{i}").into_boxed_str())).with(INLINE));
    }
    let p = reading(&bus, &row).await;
    let mut read = Vec::new();
    let all = pieces(&p).await;
    for piece in &all {
        let flat = p.flat_piece(piece).await.unwrap();
        assert!(!flat.truncated, "{piece:?}");
        assert_eq!(flat.inline.iter().filter(|i| i.role == Role::Link).count(), flat.text.split(' ').count(), "each is told to be a link");
        read.extend(flat.text.split(' ').map(str::to_string).collect::<Vec<_>>());
    }
    assert_eq!(read, (0..300).map(|i| format!("L{i}")).collect::<Vec<_>>());
    // A link far on in the row is found in the piece that reads it.
    for i in [0, 63, 64, 65, 200, 299] {
        let link = object(&format!("/r/l{i:03}"));
        let (piece, _) = p.piece_around(&doc(), &link).await.unwrap();
        let text = p.flat_piece(&piece).await.unwrap().text;
        assert!(all.contains(&piece) && text.split(' ').any(|word| word == format!("L{i}")), "{i}: {piece:?} {text}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_link_the_page_shows_in_another_way_is_in_the_piece_the_walk_comes_to() {
    let Some(bus) = PrivateBus::start() else { return eprintln!("no dbus-daemon: not tested") };
    let page = |shown| {
        [
            made("/s", raw::SECTION, "Read * now.*").with(BLOCK),
            made("/s/a", raw::LINK, "this").with(shown),
            made("/s/b", raw::PARAGRAPH, "Then more.").with(BLOCK),
        ]
    };
    let p = reading(&bus, &page(INLINE)).await;
    let before = pieces(&p).await;
    assert_eq!(before.len(), 2, "{before:?}");
    // The same objects, the link now a block: where it is looked up and what
    // the walk comes to are the same, right after the change and later.
    *p.page() = Some(page_of(&page(BLOCK)));
    let (piece, _) = p.piece_around(&doc(), &object("/s/a")).await.unwrap();
    let after = pieces(&p).await;
    assert!(after.contains(&piece), "{piece:?} is none of {after:?}");
    tokio::time::sleep(Standings::FRESH + Duration::from_millis(50)).await;
    assert_eq!(p.piece_around(&doc(), &object("/s/a")).await.unwrap(), (object("/s/a"), true));
    let later = pieces(&p).await;
    assert!(later.len() == 4 && later[1] == object("/s/a"), "{later:?}");
}

/// Text that lives as long as the test, for pages of many objects.
fn lasting(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// Every word of `words` is read once, in order, no piece is cut, and what is a link is told to be one.
async fn assert_all_read(objects: &[Made], words: &[String], links: usize) {
    let Some(bus) = PrivateBus::start() else { return eprintln!("no dbus-daemon: not tested") };
    let p = reading(&bus, objects).await;
    let (mut read, mut told) = (Vec::new(), 0);
    for piece in pieces(&p).await {
        let flat = p.flat_piece(&piece).await.unwrap();
        assert!(!flat.truncated, "{piece:?}");
        told += flat.inline.iter().filter(|i| i.role == Role::Link).count() + usize::from(p.raw_role(&piece).await == Ok(raw::LINK));
        read.extend(flat.text.split_whitespace().map(str::to_string));
    }
    assert_eq!(read, words);
    assert_eq!(told, links);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_long_list_shown_in_a_line_is_read_to_its_end() {
    // 300 items with no blank between them, in a line with other words: more than one piece reads.
    let mut page = vec![made("/s", raw::SECTION, "Topics: * end").with(BLOCK), made("/s/l", raw::LIST, lasting("*".repeat(300))).with(INLINE)];
    let mut words = vec!["Topics:".to_string()];
    for i in 0..300 {
        page.push(made(lasting(format!("/s/l/i{i:03}")), raw::LIST_ITEM, "* ").with(INLINE_BLOCK));
        page.push(made(lasting(format!("/s/l/i{i:03}/a")), raw::LINK, lasting(format!("L{i}"))).with(INLINE));
        words.push(format!("L{i}"));
    }
    words.push("end".into());
    assert_all_read(&page, &words, 300).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_paragraph_of_many_links_and_words_is_read_to_its_end() {
    let mut page = vec![made("/p", raw::PARAGRAPH, lasting(format!("See {}now", "* ".repeat(300)))).with(BLOCK)];
    let mut words = vec!["See".to_string()];
    for i in 0..300 {
        page.push(made(lasting(format!("/p/a{i:03}")), raw::LINK, lasting(format!("L{i}"))).with(INLINE));
        words.push(format!("L{i}"));
    }
    words.push("now".into());
    assert_all_read(&page, &words, 300).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_stands_deep_inside_a_line_is_read() {
    // Deeper than the text of one piece is put together.
    let mut page = vec![made("/s", raw::SECTION, "Before * after").with(BLOCK)];
    let mut path = "/s".to_string();
    for level in 0..8 {
        path.push_str("/x");
        page.push(made(lasting(path.clone()), raw::SECTION, if level == 7 { "deep" } else { "*" }).with(INLINE));
    }
    assert_all_read(&page, &["Before", "deep", "after"].map(String::from), 0).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_broad_tree_in_a_line_is_looked_into_no_further_than_one_read_goes() {
    // 60 boxes of 40 each: more than is asked about to tell what is a block. All of it is read.
    let mut page = vec![made("/s", raw::SECTION, lasting("* ".repeat(60))).with(BLOCK)];
    let mut words = Vec::new();
    for i in 0..60 {
        page.push(made(lasting(format!("/s/b{i:02}")), raw::SECTION, lasting("* ".repeat(40))).with(INLINE));
        for j in 0..40 {
            page.push(made(lasting(format!("/s/b{i:02}/c{j:02}")), raw::SECTION, lasting(format!("w{i}.{j}"))).with(INLINE));
            words.push(format!("w{i}.{j}"));
        }
    }
    assert_all_read(&page, &words, 0).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_link_long_before_the_first_word_is_in_the_piece_the_walk_comes_to() {
    let Some(bus) = PrivateBus::start() else { return eprintln!("no dbus-daemon: not tested") };
    let text = lasting(format!("*{}Words at last.", " ".repeat(2500)));
    let page = [made("/p", raw::SECTION, text).with(BLOCK), made("/p/a", raw::LINK, "First").with(INLINE)];
    let p = reading(&bus, &page).await;
    let all = pieces(&p).await;
    let (piece, _) = p.piece_around(&doc(), &object("/p/a")).await.unwrap();
    assert!(all.contains(&piece), "{piece:?} is none of {all:?}");
}
