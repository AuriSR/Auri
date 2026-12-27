use super::*;
use auri_ax::EventKind;
use auri_core::EventQueue;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn text(out: &mut Vec<u8>, t: &str) {
    out.extend_from_slice(&(t.len() as u32).to_le_bytes());
    out.extend_from_slice(t.as_bytes());
}

/// A snapshot laid out as the host's `put_snapshot` does, then its parent.
fn laid_out(role: u8, states: u32, range: Option<(i32, i32, i32)>, name: &str, value: &str, parent: (u64, i64)) -> Vec<u8> {
    let mut out = vec![role];
    out.extend_from_slice(&states.to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&5u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.push(u8::from(range.is_some()));
    let (current, minimum, maximum) = range.unwrap_or_default();
    for v in [current, minimum, maximum, 10, 20, 100, 30] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&3i32.to_le_bytes());
    out.push(0);
    for t in [name, value, "", "Alt+N", "Button"] {
        text(&mut out, t);
    }
    out.extend_from_slice(&parent.0.to_le_bytes());
    out.extend_from_slice(&parent.1.to_le_bytes());
    out
}

#[test]
fn a_node_says_its_link_process_window_and_item() {
    let n = node(3, 0x2c, 0x1_0042, 7);
    assert_eq!(parts(&n), Some((3, 0x2c, 0x1_0042, 7)));
    assert!(crate::wine_access::is_wine(&n));
    assert!(parts(&NodeId::new(":1.42", "/org/a11y/atspi/accessible/1", 0)).is_none());
}

#[test]
fn a_snapshot_is_read_as_the_host_lays_it_out() {
    let body = laid_out(4, 0x2 | 0x1, None, "OK", "", (0x10, 0));
    let s = snapshot(node(1, 9, 0x20, 0), &body).expect("read");
    assert_eq!(s.role(), Role::Button);
    assert_eq!(s.name, "OK");
    assert_eq!(s.position, Some((2, 5)));
    assert_eq!(s.child_count, 3);
    assert_eq!(s.shortcut.as_deref(), Some("Alt+N"));
    assert_eq!(s.parent, Some(node(1, 9, 0x10, 0)));
    assert!(s.states.contains(State::Focused) && s.states.contains(State::Enabled) && s.states.contains(State::Showing));
    assert_eq!(area(&body), Some(Rect { x: 10, y: 20, width: 100, height: 30 }));
}

#[test]
fn a_top_level_window_has_no_parent_and_a_range_is_a_value() {
    let s = snapshot(node(1, 9, 0x20, 0), &laid_out(18, 0x80, Some((40, 0, 100)), "Volume", "", (0, 0))).expect("read");
    assert_eq!(s.role(), Role::Slider);
    assert!(s.parent.is_none());
    assert!(!s.states.contains(State::Enabled) && !s.states.contains(State::Sensitive));
    let value = s.value.expect("value");
    assert_eq!((value.current, value.minimum, value.maximum), (40.0, 0.0, 100.0));
    let s = snapshot(node(1, 9, 0x21, 0), &laid_out(13, 0x400, None, "Size", "Large", (0x20, 0))).expect("read");
    assert_eq!(s.value.and_then(|v| v.text).as_deref(), Some("Large"));
    assert!(s.states.contains(State::Collapsed) && s.states.contains(State::Expandable));
}

#[test]
fn the_items_of_a_programs_menus_are_menu_items_whose_parent_is_their_menu() {
    // An item of a menu: its window's, with the host's tag (access_menu.c) in the item.
    let item = (1i64 << 62) | (1 << 24) | 3;
    let menu = (1i64 << 62) | (1 << 24);
    let s = snapshot(node(1, 9, 0x20, item), &laid_out(28, 0x1 | 0x2 | 0x8000, None, "Recent", "", (0x20, menu))).expect("read");
    assert_eq!(s.role(), Role::MenuItem);
    assert!(s.states.contains(State::HasPopup));
    assert_eq!(s.parent, Some(node(1, 9, 0x20, menu)));
    let roles = [(26, Role::MenuBar), (27, Role::Menu), (29, Role::CheckMenuItem), (30, Role::RadioMenuItem), (31, Role::Separator)];
    for (code, expected) in roles {
        assert_eq!(snapshot(node(1, 9, 0x20, item), &laid_out(code, 0, None, "", "", (0x20, menu))).expect("read").role(), expected);
    }
}

