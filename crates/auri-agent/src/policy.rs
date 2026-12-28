//! When the user is asked before a step is done.
//!
//! Three ways, chosen in the settings: before every step, before steps that
//! matter, or never. Whatever the choice, a password field is written into
//! only with the user's word, each time.

use crate::host::Focused;
use crate::screen::{folded, Screen};
use crate::tools::{Action, Place, Step};

/// What the settings say about asking.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Permission {
    /// Before every step in the window.
    AskAlways,
    /// Before steps that send, delete, buy, publish and the like, and before clicks on a bare point.
    #[default]
    AskRisky,
    /// Without asking.
    Automatic,
}

impl Permission {
    pub fn from_key(key: &str) -> Permission {
        match key {
            "always" => Permission::AskAlways,
            "automatic" => Permission::Automatic,
            _ => Permission::AskRisky,
        }
    }
}

/// Why the user is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    /// The settings say to ask before every step.
    EveryStep,
    /// A click on a point of the window where no text was recognized: what is there is not known.
    Point,
    /// The step matters, or cannot be undone.
    Risky,
    /// Something is written into a password field.
    Password,
}

#[path = "policy_words.rs"]
mod words;

/// Whether a name says that pressing it matters.
pub fn sounds_risky(name: &str) -> bool {
    let name = folded(name);
    let risky = |word: &str| words::RISKY_WORDS.iter().any(|language| language.contains(&word));
    words::RISKY_NAMES.contains(&name.trim())
        || words::RISKY_PHRASES.iter().any(|phrase| name.contains(phrase))
        || name.split(|c: char| !c.is_alphanumeric()).any(risky)
}

/// Whether the object numbered `object` in `screen` is a password field.
fn secret(screen: &Screen, object: Option<usize>) -> bool {
    object.and_then(|at| screen.elements.get(at)).is_some_and(|e| e.secret)
}

/// The keys held and the key pressed of `ctrl+shift+Enter`, as they are
/// compared: lower case, the key without spaces, dashes and underscores
/// (`Page Down`), as Auri reads a key's name.
fn pressed(keys: &str) -> (Vec<String>, String) {
    let lower = keys.trim().to_lowercase();
    let (held, key) = match lower.strip_suffix("++") {
        Some(held) => (held, "+"),
        None if lower == "+" => ("", "+"),
        None => lower.rsplit_once('+').unwrap_or(("", lower.as_str())),
    };
    let squeezed: String = key.chars().filter(|c| !matches!(c, ' ' | '-' | '_')).collect();
    let key = if key.chars().count() == 1 { key.to_string() } else { squeezed };
    (held.split('+').map(|name| name.trim().to_string()).filter(|name| !name.is_empty()).collect(), key)
}

/// Whether `keys` press what has the focus: Enter and the space bar, with whatever is held.
fn activates(keys: &str) -> bool {
    matches!(pressed(keys).1.as_str(), "enter" | "return" | "kpenter" | "space" | "spacebar")
}

/// Whether `keys` write into the field with the focus: a character or the
/// space bar, alone or with Shift, and the keys that paste (Control+V, also
/// with Shift, and Shift+Insert).
pub fn writes(keys: &str) -> bool {
    let (held, key) = pressed(keys);
    let only = |names: &[&str]| held.iter().all(|name| names.contains(&name.as_str()));
    let control = held.iter().any(|name| matches!(name.as_str(), "control" | "ctrl" | "ctl"));
    match key.as_str() {
        "v" if control => only(&["control", "ctrl", "ctl", "shift"]),
        "insert" | "ins" => held.len() == 1 && only(&["shift"]),
        "space" | "spacebar" => only(&["shift"]),
        _ => key.chars().count() == 1 && only(&["shift"]),
    }
}

