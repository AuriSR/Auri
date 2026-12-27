use super::*;

fn id(n: u32) -> NodeId {
    NodeId::new(":1.1", format!("/o/{n}"), 0)
}

fn facts(role: u32, parent: Option<u32>, children: &[u32]) -> Facts {
    Facts {
        role,
        name: String::new(),
        description: String::new(),
        states: vec![0, 0],
        attributes: HashMap::new(),
        parent: parent.map(id),
        children: children.iter().map(|c| id(*c)).collect(),
        child_refs: children.len(),
        text: Text::Nothing,
    }
}

/// Raw roles used below.
const DOCUMENT: u32 = 95;
const HEADING: u32 = 83;
const LINK: u32 = 88;
const LIST: u32 = 31;
const ITEM: u32 = 32;
const PARAGRAPH: u32 = 73;
const SECTION: u32 = 85;

/// The document 0 holds the heading 1 (with the link 2 and the paragraph
/// 3 in it) and the list 4 (with the item 5 in it, and the link 6 in that).
fn page() -> Page {
    let mut page = Page::new(id(0), 1, MAX_OBJECTS);
    for (n, f) in [
        (0, facts(DOCUMENT, None, &[1, 4])),
        (1, facts(HEADING, Some(0), &[2, 3])),
        (2, facts(LINK, Some(1), &[])),
        (3, facts(PARAGRAPH, Some(1), &[])),
        (4, facts(LIST, Some(0), &[5])),
        (5, facts(ITEM, Some(4), &[6])),
        (6, facts(LINK, Some(5), &[])),
    ] {
        let since = page.begin(&id(n));
        assert!(matches!(page.store(&id(n), f, since), Stored::Held { .. }));
    }
    page.complete();
    page
}

fn every<'a>() -> Rule<'a> {
    Rule { roles: &[], states: &[], attributes: &[] }
}

fn numbers(found: Option<Vec<NodeId>>) -> Option<Vec<u32>> {
    found.map(|v| v.iter().map(|n| n.path.rsplit('/').next().unwrap().parse().unwrap()).collect())
}

/// Where `n` is in the document, as the provider puts it together: the
/// place of each object in its parent, from the document down.
fn position(page: &Page, n: u32) -> Option<Vec<i32>> {
    let mut path = Vec::new();
    let mut at = id(n);
    while at != id(0) {
        path.push(page.index_in_parent(&at)?);
        at = page.facts(&at)?.parent.clone()?;
    }
    path.reverse();
    Some(path)
}

#[test]
fn objects_come_in_the_order_of_the_document_without_the_one_asked_about() {
    let mut page = page();
    assert_eq!(numbers(page.matching(&id(0), &every(), 0)), Some(vec![1, 2, 3, 4, 5, 6]));
    assert_eq!(numbers(page.matching(&id(4), &every(), 0)), Some(vec![5, 6]));
    assert_eq!(numbers(page.matching(&id(0), &every(), 2)), Some(vec![1, 2]), "no more than were asked for");
}

#[test]
fn a_question_takes_any_of_its_roles_all_of_its_states_and_any_of_its_attributes() {
    let mut page = page();
    let focusable = 11u32;
    let invalid = 36u32;
    page.objects.get_mut("/o/2").unwrap().facts.states = vec![1 << focusable, 0];
    page.objects.get_mut("/o/6").unwrap().facts.states = vec![1 << focusable, 1 << (invalid - 32)];
    let links = Rule { roles: &[LINK], states: &[], attributes: &[] };
    assert_eq!(numbers(page.matching(&id(0), &links, 0)), Some(vec![2, 6]));
    let either = Rule { roles: &[HEADING, ITEM], states: &[], attributes: &[] };
    assert_eq!(numbers(page.matching(&id(0), &either, 0)), Some(vec![1, 5]));
    let both = Rule { roles: &[], states: &[focusable, invalid], attributes: &[] };
    assert_eq!(numbers(page.matching(&id(0), &both, 0)), Some(vec![6]), "all of the states");
    let focusable_links = Rule { roles: &[LINK, HEADING], states: &[focusable], attributes: &[] };
    assert_eq!(numbers(page.matching(&id(0), &focusable_links, 0)), Some(vec![2, 6]));
    // The platform's role set ends at 128: a number past it asks for no role.
    let past = Rule { roles: &[200], states: &[], attributes: &[] };
    assert_eq!(numbers(page.matching(&id(0), &past, 0)), Some(vec![1, 2, 3, 4, 5, 6]));
    // What is on screen follows the scrolling, which nobody reports: asked for.
    let on_screen = Rule { roles: &[LINK], states: &[25], attributes: &[] };
    assert_eq!(page.matching(&id(0), &on_screen, 0), None);
}

