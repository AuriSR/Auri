//! The default keys: valid, each bound once, none on a reserved key, the groups of plain keys apart.
use super::*;

#[test]
fn defaults_are_valid_and_include_the_required_menu_binding() {
    for layout in [Layout::Desktop, Layout::Laptop] {
        let k = Keymap::for_layout(layout);
        assert_eq!(k.command(&Gesture::parse("auri+n").unwrap()), Some("menu.open"));
        assert_eq!(k.command(&Gesture::parse("auri+space").unwrap()), Some("mode.toggle"));
        assert_eq!(k.command(&Gesture::parse("AURI+Q").unwrap()), Some("auri.quit"));
        assert_eq!(k.command(&Gesture::parse("auri+control+q").unwrap()), Some("auri.restart"));
        assert_eq!(k.command(&Gesture::parse("auri+f11").unwrap()), Some("tray.open"));
        assert_eq!(k.command(&Gesture::parse("auri+control+f11").unwrap()), Some("table.spreadsheet-row"));
        // The keys of the add-on NVDA users go back through its speech with.
        for (key, command) in [("auri+shift+f11", "said.start-recording"), ("auri+shift+f12", "said.stop-recording"), ("auri+h", "said.list")] {
            assert_eq!(k.command(&Gesture::parse(key).unwrap()), Some(command));
        }
        for (key, command) in [("f12", "said.copy"), ("shift+f11", "said.before"), ("shift+f12", "said.after")] {
            assert_eq!(Keymap::layers_for(layout)[13].keymap.command(&Gesture::parse(key).unwrap()), Some(command));
        }
        assert_eq!(k.command(&Gesture::parse("auri+tab").unwrap()), Some("read.focus"));
        assert_eq!(k.command(&Gesture::parse("auri+f2").unwrap()), Some("input.pass-next-key"));
        assert_eq!(k.command(&Gesture::parse("auri+z").unwrap()), None);
    }
}

#[test]
fn layouts_differ_only_where_the_keypad_matters() {
    let (d, l) = (Keymap::for_layout(Layout::Desktop), Keymap::for_layout(Layout::Laptop));
    assert_eq!(d.command(&Gesture::parse("auri+up").unwrap()), Some("read.line"));
    assert_eq!(d.command(&Gesture::parse("auri+l").unwrap()), None);
    assert_eq!(l.command(&Gesture::parse("auri+l").unwrap()), Some("read.line"));
    assert_eq!(l.command(&Gesture::parse("auri+up").unwrap()), None);
    assert_eq!(
        d.bindings().count(),
        COMMON_BINDINGS.len() + DESKTOP_BINDINGS.len() + REVIEW_DESKTOP_BINDINGS.len() + CURSOR_COMMON_BINDINGS.len() + CURSOR_DESKTOP_BINDINGS.len()
    );
    assert_eq!(Layout::parse("Laptop"), Some(Layout::Laptop));
    assert_eq!(Layout::parse("tablet"), None);
}

#[test]
fn no_gesture_is_bound_twice_in_a_layout() {
    // A second binding of one gesture would take the first command's key away silently.
    for layout in [Layout::Desktop, Layout::Laptop] {
        let own = match layout {
            Layout::Desktop => DESKTOP_BINDINGS,
            Layout::Laptop => LAPTOP_BINDINGS,
        };
        let all: Vec<&str> =
            COMMON_BINDINGS.iter().chain(own).chain(review::chords(layout)).chain(cursors::chords(layout)).map(|(g, _)| *g).collect();
        let unique: std::collections::HashSet<Gesture> = all.iter().map(|g| Gesture::parse(g).unwrap()).collect();
        assert_eq!(unique.len(), all.len(), "a gesture is bound twice in {layout:?}");
        assert_eq!(Keymap::for_layout(layout).bindings().count(), all.len());
    }
}

