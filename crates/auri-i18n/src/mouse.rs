//! What Auri says of the mouse, as NVDA says it: what its commands say,
//! and the settings of its Mouse category. Turkish from NVDA's catalog.

use crate::catalog::{get, get_in};
use crate::say;
use crate::settings::Words;
use crate::Language;

/// Something Auri says of the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseMessage<'a> {
    /// The command that toggles mouse tracking turned it on or off.
    Tracking(bool),
    /// The command that goes through the units of text said under the
    /// pointer chose this one, by the value of the setting
    /// ("character", "word", "line", "paragraph").
    TextUnit(&'a str),
    /// The left button was locked down (`true`) or let go.
    LeftLock(bool),
    /// The right button was locked down (`true`) or let go.
    RightLock(bool),
    /// The pointer took the shape the window system names so (a CSS cursor
    /// name or an X cursor font's); `None` from [`mouse_text`] for a name
    /// that is not known.
    Shape(&'a str),
}

/// The words for `message` in `language`; `None` for a shape whose name is not known.
pub fn mouse_text(language: Language, message: &MouseMessage<'_>) -> Option<String> {
    let fixed = |text| get(language, text).to_string();
    Some(match *message {
        MouseMessage::Tracking(true) => fixed("Mouse tracking on"),
        MouseMessage::Tracking(false) => fixed("Mouse tracking off"),
        MouseMessage::TextUnit(unit) => say!(language, "Mouse text unit resolution {unit}", unit = crate::choice_label(language, TEXT_UNIT, unit)),
        // NVDA's words, as its catalog has them.
        MouseMessage::LeftLock(true) => fixed("Left mouse button lock"),
        MouseMessage::LeftLock(false) => fixed("Left mouse button unlock"),
        MouseMessage::RightLock(true) => fixed("Right mouse button locked"),
        MouseMessage::RightLock(false) => fixed("Right mouse button unlocked"),
        MouseMessage::Shape(name) => say!(language, "{shape} cursor", shape = get_in(language, "mouse pointer", shape(name)?.1)),
    })
}

/// The shapes of the pointer: the names a cursor theme gives them (CSS's,
/// then the X cursor font's and Qt's), and what is said of each. Windows names the pointer's shapes itself for NVDA; these
/// follow its names ("edit" for the text cursor, as NVDA's catalog shows).
const SHAPES: &[(&[&str], &str)] = &[
    (&["default", "left_ptr", "arrow", "top_left_arrow", "right_ptr", "center_ptr"], "normal"),
    (&["text", "xterm", "ibeam"], "edit"),
    (&["vertical-text"], "vertical text"),
    (&["pointer", "hand2", "hand", "pointing_hand"], "link"),
    (&["wait", "watch"], "busy"),
    (&["progress", "left_ptr_watch", "half-busy"], "working in background"),
    (&["help", "question_arrow", "whats_this", "left_ptr_help"], "help"),
    (&["crosshair", "cross", "tcross", "cross_reverse", "diamond_cross", "plus"], "precision select"),
    (&["not-allowed", "no-drop", "forbidden", "crossed_circle", "circle", "dnd-no-drop"], "unavailable"),
    (&["move", "fleur", "all-scroll", "all-resize", "size_all", "dnd-move"], "move"),
    (
        &[
            "ns-resize",
            "n-resize",
            "s-resize",
            "row-resize",
            "sb_v_double_arrow",
            "top_side",
            "bottom_side",
            "size_ver",
            "v_double_arrow",
            "split_v",
            "double_arrow",
        ],
        "vertical resize",
    ),
    (
        &["ew-resize", "e-resize", "w-resize", "col-resize", "sb_h_double_arrow", "left_side", "right_side", "size_hor", "h_double_arrow", "split_h"],
        "horizontal resize",
    ),
    (
        &[
            "nwse-resize",
            "nesw-resize",
            "nw-resize",
            "ne-resize",
            "se-resize",
            "sw-resize",
            "bd_double_arrow",
            "fd_double_arrow",
            "top_left_corner",
            "top_right_corner",
            "bottom_left_corner",
            "bottom_right_corner",
            "size_fdiag",
            "size_bdiag",
        ],
        "diagonal resize",
    ),
    (&["grab", "openhand", "hand1"], "grab"),
    (&["grabbing", "closedhand", "fist"], "grabbing"),
    (&["copy", "dnd-copy"], "copy"),
    (&["alias", "link", "dnd-link"], "shortcut"),
    (&["context-menu", "dnd-ask"], "context menu"),
    (&["cell"], "cell"),
    (&["zoom-in"], "zoom in"),
    (&["zoom-out"], "zoom out"),
];

/// The shape a cursor's name names: its names and what is said.
fn shape(name: &str) -> Option<&'static (&'static [&'static str], &'static str)> {
    SHAPES.iter().find(|(names, _)| names.contains(&name))
}

/// Whether two names of cursors are of the same shape (a theme's link and its target).
pub fn same_shape(a: &str, b: &str) -> bool {
    a == b || shape(a).zip(shape(b)).is_some_and(|(x, y)| std::ptr::eq(x, y))
}

/// What is said of the shapes.
pub(crate) fn shapes() -> impl Iterator<Item = &'static str> {
    SHAPES.iter().map(|(_, name)| *name)
}