/// Why the user is asked before `action`, or `None` when it is done without asking.
/// `allowed`: the user said to ask no more during this task. `focus`: what
/// has the focus now. `at_point`: the text recognized where a click at a
/// point goes, when there is one.
pub fn reason(
    permission: Permission,
    allowed: bool,
    action: &Action,
    step: &Step,
    screen: &Screen,
    focus: Option<&Focused>,
    at_point: Option<&str>,
) -> Option<Reason> {
    // Whatever the settings and whatever was allowed before.
    let into_secret = match action {
        Action::SetText { object, .. } => secret(screen, Some(*object)),
        Action::TypeText { .. } => focus.is_some_and(|f| f.secret),
        Action::PressKey { keys, .. } => writes(keys) && focus.is_some_and(|f| f.secret),
        _ => false,
    };
    if into_secret {
        return Some(Reason::Password);
    }
    if allowed {
        return None;
    }
    match permission {
        Permission::Automatic => None,
        Permission::AskAlways => Some(Reason::EveryStep),
        Permission::AskRisky => {
            let named = |object: usize| screen.elements.get(object).is_some_and(|e| sounds_risky(&e.name));
            let risky = step.risky
                || match action {
                    Action::Activate { object } | Action::Click { place: Place::Object(object), .. } => named(*object),
                    // Enter presses what has the focus.
                    Action::PressKey { keys, .. } if activates(keys) => focus.is_some_and(|f| sounds_risky(&f.name)),
                    // What was recognized there is what is clicked, as a name is.
                    Action::Click { place: Place::Point(..), .. } => at_point.is_some_and(sounds_risky),
                    _ => false,
                };
            if risky {
                Some(Reason::Risky)
            } else if matches!(action, Action::Click { place: Place::Point(..), .. }) && at_point.is_none() {
                Some(Reason::Point)
            } else {
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::Element;
    use crate::tools::Button;

    fn screen() -> Screen {
        let element = |role: &str, name: &str, secret: bool| Element { role: role.into(), name: name.into(), secret, ..Element::default() };
        Screen {
            elements: vec![
                element("button", "Cancel", false),
                element("button", "Send message", false),
                element("password-entry", "Password", true),
                element("entry", "Name", false),
            ],
            focus: Some(1),
            ..Screen::default()
        }
    }

    fn step(risky: bool) -> Step {
        Step { note: String::new(), risky }
    }

    /// What has the focus when it is the object at `at` of the list.
    fn on(screen: &Screen, at: usize) -> Focused {
        Focused { name: screen.elements[at].name.clone(), secret: screen.elements[at].secret }
    }

    #[test]
    fn a_name_that_sends_deletes_or_buys_matters_in_english_and_turkish() {
        for yes in
            ["Send", "Delete all", "GÖNDER", "Gönderiyi sil", "Siparişi onayla", "Satın Al", "Overwrite file", "Sign out", "Çıkış yap", "Place order"]
        {
            assert!(sounds_risky(yes), "{yes}");
        }
        // Saving and applying are what the user asked for, and can be done again: they are not asked about.
        for no in ["Cancel", "Silver", "Silent mode", "Kurallar", "Resend-later-info", "Paylaşılanlar", "Next", "Posta", "Save As…", "Kaydet", "Apply", ""] {
            assert!(!sounds_risky(no), "{no}");
        }
    }

    #[test]
    fn a_name_that_matters_does_so_in_every_language_auri_speaks() {
        for yes in [
            "Löschen", "Alle LÖSCHEN…", "Envoyer", "Supprimer le fichier", "Eliminar", "Cerrar sesión", "Excluir", "Elimina", "Verwijderen", "Удалить", "ОТПРАВИТЬ",
            "Видалити", "Wyślij", "Usuń", "Smazat", "Odstrániť", "Slet", "Del", "Slett", "Ta bort", "Poista", "Törlés", "Διαγραφή", "ΔΙΑΓΡΑΦΉ", "Șterge", "Изтриване",
            "Izbriši", "Избриши", "Elimina l'entrada", "حذف", "إلغاء التثبيت", "پاک کردن", "מחק", "Xóa", "Thanh toán", "删除", "刪除檔案", "削除する", "삭제하기",
        ] {
            assert!(sounds_risky(yes), "{yes}");
        }
        for no in ["Página del producto", "Abbrechen", "Annuler", "Speichern", "Отмена", "Далее", "設定", "取消", "キャンセル", "취소", "إلغاء", "ביטול", "Impostazioni", "Einstellungen"] {
            assert!(!sounds_risky(no), "{no}");
        }
    }

    #[test]
    fn steps_that_matter_are_asked_about_and_others_are_not() {
        let screen = screen();
        let send = on(&screen, 1);
        let ask = |action: Action, risky: bool| reason(Permission::AskRisky, false, &action, &step(risky), &screen, Some(&send), None);
        assert_eq!(ask(Action::Activate { object: 0 }, false), None);
        assert_eq!(ask(Action::Activate { object: 1 }, false), Some(Reason::Risky), "the name says it");
        assert_eq!(ask(Action::Activate { object: 0 }, true), Some(Reason::Risky), "the model says it");
        assert_eq!(ask(Action::PressKey { keys: "Enter".into(), times: 1 }, false), Some(Reason::Risky), "Enter presses the focused Send");
        for keys in ["Return", "space bar", "Ctrl+Enter", "shift+ENTER", "KP_Enter"] {
            assert_eq!(ask(Action::PressKey { keys: keys.into(), times: 1 }, false), Some(Reason::Risky), "{keys}");
        }
        assert_eq!(ask(Action::PressKey { keys: "tab".into(), times: 1 }, false), None);
        // Enter on what is harmless is not asked about, wherever the focus was when the window was read.
        let cancel = on(&screen, 0);
        let enter = Action::PressKey { keys: "enter".into(), times: 1 };
        assert_eq!(reason(Permission::AskRisky, false, &enter, &step(false), &screen, Some(&cancel), None), None);
        let point = Action::Click { place: Place::Point(4, 4), button: Button::Left, double: false };
        assert_eq!(ask(point.clone(), false), Some(Reason::Point));
        // On a text that was recognized, a click at a point is judged by the text, as a click on a name is.
        let at = |text: &str| reason(Permission::AskRisky, false, &point, &step(false), &screen, None, Some(text));
        assert_eq!((at("Start game"), at("Delete all")), (None, Some(Reason::Risky)));
        assert_eq!(ask(Action::Click { place: Place::Object(0), button: Button::Left, double: false }, false), None);
        assert_eq!(ask(Action::SetText { object: 3, text: "x".into() }, false), None);
        // Asked once, allowed for the task: no more questions, but for passwords.
        assert_eq!(reason(Permission::AskRisky, true, &point, &step(true), &screen, None, None), None);
    }

    #[test]
    fn the_settings_choose_between_always_and_never() {
        let screen = screen();
        let plain = Action::Focus { object: 0 };
        assert_eq!(reason(Permission::AskAlways, false, &plain, &step(false), &screen, None, None), Some(Reason::EveryStep));
        assert_eq!(reason(Permission::AskAlways, true, &plain, &step(false), &screen, None, None), None);
        assert_eq!(reason(Permission::Automatic, false, &Action::Activate { object: 1 }, &step(true), &screen, None, None), None);
        assert_eq!(
            (Permission::from_key("always"), Permission::from_key("automatic"), Permission::from_key("risky"), Permission::from_key("")),
            (Permission::AskAlways, Permission::Automatic, Permission::AskRisky, Permission::AskRisky)
        );
    }

    #[test]
    fn a_password_field_is_written_into_only_with_the_users_word() {
        let screen = screen();
        let set = Action::SetText { object: 2, text: "secret".into() };
        for permission in [Permission::AskAlways, Permission::AskRisky, Permission::Automatic] {
            for allowed in [false, true] {
                assert_eq!(reason(permission, allowed, &set, &step(false), &screen, None, None), Some(Reason::Password));
            }
        }
        // Typing goes to what has the focus now, whatever had it when the window was read (the list says object 2).
        let (name, password) = (on(&screen, 3), on(&screen, 2));
        let typed = Action::TypeText { text: "secret".into() };
        let ask = |action: &Action, focus: &Focused| reason(Permission::Automatic, true, action, &step(false), &screen, Some(focus), None);
        assert_eq!((ask(&typed, &name), ask(&typed, &password)), (None, Some(Reason::Password)));
        // A character pressed as a key is typed too; a key that types nothing is not.
        let key = |keys: &str| Action::PressKey { keys: keys.into(), times: 1 };
        assert_eq!((ask(&key("x"), &password), ask(&key("shift+X"), &password)), (Some(Reason::Password), Some(Reason::Password)));
        assert_eq!((ask(&key("x"), &name), ask(&key("tab"), &password), ask(&key("control+a"), &password)), (None, None, None));
        // The space bar writes a character, and what is pasted is written too.
        for writes in ["space", "Space Bar", "ctrl+v", "Control+Shift+V", "shift+Insert"] {
            assert_eq!(ask(&key(writes), &password), Some(Reason::Password), "{writes}");
        }
        assert_eq!((ask(&key("alt+v"), &password), ask(&key("insert"), &password), ask(&key("ctrl+v"), &name)), (None, None, None));
    }
}
