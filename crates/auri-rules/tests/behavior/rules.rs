//! Behavior tests for the presentation rules: one assertion per documented rule.
use auri_ax::{NodeId, Protection, Role, Snapshot, State, StateSet, Toolkit, Value};
use auri_rules::{present, present_change, render_speech, Context, Lexicon, Reason, Settings};

fn node(n: u32) -> NodeId {
    NodeId::new(":1.1", format!("/a/{n}"), 0)
}
fn snap(n: u32, role: Role, name: &str, states: &[State]) -> Snapshot {
    let mut all = vec![State::Enabled, State::Sensitive, State::Showing, State::Visible];
    all.extend_from_slice(states);
    Snapshot { node: Some(node(n)), role: Some(role), name: name.into(), states: StateSet::of(&all), toolkit: Toolkit::Gtk3, ..Default::default() }
}
fn say(s: &Snapshot) -> String {
    render_speech(&present(s, Reason::Focus, &Context::default(), &Settings::default()), &Lexicon::default())
}
fn say_in(s: &Snapshot, ancestors: &[Snapshot], previous: &[NodeId]) -> String {
    let ctx = Context { ancestors, previous_chain: previous, ..Default::default() };
    render_speech(&present(s, Reason::Focus, &ctx, &Settings::default()), &Lexicon::default())
}

#[test]
fn name_then_role() {
    assert_eq!(say(&snap(1, Role::Button, "Save", &[State::Focusable])), "Save, button");
}

#[test]
fn check_box_announces_both_polarities() {
    assert_eq!(say(&snap(1, Role::CheckBox, "Play sound", &[State::Focusable, State::Checked])), "Play sound, check box, checked");
    assert_eq!(say(&snap(1, Role::CheckBox, "Show banner", &[State::Focusable])), "Show banner, check box, not checked");
    assert_eq!(say(&snap(1, Role::CheckBox, "All", &[State::Focusable, State::Indeterminate])), "All, check box, partially checked");
}

#[test]
fn radio_button_with_position() {
    let mut s = snap(1, Role::RadioButton, "Monthly", &[State::Focusable, State::Checked]);
    s.position = Some((2, 3));
    assert_eq!(say(&s), "Monthly, radio button, checked, 2 of 3");
}

#[test]
fn toggle_and_switch() {
    assert_eq!(say(&snap(1, Role::ToggleButton, "Bold", &[State::Focusable, State::Pressed])), "Bold, toggle button, pressed");
    assert_eq!(say(&snap(1, Role::Switch, "Wi-Fi", &[State::Focusable, State::Checked])), "Wi-Fi, switch, on");
    assert_eq!(say(&snap(1, Role::Switch, "Wi-Fi", &[State::Focusable])), "Wi-Fi, switch, off");
}

#[test]
fn slider_reads_value() {
    let mut s = snap(1, Role::Slider, "Volume", &[State::Focusable]);
    s.value = Some(Value { current: 40.0, minimum: 0.0, maximum: 100.0, text: None });
    assert_eq!(say(&s), "Volume, slider, 40");
    s.value = Some(Value { current: 40.0, minimum: 0.0, maximum: 100.0, text: Some("40 percent".into()) });
    assert_eq!(say(&s), "Volume, slider, 40 percent");
}

#[test]
fn entries_never_carry_content() {
    let mut e = snap(1, Role::Entry, "Search", &[State::Focusable, State::Editable]);
    e.protection = Protection::Possible;
    assert_eq!(say(&e), "Search, edit");
    let mut p = snap(2, Role::PasswordEntry, "Password", &[State::Focusable, State::Editable]);
    p.protection = Protection::Protected;
    assert_eq!(say(&p), "Password, password edit");
}

#[test]
fn list_and_menu_items_omit_the_role_word_when_named() {
    let mut li = snap(1, Role::ListItem, "report.odt", &[State::Focusable]);
    li.position = Some((4, 12));
    assert_eq!(say(&li), "report.odt, 4 of 12");
    assert_eq!(say(&snap(2, Role::MenuItem, "Open…", &[State::Focusable])), "Open…");
}