/// The setting of how much text under the pointer is said.
const TEXT_UNIT: &str = "mouse.text_unit";

const fn words(key: &'static str, category: &'static str, label: &'static str) -> Words {
    Words { key, category, label }
}

/// The settings of the mouse: NVDA's labels and its Turkish catalog. The
/// Auri Cursor following the mouse is NVDA's Review Cursor setting.
pub(crate) const SETTINGS: &[Words] = &[
    words("mouse.report_shape", "keyboard", "Report mouse shape changes"),
    words("mouse.tracking", "keyboard", "Enable mouse tracking"),
    words(TEXT_UNIT, "keyboard", "Text unit resolution"),
    words("mouse.report_object", "keyboard", "Report object when mouse enters it"),
    words("mouse.ignore_injected", "keyboard", "Ignore mouse input from other applications"),
    words("review.follow_mouse", "presentation", "Follow mouse cursor"),
];

/// NVDA's units of text under the pointer, in the words of its unit labels.
pub(crate) const CHOICES: &[(&str, &str, &str)] = &[
    (TEXT_UNIT, "character", "character"),
    (TEXT_UNIT, "word", "word"),
    (TEXT_UNIT, "line", "line"),
    (TEXT_UNIT, "paragraph", "paragraph"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};
    use crate::{choice_label, setting_category, setting_category_name, setting_label};

    #[test]
    fn the_commands_say_the_setting_as_nvdas_do() {
        let said = |language, message| mouse_text(language, &message).unwrap();
        assert_eq!(said(English, MouseMessage::Tracking(true)), "Mouse tracking on");
        assert_eq!(said(Turkish, MouseMessage::Tracking(false)), "Fare izleme kapalı");
        assert_eq!(said(English, MouseMessage::TextUnit("character")), "Mouse text unit resolution character");
        assert_eq!(said(Turkish, MouseMessage::TextUnit("paragraph")), "Fare metin birim çözünürlüğü paragraf");
        assert_eq!(said(English, MouseMessage::LeftLock(true)), "Left mouse button lock");
        assert_eq!(said(Turkish, MouseMessage::RightLock(false)), "Sağ fare düğmesinin kilidi açıldı");
    }

    #[test]
    fn a_shape_is_said_by_its_names_old_and_new_and_an_unknown_one_not() {
        let said = |language, name| mouse_text(language, &MouseMessage::Shape(name));
        assert_eq!(said(English, "text").as_deref(), Some("edit cursor"));
        assert_eq!(said(English, "xterm").as_deref(), Some("edit cursor"));
        assert_eq!(said(Turkish, "hand2").as_deref(), Some("bağlantı imleci"));
        assert_eq!(said(English, "sb_v_double_arrow").as_deref(), Some("vertical resize cursor"));
        assert_eq!(said(English, "9d800788f1b08800ae810202380a0822"), None);
        assert!(same_shape("left_ptr", "default") && same_shape("pirate", "pirate"));
        assert!(!same_shape("text", "default") && !same_shape("pirate", "skull"));
    }

    #[test]
    fn the_settings_have_nvdas_labels_in_the_mouse_category() {
        assert_eq!(setting_label(Turkish, "mouse.tracking"), "Fare izlemeyi etkinleştir");
        assert_eq!(setting_label(English, "mouse.report_object"), "Report object when mouse enters it");
        assert_eq!(setting_category("mouse.ignore_injected"), "keyboard");
        assert_eq!(setting_category_name(Turkish, "keyboard"), "Klavye ve Fare");
        assert_eq!(setting_category("review.follow_mouse"), "presentation");
        assert_eq!(choice_label(Turkish, TEXT_UNIT, "word"), "sözcük");
    }
}
