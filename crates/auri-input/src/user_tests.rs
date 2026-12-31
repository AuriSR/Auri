use super::*;

fn g(text: &str) -> Gesture {
    Gesture::parse(text).unwrap()
}

fn bind(gesture: &str, command: &str, layout: Option<Layout>, layer: Option<usize>) -> UserBinding {
    UserBinding { gesture: g(gesture), command: command.into(), layout, layer, unbind: false }
}

fn unbind(gesture: &str, command: &str, layout: Option<Layout>, layer: Option<usize>) -> UserBinding {
    UserBinding { unbind: true, ..bind(gesture, command, layout, layer) }
}

const BROWSE: Option<usize> = Some(0);
const LETTERS: Option<usize> = Some(1);

#[test]
fn without_changes_the_keys_are_the_built_in_ones() {
    for layout in LAYOUTS {
        let b = effective(*layout, &[]);
        assert_eq!(b.chords, Keymap::for_layout(*layout));
        assert_eq!(b.layers, Keymap::layers_for(*layout));
    }
    assert_eq!(LAYER_NAMES.len(), Keymap::layers().len(), "every group has a name");
    assert!(EDITABLE_LAYERS.iter().all(|n| layer_index(n).is_some()));
}

#[test]
fn a_shortcut_the_user_added_is_laid_over_the_built_in_ones() {
    let user = [bind("auri+f6", "read.status-bar", None, None), bind("auri+j", "read.focus", Some(Layout::Laptop), None)];
    let (desktop, laptop) = (effective(Layout::Desktop, &user), effective(Layout::Laptop, &user));
    assert_eq!(desktop.chords.command(&g("auri+f6")), Some("read.status-bar"));
    assert_eq!(laptop.chords.command(&g("auri+f6")), Some("read.status-bar"));
    assert_eq!(desktop.chords.command(&g("auri+j")), None, "a shortcut for one layout is not in force in the other");
    assert_eq!(laptop.chords.command(&g("auri+j")), Some("read.focus"));
    // The built-in shortcuts of the same commands stay.
    assert_eq!(desktop.chords.command(&g("auri+end")), Some("read.status-bar"));
    assert_eq!(laptop.chords.command(&g("auri+tab")), Some("read.focus"));
}

#[test]
fn a_built_in_shortcut_that_was_taken_away_is_gone_and_only_for_its_command() {
    let user = [unbind("auri+t", "read.window-title", None, None), unbind("auri+r", "read.focus", None, None)];
    let b = effective(Layout::Desktop, &user);
    assert_eq!(b.chords.command(&g("auri+t")), None);
    assert_eq!(b.chords.command(&g("auri+r")), Some("ocr.recognize"), "taking it from a command that does not have it changes nothing");
    let user = [unbind("h", "nav.heading.next", None, LETTERS)];
    let b = effective(Layout::Desktop, &user);
    assert_eq!(b.layers[1].keymap.command(&g("h")), None);
    assert_eq!(b.layers[1].keymap.command(&g("shift+h")), Some("nav.heading.previous"));
    assert!(b.layers[1].characters, "the group still holds the keys that type");
}

#[test]
fn keys_that_are_no_command_reach_the_page_when_they_are_not_trapped() {
    let trapped = effective(Layout::Desktop, &[]);
    let free = trapped.clone().trapping(false);
    assert!(trapped.layers[1].characters && !free.layers[1].characters);
    assert_eq!(free.layers[1].keymap, trapped.layers[1].keymap, "the letters are commands all the same");
    let others = |b: &Bindings| b.layers.iter().enumerate().filter(|(i, _)| *i != 1).map(|(_, l)| l.clone()).collect::<Vec<_>>();
    assert_eq!(others(&free), others(&trapped), "the other groups are as they were: Auri's prompts take what is typed");
    assert_eq!(free.trapping(true), trapped);
}

#[test]
fn a_plain_key_given_to_a_command_of_browse_mode_means_one_thing_among_the_groups_that_are_on_together() {
    // Down is a key of the moving group; given to a letter command it leaves that group.
    let user = [bind("down", "nav.slider.next", None, LETTERS)];
    let b = effective(Layout::Desktop, &user);
    assert_eq!(b.layers[1].keymap.command(&g("down")), Some("nav.slider.next"));
    assert_eq!(b.layers[0].keymap.command(&g("down")), None);
    // Auri's own prompts stand alone and keep their Down.
    assert_eq!(b.layers[4].keymap.command(&g("down")), Some("modal.next"));
    assert_eq!(b.chords, Keymap::for_layout(Layout::Desktop));
}