#[test]
fn no_default_binding_sits_on_a_reserved_gesture() {
    for (text, future, layout) in RESERVED {
        let g = Gesture::parse(text).unwrap_or_else(|| panic!("reserved gesture {text} must parse"));
        for l in [Layout::Desktop, Layout::Laptop] {
            if layout.is_none_or(|x| x == l) {
                assert_eq!(Keymap::for_layout(l).command(&g), None, "{text} is reserved for {future}");
            }
        }
    }
    // The provisional binding that reported focus under an object-navigation name is gone.
    assert_eq!(Keymap::defaults().command(&Gesture::parse("auri+o").unwrap()), None);
}

#[test]
fn every_bound_command_has_exactly_one_gesture_per_layout() {
    for l in [Layout::Desktop, Layout::Laptop] {
        let k = Keymap::for_layout(l);
        let mut seen = std::collections::HashSet::new();
        for (_, c) in k.bindings() {
            assert!(seen.insert(c.to_string()), "{c} bound twice in {l:?}");
        }
    }
}

#[test]
fn nvda_s_key_opens_the_configuration_profiles_in_both_layouts() {
    let key = Gesture::parse("auri+control+p").unwrap();
    for l in [Layout::Desktop, Layout::Laptop] {
        assert_eq!(Keymap::for_layout(l).command(&key), Some("profiles.open"), "{l:?}");
    }
    assert!(RESERVED.iter().all(|(g, _, _)| Gesture::parse(g) != Some(key)), "kept for no other command");
}

#[test]
fn the_groups_of_plain_keys_hold_the_keys_of_browse_mode() {
    let layers = Keymap::layers();
    // Five groups of browse mode and Auri's lists, the keypad of the
    // Auri Cursor after them, the keys that open a combo box, the keys of
    // the Touch Cursor, the keys for the cells of a table of an office
    // document, the keys of a recognition result, those of a formula,
    // browse mode in a text of an office program, the Resource Monitor,
    // going back through what Auri said, the caret of a text that is only
    // read, the first letters of the items of a list, and what a
    // notification offers to do.
    assert_eq!(layers.len(), 17);
    assert_eq!(layers[12].keymap.command(&Gesture::parse("shift+g").unwrap()), Some("resources.gpu-memory"));
    assert_eq!(layers.iter().map(|l| l.front).collect::<Vec<_>>(), [vec![false; 12], vec![true], vec![false; 4]].concat(), "it alone is in front of the others");
    assert_eq!(layers[6].keymap.command(&Gesture::parse("alt+down").unwrap()), Some("focus.open-or-close"));
    assert_eq!(layers[6].keymap.command(&Gesture::parse("alt+up").unwrap()), Some("focus.open-or-close"));
    let (moving, letters, tab, escape, modal) = (&layers[0], &layers[1], &layers[2], &layers[3], &layers[4]);
    let g = |text: &str| Gesture::parse(text).unwrap();
    assert_eq!(moving.keymap.command(&g("right")), Some("browse.next-character"));
    assert_eq!(moving.keymap.command(&g("shift+control+left")), Some("select.previous-word"));
    assert_eq!(moving.keymap.command(&g("control+c")), Some("select.copy"));
    // NVDA's keys that are passed on to the page, and Alt+Down for what opens.
    for key in ["shift+f10", "applications", "shift+applications", "control+enter", "alt+kpenter", "control+shift+kpenter"] {
        assert_eq!(moving.keymap.command(&g(key)), Some("browse.pass-through"), "{key}");
    }
    assert_eq!(moving.keymap.command(&g("alt+down")), Some("browse.next-sentence"));
    assert_eq!(moving.keymap.command(&g("alt+up")), Some("browse.previous-sentence"));
    assert!(!moving.characters, "the keys that move take no letters with them");
    // NVDA+V, as NVDA has it.
    assert_eq!(Keymap::defaults().command(&g("auri+v")), Some("browse.screen-layout"));
    assert_eq!(letters.keymap.command(&g("h")), Some("nav.heading.next"));
    assert_eq!(letters.keymap.command(&g("shift+3")), Some("nav.heading-3.previous"));
    assert_eq!(letters.keymap.command(&g("shift+comma")), Some("browse.container-start"));
    assert!(letters.characters, "letters bound to nothing do not reach the page");
    assert_eq!(tab.keymap.command(&g("shift+tab")), Some("browse.tab-previous"));
    assert_eq!(escape.keymap.command(&g("escape")), Some("mode.browse"));
    assert_eq!(modal.keymap.command(&g("enter")), Some("modal.accept"));
    assert!(modal.characters);
}

