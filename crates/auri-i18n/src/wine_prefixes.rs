//! The words of the window of the Wine prefixes (Tools in Auri's menu).

use crate::catalog::get;
use crate::say;
use crate::Language;

/// A text of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WineUi<'a> {
    MenuItem,
    Title,
    /// What a prefix that is set up gives, said above the list.
    About,
    /// The name of the list.
    Prefixes,
    Nothing,
    /// A row of the list.
    Row {
        name: &'a str,
        launcher: &'a str,
        set_up: bool,
        path: &'a str,
    },
    /// The check box: Auri's client library is put in the prefix.
    Client,
    SetUp,
    Remove,
    /// Another prefix than those listed, chosen by its folder.
    Another,
    Refresh,
    ChooseWine {
        name: &'a str,
    },
    NoPrefix {
        path: &'a str,
    },
    Working,
    Done {
        name: &'a str,
    },
    Removed {
        name: &'a str,
    },
    InUse {
        name: &'a str,
    },
    NotDone {
        why: &'a str,
    },
}

pub fn wine_ui(language: Language, text: WineUi<'_>) -> String {
    use WineUi::*;
    let in_ = |text: &'static str| get(language, text).to_string();
    match text {
        MenuItem => in_("Wine prefixes..."),
        Title => in_("Wine prefixes"),
        About => in_("Auri reads the programs of the system's Wine by itself. A prefix of a launcher's own Wine is read once Auri is set up in it."),
        Prefixes => in_("Prefixes"),
        Nothing => in_("No Wine prefix was found."),
        Row { name, launcher, set_up, path } => {
            let state = if set_up { in_("set up") } else { in_("not set up") };
            format!("{name}, {launcher}, {state}, {path}")
        }
        Client => in_("_Put in the library for programs that speak through NVDA but do not bring it"),
        SetUp => in_("_Set up"),
        Remove => in_("_Remove"),
        Another => in_("_Another prefix..."),
        Refresh => in_("Re_fresh"),
        ChooseWine { name } => say!(language, "The wine program of {name}", name),
        NoPrefix { path } => say!(language, "There is no Wine prefix in {path}.", path),
        Working => in_("Please wait"),
        Done { name } => say!(language, "Auri is set up in {name}.", name),
        Removed { name } => say!(language, "Auri was removed from {name}.", name),
        InUse { name } => say!(language, "Programs run in {name}. Close them first.", name),
        NotDone { why } => say!(language, "It could not be done: {why}", why),
    }
}