#[test]
fn a_shortcut_goes_among_the_chords_with_the_auri_key_and_into_the_command_s_group_without_it() {
    assert_eq!(place(&g("auri+f6"), "nav.heading.next"), Ok(None));
    assert_eq!(place(&g("j"), "nav.heading.next"), Ok(LETTERS));
    assert_eq!(place(&g("j"), "nav.slider.next"), Ok(LETTERS), "a command of the family without a key of its own");
    assert_eq!(place(&g("f6"), "browse.next"), Ok(BROWSE));
    assert_eq!(place(&g("control+alt+j"), "table.next-row"), Ok(BROWSE));
    // Object navigation goes where the Auri Cursor's keys are: on the keypad by itself too.
    let review = crate::user::layer_index("review");
    assert_eq!(place(&g("kpminus"), "object.parent"), Ok(review));
    assert_eq!(place(&g("kpminus"), "review.next-mode"), Ok(review));
    assert_eq!(place(&g("k"), "read.window-title"), Err(Refusal::NeedsAuri));
    assert_eq!(place(&g("control+k"), "auri.quit"), Err(Refusal::NeedsAuri));
    assert_eq!(place(&g("f6"), "modal.accept"), Err(Refusal::ReadOnly));
    assert_eq!(place(&g("f6"), "mode.browse"), Err(Refusal::ReadOnly));
    assert_eq!(place(&g("auri+f6"), "modal.accept"), Ok(None));
}

#[test]
fn a_shortcut_that_another_command_has_is_found_where_both_could_be_met() {
    assert_eq!(check(&[], &g("auri+f6"), "read.focus", None), Check::Free);
    assert_eq!(check(&[], &g("auri+t"), "read.focus", None), Check::Taken { command: "read.window-title".into() });
    assert_eq!(check(&[], &g("auri+tab"), "read.focus", None), Check::Refused(Refusal::SameCommand));
    // A shortcut of one layout is in the way in that layout only.
    assert_eq!(check(&[], &g("auri+l"), "read.focus", Some(Layout::Desktop)), Check::Free);
    assert_eq!(check(&[], &g("auri+l"), "read.focus", Some(Layout::Laptop)), Check::Taken { command: "read.line".into() });
    assert_eq!(check(&[], &g("auri+l"), "read.focus", None), Check::Taken { command: "read.line".into() });
    assert_eq!(check(&[], &g("auri+l"), "read.line", None), Check::Free, "it has it in one layout only: for all layouts it is new");
    // Plain keys: across the groups that are on together, not against the chords.
    assert_eq!(check(&[], &g("k"), "nav.heading.next", None), Check::Taken { command: "nav.link.next".into() });
    assert_eq!(check(&[], &g("down"), "nav.heading.next", None), Check::Taken { command: "browse.next".into() });
    assert_eq!(check(&[], &g("j"), "nav.heading.next", None), Check::Free);
    assert_eq!(check(&[], &g("tab"), "nav.heading.next", None), Check::Refused(Refusal::ReadOnly), "Tab's group cannot be changed");
    assert_eq!(check(&[], &g("j"), "read.focus", None), Check::Refused(Refusal::NeedsAuri));
    // What the user changed counts.
    let user = [bind("auri+f6", "read.status-bar", None, None), unbind("auri+t", "read.window-title", None, None)];
    assert_eq!(check(&user, &g("auri+f6"), "read.focus", None), Check::Taken { command: "read.status-bar".into() });
    assert_eq!(check(&user, &g("auri+t"), "read.focus", None), Check::Free);
}

