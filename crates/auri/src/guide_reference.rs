//! The two pages of the user guide that list what the program has: every
//! setting (`settings.md`) and every command with its keys
//! (`keyboard-shortcuts.md`), in English and Turkish. They are written from
//! the tables Auri itself uses, so the guide cannot name a setting or a key
//! another way than the program does. After changing a setting or a
//! command, write them again:
//!
//!   AURI_WRITE_GUIDE=1 cargo test -p auri guide_reference

use auri_config::{Fixed, Kind, Spec};
use auri_i18n::Language;
use auri_input::Layout;
use std::fmt::Write;
use std::path::PathBuf;

const LANGUAGES: [Language; 2] = [Language::English, Language::Turkish];
/// Around the list of settings in `settings.md`, whose beginning is written by hand.
const BEGIN: &str = "<!-- Written by the program from here on: see crates/auri/src/guide_reference.rs -->";

/// The settings of signing in, which the window shows after the others of
/// General and which are kept outside the configuration (`sign_in.rs` and
/// `login_screen.rs`).
const SIGN_IN: [Spec; 2] = [
    Spec { key: "general.start_after_sign_in", kind: Kind::Bool, default: Fixed::Bool(false), description: "Whether the desktop starts Auri as you sign in." },
    Spec {
        key: "general.use_during_sign_in",
        kind: Kind::Bool,
        default: Fixed::Bool(false),
        description: "Whether the login screen starts Auri, with the settings you saved.",
    },
];

fn page(language: Language, name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/user-guide").join(language.code()).join(name)
}

/// A heading with the anchor that F1 and links go to.
fn heading(text: &mut String, level: usize, anchor: &str, words: &str) {
    let _ = write!(text, "\n<a id=\"{anchor}\"></a>\n\n{} {words}\n", "#".repeat(level));
}

/// The settings, by their categories in the window's order.
fn settings(language: Language) -> String {
    let mut text = String::new();
    for (category, _) in auri_i18n::SETTING_CATEGORIES {
        let specs: Vec<&Spec> =
            auri_config::specs().iter().filter(|s| s.kind != Kind::Kept).chain(SIGN_IN.iter()).filter(|s| auri_i18n::setting_category(s.key) == *category).collect();
        if specs.is_empty() {
            continue;
        }
        heading(&mut text, 2, &format!("settings-{category}"), &auri_i18n::setting_category_name(language, category));
        for spec in specs {
            heading(&mut text, 3, spec.key, &auri_i18n::setting_label(language, spec.key));
            let _ = write!(text, "\n{}\n\n{}\n", auri_i18n::setting_description(language, spec.description), values(language, spec));
        }
    }
    text
}

/// What values a setting takes, and the one it has until it is changed.
fn values(language: Language, spec: &Spec) -> String {
    let turkish = language == Language::Turkish;
    let choice = |v: &str| auri_i18n::choice_label(language, spec.key, v);
    let default = match spec.default {
        Fixed::Bool(true) => (if turkish { "açık" } else { "on" }).to_string(),
        Fixed::Bool(false) => (if turkish { "kapalı" } else { "off" }).to_string(),
        Fixed::Integer(i) => i.to_string(),
        Fixed::Text(t) if matches!(spec.kind, Kind::Choice(_)) => choice(t),
        Fixed::Text(t) => format!("`{t}`"),
        Fixed::List([]) => (if turkish { "hiçbiri" } else { "none" }).to_string(),
        Fixed::List(l) => l.iter().map(|v| choice(v)).collect::<Vec<_>>().join(", "),
        Fixed::Unset => (if turkish { "ayarlanmamış" } else { "unset" }).to_string(),
    };
    let listed = |values: &[&str]| values.iter().map(|v| choice(v)).collect::<Vec<_>>().join(", ");
    match (spec.kind, turkish) {
        (Kind::Integer { min, max }, false) => format!("From {min} to {max}. Default: {default}."),
        (Kind::Integer { min, max }, true) => format!("{min} ile {max} arası. Varsayılan: {default}."),
        (Kind::Choice(values), false) => format!("One of: {}. Default: {default}.", listed(values)),
        (Kind::Choice(values), true) => format!("Seçenekler: {}. Varsayılan: {default}.", listed(values)),
        (Kind::Choices(values) | Kind::AnyOf(values), false) => format!("Any of: {}. Default: {default}.", listed(values)),
        (Kind::Choices(values) | Kind::AnyOf(values), true) => format!("Herhangi biri: {}. Varsayılan: {default}.", listed(values)),
        (_, false) => format!("Default: {default}."),
        (_, true) => format!("Varsayılan: {default}."),
    }
}

/// `settings.md` as it is to be: what is written by hand, then the settings.
fn settings_page(language: Language, now: &str) -> String {
    let by_hand = now.split_once(BEGIN).map_or(now, |(before, _)| before).trim_end();
    format!("{by_hand}\n\n{BEGIN}\n{}", settings(language))
}