#[test]
fn the_order_kept_for_questions_follows_every_change() {
    let mut page = page();
    let links = Rule { roles: &[LINK], states: &[], attributes: &[] };
    assert_eq!(numbers(page.matching(&id(0), &links, 0)), Some(vec![2, 6]));
    // The paragraph 3 became a link.
    page.changed("/o/3");
    assert_eq!(page.matching(&id(0), &links, 0), None);
    let since = page.begin(&id(3));
    page.store(&id(3), facts(LINK, Some(1), &[]), since);
    assert_eq!(numbers(page.matching(&id(0), &links, 0)), Some(vec![2, 3, 6]));
    // The list 4 went away.
    page.gone("/o/4");
    assert_eq!(page.matching(&id(0), &links, 0), None, "the document it was in changed");
    let since = page.begin(&id(0));
    page.store(&id(0), facts(DOCUMENT, None, &[1]), since);
    assert_eq!(numbers(page.matching(&id(0), &links, 0)), Some(vec![2, 3]));
}

#[test]
fn a_figure_is_found_by_what_it_says_it_is() {
    let mut page = page();
    let set = |page: &mut Page, n: &str, k: &str, v: &str| {
        page.objects.get_mut(n).unwrap().facts.attributes.insert(k.into(), v.into());
    };
    set(&mut page, "/o/3", "xml-roles", "figure");
    set(&mut page, "/o/5", "tag", "FIGURE");
    set(&mut page, "/o/4", "xml-roles", "list");
    set(&mut page, "/o/6", "xml-roles", "figure region");
    page.objects.get_mut("/o/3").unwrap().facts.role = SECTION;
    let figure = Rule { roles: &[], states: &[], attributes: &[("xml-roles", "figure"), ("tag", "figure")] };
    // Either attribute, its value regardless of case, and the whole value only.
    assert_eq!(numbers(page.matching(&id(0), &figure, 0)), Some(vec![3, 5]));
}

#[test]
fn a_position_is_the_place_of_each_object_in_its_parent_from_the_document_down() {
    let page = page();
    assert_eq!(position(&page, 0), Some(vec![]));
    assert_eq!(position(&page, 3), Some(vec![0, 1]));
    assert_eq!(position(&page, 6), Some(vec![1, 0, 0]));
    assert!(position(&page, 3) < position(&page, 4), "positions compare as the objects follow one another");
    assert_eq!(page.index_in_parent(&id(9)), None, "an object the copy does not hold is asked for");
}

#[test]
fn nothing_is_answered_before_the_copy_is_complete_nor_of_another_object() {
    let mut page = Page::new(id(0), 1, MAX_OBJECTS);
    let since = page.begin(&id(0));
    page.store(&id(0), facts(DOCUMENT, None, &[]), since);
    assert!(page.facts(&id(0)).is_none());
    assert!(page.matching(&id(0), &every(), 0).is_none());
    page.complete();
    assert!(page.facts(&id(0)).is_some());
    assert!(page.facts(&NodeId::new(":1.2", "/o/0", 0)).is_none(), "another application");
    assert!(page.facts(&NodeId::new(":1.1", "/o/0", 1)).is_none(), "another object at the same path");
}