#[test]
fn unnamed_interactive_object_is_never_silent() {
    assert_eq!(say(&snap(1, Role::Button, "", &[State::Focusable])), "unlabeled, button");
    assert_eq!(say(&snap(1, Role::ListItem, "  ", &[State::Focusable])), "unlabeled, list item");
}

#[test]
fn unavailable_is_spoken() {
    let s = Snapshot {
        node: Some(node(1)),
        role: Some(Role::Button),
        name: "Save".into(),
        states: StateSet::of(&[State::Showing]),
        ..Default::default()
    };
    assert_eq!(say(&s), "Save, button, unavailable");
}

#[test]
fn link_and_heading() {
    assert_eq!(say(&snap(1, Role::Link, "Documentation", &[State::Focusable, State::Visited])), "Documentation, link, visited");
    let mut h = snap(2, Role::Heading, "Installation", &[]);
    h.level = Some(2);
    assert_eq!(say(&h), "Installation, heading level 2");
}

#[test]
fn a_level_bar_is_called_so_and_says_its_value() {
    let mut meter = snap(3, Role::LevelBar, "Password strength", &[]);
    meter.value = Some(auri_ax::Value { current: 0.6, minimum: 0.0, maximum: 1.0, text: None });
    assert_eq!(say(&meter), "Password strength, level bar, 0.6");
    // What the page or toolkit says of its value is said instead.
    meter.value = Some(auri_ax::Value { current: 0.6, minimum: 0.0, maximum: 1.0, text: Some("strong".into()) });
    assert_eq!(say(&meter), "Password strength, level bar, strong");
}

#[test]
fn expandable_states() {
    assert_eq!(say(&snap(1, Role::ComboBox, "Language", &[State::Focusable, State::Expandable])), "Language, combo box, collapsed");
    let mut t = snap(2, Role::TreeItem, "src", &[State::Focusable, State::Expandable, State::Expanded]);
    t.level = Some(2);
    t.position = Some((1, 5));
    assert_eq!(say(&t), "level 2, src, expanded, 1 of 5");
}

#[test]
fn a_row_of_a_tree_says_its_level_only_when_it_changed() {
    let at = |s: &Snapshot, previous_level: Option<u32>, reason: Reason| {
        let ctx = Context { previous_level, ..Default::default() };
        render_speech(&present(s, reason, &ctx, &Settings::default()), &Lexicon::default())
    };
    let mut item = snap(1, Role::TreeItem, "main.rs", &[State::Focusable]);
    item.level = Some(2);
    item.position = Some((2, 3));
    // Come into the tree, and moved to another level: said first.
    assert_eq!(at(&item, None, Reason::Focus), "level 2, main.rs, 2 of 3");
    assert_eq!(at(&item, Some(1), Reason::Focus), "level 2, main.rs, 2 of 3");
    // Along the same level: not said again.
    assert_eq!(at(&item, Some(2), Reason::Focus), "main.rs, 2 of 3");
    // Asked for: always said.
    assert_eq!(at(&item, Some(2), Reason::Query), "level 2, main.rs, tree item, 2 of 3");
    // A row of a tree that is a cell, as in one toolkit.
    let mut cell = snap(2, Role::Cell, "lib.rs", &[State::Focusable]);
    cell.level = Some(2);
    assert_eq!(at(&cell, Some(2), Reason::Focus), "lib.rs");
    assert_eq!(at(&cell, Some(1), Reason::Focus), "level 2, lib.rs");
    assert_eq!(auri_rules::tree_level(&cell), Some(2));
    // A heading has a level, but is no row of a tree.
    let mut heading = snap(3, Role::Heading, "Usage", &[]);
    heading.level = Some(2);
    assert_eq!(auri_rules::tree_level(&heading), None);
}