#[test]
fn giving_a_shortcut_that_is_taken_moves_it_and_says_so_in_the_list() {
    let mut user = Vec::new();
    add(&mut user, g("auri+t"), "read.focus", None);
    assert_eq!(user, [unbind("auri+t", "read.window-title", None, None), bind("auri+t", "read.focus", None, None)]);
    let b = effective(Layout::Desktop, &user);
    assert_eq!(b.chords.command(&g("auri+t")), Some("read.focus"));
    let shown = listed(&user);
    assert!(!shown.iter().any(|l| l.command == "read.window-title"), "the command that lost it lists it no more");
    let focus: Vec<(String, bool)> = shown.iter().filter(|l| l.command == "read.focus").map(|l| (l.gesture.to_string(), l.user)).collect();
    assert_eq!(focus, [("auri+tab".to_string(), false), ("auri+t".to_string(), true)]);
    // Given on to a third command, the user's own entry moves; nothing piles up.
    add(&mut user, g("auri+t"), "speech.stop", None);
    assert_eq!(user, [unbind("auri+t", "read.window-title", None, None), bind("auri+t", "speech.stop", None, None)]);
}

#[test]
fn giving_a_shortcut_for_one_layout_leaves_the_other_layout_as_it_was() {
    // The user's own shortcut for every layout stays in the other layout.
    let mut user = vec![bind("auri+f6", "read.status-bar", None, None)];
    assert_eq!(check(&user, &g("auri+f6"), "read.focus", Some(Layout::Desktop)), Check::Taken { command: "read.status-bar".into() });
    add(&mut user, g("auri+f6"), "read.focus", Some(Layout::Desktop));
    assert_eq!(user, [bind("auri+f6", "read.status-bar", Some(Layout::Laptop), None), bind("auri+f6", "read.focus", Some(Layout::Desktop), None)]);
    assert_eq!(effective(Layout::Desktop, &user).chords.command(&g("auri+f6")), Some("read.focus"));
    assert_eq!(effective(Layout::Laptop, &user).chords.command(&g("auri+f6")), Some("read.status-bar"));
    // A built-in shortcut taken away in every layout and given back in one stays away in the other.
    let mut user = vec![unbind("auri+t", "read.window-title", None, None)];
    add(&mut user, g("auri+t"), "read.window-title", Some(Layout::Desktop));
    assert_eq!(user, [unbind("auri+t", "read.window-title", Some(Layout::Laptop), None)]);
    assert_eq!(effective(Layout::Desktop, &user).chords.command(&g("auri+t")), Some("read.window-title"));
    assert_eq!(effective(Layout::Laptop, &user).chords.command(&g("auri+t")), None);
    // Plain keys of groups that are on together: the same.
    let mut user = vec![bind("j", "nav.slider.next", None, LETTERS)];
    add(&mut user, g("j"), "browse.next", Some(Layout::Laptop));
    assert_eq!(effective(Layout::Desktop, &user).layers[1].keymap.command(&g("j")), Some("nav.slider.next"));
    assert_eq!(effective(Layout::Laptop, &user).layers[0].keymap.command(&g("j")), Some("browse.next"));
    assert_eq!(effective(Layout::Laptop, &user).layers[1].keymap.command(&g("j")), None);
    // Removing it from one layout leaves the other too.
    let mut user = vec![bind("auri+f6", "read.focus", None, None)];
    remove(&mut user, g("auri+f6"), "read.focus", Some(Layout::Desktop), None);
    assert_eq!(user, [bind("auri+f6", "read.focus", Some(Layout::Laptop), None)]);
    // Given for every layout, it replaces what each layout had.
    let mut user = vec![bind("auri+f6", "read.status-bar", Some(Layout::Laptop), None), bind("auri+f6", "read.focus", Some(Layout::Desktop), None)];
    add(&mut user, g("auri+f6"), "speech.stop", None);
    assert_eq!(user, [bind("auri+f6", "speech.stop", None, None)]);
}

#[test]
fn removing_forgets_what_the_user_added_and_records_what_was_built_in() {
    let mut user = vec![bind("auri+f6", "read.focus", None, None)];
    remove(&mut user, g("auri+f6"), "read.focus", None, None);
    assert_eq!(user, Vec::new());
    remove(&mut user, g("auri+tab"), "read.focus", None, None);
    assert_eq!(user, [unbind("auri+tab", "read.focus", None, None)]);
    assert!(!listed(&user).iter().any(|l| l.command == "read.focus"));
    // Adding it again is no change at all: the record of taking it away goes.
    add(&mut user, g("auri+tab"), "read.focus", None);
    assert_eq!(user, Vec::new());
    // A built-in shortcut of one layout is taken away for that layout.
    remove(&mut user, g("auri+up"), "read.line", Some(Layout::Desktop), None);
    assert_eq!(user, [unbind("auri+up", "read.line", Some(Layout::Desktop), None)]);
    // The keys of a group that cannot be changed stay.
    let mut user = Vec::new();
    remove(&mut user, g("escape"), "modal.cancel", None, Some(4));
    assert_eq!(user, Vec::new());
}

