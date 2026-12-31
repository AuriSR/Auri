//! Braille text of a presentation: the same fragments speech renders, in
//! the order and with the short labels NVDA shows on a display
//! (`getPropertiesBraille`, `braille/labels.py`): name, value, states,
//! role, error, description, key, position, level, what the page says of
//! it; "btn" for a button, "⣏⣿⣹" for checked. The Turkish labels are
//! those of NVDA's Turkish catalog. What NVDA has no label for is shown
//! in the words speech says.

use crate::{Fragment, Lexicon, Presentation, StateWord};
use auri_ax::{PagePart, Role};
use auri_i18n::{context, get, say};

/// NVDA's label for a role, when it has one.
fn role_label(role: Role, lex: &Lexicon) -> Option<&'static str> {
    use Role::*;
    let label = match role {
        Application => context!("braille", "app"),
        Window => context!("braille", "wnd"),
        Dialog => context!("braille", "dlg"),
        Button => context!("braille", "btn"),
        ToggleButton => context!("braille", "tgbtn"),
        CheckBox => context!("braille", "chk"),
        RadioButton => context!("braille", "rbtn"),
        Switch => context!("braille", "swtch"),
        SpinButton => context!("braille", "spnbtn"),
        ComboBox => context!("braille", "cbo"),
        Entry => context!("braille", "edt"),
        PasswordEntry => context!("braille", "pwdedt"),
        Link => context!("braille", "lnk"),
        List => context!("braille", "lst"),
        Menu => context!("braille", "mnu"),
        MenuBar => context!("braille", "mnubar"),
        MenuItem => context!("braille", "mnuitem"),
        TabList => context!("braille", "tabctl"),
        Tree => context!("braille", "tv"),
        TreeItem => context!("braille", "tvitem"),
        Table => context!("braille", "tbl"),
        ToolBar => context!("braille", "tlbar"),
        StatusBar => context!("braille", "stbar"),
        ProgressBar => context!("braille", "prgbar"),
        ScrollBar => context!("braille", "scrlbar"),
        Image => context!("braille", "gra"),
        Document => context!("braille", "doc"),
        Section => context!("braille", "sect"),
        Grouping => context!("braille", "grp"),
        Panel => context!("braille", "pnl"),
        Tooltip => context!("braille", "tltip"),
        Terminal => context!("braille", "term"),
        Insertion => context!("braille", "ins"),
        Deletion => context!("braille", "del"),
        Mark => context!("braille", "hlght"),
        Landmark => context!("braille", "lmk"),
        _ => return None,
    };
    Some(get(lex.language(), label))
}

/// The role as a display shows it: NVDA's label, else the word speech says.
fn role_text(role: Role, lex: &Lexicon) -> String {
    role_label(role, lex).map_or_else(|| lex.role(role).to_string(), str::to_string)
}

/// A landmark's role and kind, as NVDA shows it: "lmk navi"; a region "rgn".
fn landmark_text(part: PagePart, lex: &Lexicon) -> String {
    use PagePart::*;
    let kind = match part {
        Banner => get(lex.language(), context!("braille", "bnnr")),
        Complementary => get(lex.language(), context!("braille", "cmpl")),
        ContentInfo => get(lex.language(), context!("braille", "cinf")),
        Main => get(lex.language(), context!("braille", "main")),
        Navigation => get(lex.language(), context!("braille", "navi")),
        Search => get(lex.language(), context!("braille", "srch")),
        Form => "form",
        Region => return get(lex.language(), context!("braille", "rgn")).to_string(),
        BlockQuote => return get(lex.language(), context!("braille", "bqt")).to_string(),
        Article => return get(lex.language(), context!("braille", "art")).to_string(),
        Figure => return get(lex.language(), context!("braille", "fig")).to_string(),
        Caption => return get(lex.language(), context!("braille", "cap")).to_string(),
        LayoutTable => return role_text(Role::Table, lex),
    };
    format!("{} {kind}", get(lex.language(), context!("braille", "lmk")))
}

/// NVDA's label for a state, when it has one.
fn state_label(word: StateWord, lex: &Lexicon) -> Option<&'static str> {
    use StateWord::*;
    Some(match word {
        Checked | On => "⣏⣿⣹",
        NotChecked | Off => "⣏⣀⣹",
        PartiallyChecked => "⣏⣸⣹",
        Pressed => "⢎⣿⡱",
        NotPressed => "⢎⣀⡱",
        Expanded => "-",
        Collapsed => "+",
        Selected => get(lex.language(), context!("braille", "sel")),
        NotSelected => get(lex.language(), context!("braille", "nsel")),
        Required => get(lex.language(), context!("braille", "req")),
        Invalid => get(lex.language(), context!("braille", "invalid")),
        ReadOnly => get(lex.language(), context!("braille", "ro")),
        HasPopup | Submenu => get(lex.language(), context!("braille", "submnu")),
        MultiLine => get(lex.language(), context!("braille", "mln")),
        SortedAscending => get(lex.language(), context!("braille", "sorted asc")),
        SortedDescending => get(lex.language(), context!("braille", "sorted desc")),
        HasFormula => get(lex.language(), context!("braille", "frml")),
        HasComment => get(lex.language(), context!("braille", "cmnt")),
        _ => return None,
    })
}