#[test]
fn description_follows_states_and_is_not_repeated() {
    let mut s = snap(1, Role::Button, "Save", &[State::Focusable]);
    s.description = "Writes the file to disk".into();
    assert_eq!(say(&s), "Save, button, Writes the file to disk");
    s.description = "Save".into();
    assert_eq!(say(&s), "Save, button");
}

#[test]
fn newly_entered_context_is_announced_outermost_first() {
    let window = snap(10, Role::Window, "Settings", &[]);
    let filler = snap(11, Role::Filler, "", &[]);
    let group = snap(12, Role::Grouping, "Notifications", &[]);
    let cb = snap(1, Role::CheckBox, "Play sound", &[State::Focusable, State::Checked]);
    // ancestors are nearest first
    let chain = [group.clone(), filler.clone(), window.clone()];
    assert_eq!(say_in(&cb, &chain, &[]), "Settings, window. Notifications, grouping. Play sound, check box, checked");
}

#[test]
fn a_part_of_a_window_named_as_its_title_is_said_once() {
    let ok = snap(1, Role::Button, "OK", &[State::Focusable]);
    for (title, page, said) in [
        ("Home", "Home", "Home, window. OK, button"),
        ("New Document (Draft) - Text Editor", "New Document", "New Document (Draft) - Text Editor, window. OK, button"),
        ("Homework", "Home", "Homework, window. Home, panel. OK, button"),
        ("Settings", "Sound", "Settings, window. Sound, panel. OK, button"),
    ] {
        let chain = [snap(2, Role::Panel, page, &[]), snap(3, Role::Window, title, &[])];
        assert_eq!(say_in(&ok, &chain, &[]), said);
    }
    // In a window that was entered before, nothing else says it.
    let chain = [snap(2, Role::Panel, "Home", &[]), snap(3, Role::Window, "Home", &[])];
    assert_eq!(say_in(&ok, &chain, &[chain[1].node.clone().unwrap()]), "Home, panel. OK, button");
}

#[test]
fn a_panel_with_the_focus_that_is_called_as_its_window_is_not_said_after_it() {
    let pane = snap(1, Role::Panel, "Letter - Writer", &[State::Focusable]);
    let window = snap(2, Role::Window, "Letter - Writer", &[]);
    assert_eq!(say_in(&pane, std::slice::from_ref(&window), &[]), "Letter - Writer, window");
    // In a window that was entered before, it is all there is to say.
    assert_eq!(say_in(&pane, std::slice::from_ref(&window), &[node(2)]), "Letter - Writer, panel");
}

#[test]
fn context_already_entered_is_not_repeated() {
    let window = snap(10, Role::Window, "Settings", &[]);
    let group = snap(12, Role::Grouping, "Notifications", &[]);
    let cb = snap(2, Role::CheckBox, "Show banner", &[State::Focusable]);
    let chain = [group.clone(), window.clone()];
    assert_eq!(say_in(&cb, &chain, &[node(12), node(10)]), "Show banner, check box, not checked");
    // moving from elsewhere in the window into the group announces only the group
    assert_eq!(say_in(&cb, &chain, &[node(10)]), "Notifications, grouping. Show banner, check box, not checked");
}

#[test]
fn unnamed_generic_containers_are_never_context() {
    let panel = snap(11, Role::Panel, "", &[]);
    let filler = snap(12, Role::Filler, "Named filler", &[]);
    let b = snap(1, Role::Button, "OK", &[State::Focusable]);
    assert_eq!(say_in(&b, &[filler, panel], &[]), "OK, button");
}

#[test]
fn dialog_is_context_even_unnamed_and_ancestor_repeating_subject_is_skipped() {
    let dialog = snap(10, Role::Dialog, "", &[]);
    let b = snap(1, Role::Button, "OK", &[State::Focusable]);
    assert_eq!(say_in(&b, &[dialog], &[]), "dialog. OK, button");
    let group = snap(11, Role::Grouping, "OK", &[]);
    assert_eq!(say_in(&b, &[group], &[]), "OK, button");
}