/// The whole of `keyboard-shortcuts.md`.
fn shortcuts_page(language: Language) -> String {
    let turkish = language == Language::Turkish;
    let (title, about, columns, same, without, without_about, no_key) = if turkish {
        (
            "Klavye Kısayolları",
            "Auri'nin bütün komutları ve Auri ile gelen tuşları, Girdi hareketleri penceresindeki kategorileriyle. Tuşların çoğu masa üstü ve dizüstü klavye düzenlerinde aynıdır; bir komutun dizüstü düzenindeki tuşu farklıysa kendi sütununda yazar. Her tuşu [Girdi hareketleri](getting-started.md#InputGestures) penceresinden değiştirebilirsiniz.\n\nAuri tuşu içermeyen tuşlar yalnızca komutun anlamlı olduğu yerde Auri'nindir: tarama kipinin harfleri tarama kipinde, sayısal tuş takımının tuşları Num Lock kapalıyken, dokunma imlecinin tuşları dokunma imleci açıkken. Yalnızca Auri'nin söyledikleri arasında gezinen F12, şift+F11 ve şift+F12 her yerde Auri'nindir; Auri+F2 böyle bir tuşu uygulamaya geçirir.",
            ["Komut", "Tuş", "Dizüstü düzeni", "Ne yapar"],
            "aynı",
            "Tuşu Olmayan Komutlar",
            "Bu komutlara Girdi hareketleri penceresinden bir tuş verebilirsiniz.",
            "yok",
        )
    } else {
        (
            "Keyboard Shortcuts",
            "All of Auri's commands and the keys they come with, in the categories of the Input Gestures window. Most keys are the same in the desktop and the laptop keyboard layout; where a command has another key in the laptop layout, it has a column of its own. You can change every key in [Input Gestures](getting-started.md#InputGestures).\n\nKeys without the Auri key belong to Auri only where their command makes sense: the letters of browse mode in browse mode, the keys of the number pad while Num Lock is off, the keys of the Touch Cursor while the Touch Cursor is on. Only F12, Shift+F11 and Shift+F12, which go back through what Auri said, are Auri's everywhere; Auri+F2 passes such a key on to the application.",
            ["Command", "Key", "Laptop layout", "What it does"],
            "same",
            "Commands Without a Key",
            "You can give these commands a key in the Input Gestures window.",
            "none",
        )
    };
    let bindings = auri_input::user::listed(&[]);
    let keys = |command: &str, layout: Layout| -> Vec<String> {
        let mut keys: Vec<String> = Vec::new();
        for binding in bindings.iter().filter(|b| b.command == command && b.layout.is_none_or(|l| l == layout)) {
            let key = auri_i18n::gesture_display(language, &binding.gesture.to_string());
            // A key of a braille display is in the guide's chapter on braille.
            if binding.gesture.display_key().is_none() && !keys.contains(&key) {
                keys.push(key);
            }
        }
        keys
    };
    let shown = |keys: &[String]| if keys.is_empty() { no_key.to_string() } else { keys.join(", ").replace('|', "\\|") };
    let mut text = format!("<!-- Written by the program: see crates/auri/src/guide_reference.rs -->\n\n<a id=\"KeyboardShortcuts\"></a>\n\n# {title}\n\n{about}\n");
    let mut keyless = Vec::new();
    for category in auri_core::Category::ALL {
        // What the keys of Auri's own prompts do is said where the prompts are described.
        let commands = auri_core::COMMANDS.iter().filter(|c| c.category() == *category && !c.id.starts_with("modal.") && c.id != auri_input::keymap::KEEP_KEY);
        let mut rows = Vec::new();
        for c in commands {
            let (name, what) = (auri_i18n::command_name(language, c.name), auri_i18n::command_description(language, c.description));
            let (desktop, laptop) = (keys(c.id, Layout::Desktop), keys(c.id, Layout::Laptop));
            if desktop.is_empty() && laptop.is_empty() {
                keyless.push(format!("| {name} | {what} |"));
            } else {
                rows.push((name, desktop, laptop, what));
            }
        }
        if rows.is_empty() {
            continue;
        }
        heading(&mut text, 2, &format!("keys-{}", category.key()), auri_i18n::category_name(language, category.key()));
        // A table where no key differs has no column for the laptop layout.
        let differs = rows.iter().any(|(_, desktop, laptop, _)| desktop != laptop);
        let columns: Vec<&str> = columns.into_iter().enumerate().filter(|(n, _)| differs || *n != 2).map(|(_, c)| c).collect();
        let _ = write!(text, "\n| {} |\n|{}\n", columns.join(" | "), "---|".repeat(columns.len()));
        for (name, desktop, laptop, what) in rows {
            let _ = match differs {
                true => writeln!(text, "| {name} | {} | {} | {what} |", shown(&desktop), if desktop == laptop { same.to_string() } else { shown(&laptop) }),
                false => writeln!(text, "| {name} | {} | {what} |", shown(&desktop)),
            };
        }
    }
    heading(&mut text, 2, "keys-none", without);
    let _ = write!(text, "\n{without_about}\n\n| {} | {} |\n|---|---|\n{}\n", columns[0], columns[3], keyless.join("\n"));
    text
}

#[test]
fn the_reference_pages_of_the_guide_are_what_the_program_has() {
    let write = std::env::var_os("AURI_WRITE_GUIDE").is_some();
    for language in LANGUAGES {
        for name in ["settings.md", "keyboard-shortcuts.md"] {
            let path = page(language, name);
            let now = std::fs::read_to_string(&path).unwrap_or_default();
            let wanted = if name == "settings.md" { settings_page(language, &now) } else { shortcuts_page(language) };
            if write {
                std::fs::write(&path, &wanted).unwrap();
            } else {
                let differs = wanted.lines().zip(now.lines()).find(|(a, b)| a != b);
                assert!(
                    wanted == now,
                    "{} is not what the program has (first difference: {differs:?}). Write it again: AURI_WRITE_GUIDE=1 cargo test -p auri guide_reference",
                    path.display()
                );
            }
        }
    }
}