fn state_text(word: StateWord, lex: &Lexicon) -> String {
    state_label(word, lex).map_or_else(|| lex.state(word).to_string(), str::to_string)
}

/// A container shown before what has focus: its name and its role ("Notes wnd").
pub fn braille_context(name: &str, role: Role, part: Option<PagePart>, lex: &Lexicon) -> String {
    let role = part.map_or_else(|| role_text(role, lex), |part| landmark_text(part, lex));
    match name.trim() {
        "" => role,
        name => format!("{name} {role}"),
    }
}

/// The letters of the marks where bold, italic, underlined and struck-through
/// text, a spelling error and a grammar error start (NVDA's
/// `fontAttributeFormattingMarkers`), in this order. Where they end the
/// letters have dot 7 too.
pub fn braille_format_letters(lex: &Lexicon) -> [&'static str; 6] {
    [
        context!("braille formatting symbol", "⠃"),
        context!("braille formatting symbol", "⠊"),
        context!("braille formatting symbol", "⠥"),
        context!("braille formatting symbol", "⠎"),
        context!("braille formatting symbol", "⠑"),
        context!("braille formatting symbol", "⠛"),
    ]
    .map(|letter| get(lex.language(), letter))
}

/// Where a container ends: "lst end".
pub fn braille_end(container: &str, lex: &Lexicon) -> String {
    say!(lex.language(), context!("braille", "{container} end"), container)
}

/// The row of a cell, up to `last` for one that covers several: "r2", "r2-3".
pub fn braille_row(row: i32, last: i32, lex: &Lexicon) -> String {
    match last > row {
        true => say!(lex.language(), context!("braille", "r{row}-{last}"), row, last),
        false => say!(lex.language(), context!("braille", "r{row}"), row),
    }
}

/// The column of a cell, up to `last` for one that covers several: "c3", "c3-5".
pub fn braille_column(column: i32, last: i32, lex: &Lexicon) -> String {
    match last > column {
        true => say!(lex.language(), context!("braille", "c{column}-{last}"), column, last),
        false => say!(lex.language(), context!("braille", "c{column}"), column),
    }
}