#[test]
fn a_changed_object_is_asked_for_until_it_is_copied_again() {
    let mut page = page();
    assert!(page.changed("/o/3"));
    assert!(page.facts(&id(3)).is_none());
    assert!(page.facts(&id(2)).is_some(), "the others still answer");
    assert_eq!(position(&page, 2), Some(vec![0, 0]));
    assert!(page.matching(&id(0), &every(), 0).is_none(), "a question for the whole document is asked");
    assert_eq!(numbers(page.matching(&id(4), &every(), 0)), Some(vec![5, 6]), "one for a part that did not change is not");
    assert_eq!(page.marked(), vec![id(3)]);
    assert!(!page.changed("/o/99"), "nothing the copy holds");
    // Copied again: it answers again.
    let since = page.begin(&id(3));
    assert_eq!(page.store(&id(3), facts(PARAGRAPH, Some(1), &[]), since), Stored::Held { new: vec![], left: vec![] });
    assert!(page.facts(&id(3)).is_some());
    assert!(page.marked().is_empty());
}

#[test]
fn a_change_reported_while_an_object_was_asked_for_keeps_it_marked() {
    let mut page = page();
    page.changed("/o/3");
    let since = page.begin(&id(3));
    page.changed("/o/3");
    page.store(&id(3), facts(PARAGRAPH, Some(1), &[]), since);
    assert!(page.facts(&id(3)).is_none(), "what was found may be from before the change");
    assert_eq!(page.marked(), vec![id(3)]);
    // An object not held yet that changes while it is asked for.
    let since = page.begin(&id(7));
    assert!(page.changed("/o/7"));
    page.store(&id(7), facts(LINK, Some(3), &[]), since);
    assert!(page.facts(&id(7)).is_none());
}

fn marked(page: &Page) -> Vec<NodeId> {
    let mut marked = page.marked();
    marked.sort_by(|a, b| a.path.cmp(&b.path));
    marked
}

#[test]
fn a_change_marks_the_object_it_is_in_and_with_inside_the_objects_in_it() {
    // The selection of the list 5 changed: the combo box 4 it is in says where the selected item is.
    let mut selected = page();
    assert!(selected.changed_around("/o/5", false));
    assert_eq!(marked(&selected), vec![id(4), id(5)]);
    assert!(selected.facts(&id(6)).is_some());
    // The combo box 4 opened: the list 5 in it is shown, without a word of its own.
    let mut opened = page();
    assert!(opened.changed_around("/o/4", true));
    assert_eq!(marked(&opened), vec![id(0), id(4), id(5)]);
    assert!(opened.facts(&id(6)).is_some(), "not what is further inside");
}

#[test]
fn when_children_change_the_parent_and_what_was_in_it_are_asked_for() {
    let mut page = page();
    assert!(page.changed_around("/o/1", true));
    for n in [0, 1, 2, 3] {
        assert!(page.facts(&id(n)).is_none(), "object {n}");
    }
    assert_eq!(page.index_in_parent(&id(2)), None);
    assert!(page.facts(&id(4)).is_some());
    // Copied again: the link 2 left, the new link 7 came.
    assert_eq!(marked(&page), vec![id(0), id(1), id(2), id(3)]);
    let since = page.begin(&id(1));
    assert_eq!(page.store(&id(1), facts(HEADING, Some(0), &[7, 3]), since), Stored::Held { new: vec![id(7)], left: vec![id(2)] });
}

#[test]
fn what_left_a_parent_leaves_the_copy_unless_it_is_somewhere_else_now() {
    let mut page = page();
    // The item 5 says it is in the heading 1 now.
    page.objects.get_mut("/o/5").unwrap().facts.parent = Some(id(1));
    page.left(&id(5), &id(4));
    assert!(page.holds(&id(5)));
    page.left(&id(2), &id(1));
    assert!(!page.holds(&id(2)));
    // Its subtree goes with it.
    page.objects.get_mut("/o/5").unwrap().facts.parent = Some(id(4));
    page.left(&id(5), &id(4));
    assert!(!page.holds(&id(5)) && !page.holds(&id(6)));
}

#[test]
fn an_object_that_went_away_takes_what_was_in_it_along() {
    let mut page = page();
    assert!(page.gone("/o/4"));
    for n in [4, 5, 6] {
        assert!(!page.holds(&id(n)), "object {n}");
    }
    assert!(page.facts(&id(0)).is_none(), "what held it is asked for");
    assert!(page.facts(&id(1)).is_some());
    // Gone while it was asked for: what was found is not taken in.
    let since = page.begin(&id(8));
    assert!(page.gone("/o/8"));
    assert_eq!(page.store(&id(8), facts(LINK, Some(3), &[]), since), Stored::Dropped);
    assert!(!page.holds(&id(8)));
}