fn change(before: &Snapshot, after: &Snapshot) -> String {
    render_speech(&present_change(before, after, &Settings::default()), &Lexicon::default())
}

#[test]
fn a_toggle_button_that_expands_something_announces_only_the_expansion() {
    assert_eq!(say(&snap(1, Role::ToggleButton, "Advanced", &[State::Focusable, State::Expandable])), "Advanced, toggle button, collapsed");
    let open = snap(1, Role::ToggleButton, "Advanced", &[State::Focusable, State::Expandable, State::Expanded, State::Pressed]);
    assert_eq!(say(&open), "Advanced, toggle button, expanded");
}

#[test]
fn a_description_that_repeats_the_value_is_not_said() {
    let mut s = snap(1, Role::Slider, "Volume", &[State::Focusable]);
    s.value = Some(Value { current: 40.0, minimum: 0.0, maximum: 100.0, text: None });
    s.description = "40".into();
    assert_eq!(say(&s), "Volume, slider, 40");
}

#[test]
fn checkable_menu_items_announce_both_polarities() {
    assert_eq!(say(&snap(1, Role::CheckMenuItem, "Word wrap", &[State::Focusable])), "Word wrap, not checked");
    assert_eq!(say(&snap(1, Role::CheckMenuItem, "Word wrap", &[State::Focusable, State::Checked])), "Word wrap, checked");
    assert_eq!(say(&snap(1, Role::RadioMenuItem, "Large", &[State::Focusable])), "Large, not checked");
    // An ordinary menu item says nothing about a state it does not have.
    assert_eq!(say(&snap(1, Role::MenuItem, "Open…", &[State::Focusable])), "Open…");
}

#[test]
fn a_change_says_only_the_new_state() {
    let off = snap(1, Role::CheckBox, "Play sound", &[State::Focusable]);
    let on = snap(1, Role::CheckBox, "Play sound", &[State::Focusable, State::Checked]);
    assert_eq!(change(&off, &on), "checked");
    assert_eq!(change(&on, &off), "not checked");
    let mixed = snap(1, Role::CheckBox, "Play sound", &[State::Focusable, State::Indeterminate]);
    assert_eq!(change(&on, &mixed), "partially checked");
}

#[test]
fn a_row_with_a_box_says_when_it_is_ticked_or_cleared() {
    // A cell, an item of a list and of a tree that can be ticked say so when they are come to: also when they change.
    for role in [Role::Cell, Role::ListItem, Role::TreeItem] {
        let clear = snap(1, role, "", &[State::Focusable, State::Checkable]);
        let ticked = snap(1, role, "", &[State::Focusable, State::Checkable, State::Checked]);
        assert_eq!(change(&clear, &ticked), "checked");
        assert_eq!(change(&ticked, &clear), "not checked");
        assert!(present_change(&ticked, &ticked, &Settings::default()).is_empty());
    }
    // A row without a box says nothing of one.
    let plain = snap(1, Role::Cell, "Ada", &[State::Focusable]);
    assert!(present_change(&plain, &plain, &Settings::default()).is_empty());
}

#[test]
fn a_change_uses_the_words_of_the_role() {
    let sw = |states: &[State]| snap(1, Role::Switch, "Wi-Fi", states);
    assert_eq!(change(&sw(&[State::Focusable]), &sw(&[State::Focusable, State::Checked])), "on");
    assert_eq!(change(&sw(&[State::Focusable, State::Checked]), &sw(&[State::Focusable])), "off");
    let tb = |states: &[State]| snap(1, Role::ToggleButton, "Bold", states);
    assert_eq!(change(&tb(&[State::Focusable]), &tb(&[State::Focusable, State::Pressed])), "pressed");
    assert_eq!(change(&tb(&[State::Focusable, State::Pressed]), &tb(&[State::Focusable])), "not pressed");
    let cb = |states: &[State]| snap(1, Role::ComboBox, "Language", states);
    assert_eq!(change(&cb(&[State::Focusable, State::Expandable]), &cb(&[State::Focusable, State::Expandable, State::Expanded])), "expanded");
    assert_eq!(change(&cb(&[State::Focusable, State::Expandable, State::Expanded]), &cb(&[State::Focusable, State::Expandable])), "collapsed");
}