#[test]
fn a_snapshot_cut_short_is_not_read() {
    let body = laid_out(4, 0, None, "OK", "", (0, 0));
    assert!(snapshot(node(1, 9, 0x20, 0), &body[..body.len() - 30]).is_none());
}

#[test]
fn part_of_a_text_counts_characters_as_auri_does() {
    let t: Vec<char> = "a😀b".chars().collect();
    assert_eq!(slice(&t, 1, 2), "😀");
    assert_eq!(slice(&t, 2, 99), "b");
    assert_eq!(slice(&t, -4, 1), "a");
}

#[test]
fn a_paragraph_is_the_one_its_offset_is_in() {
    let t: Vec<char> = "one\r\ntwo two\r\nthree".chars().collect();
    assert_eq!(paragraph(&t, 0), (0, 5));
    assert_eq!(paragraph(&t, 6), (5, 14));
    assert_eq!(slice(&t, 5, 14), "two two\r\n");
    assert_eq!(paragraph(&t, 16), (14, 19));
    assert_eq!(paragraph(&t, 99), (14, 19));
}

#[test]
fn the_caret_is_the_end_of_the_selection_that_moved_and_its_end_without_one() {
    // Shift+Left from offset 5 twice: the host saw the start move.
    let back = text_state_of(3, 5, 3, 10);
    assert_eq!((back.caret, back.selection), (3, Some((3, 5))));
    // Shift+Right: the end moved.
    let on = text_state_of(5, 7, 7, 10);
    assert_eq!((on.caret, on.selection), (7, Some((5, 7))));
    // No selection; a host that did not say where its caret is; offsets past the text.
    assert_eq!((text_state_of(4, 4, 4, 10).caret, text_state_of(4, 4, 4, 10).selection), (4, None));
    assert_eq!(text_state_of(2, 6, 6, 10).caret, 6);
    let past = text_state_of(8, 20, 20, 10);
    assert_eq!((past.caret, past.selection), (10, Some((8, 10))));
}

fn frame(kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut f = vec![kind];
    f.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    f.extend_from_slice(payload);
    f
}

fn event(kind: u8, pid: u32, window: u64, item: i64) -> Vec<u8> {
    let mut e = vec![kind];
    e.extend_from_slice(&pid.to_le_bytes());
    e.extend_from_slice(&window.to_le_bytes());
    e.extend_from_slice(&item.to_le_bytes());
    frame(b'E', &e)
}