#[test]
fn a_page_larger_than_is_copied_is_not_copied_at_all() {
    let mut page = Page::new(id(0), 1, 3);
    for n in 0..3 {
        let since = page.begin(&id(n));
        assert!(matches!(page.store(&id(n), facts(PARAGRAPH, None, &[]), since), Stored::Held { .. }));
    }
    // Copied again, an object that is held does not count twice.
    let since = page.begin(&id(1));
    assert!(matches!(page.store(&id(1), facts(PARAGRAPH, None, &[]), since), Stored::Held { .. }));
    let since = page.begin(&id(3));
    assert_eq!(page.store(&id(3), facts(PARAGRAPH, None, &[]), since), Stored::TooLarge);
    page.complete();
    assert!(page.facts(&id(1)).is_none(), "given up at once");
    drop(page.give_up());
    assert_eq!(page.len(), 0);
    assert!(page.facts(&id(0)).is_none(), "everything is asked for");
}

#[test]
fn something_that_could_not_be_copied_is_asked_for_and_so_is_the_whole() {
    let mut page = page();
    page.failed(&id(5));
    assert!(!page.holds(&id(5)) && !page.holds(&id(6)));
    assert!(page.facts(&id(4)).is_some());
    assert!(page.matching(&id(0), &every(), 0).is_none(), "the copy cannot tell what is inside the list");
    assert_eq!(numbers(page.matching(&id(1), &every(), 0)), Some(vec![2, 3]));
}

#[test]
fn the_text_of_what_may_hold_a_password_is_never_copied() {
    const EDITABLE: u32 = 7;
    let editable = [1 << EDITABLE, 0];
    // A password field and a terminal; an entry, as the snapshot rates it, only when editable.
    for role in [40, 60] {
        assert!(never_copied(role, &[0, 0]), "role {role}");
    }
    assert!(never_copied(79, &editable) && !never_copied(79, &[0, 0]));
    assert!(never_copied(SECTION, &editable), "an editable section");
    assert!(!never_copied(PARAGRAPH, &[0, 0]));
    // Nor of what is inside one.
    let mut page = page();
    page.objects.get_mut("/o/5").unwrap().facts.text = Text::Guarded;
    assert!(page.guards(&id(5)));
    assert!(!page.guards(&id(4)));
}

#[test]
fn a_container_reported_again_marks_what_is_in_it_once_until_it_is_copied_again() {
    let mut page = page();
    assert!(page.changed_around("/o/1", true));
    assert_eq!(marked(&page), vec![id(0), id(1), id(2), id(3)]);
    // The link 2 is copied again; the heading 1 is reported again.
    let since = page.begin(&id(2));
    page.store(&id(2), facts(LINK, Some(1), &[]), since);
    assert!(page.facts(&id(2)).is_some());
    page.changed_around("/o/1", true);
    assert!(page.facts(&id(2)).is_none(), "what was copied since is marked again");
    // Nothing was copied since: nothing more to mark.
    let changes = page.changes;
    page.changed_around("/o/1", true);
    assert_eq!(page.changes, changes + 2, "the heading and the document, not the objects in it");
    // Asked for again: a report that comes before the answer marks it again.
    let since = page.begin(&id(3));
    page.changed_around("/o/1", true);
    assert!(matches!(page.store(&id(3), facts(PARAGRAPH, Some(1), &[]), since), Stored::Held { .. }));
    assert!(page.facts(&id(3)).is_none(), "the answer may be older than the report");
}

#[test]
fn the_place_in_the_parent_is_asked_for_when_the_parent_lists_what_names_no_object() {
    let mut page = page();
    assert_eq!(page.index_in_parent(&id(3)), Some(1));
    page.objects.get_mut("/o/1").unwrap().facts.child_refs = 3;
    assert_eq!(page.index_in_parent(&id(3)), None);
}