#[test]
fn an_unchanged_object_presents_no_change() {
    let s = snap(1, Role::CheckBox, "Play sound", &[State::Focusable, State::Checked]);
    assert!(present_change(&s, &s, &Settings::default()).is_empty());
    // States that are never announced do not count as a change.
    let focused = snap(1, Role::CheckBox, "Play sound", &[State::Focusable, State::Checked, State::Focused]);
    assert!(present_change(&s, &focused, &Settings::default()).is_empty());
}

#[test]
fn becoming_unavailable_is_a_change_and_becoming_available_is_silent() {
    let enabled = snap(1, Role::Button, "Reset", &[State::Focusable]);
    let disabled = Snapshot {
        node: Some(node(1)),
        role: Some(Role::Button),
        name: "Reset".into(),
        states: StateSet::of(&[State::Showing, State::Focusable]),
        ..Default::default()
    };
    assert_eq!(change(&enabled, &disabled), "unavailable");
    assert_eq!(change(&disabled, &enabled), "");
}

#[test]
fn a_changed_value_name_or_description_is_said() {
    let mut a = snap(1, Role::Slider, "Volume", &[State::Focusable]);
    a.value = Some(Value { current: 40.0, minimum: 0.0, maximum: 100.0, text: None });
    let mut b = a.clone();
    b.value = Some(Value { current: 50.0, minimum: 0.0, maximum: 100.0, text: None });
    assert_eq!(change(&a, &b), "50");
    let apply = snap(2, Role::Button, "Apply", &[State::Focusable]);
    let applied = snap(2, Role::Button, "Applied", &[State::Focusable]);
    assert_eq!(change(&apply, &applied), "Applied");
    let mut described = applied.clone();
    described.description = "Nothing left to apply".into();
    assert_eq!(change(&applied, &described), "Nothing left to apply");
    // With descriptions switched off, a new description is not announced.
    let quiet = Settings { description: false, ..Default::default() };
    assert!(present_change(&applied, &described, &quiet).is_empty());
}

#[test]
fn several_changes_are_said_in_presentation_order() {
    let mut a = snap(1, Role::Slider, "Volume", &[State::Focusable]);
    a.value = Some(Value { current: 40.0, minimum: 0.0, maximum: 100.0, text: None });
    let mut b = snap(1, Role::Slider, "Loudness", &[State::Focusable]);
    b.value = Some(Value { current: 0.0, minimum: 0.0, maximum: 100.0, text: Some("muted".into()) });
    assert_eq!(change(&a, &b), "Loudness, muted");
}

#[test]
fn a_state_that_only_appears_on_focus_is_not_announced_as_a_change() {
    // "visited", "required", "read only" and the like describe the object;
    // they are said with it, not when an unrelated notification arrives later.
    let a = snap(1, Role::Link, "Documentation", &[State::Focusable]);
    let b = snap(1, Role::Link, "Documentation", &[State::Focusable, State::Visited]);
    assert!(present_change(&a, &b, &Settings::default()).is_empty());
}

#[test]
fn a_menu_item_that_can_be_checked_says_so_whatever_its_role() {
    // Some toolkits mark a checkable item by a state instead of by its role.
    assert_eq!(say(&snap(1, Role::MenuItem, "Word wrap", &[State::Focusable, State::Checkable])), "Word wrap, not checked");
    assert_eq!(say(&snap(1, Role::MenuItem, "Word wrap", &[State::Focusable, State::Checkable, State::Checked])), "Word wrap, checked");
}