#[test]
fn the_list_says_for_which_layouts_a_shortcut_is_and_whose_it_is() {
    let shown = listed(&[]);
    let of = |command: &str| -> Vec<(String, Option<Layout>, Option<usize>)> {
        shown.iter().filter(|l| l.command == command).map(|l| (l.gesture.to_string(), l.layout, l.layer)).collect()
    };
    assert_eq!(of("read.window-title"), [("auri+t".to_string(), None, None)]);
    assert_eq!(of("read.line"), [("auri+l".to_string(), Some(Layout::Laptop), None), ("auri+up".to_string(), Some(Layout::Desktop), None)]);
    assert_eq!(of("nav.heading.next"), [("h".to_string(), None, LETTERS)]);
    assert!(shown.iter().all(|l| !l.user));
    // What the desktop layout has, and what only the laptop layout has.
    let (desktop, laptop) = (Keymap::for_layout(Layout::Desktop), Keymap::for_layout(Layout::Laptop));
    let only_laptop = laptop.bindings().filter(|(g, c)| desktop.command(g) != Some(*c)).count();
    // The keys for an office text that are browse mode's are listed there: those
    // for tables, and Enter (two keys), Space, Tab and Shift+Tab. So are those
    // of a text that is only read.
    let borrowed = ["office-table", "read-only"].map(|name| layer_index(name).unwrap());
    let in_groups = |layout: Layout| {
        let layers = Keymap::layers_for(layout);
        layers.iter().enumerate().filter(|(i, _)| !borrowed.contains(i)).map(|(_, l)| l.keymap.bindings().count()).sum::<usize>() - 5
    };
    let groups_only_laptop = Keymap::layers_for(Layout::Laptop)
        .iter()
        .zip(Keymap::layers_for(Layout::Desktop))
        .map(|(l, d)| l.keymap.bindings().filter(|(g, c)| d.keymap.command(g) != Some(*c)).count())
        .sum::<usize>();
    // And the keys of a braille display, for every layout.
    let display = auri_braille::keys::BUILT_IN.len();
    let total = desktop.bindings().count() + only_laptop + in_groups(Layout::Desktop) + groups_only_laptop + display;
    assert_eq!(shown.len(), total, "every built-in shortcut once");
    // The same list twice: the order does not depend on chance.
    assert_eq!(listed(&[]), shown);
}

#[test]
fn a_later_change_wins_over_an_earlier_one() {
    let user = [bind("auri+f6", "read.focus", None, None), bind("auri+f6", "speech.stop", None, None)];
    assert_eq!(effective(Layout::Desktop, &user).chords.command(&g("auri+f6")), Some("speech.stop"));
    let user = [bind("auri+f6", "read.focus", None, None), unbind("auri+f6", "read.focus", None, None)];
    assert_eq!(effective(Layout::Desktop, &user).chords.command(&g("auri+f6")), None);
}

#[test]
fn a_plain_key_joins_the_keys_of_review_only_when_it_is_on_the_keypad() {
    let review = layer_index("review");
    assert!(review.is_some() && editable(review));
    assert_eq!(place(&g("kp0"), "review.to-focus"), Ok(review));
    assert_eq!(place(&g("a"), "review.to-focus"), Err(Refusal::NeedsAuri), "a key that types would be lost in every application");
    assert_eq!(place(&g("auri+a"), "review.to-focus"), Ok(None));
    // In the laptop layout the keypad reviews nothing until the user says so.
    assert_eq!(effective(Layout::Laptop, &[]).layers[review.unwrap()].keymap.bindings().count(), 0);
}