#[test]
fn where_a_member_is_in_its_set_is_never_answered_from_the_copy() {
    let mut a = HashMap::new();
    a.insert("tag".to_string(), "li".to_string());
    assert!(!positional(&a));
    a.insert("setsize".to_string(), "3".to_string());
    assert!(positional(&a));
}

#[test]
fn what_left_a_parent_and_changed_since_stays_until_it_is_copied_again() {
    let mut page = page();
    // The link 2 moved: reported of itself, and listed as gone by the heading 1.
    page.changed("/o/2");
    page.left(&id(2), &id(1));
    assert!(page.holds(&id(2)), "copied again, it says where it is now");
    assert!(page.facts(&id(2)).is_none());
}

#[test]
fn a_container_reported_again_marks_what_is_being_asked_for_in_it() {
    let mut page = page();
    page.changed_around("/o/1", true);
    // The paragraph 3 is asked for (its first copy, as when it is walked); the heading 1 is reported again.
    page.objects.remove("/o/3");
    let since = page.begin(&id(3));
    page.changed_around("/o/1", true);
    assert!(matches!(page.store(&id(3), facts(PARAGRAPH, Some(1), &[]), since), Stored::Held { .. }));
    assert!(page.facts(&id(3)).is_none(), "the answer may be older than the report");
}

#[test]
fn when_the_focus_moves_the_object_that_had_it_changed_too() {
    let mut page = Page::new(id(0), 1, MAX_OBJECTS);
    for (n, f) in [(0, facts(DOCUMENT, None, &[1, 2])), (1, facts(LINK, Some(0), &[])), (2, facts(LINK, Some(0), &[]))] {
        let mut f = f;
        if n == 1 {
            f.states = vec![1 << 12, 0];
        }
        let since = page.begin(&id(n));
        page.store(&id(n), f, since);
    }
    page.complete();
    // Firefox reports the link 2 gaining the focus, and nothing of the link 1 losing it.
    assert!(page.focus_moved("/o/2"));
    assert!(page.facts(&id(1)).is_none() && page.facts(&id(2)).is_none());
}

#[test]
fn nothing_is_answered_while_the_document_loads() {
    let mut page = page();
    assert!(page.facts(&id(2)).is_some());
    page.busy = true;
    assert!(page.facts(&id(2)).is_none());
    assert!(page.matching(&id(0), &every(), 0).is_none());
    // A document copied while it says it is busy is not answered from either.
    let mut page = Page::new(id(0), 1, MAX_OBJECTS);
    let mut document = facts(DOCUMENT, None, &[]);
    document.states = vec![1 << 3, 0];
    let since = page.begin(&id(0));
    page.store(&id(0), document, since);
    page.complete();
    assert!(page.facts(&id(0)).is_none());
}

#[test]
fn a_page_that_finished_loading_is_copied_again_unless_its_copy_waited_for_that() {
    let mut copied = page();
    assert!(copied.copies_again_on_load(), "a copy made before the load ended");
    let mut waiting = Page::new(id(0), 2, MAX_OBJECTS);
    assert!(!waiting.copies_again_on_load(), "a copy that waits for the load");
    waiting.busy = true;
    assert!(waiting.copies_again_on_load(), "one made while it said it was busy");
    // Never copied: not again either. Given up for a while: again.
    drop(copied.give_up());
    assert!(!copied.copies_again_on_load());
    copied.retry_at = Some(Instant::now());
    assert!(copied.copies_again_on_load());
}

#[test]
fn an_object_found_destroyed_leaves_and_what_listed_it_is_asked_for() {
    let mut held = page();
    // Held: it leaves with what is inside it, and its parent is asked for.
    held.destroyed(&id(5), None);
    assert!(!held.holds(&id(5)) && !held.holds(&id(6)));
    assert!(held.facts(&id(4)).is_none());
    // Not held yet: the object that listed it is asked for.
    let mut page2 = page();
    page2.destroyed(&id(9), Some(&id(3)));
    assert!(page2.facts(&id(3)).is_none());
    assert!(page2.facts(&id(2)).is_some());
}