#[test]
fn a_name_that_changes_as_an_object_expands_is_not_announced() {
    // Toolkits fold revealed content into the name of what revealed it.
    let closed = snap(1, Role::Button, "Advanced", &[State::Focusable, State::Expandable]);
    let open = snap(1, Role::Button, "Advanced Verbose", &[State::Focusable, State::Expandable, State::Expanded]);
    assert_eq!(change(&closed, &open), "expanded");
    assert_eq!(change(&open, &closed), "collapsed");
}

#[test]
fn a_container_that_takes_focus_without_a_name_is_just_its_role() {
    // "unlabeled" is for controls; a list or a group that has focus is not missing a label.
    assert_eq!(say(&snap(1, Role::List, "", &[State::Focusable])), "list");
    assert_eq!(say(&snap(1, Role::Grouping, "", &[State::Focusable])), "grouping");
    assert_eq!(say(&snap(1, Role::Button, "", &[State::Focusable])), "unlabeled, button");
}

#[test]
fn nested_unnamed_containers_of_one_role_are_announced_once() {
    let window = snap(10, Role::Window, "Settings", &[]);
    let outer = snap(11, Role::List, "", &[]);
    let inner = snap(12, Role::List, "", &[]);
    let item = snap(1, Role::ListItem, "English", &[State::Focusable]);
    assert_eq!(say_in(&item, &[inner.clone(), outer.clone(), window.clone()], &[]), "Settings, window. list. English");
    // Named ones are different containers and are both said.
    let named_outer = snap(11, Role::List, "Languages", &[]);
    assert_eq!(say_in(&item, &[inner, named_outer, window], &[]), "Settings, window. Languages, list. list. English");
}

#[test]
fn a_menu_item_that_opens_a_menu_says_submenu() {
    assert_eq!(say(&snap(1, Role::MenuItem, "Recent", &[State::Focusable, State::HasPopup])), "Recent, submenu");
    // On a button the same state keeps its general wording.
    assert_eq!(say(&snap(1, Role::Button, "Options", &[State::Focusable, State::HasPopup])), "Options, button, has popup");
}

#[test]
fn a_form_is_context_only_when_it_has_a_name() {
    let b = snap(1, Role::Button, "Send", &[State::Focusable]);
    assert_eq!(say_in(&b, &[snap(10, Role::Form, "", &[])], &[]), "Send, button");
    assert_eq!(say_in(&b, &[snap(10, Role::Form, "Contact", &[])], &[]), "Contact, form. Send, button");
}

#[test]
fn a_window_or_dialog_named_like_what_has_focus_is_still_announced() {
    // The context sentence is the only thing that says another window was entered.
    let entry = snap(1, Role::Entry, "Find", &[State::Focusable, State::Editable]);
    assert_eq!(say_in(&entry, &[snap(10, Role::Dialog, "Find", &[])], &[]), "Find, dialog. Find, edit");
    assert_eq!(say_in(&entry, &[snap(10, Role::Window, "Find", &[])], &[]), "Find, window. Find, edit");
    assert_eq!(say_in(&entry, &[snap(10, Role::Alert, "Find", &[])], &[]), "Find, alert. Find, edit");
    // A group that only repeats the name is still left out.
    assert_eq!(say_in(&entry, &[snap(10, Role::Grouping, "Find", &[])], &[]), "Find, edit");
}

#[test]
fn a_value_that_repeats_the_name_is_said_once() {
    // A combo box without a label is named by what is selected in it.
    let mut combo = snap(1, Role::ComboBox, "English", &[State::Focusable, State::Expandable]);
    combo.value = Some(Value { text: Some("English".into()), ..Default::default() });
    assert_eq!(say(&combo), "English, combo box, collapsed");
    let mut turkish = snap(1, Role::ComboBox, "Turkish", &[State::Focusable, State::Expandable]);
    turkish.value = Some(Value { text: Some("Turkish".into()), ..Default::default() });
    assert_eq!(change(&combo, &turkish), "Turkish");
}