#[tokio::test]
async fn what_a_host_tells_and_answers_goes_where_it_belongs() {
    let queue = Arc::new(EventQueue::new(64));
    let access = WineAccess::new(queue.clone());
    let (mut host, ours) = tokio::io::duplex(1 << 16);
    let serving = access.clone();
    let served = tokio::spawn(async move {
        let (mut read, mut write) = tokio::io::split(ours);
        serving.serve(&mut read, &mut write, b"\x01/nowhere/pfx").await
    });
    // A window comes to the front, in two pieces, and an item of a list takes the focus.
    let mut told = event(2, 9, 0x20, 0);
    told.extend(event(1, 9, 0x30, 4));
    host.write_all(&told[..7]).await.unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;
    host.write_all(&told[7..]).await.unwrap();
    let first = tokio::time::timeout(Duration::from_secs(2), queue.pop()).await.unwrap();
    assert!(matches!(first.kind, EventKind::WindowActivated(ref n) if *n == node(1, 9, 0x20, 0)));
    let second = tokio::time::timeout(Duration::from_secs(2), queue.pop()).await.unwrap();
    assert!(matches!(second.kind, EventKind::FocusGained(ref n) if *n == node(1, 9, 0x30, 4)));
    assert_eq!(access.front(), Some(node(1, 9, 0x20, 0)));
    // The item is read: the request goes out, its answer comes back to whoever asked.
    let asking = access.clone();
    let asked = tokio::spawn(async move { asking.snapshot(&node(1, 9, 0x30, 4)).await });
    let mut head = [0u8; 5 + 21];
    host.read_exact(&mut head).await.unwrap();
    assert_eq!(head[0], b'R');
    assert_eq!(head[9], Ask::Read as u8);
    assert_eq!(u64::from_le_bytes(head[10..18].try_into().unwrap()), 0x30);
    assert_eq!(i64::from_le_bytes(head[18..26].try_into().unwrap()), 4);
    let mut answer = head[5..9].to_vec();
    answer.push(0);
    answer.extend(laid_out(12, 0x1 | 0x4, None, "Second", "", (0x30, 0)));
    host.write_all(&frame(b'r', &answer)).await.unwrap();
    let read = tokio::time::timeout(Duration::from_secs(2), asked).await.unwrap().unwrap().expect("read");
    assert_eq!((read.role(), read.name.as_str()), (Role::ListItem, "Second"));
    // The window in front went with nothing of the host's after it: none of its windows is in front, and nothing more is told.
    host.write_all(&event(2, 0, 0, 0)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(access.front().is_none());
    assert!(tokio::time::timeout(Duration::from_millis(50), queue.pop()).await.is_err());
    // A live region changed: its name comes with it, said as dynamic content; one without its name is dropped.
    let text = "3 apples picked";
    let mut live = event(11, 9, 0x40, 0)[5..].to_vec();
    live.extend_from_slice(&(text.len() as u32).to_le_bytes());
    live.extend_from_slice(text.as_bytes());
    host.write_all(&event(11, 9, 0x40, 0)).await.unwrap();
    host.write_all(&frame(b'E', &live)).await.unwrap();
    let said = tokio::time::timeout(Duration::from_secs(2), queue.pop()).await.unwrap();
    assert!(matches!(said.kind, EventKind::Announcement { ref node, ref text, assertive: false, live: true }
        if *node == super::node(1, 9, 0x40, 0) && text == "3 apples picked"));
    // The host goes: its applications are gone, and none of its windows is in front.
    drop(host);
    tokio::time::timeout(Duration::from_secs(2), served).await.unwrap().unwrap().unwrap();
    let gone = tokio::time::timeout(Duration::from_secs(2), queue.pop()).await.unwrap();
    assert!(matches!(gone.kind, EventKind::ApplicationGone(ref app) if &**app == "wine:1:9"));
    assert!(access.front().is_none() && !access.linked());
    assert_eq!(access.snapshot(&node(1, 9, 0x30, 4)).await.unwrap_err(), AxError::Gone);
}

#[tokio::test]
async fn a_hosts_window_in_front_is_asked_for_when_it_told_none() {
    let queue = Arc::new(EventQueue::new(64));
    let access = WineAccess::new(queue.clone());
    let (mut host, ours) = tokio::io::duplex(1 << 16);
    let serving = access.clone();
    tokio::spawn(async move {
        let (mut read, mut write) = tokio::io::split(ours);
        serving.serve(&mut read, &mut write, b"\x01/nowhere/pfx").await
    });
    tokio::time::sleep(Duration::from_millis(20)).await;
    let asking = access.clone();
    let asked = tokio::spawn(async move { asking.front_from(1).await });
    // The window in front, with its process; then the focus in it.
    for (what, answer) in [
        (Ask::Foreground, [&0x20u64.to_le_bytes()[..], &0i64.to_le_bytes(), &9u32.to_le_bytes()].concat()),
        (Ask::Focus, [&0x30u64.to_le_bytes()[..], &0i64.to_le_bytes()].concat()),
    ] {
        let mut head = [0u8; 5 + 21];
        host.read_exact(&mut head).await.unwrap();
        assert_eq!(head[9], what as u8);
        let mut reply = head[5..9].to_vec();
        reply.push(0);
        reply.extend(answer);
        host.write_all(&frame(b'r', &reply)).await.unwrap();
    }
    tokio::time::timeout(Duration::from_secs(2), asked).await.unwrap().unwrap();
    let first = tokio::time::timeout(Duration::from_secs(2), queue.pop()).await.unwrap();
    assert!(matches!(first.kind, EventKind::WindowActivated(ref n) if *n == node(1, 9, 0x20, 0)));
    let second = tokio::time::timeout(Duration::from_secs(2), queue.pop()).await.unwrap();
    assert!(matches!(second.kind, EventKind::FocusGained(ref n) if *n == node(1, 9, 0x30, 0)));
    assert_eq!(access.front(), Some(node(1, 9, 0x20, 0)));
}

#[tokio::test]
async fn a_host_that_does_not_answer_is_unresponsive_and_a_gone_object_is_gone() {
    let queue = Arc::new(EventQueue::new(64));
    let access = WineAccess::new(queue);
    let (mut host, ours) = tokio::io::duplex(1 << 16);
    let serving = access.clone();
    tokio::spawn(async move {
        let (mut read, mut write) = tokio::io::split(ours);
        serving.serve(&mut read, &mut write, b"\x01/nowhere/pfx").await
    });
    tokio::time::sleep(Duration::from_millis(20)).await;
    let asking = access.clone();
    let asked = tokio::spawn(async move { asking.snapshot(&node(1, 9, 0x30, 0)).await });
    let mut head = [0u8; 5 + 21];
    host.read_exact(&mut head).await.unwrap();
    let mut answer = head[5..9].to_vec();
    answer.push(1);
    host.write_all(&frame(b'r', &answer)).await.unwrap();
    assert_eq!(asked.await.unwrap().unwrap_err(), AxError::Gone);
    // Asked again, the host says nothing: given up after the time it has.
    let window = node(1, 9, 0x30, 0);
    let asked = access.snapshot(&window);
    assert_eq!(tokio::time::timeout(Duration::from_secs(5), asked).await.unwrap().unwrap_err(), AxError::Unresponsive);
}

#[tokio::test]
async fn below_a_lock_screen_nothing_of_a_windows_program_is_read() {
    let queue = Arc::new(EventQueue::new(64));
    let access = WineAccess::new(queue.clone());
    let lock = Arc::new(auri_atspi::lock::LockScreen::default());
    access.below(lock.clone());
    let (mut host, ours) = tokio::io::duplex(1 << 16);
    let serving = access.clone();
    tokio::spawn(async move {
        let (mut read, mut write) = tokio::io::split(ours);
        serving.serve(&mut read, &mut write, b"\x01/nowhere/pfx").await
    });
    host.write_all(&event(2, 9, 0x20, 0)).await.unwrap();
    tokio::time::timeout(Duration::from_secs(2), queue.pop()).await.unwrap();
    assert_eq!(access.front(), Some(node(1, 9, 0x20, 0)));
    lock.set(Some(std::collections::HashSet::from([1])));
    assert!(access.front().is_none());
    assert_eq!(access.snapshot(&node(1, 9, 0x20, 0)).await.unwrap_err(), AxError::Gone);
    // Nothing was asked of the host.
    let mut nothing = [0u8; 1];
    assert!(tokio::time::timeout(Duration::from_millis(100), host.read(&mut nothing)).await.is_err());
    lock.set(None);
    assert_eq!(access.front(), Some(node(1, 9, 0x20, 0)));
}

#[test]
fn the_text_right_after_a_group_box_is_its_description_and_not_the_dialogs() {
    use Role::{Button, Grouping, Image, Label};
    let roles = [Label, Grouping, Label, Image, Grouping, Image, Label, Button];
    assert!(!dialog_text_skips(&roles, 0));
    assert!(dialog_text_skips(&roles, 2));
    assert!(dialog_text_skips(&roles, 6));
    assert!(!dialog_text_skips(&roles, 7));
}

#[test]
fn a_line_holds_the_break_that_ends_it() {
    let text: Vec<char> = "one\r\ntwo\nthree".chars().collect();
    assert_eq!(with_break(&text, 3), 5);
    assert_eq!(with_break(&text, 8), 9);
    // A line the control wrapped, and the last: nothing follows to take.
    assert_eq!(with_break(&text, 2), 2);
    assert_eq!(with_break(&text, 14), 14);
}

#[test]
fn what_iaccessible2_says_of_an_object_is_read_after_its_parent() {
    // A landmark of IAccessible2's, with its attributes after the parent; a host before IAccessible2 sent none.
    let mut body = laid_out(44, 0, None, "Site", "", (0x20, 0));
    text(&mut body, "xml-roles:navigation;tag:nav;");
    let s = snapshot(node(1, 9, 0x20, IA2), &body).expect("read");
    assert_eq!((s.role(), s.page_part), (Role::Landmark, Some(auri_ax::PagePart::Navigation)));
    assert_eq!(s.parent, Some(node(1, 9, 0x20, 0)));
    assert_eq!(snapshot(node(1, 9, 0x20, IA2), &laid_out(44, 0, None, "Site", "", (0x20, 0))).expect("read").page_part, None);
    let roles = [(41, Role::Heading), (42, Role::Paragraph), (43, Role::Section), (45, Role::Form), (46, Role::ToggleButton), (50, Role::Mark)];
    for (code, expected) in roles {
        assert_eq!(snapshot(node(1, 9, 0x20, IA2), &laid_out(code, 0, None, "", "", (0x20, 0))).expect("read").role(), expected);
    }
    let s = snapshot(node(1, 9, 0x20, IA2), &laid_out(9, 0x40000 | 0x80000, None, "Name", "", (0x20, 0))).expect("read");
    assert!(s.states.contains(State::Required) && s.states.contains(State::InvalidEntry));
}

/// An object of IAccessible2's, as the host names it: its tag and its unique id.
const IA2: i64 = (2i64 << 62) | (1 << 61) | 0xffff_fff7;

#[tokio::test]
async fn what_iaccessible2_tells_comes_with_its_object_and_its_text_is_asked_of_it() {
    let queue = Arc::new(EventQueue::new(64));
    let access = WineAccess::new(queue.clone());
    let (mut host, ours) = tokio::io::duplex(1 << 16);
    let serving = access.clone();
    tokio::spawn(async move {
        let (mut read, mut write) = tokio::io::split(ours);
        serving.serve(&mut read, &mut write, b"\x01/nowhere/pfx").await
    });
    let with = |kind: u8, numbers: &[u32]| {
        let mut e = event(kind, 9, 0x40, IA2)[5..].to_vec();
        numbers.iter().for_each(|n| e.extend_from_slice(&n.to_le_bytes()));
        frame(b'E', &e)
    };
    host.write_all(&with(12, &[3])).await.unwrap();
    host.write_all(&with(13, &[3, 2])).await.unwrap();
    host.write_all(&with(16, &[])).await.unwrap();
    let object = node(1, 9, 0x40, IA2);
    let next = || async { tokio::time::timeout(Duration::from_secs(2), queue.pop()).await.unwrap().kind };
    assert!(matches!(next().await, EventKind::CaretMoved { ref node, offset: 3 } if *node == object));
    assert!(matches!(next().await, EventKind::TextInserted { ref node, start: 3, length: 2, .. } if *node == object));
    assert!(matches!(next().await, EventKind::DocumentLoaded(ref node) if *node == object));
    // A live region the page says is to be said at once.
    let mut live = event(11, 9, 0x40, IA2)[5..].to_vec();
    text(&mut live, "Sent.");
    live.push(1);
    host.write_all(&frame(b'E', &live)).await.unwrap();
    assert!(matches!(next().await, EventKind::Announcement { ref text, assertive: true, live: true, .. } if text == "Sent."));
    // What the program asked UI Automation to say: not dynamic content.
    let mut note = event(18, 9, 0x40, 0)[5..].to_vec();
    text(&mut note, "Prices updated");
    note.push(0);
    host.write_all(&frame(b'E', &note)).await.unwrap();
    assert!(matches!(next().await, EventKind::Announcement { ref text, assertive: false, live: false, .. } if text == "Prices updated"));
    // One that takes the place of what is being said, and one that only asks for silence.
    for said in ["Order on hold", ""] {
        let mut note = event(18, 9, 0x40, 0)[5..].to_vec();
        text(&mut note, said);
        note.push(2);
        host.write_all(&frame(b'E', &note)).await.unwrap();
    }
    assert!(matches!(next().await, EventKind::StopSpeech(_)));
    assert!(matches!(next().await, EventKind::Announcement { ref text, assertive: true, .. } if text == "Order on hold"));
    assert!(matches!(next().await, EventKind::StopSpeech(_)));
    // The caret put in an object's text: the object in the item's place, the offset after the request.
    let asking = access.clone();
    let asked = tokio::spawn(async move { asking.set_caret(&node(1, 9, 0x40, IA2), 5).await });
    let mut head = [0u8; 5 + 29];
    host.read_exact(&mut head).await.unwrap();
    assert_eq!((head[9], i64::from_le_bytes(head[18..26].try_into().unwrap())), (Ask::SetCaret as u8, IA2));
    assert_eq!(i64::from_le_bytes(head[26..34].try_into().unwrap()), 5);
    let mut answer = head[5..9].to_vec();
    answer.push(0);
    host.write_all(&frame(b'r', &answer)).await.unwrap();
    tokio::time::timeout(Duration::from_secs(2), asked).await.unwrap().unwrap().expect("caret put");
}

/// A host whose answers `answer` makes from what it is asked, of which item and with what after: what it was
/// asked, counted.
fn host_answering(answer: fn(u8, i64, &[u8]) -> Vec<u8>) -> (Arc<WineAccess>, Arc<std::sync::atomic::AtomicUsize>) {
    let access = WineAccess::new(Arc::new(EventQueue::new(64)));
    let (host, ours) = tokio::io::duplex(1 << 16);
    let serving = access.clone();
    tokio::spawn(async move {
        let (mut read, mut write) = tokio::io::split(ours);
        serving.serve(&mut read, &mut write, b"\x01/nowhere/pfx").await
    });
    let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counting = asked.clone();
    tokio::spawn(async move {
        let (mut read, mut write) = tokio::io::split(host);
        let mut head = [0u8; 5];
        while read.read_exact(&mut head).await.is_ok() {
            let mut request = vec![0u8; u32::from_le_bytes(head[1..5].try_into().unwrap()) as usize];
            read.read_exact(&mut request).await.unwrap();
            counting.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let mut reply = request[..4].to_vec();
            reply.push(0);
            reply.extend(answer(request[4], i64::from_le_bytes(request[13..21].try_into().unwrap()), &request[21..]));
            write.write_all(&frame(b'r', &reply)).await.unwrap();
        }
    });
    (access, asked)
}

fn objects(items: impl Iterator<Item = i64>) -> Vec<u8> {
    let items: Vec<i64> = items.collect();
    let mut out = (items.len() as u32).to_le_bytes().to_vec();
    for item in items {
        out.extend_from_slice(&0x20u64.to_le_bytes());
        out.extend_from_slice(&item.to_le_bytes());
    }
    out
}

#[tokio::test]
async fn a_dialogs_text_is_read_from_each_object_once_and_so_many_at_most() {
    // A group box that holds itself again and again, after a label of a long text.
    let (access, asked) = host_answering(|what, item, _| match what {
        w if w == Ask::Children as u8 => objects([6, 5, 5, 5, 5, 5, 5].into_iter()),
        w if w == Ask::Read as u8 && item == 6 => laid_out(8, 0, None, &"x".repeat(3000), "", (0x20, 0)),
        _ => laid_out(7, 0, None, "Group", "", (0x20, 0)),
    });
    tokio::time::sleep(Duration::from_millis(20)).await;
    let said = tokio::time::timeout(Duration::from_secs(10), access.dialog_text(&node(1, 9, 0x20, 0))).await.expect("in time").unwrap();
    assert_eq!(said, "x".repeat(1000));
    assert!(asked.load(std::sync::atomic::Ordering::SeqCst) <= 4);
    // Group boxes, each holding fifty others, eight deep: no more than so many are read.
    let (access, asked) = host_answering(|what, item, _| match what {
        w if w == Ask::Children as u8 => objects((1..=50).map(|k| item * 50 + k)),
        _ => laid_out(7, 0, None, "Group", "", (0x20, 0)),
    });
    tokio::time::sleep(Duration::from_millis(20)).await;
    let said = tokio::time::timeout(Duration::from_secs(10), access.dialog_text(&node(1, 9, 0x20, 0))).await.expect("in time").unwrap();
    assert!(said.is_empty());
    assert!(asked.load(std::sync::atomic::Ordering::SeqCst) <= 2 * MOST_DIALOG_OBJECTS + 1);
}

/// A part of a document's copy as the host sends it: of `total` records, `count` from `first`, and `bytes` of them.
fn part(total: u32, first: u32, count: u32, bytes: usize) -> Vec<u8> {
    let mut out = [total.to_le_bytes(), first.to_le_bytes(), count.to_le_bytes()].concat();
    out.push(0);
    out.resize(13 + bytes, 0);
    out
}

#[tokio::test]
async fn a_copy_is_given_up_when_a_host_sends_more_than_a_copy_holds() {
    // More records than a copy has, one at a time, for ever.
    let (access, _) = host_answering(|_, _, payload| part(u32::MAX, u32::from_le_bytes(payload[..4].try_into().unwrap()), 1, 1000));
    tokio::time::sleep(Duration::from_millis(20)).await;
    let copied = tokio::time::timeout(Duration::from_secs(10), access.page(&node(1, 9, 0x20, 0))).await.expect("in time");
    assert_eq!(copied.unwrap_err(), AxError::Gone);
    // A part of more records than are left, which would count past the end.
    let (access, _) = host_answering(|_, _, _| part(10, 0, u32::MAX, 0));
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert_eq!(access.page(&node(1, 9, 0x20, 0)).await.unwrap_err(), AxError::Gone);
    // Parts that hold more bytes than a copy does.
    let (access, asked) = host_answering(|_, _, payload| part(50_000, u32::from_le_bytes(payload[..4].try_into().unwrap()), 1, 60_000));
    tokio::time::sleep(Duration::from_millis(20)).await;
    let copied = tokio::time::timeout(Duration::from_secs(20), access.page(&node(1, 9, 0x20, 0))).await.expect("in time");
    assert_eq!(copied.unwrap_err(), AxError::Gone);
    assert!(asked.load(std::sync::atomic::Ordering::SeqCst) <= 24 * 1024 * 1024 / 60_000 + 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_copy_that_comes_slowly_is_given_up_before_the_watchdog_would_end_auri() {
    // Parts that are right, each after a while, for ever.
    let (access, _) = host_answering(|_, _, payload| {
        std::thread::sleep(Duration::from_millis(250));
        part(50_000, u32::from_le_bytes(payload[..4].try_into().unwrap()), 1, 10)
    });
    tokio::time::sleep(Duration::from_millis(20)).await;
    let started = std::time::Instant::now();
    let copied = tokio::time::timeout(Duration::from_secs(10), access.page(&node(1, 9, 0x20, 0))).await.expect("in time");
    assert_eq!(copied.unwrap_err(), AxError::Unresponsive);
    let took = started.elapsed();
    // The state owner's heartbeat is stale after 5 seconds.
    assert!(crate::wine_document::COPY_WHOLE < Duration::from_secs(5));
    assert!(took < Duration::from_millis(4600), "{took:?}");
}

#[test]
fn a_password_field_is_marked_protected_as_the_bus_marks_its_own() {
    let s = snapshot(node(1, 9, 0x20, 0), &laid_out(10, 0x2, None, "PIN", "", (0x10, 0))).expect("read");
    assert_eq!(s.role(), Role::PasswordEntry);
    assert_eq!(s.protection, auri_ax::Protection::Protected);
    let s = snapshot(node(1, 9, 0x20, 0), &laid_out(4, 0x2, None, "OK", "", (0x10, 0))).expect("read");
    assert_eq!(s.protection, auri_ax::Protection::None);
}
