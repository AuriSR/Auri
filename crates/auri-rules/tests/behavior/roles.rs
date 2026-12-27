//! Every role and every state in one table each: what is said and what a
//! braille display shows. A word that goes missing or changes shows here.
//!
//! `AURI_WRITE_TABLES=1 cargo test -p auri-rules roles` writes them anew; read
//! the difference before it is committed.
use auri_ax::{NodeId, PagePart, Role, Snapshot, State, StateSet, Toolkit, Value};
use auri_i18n::Language;
use auri_rules::{present, render_braille, render_speech, Context, Fragment, Lexicon, Presentation, Reason, Settings, StateWord};
use std::fmt::Write;

const ROLES: &[Role] = {
    use Role::*;
    &[
        Application,
        Window,
        Dialog,
        Alert,
        Button,
        ToggleButton,
        CheckBox,
        RadioButton,
        Switch,
        Slider,
        SpinButton,
        ComboBox,
        Entry,
        PasswordEntry,
        Text,
        Label,
        Link,
        Heading,
        List,
        ListItem,
        Menu,
        MenuBar,
        MenuItem,
        CheckMenuItem,
        RadioMenuItem,
        Tab,
        TabList,
        Tree,
        TreeItem,
        Table,
        Cell,
        ColumnHeader,
        RowHeader,
        ToolBar,
        StatusBar,
        ProgressBar,
        LevelBar,
        ScrollBar,
        Separator,
        Image,
        Document,
        Paragraph,
        Section,
        Landmark,
        Form,
        Grouping,
        Panel,
        Filler,
        Tooltip,
        Notification,
        Terminal,
        Insertion,
        Deletion,
        Mark,
        Math,
        Pager,
        Unknown(0),
    ]
};

const STATES: &[StateWord] = {
    use StateWord::*;
    &[
        Unavailable,
        Checked,
        NotChecked,
        PartiallyChecked,
        Pressed,
        NotPressed,
        On,
        Off,
        Selected,
        NotSelected,
        Expanded,
        Collapsed,
        Required,
        Invalid,
        ReadOnly,
        HasPopup,
        Submenu,
        Visited,
        MultiLine,
        CurrentPage,
        CurrentStep,
        CurrentLocation,
        CurrentDate,
        CurrentTime,
        Current,
        SortedAscending,
        SortedDescending,
        Sorted,
        HasDetails,
        HasComment,
        HasFootnote,
        HasFormula,
    ]
};

const PARTS: &[PagePart] = {
    use PagePart::*;
    &[Banner, Complementary, ContentInfo, Main, Navigation, Search, Form, Region, BlockQuote, Article, Figure, Caption, LayoutTable]
};

/// The table as it is kept in the file, or what differs from it.
fn compare(file: &str, table: &str) {
    let path = format!("{}/tests/behavior/{file}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("AURI_WRITE_TABLES").is_some() {
        std::fs::write(&path, table).unwrap();
    }
    let kept = std::fs::read_to_string(&path).unwrap_or_default();
    let changed: Vec<_> = table.lines().zip(kept.lines()).filter(|(now, before)| now != before).collect();
    assert!(table == kept, "{file} is not what the rules give now (now, before): {changed:#?}");
}

/// An object of a role with all that a role may tell of itself, named or not.
fn object(role: Role, name: &str) -> Snapshot {
    let states =
        [State::Enabled, State::Sensitive, State::Showing, State::Visible, State::Focusable, State::Checked, State::Pressed, State::Selected];
    Snapshot {
        node: Some(NodeId::new(":1.1", "/a/1", 0)),
        role: Some(role),
        name: name.into(),
        states: StateSet::of(&states),
        toolkit: Toolkit::Gtk3,
        value: Some(Value { current: 4.0, minimum: 0.0, maximum: 10.0, text: None }),
        position: Some((2, 3)),
        level: Some(1),
        ..Default::default()
    }
}

#[test]
fn every_role_is_said_and_shown_by_its_own_rule() {
    let mut table = String::from("role | said | said without a name | shown | shown in Turkish\n");
    for &role in ROLES {
        let presented = |name: &str| present(&object(role, name), Reason::Focus, &Context::default(), &Settings::default());
        let (english, turkish) = (Lexicon::default(), Lexicon::new(Language::Turkish));
        let said = |name: &str| render_speech(&presented(name), &english);
        let shown = |words: &Lexicon| render_braille(&presented("A"), words);
        writeln!(table, "{role:?} | {} | {} | {} | {}", said("A"), said(""), shown(&english), shown(&turkish)).unwrap();
    }
    compare("roles.txt", &table);
}

#[test]
fn every_state_and_part_of_a_page_has_its_word_and_its_braille() {
    let (english, turkish) = (Lexicon::default(), Lexicon::new(Language::Turkish));
    let mut table = String::from("state or part | said | shown | shown in Turkish\n");
    let states = STATES.iter().map(|s| (format!("{s:?}"), Fragment::State(*s)));
    let parts = PARTS.iter().map(|p| (format!("{p:?}"), Fragment::Landmark(*p)));
    for (name, fragment) in states.chain(parts) {
        let p = Presentation { fragments: vec![fragment] };
        writeln!(table, "{name} | {} | {} | {}", render_speech(&p, &english), render_braille(&p, &english), render_braille(&p, &turkish)).unwrap();
    }
    compare("states.txt", &table);
}