#[test]
fn turkish_wording_comes_from_auris_own_tables() {
    let tr = Lexicon::new(auri_i18n::Language::Turkish);
    let say = |s: &Snapshot, ancestors: &[Snapshot]| {
        let ctx = Context { ancestors, previous_chain: &[], ..Default::default() };
        render_speech(&present(s, Reason::Focus, &ctx, &Settings::default()), &tr)
    };
    assert_eq!(say(&snap(1, Role::CheckBox, "Ses çal", &[State::Focusable, State::Checked]), &[]), "Ses çal onay kutusu, işaretli");
    assert_eq!(say(&snap(1, Role::Button, "", &[State::Focusable]), &[]), "etiketsiz, düğmesi");
    // Position and level: the numbers stand alone, no suffix is attached to them.
    let mut radio = snap(1, Role::RadioButton, "Aylık", &[State::Focusable, State::Checked]);
    radio.position = Some((2, 3));
    assert_eq!(say(&radio, &[]), "Aylık seçim düğmesi, işaretli, 2 bölü 3");
    let mut heading = snap(1, Role::Heading, "Kurulum", &[]);
    heading.level = Some(2);
    assert_eq!(say(&heading, &[]), "Kurulum başlık seviyesi 2");
    let mut strength = snap(1, Role::LevelBar, "Parola gücü", &[]);
    strength.value = Some(auri_ax::Value { current: 0.6, minimum: 0.0, maximum: 1.0, text: None });
    assert_eq!(say(&strength, &[]), "Parola gücü düzey çubuğu, 0.6");
    // A container that is entered is said before the object, as its own sentence.
    let dialog = snap(2, Role::Dialog, "Ayarlar", &[]);
    assert_eq!(say(&snap(1, Role::Button, "Kapat", &[State::Focusable]), &[dialog]), "Ayarlar iletişim kutusu. Kapat düğmesi");
}

#[test]
fn a_combo_box_does_not_say_the_position_of_its_chosen_item_as_its_own() {
    let mut combo = snap(1, Role::ComboBox, "Size", &[State::Focusable, State::Expandable]);
    combo.value = Some(Value { current: 0.0, minimum: 0.0, maximum: 0.0, text: Some("Small".into()) });
    combo.position = Some((1, 3));
    assert_eq!(say(&combo), "Size, combo box, Small, collapsed");
    assert_eq!(
        render_speech(&present(&combo, Reason::Query, &Context::default(), &Settings::default()), &Lexicon::default()),
        "Size, combo box, Small, collapsed"
    );
    // The items of the list it opens say theirs.
    let mut item = snap(2, Role::MenuItem, "Medium", &[State::Focusable]);
    item.position = Some((2, 3));
    assert_eq!(say(&item), "Medium, 2 of 3");
}

#[test]
fn a_landmark_says_its_kind_in_place_of_its_role() {
    let landmark = |n: u32, name: &str, part: auri_ax::PagePart| Snapshot { page_part: Some(part), ..snap(n, Role::Landmark, name, &[]) };
    let query = |s: &Snapshot| render_speech(&present(s, Reason::Query, &Context::default(), &Settings::default()), &Lexicon::default());
    assert_eq!(query(&landmark(1, "Site", auri_ax::PagePart::Navigation)), "Site, navigation landmark");
    assert_eq!(query(&landmark(1, "", auri_ax::PagePart::Main)), "main landmark");
    // A part of the page with a name of its own is a region.
    assert_eq!(query(&landmark(1, "Feedback", auri_ax::PagePart::Region)), "Feedback, region");
    // Without a kind, a landmark is a landmark.
    assert_eq!(query(&snap(1, Role::Landmark, "Site", &[])), "Site, landmark");
    // Entered on the way to the focus, as its own sentence, in English and in Turkish.
    let site = landmark(2, "Site", auri_ax::PagePart::Navigation);
    let home = snap(1, Role::Link, "Home", &[State::Focusable]);
    assert_eq!(say_in(&home, std::slice::from_ref(&site), &[]), "Site, navigation landmark. Home, link");
    let ctx = Context { ancestors: std::slice::from_ref(&site), previous_chain: &[], ..Default::default() };
    let tr = Lexicon::new(auri_i18n::Language::Turkish);
    assert_eq!(render_speech(&present(&home, Reason::Focus, &ctx, &Settings::default()), &tr), "Site dolaşım sınır imi. Home link");
}

