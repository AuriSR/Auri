//! Braille text of a presentation: the same fragments speech renders, in
//! the order and with the short labels NVDA shows on a display
//! (`getPropertiesBraille`, `braille/labels.py`): name, value, states,
//! role, error, description, key, position, level, what the page says of
//! it; "btn" for a button, "⣏⣿⣹" for checked. The Turkish labels are
//! those of NVDA's Turkish catalog. What NVDA has no label for is shown
//! in the words speech says.

use crate::{Fragment, Lexicon, Presentation, StateWord};
use auri_ax::{PagePart, Role};
use auri_i18n::Language;

/// NVDA's label for a role, when it has one.
fn role_label(role: Role, lex: &Lexicon) -> Option<&'static str> {
    use Role::*;
    let (en, tr) = match role {
        Application => ("app", "uyg"),
        Window => ("wnd", "pnc"),
        Dialog => ("dlg", "ik"),
        Button => ("btn", "dğm"),
        ToggleButton => ("tgbtn", "gçşdğm"),
        CheckBox => ("chk", "ok"),
        RadioButton => ("rbtn", "sd"),
        Switch => ("swtch", "nhtr"),
        SpinButton => ("spnbtn", "döndğm"),
        ComboBox => ("cbo", "sk"),
        Entry => ("edt", "yza"),
        PasswordEntry => ("pwdedt", "prlyza"),
        Link => ("lnk", "lnk"),
        List => ("lst", "lst"),
        Menu => ("mnu", "mnü"),
        MenuBar => ("mnubar", "mçb"),
        MenuItem => ("mnuitem", "mnüöğe"),
        TabList => ("tabctl", "skmdntm"),
        Tree => ("tv", "ag"),
        TreeItem => ("tvitem", "ağçg"),
        Table => ("tbl", "tbl"),
        ToolBar => ("tlbar", "arçb"),
        StatusBar => ("stbar", "drmçb"),
        ProgressBar => ("prgbar", "aşmçb"),
        ScrollBar => ("scrlbar", "kydçb"),
        Image => ("gra", "grf"),
        Document => ("doc", "bel"),
        Section => ("sect", "blm"),
        Grouping => ("grp", "grp"),
        Panel => ("pnl", "pnl"),
        Tooltip => ("tltip", "ipu"),
        Terminal => ("term", "uçbr"),
        Insertion => ("ins", "ekle"),
        Deletion => ("del", "sil"),
        Mark => ("hlght", "vrgl"),
        Landmark => ("lmk", "snr"),
        _ => return None,
    };
    Some(lex.pick(en, tr))
}

/// The role as a display shows it: NVDA's label, else the word speech says.
fn role_text(role: Role, lex: &Lexicon) -> String {
    role_label(role, lex).map_or_else(|| lex.role(role).to_string(), str::to_string)
}

/// A landmark's role and kind, as NVDA shows it: "lmk navi"; a region "rgn".
fn landmark_text(part: PagePart, lex: &Lexicon) -> String {
    use PagePart::*;
    let kind = match part {
        Banner => lex.pick("bnnr", "bnr"),
        Complementary => lex.pick("cmpl", "tmmlyc"),
        ContentInfo => lex.pick("cinf", "içrkblg"),
        Main => lex.pick("main", "ana"),
        Navigation => lex.pick("navi", "dlşm"),
        Search => lex.pick("srch", "ara"),
        Form => "form",
        Region => return lex.pick("rgn", "blg").to_string(),
        BlockQuote => return lex.pick("bqt", "lnt").to_string(),
        Article => return lex.pick("art", "mkl").to_string(),
        Figure => return lex.pick("fig", "fig").to_string(),
        Caption => return lex.pick("cap", "resy").to_string(),
        LayoutTable => return role_text(Role::Table, lex),
    };
    format!("{} {kind}", lex.pick("lmk", "snr"))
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
        Selected => lex.pick("sel", "seç"),
        NotSelected => lex.pick("nsel", "sçldğl"),
        Required => lex.pick("req", "grkl"),
        Invalid => lex.pick("invalid", "geçersiz"),
        ReadOnly => lex.pick("ro", "so"),
        HasPopup | Submenu => lex.pick("submnu", "altmnu"),
        MultiLine => lex.pick("mln", "çkstryza"),
        SortedAscending => lex.pick("sorted asc", "sıralı artan"),
        SortedDescending => lex.pick("sorted desc", "z'den A'ya sıralı"),
        HasFormula => lex.pick("frml", "frml"),
        HasComment => lex.pick("cmnt", "açkl"),
        _ => return None,
    })
}

fn state_text(word: StateWord, lex: &Lexicon) -> String {
    state_label(word, lex).map_or_else(|| lex.state(word).to_string(), str::to_string)
}

/// The role of an object in a line of a document, as a display shows it
/// before its text: "lnk", "vlnk" for a visited link, "h2" for a heading of level 2.
pub fn braille_role(role: Role, level: Option<u32>, visited: bool, lex: &Lexicon) -> String {
    match (role, level) {
        (Role::Heading, Some(l)) => format!("{}{l}", lex.pick("h", "b")),
        (Role::Link, _) if visited => lex.pick("vlnk", "zbln").to_string(),
        _ => role_text(role, lex),
    }
}

/// A container shown before what has focus: its name and its role ("Notes wnd").
pub fn braille_context(name: &str, role: Role, part: Option<PagePart>, lex: &Lexicon) -> String {
    let role = part.map_or_else(|| role_text(role, lex), |part| landmark_text(part, lex));
    match name.trim() {
        "" => role,
        name => format!("{name} {role}"),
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
                Some(l) => push(&mut words, lex.pick("h", "b").to_string() + &l.to_string()),
                None => push(&mut words, role_text(Role::Heading, lex)),
            },
            Fragment::Role(Role::Link) if visited => push(&mut words, lex.pick("vlnk", "zbln").to_string()),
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
                match lex.language() {
                    Language::English => format!("{index} of {total}"),
                    Language::Turkish => format!("{index} bölü {total}"),
                },
            ),
            _ => {}
        }
    }
    if let (Some(l), false) = (level, heading) {
        push(&mut words, format!("{} {l}", lex.pick("lv", "sv")));
    }
    for f in &fragments {
        match f {
            Fragment::State(s) if s.of_the_page() => push(&mut words, state_text(*s, lex)),
            Fragment::Message(m) => push(&mut words, m.clone()),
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
    fn a_container_is_its_name_and_role() {
        let en = Lexicon::new(Language::English);
        assert_eq!(braille_context("Notes - Editor", Role::Window, None, &en), "Notes - Editor wnd");
        assert_eq!(braille_context("", Role::List, None, &en), "lst");
        assert_eq!(braille_context("", Role::Landmark, Some(PagePart::Navigation), &en), "lmk navi");
        assert_eq!(braille_context("Site", Role::Landmark, Some(PagePart::Navigation), &Lexicon::new(Language::Turkish)), "Site snr dlşm");
    }
}
