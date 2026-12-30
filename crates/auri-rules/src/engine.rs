use crate::table::{announced_as_change, rule_for, state_words, ContextPolicy, RoleWord};
use crate::{Fragment, Presentation, StateWord};
use auri_ax::{NodeId, PagePart, Protection, Role, Snapshot, State};

/// Why something is being presented. Selects which fragments apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reason {
    /// The subject gained focus.
    Focus,
    /// The user asked: everything, including what focus leaves out.
    Query,
}

/// User-adjustable presentation switches. Defaults are the documented
/// "normal" verbosity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub position: bool,
    pub description: bool,
    pub context: bool,
    /// Say the key that operates the subject.
    pub shortcut: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { position: true, description: true, context: true, shortcut: true }
    }
}

/// What surrounds the subject.
#[derive(Clone, Debug, Default)]
pub struct Context<'a> {
    /// Ancestors of the subject, nearest first.
    pub ancestors: &'a [Snapshot],
    /// The ancestor chain of the previous subject (any order).
    pub previous_chain: &'a [NodeId],
    /// How deep in a tree the previous subject was ([`tree_level`]); `None`
    /// when it was no row of a tree, or when there was none.
    pub previous_level: Option<u32>,
}

/// How deep a row of a tree is: the level of a tree item, or of a cell (in
/// one toolkit the rows of a tree are cells). `None` for anything else.
pub fn tree_level(subject: &Snapshot) -> Option<u32> {
    subject.level.filter(|_| matches!(subject.role(), Role::TreeItem | Role::Cell))
}

/// Ancestors that were newly entered, outermost first, limited to those worth
/// announcing: named containers, and roles that carry meaning on their own.
pub fn context_entered(ctx: &Context<'_>, subject: &Snapshot) -> Vec<Fragment> {
    let mut out = Vec::new();
    for (i, a) in ctx.ancestors.iter().enumerate().rev() {
        let Some(id) = a.node.as_ref() else { continue };
        if ctx.previous_chain.contains(id) {
            continue;
        }
        let role = a.role();
        let named = !a.name.trim().is_empty();
        let announce = match role {
            // A strip of tabs is said where one of its tabs has the focus. A
            // GTK 3 notebook holds its pages inside its tabs: Pluma and
            // terminals keep one around their text, with its tabs hidden,
            // and every move into the text would say it (as NVDA has it).
            Role::TabList => subject.role() == Role::Tab,
            // The entry of a combo box one types into (GTK 3, a page) is in
            // the combo box, which says what it is for, as Orca and NVDA say
            // it around the entry: "Search for, combo box".
            Role::ComboBox => named && is_entry(subject),
            // A chooser inside a dialog is part of it, no window of its own:
            // GTK's open and save dialogs hold a "File Chooser Widget" (NVDA
            // does not say it either). Not past a document: a page's dialogs
            // are its own.
            Role::Dialog if ctx.ancestors[i + 1..].iter().take_while(|o| o.role() != Role::Document).any(|o| o.role() == Role::Dialog) => false,
            _ => match rule_for(role).context {
                ContextPolicy::Always => true,
                ContextPolicy::WhenNamed => named,
                ContextPolicy::Never => false,
            },
        };
        if !announce {
            continue;
        }
        // An ancestor that would only repeat the subject's own name adds
        // nothing, unless it is a window of its own: then the sentence about
        // it is what tells the user that they are somewhere else.
        let own_window = matches!(role, Role::Window | Role::Dialog | Role::Alert);
        if !own_window && !a.name.is_empty() && a.name == subject.name {
            continue;
        }
        // GTK 4 programs name the part of a window that holds a page after
        // the page, as the window's title does: "Home, window. Home, panel."
        if matches!(role, Role::Panel | Role::Grouping) && named && window_said(ctx, i + 1).is_some_and(|w| begins_title(&w.name, &a.name)) {
            continue;
        }
        let context = Fragment::Context { name: a.name.trim().to_string(), role, part: landmark_part(a) };
        // Toolkits nest containers of one kind in each other; without names
        // they are one container to the listener.
        if a.name.trim().is_empty() && out.last() == Some(&context) {
            continue;
        }
        out.push(context);
    }
    out
}