#[test]
fn the_entry_of_a_combo_box_one_types_into_is_named_by_the_combo_box_around_it() {
    // Pluma's Replace dialog: GTK 3 labels the combo box, the entry inside it takes focus.
    let dialog = snap(1, Role::Dialog, "Replace", &[]);
    let search = snap(2, Role::ComboBox, "Search for:", &[]);
    let entry = snap(3, Role::Entry, "", &[State::Focusable, State::Editable]);
    assert_eq!(say_in(&entry, &[search.clone(), dialog.clone()], &[]), "Replace, dialog. Search for:, combo box. edit");
    // Coming from the other entry of the dialog, only the combo box entered is said.
    assert_eq!(say_in(&entry, &[search, dialog], &[node(1), node(9)]), "Search for:, combo box. edit");
    // A combo box without a name names nothing, and its entry is unlabeled.
    let bare = snap(4, Role::ComboBox, "", &[]);
    assert_eq!(say_in(&entry, &[bare], &[]), "unlabeled, edit");
    // A combo box above something else than an entry is not said around it.
    let menu = snap(5, Role::Menu, "", &[]);
    let item = snap(6, Role::MenuItem, "English", &[State::Focusable]);
    assert_eq!(say_in(&item, &[menu, snap(7, Role::ComboBox, "Language", &[])], &[node(7)]), "menu. English");
}

#[test]
fn text_of_several_lines_is_not_called_unlabeled() {
    let editor = snap(1, Role::Entry, "", &[State::Focusable, State::Editable, State::MultiLine]);
    assert_eq!(say(&editor), "edit, multi-line");
    assert_eq!(say(&snap(2, Role::Entry, "", &[State::Focusable, State::Editable])), "unlabeled, edit");
    // Text of several lines only to read: the text of a message window.
    let message = snap(3, Role::Text, "", &[State::Focusable, State::MultiLine]);
    assert!(!say(&message).contains("unlabeled"), "{}", say(&message));
}

#[test]
fn a_strip_of_tabs_is_said_around_its_tab_only() {
    let strip = snap(1, Role::TabList, "", &[]);
    let tab = snap(2, Role::Tab, "notes.txt", &[State::Focusable, State::Selected]);
    assert_eq!(say_in(&tab, std::slice::from_ref(&strip), &[]), "tab list. notes.txt, tab, selected");
    // GTK 3 keeps a notebook around a text editor's text, with its tabs hidden.
    let text = snap(3, Role::Entry, "", &[State::Focusable, State::Editable, State::MultiLine]);
    assert_eq!(say_in(&text, &[tab, strip], &[]), "edit, multi-line");
}

#[test]
fn a_chooser_inside_a_dialog_is_not_a_dialog_of_its_own() {
    let outer = snap(1, Role::Dialog, "Open Files", &[]);
    let inner = snap(2, Role::Dialog, "File Chooser Widget", &[]);
    let table = snap(3, Role::Table, "Files", &[]);
    let cell = snap(4, Role::Cell, "notes.txt", &[State::Focusable]);
    assert_eq!(say_in(&cell, &[table, inner, outer], &[]), "Open Files, dialog. Files, table. notes.txt");
}

#[test]
fn a_control_without_a_name_is_named_by_its_description() {
    // Pluma's Go to Line entry has only a tooltip, which Orca says as its name.
    let mut line = snap(1, Role::Entry, "", &[State::Focusable, State::Editable]);
    line.description = "Line you want to move the cursor to".into();
    assert_eq!(say(&line), "Line you want to move the cursor to, edit");
    // A name of its own stays, and the description follows.
    line.name = "Line".into();
    assert_eq!(say(&line), "Line, edit, Line you want to move the cursor to");
}