#[test]
fn the_keys_that_move_the_caret_of_a_text_only_read_are_browse_mode_s_as_the_user_has_them() {
    let keys = |b: &Bindings| b.layers[layer_index("read-only").unwrap()].keymap.clone();
    let browse = layer_index("browse");
    let built_in = keys(&effective(Layout::Desktop, &[]));
    assert_eq!(built_in.command(&g("down")), Some("browse.next"));
    assert_eq!(built_in.command(&g("h")), None, "a letter is the application's");
    assert!(listed(&[]).iter().all(|l| l.layer != layer_index("read-only")), "the borrowed keys are not listed on their own");
    let user = [unbind("control+end", "browse.bottom", None, browse), bind("control+down", "browse.bottom", None, browse)];
    let changed = keys(&effective(Layout::Desktop, &user));
    assert_eq!(changed.command(&g("control+end")), None);
    assert_eq!(changed.command(&g("control+down")), Some("browse.bottom"));
}

#[test]
fn the_keys_for_tables_of_an_office_text_are_browse_mode_s_as_the_user_has_them() {
    let office = layer_index("office-table");
    let office_keys = |b: &Bindings| office.and_then(|i| b.layers.get(i)).map(|l| l.keymap.clone()).unwrap();
    // As built in: the same keys as browse mode's, and listed once, for browse mode.
    let built_in = office_keys(&effective(Layout::Desktop, &[]));
    assert_eq!(built_in.command(&g("control+alt+down")), Some("table.next-row"));
    assert!(listed(&[]).iter().all(|l| l.layer != office), "the borrowed keys are not listed on their own");
    // A key the user gives a table command in browse mode works in an office table too.
    let user = [unbind("control+alt+down", "table.next-row", None, BROWSE), bind("control+alt+j", "table.next-row", None, BROWSE)];
    let changed = office_keys(&effective(Layout::Desktop, &user));
    assert_eq!(changed.command(&g("control+alt+down")), None);
    assert_eq!(changed.command(&g("control+alt+j")), Some("table.next-row"));
    // Only the keys for tables are borrowed.
    assert_eq!(changed.command(&g("h")), None);
}

#[test]
fn browse_mode_in_an_office_text_has_the_keys_of_browse_mode_as_the_user_has_them() {
    let layer = layer_index("office-browse");
    let keys = |user: &[UserBinding]| layer.and_then(|i| effective(Layout::Desktop, user).layers.get(i).map(|l| l.keymap.clone())).unwrap();
    let built_in = keys(&[]);
    assert_eq!(built_in.command(&g("enter")), Some("browse.activate"));
    assert_eq!(built_in.command(&g("tab")), Some("browse.tab-next"));
    // Its own: a page break is not written, nothing is deleted.
    assert_eq!(built_in.command(&g("control+enter")), Some("browse.activate"));
    for key in ["backspace", "delete", "control+delete", "shift+enter", "alt+enter", "kpdelete", "control+tab", "control+-"] {
        assert_eq!(built_in.command(&g(key)), Some("browse.keep-key"), "{key}");
    }
    // The arrows and what selects stay the application's.
    for key in ["down", "control+right", "home", "shift+right", "control+a", "control+c", "applications"] {
        assert_eq!(built_in.command(&g(key)), None, "{key}");
    }
    // Listed once, for browse mode; its own keys for itself.
    let listed = listed(&[]);
    let of = |key: &str, command: &str| listed.iter().filter(|l| l.gesture == g(key) && l.command == command).map(|l| l.layer).collect::<Vec<_>>();
    assert_eq!(of("enter", "browse.activate"), [BROWSE]);
    assert_eq!(of("control+enter", "browse.activate"), [layer]);
    // Another key for following a link follows one here too.
    let user = [unbind("space", "browse.activate", None, BROWSE), bind("control+alt+j", "browse.activate", None, BROWSE)];
    let changed = keys(&user);
    assert_eq!(changed.command(&g("control+alt+j")), Some("browse.activate"));
    // The one taken from it types no blank into the document.
    assert_eq!(changed.command(&g("space")), Some("browse.keep-key"));
    // A key given to a command of browse mode on the web deletes nothing here,
    // and may be given to one: this group is no hindrance.
    assert_eq!(check(&[], &g("backspace"), "browse.previous", None), Check::Free);
    assert_eq!(check(&[], &g("shift+delete"), "nav.heading.next", None), Check::Free);
    let mut user = Vec::new();
    add(&mut user, g("backspace"), "browse.previous", None);
    add(&mut user, g("enter"), "browse.next", None);
    let changed = keys(&user);
    assert_eq!(changed.command(&g("backspace")), Some("browse.keep-key"));
    assert_eq!(changed.command(&g("enter")), Some("browse.keep-key"));
}