/// The first window among the ancestors from `index` on, when it is said with what is in it.
fn window_said<'a>(ctx: &'a Context<'_>, index: usize) -> Option<&'a Snapshot> {
    let window = ctx.ancestors[index..].iter().find(|a| matches!(a.role(), Role::Window | Role::Dialog | Role::Alert))?;
    window.node.as_ref().is_some_and(|w| !ctx.previous_chain.contains(w)).then_some(window)
}

/// True when `title` is `name`, or goes on after it with something set apart
/// from it: "New Document (Draft) - Text Editor", but not "Homework".
fn begins_title(title: &str, name: &str) -> bool {
    let rest = title.trim().strip_prefix(name.trim());
    rest.is_some_and(|rest| rest.is_empty() || [" (", " - ", " – ", " — ", ": "].iter().any(|apart| rest.starts_with(apart)))
}

/// Text to edit, of one line or of several.
fn is_entry(subject: &Snapshot) -> bool {
    matches!(subject.role(), Role::Entry | Role::PasswordEntry)
}

/// True for an entry without a name that misses no label: one inside a
/// combo box with a name, which names it (said around it, see
/// [`context_entered`]), and text of several lines, which is a document to
/// write in, as a text editor's, or to read, as the text of a message
/// window. Neither NVDA nor Orca calls them unlabeled.
fn named_around(subject: &Snapshot, ctx: &Context<'_>) -> bool {
    let several_lines = subject.states.contains(State::MultiLine) && (is_entry(subject) || subject.role() == Role::Text);
    several_lines || (is_entry(subject) && ctx.ancestors.first().is_some_and(|a| a.role() == Role::ComboBox && !a.name.trim().is_empty()))
        // There is one in a panel, and its role says all of what it is; what only fills a place in a window is nothing to name.
        || matches!(subject.role(), Role::Pager | Role::Filler)
}

/// What a landmark is beyond its role, as the established Windows screen
/// reader says it in place of the role: its kind ("main landmark"), or, for
/// a part of the page with a name of its own, a region. `None` for what is
/// no landmark, and for a landmark that does not say its kind.
pub fn landmark_part(subject: &Snapshot) -> Option<PagePart> {
    subject.page_part.filter(|p| subject.role() == Role::Landmark && (p.is_landmark() || *p == PagePart::Region))
}

/// The kind of a landmark as messages know it: `landmark-main`,
/// `landmark-navigation`, `region`; `landmark` for what says no kind.
pub fn landmark_kind(part: Option<PagePart>) -> &'static str {
    match part {
        Some(PagePart::Banner) => "landmark-banner",
        Some(PagePart::Complementary) => "landmark-complementary",
        Some(PagePart::ContentInfo) => "landmark-contentinfo",
        Some(PagePart::Main) => "landmark-main",
        Some(PagePart::Navigation) => "landmark-navigation",
        Some(PagePart::Search) => "landmark-search",
        Some(PagePart::Form) => "landmark-form",
        Some(PagePart::Region) => "region",
        _ => "landmark",
    }
}