/// The subject of a presentation as a display shows it. Its context, the
/// containers entered, is not part of it: a display shows every container,
/// each as [`braille_context`] gives it.
pub fn render_braille(p: &Presentation, lex: &Lexicon) -> String {
    let fragments: Vec<&Fragment> = p.fragments.iter().filter(|f| !matches!(f, Fragment::Context { .. } | Fragment::Statement(_))).collect();
    let level = fragments.iter().find_map(|f| match f {
        Fragment::Level(l) => Some(*l),
        _ => None,
    });
    let heading = fragments.iter().any(|f| matches!(f, Fragment::Role(Role::Heading)));
    let visited = fragments.iter().any(|f| matches!(f, Fragment::State(StateWord::Visited)));
    let mut words: Vec<String> = Vec::new();
    let push = |words: &mut Vec<String>, text: String| {
        if !text.trim().is_empty() {
            words.push(text);
        }
    };
    for f in &fragments {
        match f {
            Fragment::Name(n) => push(&mut words, n.clone()),
            Fragment::Unlabeled => push(&mut words, lex.unlabeled().to_string()),
            _ => {}
        }
    }
    for f in &fragments {
        if let Fragment::Value(v) = f {
            push(&mut words, v.clone());
        }
    }
    for f in &fragments {
        match f {
            Fragment::State(StateWord::Visited) => {}
            Fragment::State(s) if !s.of_the_page() => push(&mut words, state_text(*s, lex)),
            _ => {}
        }
    }
    for f in &fragments {
        match f {
            Fragment::Role(Role::Heading) => match level {
                Some(l) => push(&mut words, get(lex.language(), context!("braille", "h")).to_string() + &l.to_string()),
                None => push(&mut words, role_text(Role::Heading, lex)),
            },
            Fragment::Role(Role::Link) if visited => push(&mut words, get(lex.language(), context!("braille", "vlnk")).to_string()),
            Fragment::Role(r) => push(&mut words, role_text(*r, lex)),
            Fragment::RoleText(t) => push(&mut words, t.clone()),
            Fragment::Landmark(part) => push(&mut words, landmark_text(*part, lex)),
            _ => {}
        }
    }
    for f in &fragments {
        match f {
            Fragment::ErrorMessage(e) => push(&mut words, e.clone()),
            Fragment::Description(d) => push(&mut words, d.clone()),
            _ => {}
        }
    }
    for f in &fragments {
        match f {
            Fragment::Shortcut(_) => push(&mut words, lex.fragment(f)),
            Fragment::Position { index, total } => push(
                &mut words,
                say!(lex.language(), "{index} of {total}", index, total),
            ),
            _ => {}
        }
    }
    if let (Some(l), false) = (level, heading) {
        push(&mut words, format!("{} {l}", get(lex.language(), context!("braille", "lv"))));
    }
    for f in &fragments {
        match f {
            Fragment::State(s) if s.of_the_page() => push(&mut words, state_text(*s, lex)),
            Fragment::Message(m) | Fragment::Phrases(m, _) => push(&mut words, m.clone()),
            Fragment::Cue(_) => push(&mut words, lex.fragment(f)),
            _ => {}
        }
    }
    // Marks of how the words are spoken are not shown.
    crate::marks::unmarked(&words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use auri_i18n::Language;

    fn p(fragments: Vec<Fragment>) -> Presentation {
        Presentation { fragments }
    }

    #[test]
    fn a_control_is_shown_as_nvda_shows_it() {
        let en = Lexicon::new(Language::English);
        let tr = Lexicon::new(Language::Turkish);
        let check = p(vec![
            Fragment::Context { name: "Options".into(), role: Role::Dialog, part: None },
            Fragment::Name("Bold".into()),
            Fragment::Role(Role::CheckBox),
            Fragment::State(StateWord::Checked),
        ]);
        assert_eq!(render_braille(&check, &en), "Bold ⣏⣿⣹ chk");
        assert_eq!(render_braille(&check, &tr), "Bold ⣏⣿⣹ ok");
        let item = p(vec![
            Fragment::Name("Inbox".into()),
            Fragment::Role(Role::TreeItem),
            Fragment::State(StateWord::Collapsed),
            Fragment::Position { index: 2, total: 5 },
            Fragment::Level(1),
        ]);
        assert_eq!(render_braille(&item, &en), "Inbox + tvitem 2 of 5 lv 1");
        assert_eq!(render_braille(&item, &tr), "Inbox + ağçg 2 bölü 5 sv 1");
        let heading = p(vec![Fragment::Name("News".into()), Fragment::Role(Role::Heading), Fragment::Level(2)]);
        assert_eq!(render_braille(&heading, &en), "News h2");
        assert_eq!(render_braille(&heading, &tr), "News b2");
        let field = p(vec![
            Fragment::Name("Name".into()),
            Fragment::Role(Role::Entry),
            Fragment::State(StateWord::Required),
            Fragment::Value("Ada".into()),
            Fragment::Shortcut("alt+N".into()),
        ]);
        assert_eq!(render_braille(&field, &en), "Name Ada req edt Alt+N");
        let link = p(vec![
            Fragment::Name("Home".into()),
            Fragment::State(StateWord::Visited),
            Fragment::Role(Role::Link),
            Fragment::State(StateWord::CurrentPage),
        ]);
        assert_eq!(render_braille(&link, &en), "Home vlnk current page");
        // What NVDA has no label for is in the words speech says.
        assert_eq!(
            render_braille(&p(vec![Fragment::Name("Volume".into()), Fragment::Role(Role::Slider), Fragment::Value("50".into())]), &tr),
            "Volume 50 sürgü"
        );
    }

    #[test]
    fn a_cell_is_its_row_and_column_and_a_container_ends_with_a_word() {
        let (en, tr) = (Lexicon::new(Language::English), Lexicon::new(Language::Turkish));
        assert_eq!((braille_row(2, 2, &en), braille_column(3, 5, &en)), ("r2".into(), "c3-5".into()));
        assert_eq!((braille_row(2, 3, &tr), braille_column(3, 3, &tr)), ("sat2-3".into(), "süt3".into()));
        assert_eq!((braille_end("lst", &en), braille_end("lst", &tr)), ("lst end".into(), "lst sonu".into()));
    }

    #[test]
    fn a_container_is_its_name_and_role() {
        let en = Lexicon::new(Language::English);
        assert_eq!(braille_context("Notes - Editor", Role::Window, None, &en), "Notes - Editor wnd");
        assert_eq!(braille_context("", Role::List, None, &en), "lst");
        assert_eq!(braille_context("", Role::Landmark, Some(PagePart::Navigation), &en), "lmk navi");
        assert_eq!(braille_context("Site", Role::Landmark, Some(PagePart::Navigation), &Lexicon::new(Language::Turkish)), "Site snr dlşm");
    }
}