#[test]
fn the_office_commands_have_a_key_in_every_layout() {
    for layout in LAYOUTS {
        let b = effective(*layout, &[]);
        for command in
            ["read.formula", "read.formatting", "read.comment", "table.set-column-headers", "table.set-row-headers", "table.spreadsheet-row"]
        {
            let keys = b.chords.bindings().filter(|(_, c)| *c == command).count();
            assert_eq!(keys, 1, "{command} has one key in {layout:?}");
        }
    }
    // Typed without Shift on any layout: a letter, not a sign.
    assert_eq!(effective(Layout::Desktop, &[]).chords.command(&g("auri+alt+f")), Some("read.formula"));
}

#[test]
fn the_keys_of_a_braille_display_are_shortcuts_of_their_own() {
    // As NVDA writes them, and back.
    let back = g("br(brltty):FWINLT");
    assert_eq!(back.to_string(), "br(brltty):fwinlt");
    assert_eq!(back.display_key(), Some("fwinlt"));
    assert_eq!(Gesture::parse("br(brltty):nothing"), None);
    assert_eq!(g("auri+t").display_key(), None);
    // NVDA's keys of BRLTTY's displays, for every layout, and not among the keyboard's.
    let built_in = effective(Layout::Desktop, &[]);
    assert!(built_in.display.contains(&("fwinlt".to_string(), "braille.scroll-back".to_string())));
    assert!(built_in.display.contains(&("route".to_string(), "braille.route-to".to_string())));
    assert_eq!(built_in.chords.command(&back), None);
    assert!(listed(&[]).iter().any(|l| l.gesture == back && l.command == "braille.scroll-back" && l.layout.is_none() && !l.user));
    // Given to another command, in no group: it is no key of the keyboard.
    assert_eq!(place(&g("br(brltty):home"), "read.time"), Ok(None));
    assert_eq!(check(&[], &back, "read.time", None), Check::Taken { command: "braille.scroll-back".into() });
    let mut user = Vec::new();
    add(&mut user, back, "read.time", None);
    add(&mut user, g("br(brltty):home"), "read.focus", None);
    let changed = effective(Layout::Laptop, &user);
    assert!(changed.display.contains(&("fwinlt".to_string(), "read.time".to_string())));
    assert!(changed.display.contains(&("home".to_string(), "read.focus".to_string())));
    assert!(!changed.display.iter().any(|(_, c)| c == "braille.scroll-back"));
}

#[test]
fn what_an_add_on_proposes_is_in_force_where_it_takes_nothing_away() {
    let free = g("auri+control+alt+shift+j");
    assert_eq!(effective(Layout::Desktop, &[]).chords.command(&free), None);
    let proposed: Vec<Proposed> = vec![
        (free, "addon:clock:say".into()),
        // A built-in shortcut stays what it is.
        (g("auri+alt+f"), "addon:clock:steal".into()),
        // Of two add-ons that propose the same keys, the first has them.
        (free, "addon:other:say".into()),
        // Without the Auri modifier, and a key of a braille display: never.
        (g("control+alt+j"), "addon:clock:plain".into()),
        (g("br(brltty):home"), "addon:clock:display".into()),
    ];
    for layout in LAYOUTS {
        let keys = effective_with(*layout, &proposed, &[]);
        assert_eq!(keys.chords.command(&free), Some("addon:clock:say"));
        assert_eq!(keys.chords.command(&g("auri+alt+f")), effective(*layout, &[]).chords.command(&g("auri+alt+f")));
        assert!(!keys.chords.bindings().any(|(_, c)| c.starts_with("addon:") && c != "addon:clock:say"));
        assert!(!keys.display.iter().any(|(_, c)| c.starts_with("addon:")));
    }
    // Listed as a built-in shortcut is.
    let shown = listed_with(&proposed, &[]);
    assert!(shown.iter().any(|l| l.gesture == free && l.command == "addon:clock:say" && !l.user && l.layout.is_none()));
    // The user's own shortcut on the same keys comes first, whenever the add-on arrived.
    let mut user = Vec::new();
    assert_eq!(check_with(&proposed, &user, &free, "read.time", None), Check::Taken { command: "addon:clock:say".into() });
    add_with(&proposed, &mut user, free, "read.time", None);
    assert_eq!(effective_with(Layout::Desktop, &proposed, &user).chords.command(&free), Some("read.time"));
    assert_eq!(effective(Layout::Desktop, &user).chords.command(&free), Some("read.time"));
    // The user had the keys before the add-on came: nothing in the user's list names the add-on.
    let mut before = Vec::new();
    add(&mut before, free, "read.time", None);
    assert!(before.iter().all(|u| !u.command.starts_with("addon:")));
    assert_eq!(effective_with(Layout::Desktop, &proposed, &before).chords.command(&free), Some("read.time"));
    // A key kept for a command to come is no add-on's, in the layout it is kept in.
    for (key, _, kept_in) in crate::keymap::RESERVED {
        let kept = vec![(g(key), "addon:clock:kept".to_string())];
        for layout in LAYOUTS {
            let has = effective_with(*layout, &kept, &[]).chords.command(&g(key)).is_some_and(|c| c.starts_with("addon:"));
            // In the other layout it is the add-on's when no command of Auri's has it there.
            let free = effective(*layout, &[]).chords.command(&g(key)).is_none();
            assert_eq!(has, free && kept_in.is_some_and(|of| of != *layout), "{key} in {layout:?}");
        }
    }
    // Taken away by the user, it stays away; given another key, it has that one.
    let mut user = Vec::new();
    remove_with(&proposed, &mut user, free, "addon:clock:say", None, None);
    assert_eq!(user, vec![UserBinding { gesture: free, command: "addon:clock:say".into(), layout: None, layer: None, unbind: true }]);
    assert_eq!(effective_with(Layout::Desktop, &proposed, &user).chords.command(&free), None);
    let other = g("auri+control+alt+shift+k");
    add_with(&proposed, &mut user, other, "addon:clock:say", None);
    assert_eq!(effective_with(Layout::Laptop, &proposed, &user).chords.command(&other), Some("addon:clock:say"));
}