/// Produce the presentation of `subject`.
///
/// The order begins with the context newly entered, the level, the name and
/// the role; then what the object holds and is, its description and its
/// position (tests/behavior/roles.txt has the result for every role). Text content of text-entry objects is never part of
/// a presentation: snapshots do not carry it.
pub fn present(subject: &Snapshot, reason: Reason, ctx: &Context<'_>, settings: &Settings) -> Presentation {
    let role = subject.role();
    let rule = rule_for(role);
    let mut f = Vec::new();
    if settings.context {
        f.extend(context_entered(ctx, subject));
    }
    // A row of a tree says how deep it is; in one toolkit that is a cell.
    // A table that is no tree has rows of the first level only: not said.
    // Focus that moves says the level when it is not that of the row it
    // came from, which is also when it comes into the tree (as Orca does;
    // NVDA too puts a level that changed first). Asked, it is always said.
    let in_tree = role == Role::Cell && (subject.level.is_some_and(|l| l > 1) || subject.states.contains(State::Expandable));
    let changed = reason == Reason::Query || tree_level(subject) != ctx.previous_level;
    if let Some(l) = subject.level.filter(|_| changed && ((rule.level && role == Role::TreeItem) || in_tree)) {
        f.push(Fragment::Level(l));
    }
    let interactive = subject.states.contains(State::Focusable) || rule.role_word == RoleWord::Always;
    // A control without a name that has a description (its tooltip: Pluma's
    // Go to Line entry, "Line you want to move the cursor to") is named by
    // it, as Orca names it; it is then not said a second time.
    let name = match subject.name.trim() {
        "" if interactive && rule.context == ContextPolicy::Never => subject.description.trim(),
        own => own,
    };
    let named = !name.is_empty();
    // LibreOffice gives the focus to a panel around all of its window, called as the window, which has just been said.
    let is_window_again = settings.context
        && named
        && matches!(role, Role::Panel | Role::Grouping | Role::Filler)
        && window_said(ctx, 0).is_some_and(|w| w.name.trim() == name);
    if named && !is_window_again {
        f.push(Fragment::Name(name.to_string()));
    } else if !named && interactive && rule.context == ContextPolicy::Never && !named_around(subject, ctx) {
        // A control without a name is never silent. A container that has
        // focus is not missing a label: its role says what it is.
        f.push(Fragment::Unlabeled);
    }
    let speak_role = match rule.role_word {
        RoleWord::Always => true,
        RoleWord::WhenUnnamed => !named,
        RoleWord::Never => false,
    };
    // What the page calls the object in place of its role is said where the
    // role would be, also for a role said only when asked (NVDA's
    // `roleText`); never for a cell, whose role NVDA never says.
    let role_text = subject
        .role_description
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty() && !matches!(role, Role::Cell | Role::ColumnHeader | Role::RowHeader));
    if let Some(text) = role_text {
        f.push(Fragment::RoleText(text.to_string()));
    } else if (speak_role && !is_window_again) || reason == Reason::Query {
        // A landmark says what kind it is: "main landmark".
        f.push(landmark_part(subject).map_or(Fragment::Role(role), Fragment::Landmark));
    }
    if rule.level && role == Role::Heading {
        if let Some(l) = subject.level {
            f.push(Fragment::Level(l));
        }
    }
    // A control named by what it shows (a combo box without a label) says it once.
    let value = subject.value.as_ref().filter(|_| rule.value).map(format_value).filter(|v| v != name);
    if let Some(v) = &value {
        f.push(Fragment::Value(v.clone()));
    }
    for w in state_words(role, &rule, subject.states) {
        f.push(Fragment::State(w));
    }
    f.extend(page_states(subject).into_iter().map(Fragment::State));
    if matches!(role, Role::Cell | Role::ListItem | Role::TreeItem) {
        // A row with a box to tick.
        if subject.states.contains(State::Checkable) && !f.iter().any(|x| matches!(x, Fragment::State(StateWord::Checked | StateWord::NotChecked))) {
            f.push(Fragment::State(if subject.states.contains(State::Checked) { StateWord::Checked } else { StateWord::NotChecked }));
        }
        // Where several can be selected, focus on an item does not select
        // it: that it is not selected is said, as the others say it.
        if subject.in_multiselect && subject.states.contains(State::Selectable) && !subject.states.contains(State::Selected) {
            f.push(Fragment::State(StateWord::NotSelected));
        }
    }
    if settings.description || reason == Reason::Query {
        let d = subject.description.trim();
        // Some toolkits describe a slider by the value it shows.
        if !d.is_empty() && d != name && value.as_deref() != Some(d) {
            f.push(Fragment::Description(d.to_string()));
        }
    }
    if let Some(keys) = subject.shortcut.as_ref().filter(|_| settings.shortcut || reason == Reason::Query) {
        f.push(Fragment::Shortcut(keys.clone()));
    }
    // The position a combo box reports is that of the item chosen in it, not its own.
    // A cell has one only where it is the row of a list.
    let counts = rule.position || role == Role::Cell;
    if ((counts && settings.position) || reason == Reason::Query) && role != Role::ComboBox {
        if let Some((index, total)) = subject.position.filter(|(i, t)| *i >= 1 && *t >= *i) {
            f.push(Fragment::Position { index, total });
        }
    }
    // What is wrong with what was entered: the last thing said of it, as NVDA says it.
    if let Some(error) = subject.error_message.as_deref().map(str::trim).filter(|e| !e.is_empty() && subject.states.contains(State::InvalidEntry)) {
        f.push(Fragment::ErrorMessage(error.to_string()));
    }
    debug_assert!(subject.protection != Protection::Protected || !f.iter().any(|x| matches!(x, Fragment::Value(_))));
    Presentation { fragments: f }
}