#[test]
fn groups_that_may_be_on_together_bind_different_keys() {
    let layers = Keymap::layers();
    // Auri's own lists and prompts stand alone, and so do the Touch
    // Cursor, a recognition result and a formula; the keypad of the Auri Cursor does not.
    assert_eq!(layers.iter().map(|l| l.exclusive).collect::<Vec<_>>(), [false, false, false, false, true, false, false, true, false, true, true, false, false, false, false, false, false]);
    // Every other pair may be on at once: no key means two things. But
    // for the keys that open a combo box, which browse mode has for a
    // control of the page that opens: the state owner asks for that
    // group only where the keys of browse mode are not on.
    // The same goes for the keys of the cells of an office document's
    // table, which are on only where the browse mode of a page is not. The
    // keys of browse mode in such a document stand behind all the others:
    // what they keep from it is what no other group has a use for. The
    // Resource Monitor's stand in front of all of them while it is on.
    // A text that is only read has some keys of browse mode, where no page is,
    // and so has a notification in a list.
    let (moving, opening, office_table, office_browse, read_only, notification) = (0, 6, 8, 11, 14, 16);
    let together: Vec<(usize, &KeyLayer)> = layers.iter().enumerate().filter(|(_, l)| !l.exclusive && !l.front).collect();
    for (at, (i, one)) in together.iter().enumerate() {
        for (j, other) in &together[at + 1..] {
            if [(moving, opening), (moving, office_table), (moving, read_only), (moving, notification), (office_browse, read_only)].contains(&(*i, *j)) || *j == office_browse {
                continue;
            }
            for (gesture, command) in one.keymap.bindings() {
                assert_eq!(other.keymap.command(gesture), None, "{gesture} is {command} too");
            }
        }
    }
    assert!(layers[opening].keymap.bindings().all(|(g, _)| layers[moving].keymap.command(g).is_some()));
    // What is beside the groups that stand alone has no key that one of them has.
    for beside in layers.iter().filter(|l| l.beside) {
        for (gesture, command) in beside.keymap.bindings() {
            assert!(layers.iter().filter(|l| l.exclusive).all(|l| l.keymap.command(gesture).is_none()), "{gesture} is {command} too");
        }
    }
    // The group that stands alone does share keys with the others: that is why it must.
    let modal = &layers[4].keymap;
    assert!(together.iter().any(|(_, l)| l.keymap.bindings().any(|(g, _)| modal.command(g).is_some())));
}

#[test]
fn a_prompt_holds_the_keys_that_would_move_the_page_behind_it() {
    let modal = &Keymap::layers()[4].keymap;
    let g = |text: &str| Gesture::parse(text).unwrap();
    assert_eq!(modal.command(&g("pageup")), Some("modal.page-up"));
    assert_eq!(modal.command(&g("pagedown")), Some("modal.page-down"));
    assert_eq!(modal.command(&g("delete")), Some("modal.ignore"));
    assert_eq!(modal.command(&g("shift+enter")), Some("modal.move"));
    assert_eq!(modal.command(&g("shift+kpenter")), modal.command(&g("shift+enter")));
    assert_eq!(modal.command(&g("kpenter")), modal.command(&g("enter")));
}

#[test]
fn bindings_can_be_changed() {
    let mut k = Keymap::defaults();
    let g = Gesture::parse("auri+z").unwrap();
    k.bind(g, "speech.stop");
    assert_eq!(k.command(&g), Some("speech.stop"));
    k.unbind(&g);
    assert_eq!(k.command(&g), None);
}