#[test]
fn the_keys_of_the_resource_monitor_stay_whatever_the_user_gives_the_same_keys_to() {
    let monitor = layer_index("resources").unwrap();
    let user = [bind("c", "nav.slider.next", None, LETTERS), bind("space", "browse.next-page", None, Some(0))];
    let b = effective(Layout::Desktop, &user);
    assert_eq!(b.layers[1].keymap.command(&g("c")), Some("nav.slider.next"));
    assert_eq!(b.layers[monitor].keymap.command(&g("c")), Some("resources.cpu"));
    assert_eq!(b.layers[monitor].keymap.command(&g("space")), Some("resources.summary"));
    assert!(b.layers[monitor].front && !b.layers[monitor].exclusive);
    // A report can be given a shortcut with the Auri key; its plain key stays as it is.
    assert_eq!(place(&g("auri+shift+g"), "resources.gpu"), Ok(None));
    assert_eq!(place(&g("x"), "resources.gpu"), Err(Refusal::ReadOnly));
}

#[test]
fn the_keys_that_go_back_through_what_was_said_are_function_keys_and_can_be_changed() {
    let said = layer_index("said");
    assert_eq!(place(&g("f12"), "said.copy"), Ok(said));
    // Those that have no plain key by default can have one, and all can have one with the Auri key.
    assert_eq!(place(&g("control+f9"), "said.list"), Ok(said));
    assert_eq!(place(&g("auri+j"), "said.before"), Ok(None));
    // They are on whatever has focus: any other key would be lost to every application.
    for key in ["k", "control+k", "down", "shift+escape", "kp5"] {
        assert_eq!(place(&g(key), "said.before"), Err(Refusal::NeedsAuri), "{key}");
    }
    // F12 given up: it is the applications' again.
    let mut user = Vec::new();
    remove(&mut user, g("f12"), "said.copy", None, said);
    assert_eq!(user, [unbind("f12", "said.copy", None, said)]);
    assert_eq!(effective(Layout::Desktop, &user).layers[13].keymap.command(&g("f12")), None);
    add(&mut user, g("f8"), "said.copy", None);
    assert_eq!(effective(Layout::Laptop, &user).layers[13].keymap.command(&g("f8")), Some("said.copy"));
    // A function key browse mode was given means one thing, also beside a prompt.
    add(&mut user, g("f8"), "browse.next-page", None);
    assert_eq!(effective(Layout::Laptop, &user).layers[13].keymap.command(&g("f8")), None);
}