/// What a page says of an object beyond its states, in NVDA's order: that
/// it is the current one, how a header sorts, that it has details.
pub fn page_states(subject: &Snapshot) -> Vec<StateWord> {
    let mut out = Vec::new();
    out.extend(subject.current.map(StateWord::of_current));
    if matches!(subject.role(), Role::ColumnHeader | Role::RowHeader) {
        out.extend(subject.sort.map(StateWord::of_sort));
    }
    out.extend(subject.details.map(StateWord::of_details));
    out
}

/// Produce the presentation of what changed on an object the user is on:
/// only the difference between what was last presented (`previous`) and what
/// the object is now (`current`), in the order of a full presentation.
///
/// Empty when nothing that is announced by itself changed.
pub fn present_change(previous: &Snapshot, current: &Snapshot, settings: &Settings) -> Presentation {
    let role = current.role();
    let rule = rule_for(role);
    let before = state_words(previous.role(), &rule_for(previous.role()), previous.states);
    let states: Vec<StateWord> =
        state_words(role, &rule, current.states).into_iter().filter(|w| announced_as_change(*w) && !before.contains(w)).collect();
    let mut f = Vec::new();
    let name = current.name.trim();
    // Toolkits fold revealed content into the name of what revealed it: when
    // an object expands or collapses, that is the news, not its name.
    let expansion = states.iter().any(|w| matches!(w, StateWord::Expanded | StateWord::Collapsed));
    if !name.is_empty() && name != previous.name.trim() && !expansion {
        f.push(Fragment::Name(name.to_string()));
    }
    let value = current.value.as_ref().filter(|_| rule.value).map(format_value).filter(|v| v != name);
    if let Some(v) = &value {
        if previous.value.as_ref().map(format_value).as_ref() != Some(v) {
            f.push(Fragment::Value(v.clone()));
        }
    }
    f.extend(states.into_iter().map(Fragment::State));
    // A row with a box to tick, ticked or cleared: said as it is said when the row is come to.
    if matches!(role, Role::Cell | Role::ListItem | Role::TreeItem)
        && current.states.contains(State::Checkable)
        && current.states.contains(State::Checked) != previous.states.contains(State::Checked)
        && !f.iter().any(|x| matches!(x, Fragment::State(StateWord::Checked | StateWord::NotChecked)))
    {
        f.push(Fragment::State(if current.states.contains(State::Checked) { StateWord::Checked } else { StateWord::NotChecked }));
    }
    if settings.description {
        let d = current.description.trim();
        if !d.is_empty() && d != previous.description.trim() && d != name && value.as_deref() != Some(d) {
            f.push(Fragment::Description(d.to_string()));
        }
    }
    Presentation { fragments: f }
}

/// The words of a value: its text, or its number with two decimals at most.
pub fn format_value(v: &auri_ax::Value) -> String {
    if let Some(t) = v.text.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        return t.to_string();
    }
    if v.current.fract().abs() < 1e-9 {
        format!("{}", v.current.round() as i64)
    } else {
        format!("{:.2}", v.current).trim_end_matches('0').trim_end_matches('.').to_string()
    }
}
