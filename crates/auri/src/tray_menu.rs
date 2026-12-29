//! The menu of a tray icon, over the protocol `com.canonical.dbusmenu`: the
//! program says what is in it, and whoever shows the tray shows the menu.
//!
//! One level is asked for at a time, as the user opens it. Programs fill a
//! submenu, and often the whole menu, only when they are told that it is about
//! to be shown.

use super::{ask, fitting, sayable, Answer, ANSWER, PRESSED};
use auri_protocol::{TrayMenu, TrayMenuEntry};
use std::collections::HashMap;
use zbus::{Connection, OwnedVariant, Variant};

const MENU: &str = "com.canonical.dbusmenu";
/// The most entries that are shown of one menu.
const MOST: usize = 256;
/// What is asked of each entry.
const ASKED: [&str; 7] = ["type", "label", "enabled", "visible", "toggle-type", "toggle-state", "children-display"];

/// An entry as the protocol sends it: its number, what is known of it, and what is in it.
type Layout = (i32, HashMap<String, OwnedVariant>, Vec<OwnedVariant>);

async fn event(bus: &Connection, (service, menu): (&str, &str), entry: i32, what: &str) -> Answer<()> {
    ask(bus, service, menu, MENU, "Event", &(entry, what, Variant::I32(0), 0u32), PRESSED).await
}

/// What is in the menu, or in the submenu of the entry `under`; `None` when its program does not say.
pub(super) async fn entries(bus: &Connection, at: (&str, &str), under: i32) -> Option<TrayMenu> {
    // Whether anything changed is of no matter: all of it is asked for next.
    let _: Answer<bool> = ask(bus, at.0, at.1, MENU, "AboutToShow", &(under,), ANSWER).await;
    event(bus, at, under, "opened").await;
    let layout: Answer<(u32, Layout)> = ask(bus, at.0, at.1, MENU, "GetLayout", &(under, 1i32, &ASKED[..]), PRESSED).await;
    let Some((_, (_, _, children))) = layout.given() else {
        closed(bus, at, &[under]).await;
        return None;
    };
    Some(TrayMenu { entries: fitting(children.iter().filter_map(|child| entry(child)).take(MOST)) })
}

/// The user chose an entry; false when its program is gone.
pub(super) async fn choose(bus: &Connection, at: (&str, &str), entry: i32) -> bool {
    // One that takes long to answer was told: what it does may wait for the user.
    !matches!(event(bus, at, entry, "clicked").await, Answer::Refused)
}

/// The menus under these entries are no longer shown. However many they are, the program has the time for one answer.
pub(super) async fn closed(bus: &Connection, at: (&str, &str), menus: &[i32]) {
    let told = async {
        for menu in menus {
            event(bus, at, *menu, "closed").await;
        }
    };
    let _ = tokio::time::timeout(PRESSED, told).await;
}

/// An entry to be shown: not a line between others, and not one that is hidden.
fn entry(child: &Variant<'_>) -> Option<TrayMenuEntry> {
    let child = match child {
        Variant::Variant(inner) => inner,
        other => other,
    };
    let Variant::Structure(child) = child else { return None };
    let [Variant::I32(id), Variant::Dict(known), ..] = child.fields() else { return None };
    let known: HashMap<&str, &Variant<'_>> = known
        .iter()
        .filter_map(|(name, value)| {
            let Variant::Str(name) = name else { return None };
            Some((name.as_str(), if let Variant::Variant(inner) = value { &**inner } else { value }))
        })
        .collect();
    let is = |name: &str, wanted: &str| matches!(known.get(name), Some(Variant::Str(value)) if value.as_str() == wanted);
    let on = |name: &str| !matches!(known.get(name), Some(Variant::Bool(false)));
    if is("type", "separator") || !on("visible") {
        return None;
    }
    let text = match known.get("label") {
        Some(Variant::Str(label)) => sayable(&without_mnemonic(label.as_str()))?,
        _ => return None,
    };
    let toggles = is("toggle-type", "checkmark") || is("toggle-type", "radio");
    let checked = toggles.then(|| matches!(known.get("toggle-state"), Some(Variant::I32(1))));
    Some(TrayMenuEntry { id: *id, text, enabled: on("enabled"), checked, submenu: is("children-display", "submenu") })
}

/// The first underscore marks the letter after it as the entry's key; two of them are one.
fn without_mnemonic(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut characters = label.chars().peekable();
    let mut marked = false;
    while let Some(c) = characters.next() {
        if c == '_' && characters.peek() == Some(&'_') {
            characters.next();
        } else if c == '_' && !marked {
            marked = true;
            continue;
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_of_a_menus_key_is_not_part_of_its_words() {
        assert_eq!(without_mnemonic("_Quit"), "Quit");
        assert_eq!(without_mnemonic("Save __as_s"), "Save _ass");
        assert_eq!(without_mnemonic("snake_case_name"), "snakecase_name");
        assert_eq!(without_mnemonic("Open"), "Open");
    }
}
