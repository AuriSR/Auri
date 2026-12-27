//! The keys Auri Agent presses (docs/developer/agent.md): their names as a model writes
//! them, and which of them write into the field with the focus.

/// A key as a model may write it, in the names Auri's keys have: `Ctrl+Page
/// Down` is `control+pagedown`, `Return` is `enter`.
pub(super) fn keys_as_auri_names(keys: &str) -> String {
    let lower = keys.trim().to_lowercase();
    // The plus key itself ends `control++`.
    let (held, key) = match lower.strip_suffix("++") {
        Some(held) => (held.to_string(), "+".to_string()),
        None if lower == "+" => (String::new(), "+".to_string()),
        None => match lower.rsplit_once('+') {
            Some((held, key)) => (held.to_string(), key.to_string()),
            None => (String::new(), lower.clone()),
        },
    };
    let squeezed: String = key.chars().filter(|c| !matches!(c, ' ' | '-' | '_')).collect();
    let key = match squeezed.as_str() {
        "return" => "enter",
        "esc" => "escape",
        "del" => "delete",
        "ins" => "insert",
        "pgup" | "prior" => "pageup",
        "pgdn" | "pgdown" | "next" => "pagedown",
        "arrowup" | "uparrow" => "up",
        "arrowdown" | "downarrow" => "down",
        "arrowleft" | "leftarrow" => "left",
        "arrowright" | "rightarrow" => "right",
        "spacebar" => "space",
        "menu" | "contextmenu" | "apps" => "applications",
        // One character is itself, a dash too.
        _ if key.chars().count() == 1 => key.as_str(),
        other => other,
    }
    .to_string();
    let held: Vec<&str> = held
        .split('+')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| match name {
            "ctrl" | "ctl" => "control",
            "win" | "windows" | "meta" | "cmd" | "command" => "super",
            "option" | "opt" => "alt",
            other => other,
        })
        .collect();
    if held.is_empty() {
        key
    } else {
        format!("{}+{key}", held.join("+"))
    }
}

/// Whether the key writes into the field with the focus: a character or
/// the space bar, alone or with Shift, and the keys that paste (Control+V,
/// also with Shift, and Shift+Insert). In a password field these are
/// pressed only with the user's word.
pub(super) fn key_writes(modifiers: &[&str], key: &str) -> bool {
    let only = |names: &[&str]| modifiers.iter().all(|held| names.contains(held));
    match key {
        "v" if modifiers.contains(&"control") => only(&["control", "shift"]),
        "insert" => modifiers == ["shift"],
        "space" => only(&["shift"]),
        _ => key.chars().count() == 1 && only(&["shift"]),
    }
}
