//! What Auri says of the mouse, as NVDA says it: what its commands say,
//! and the settings of its Mouse category. Turkish from NVDA's catalog.

use crate::settings::Words;
use crate::Language::{self, English, Turkish};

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
    Some(match (*message, language) {
        (MouseMessage::Tracking(true), English) => "Mouse tracking on".into(),
        (MouseMessage::Tracking(false), English) => "Mouse tracking off".into(),
        (MouseMessage::Tracking(true), Turkish) => "Fare izleme açık".into(),
        (MouseMessage::Tracking(false), Turkish) => "Fare izleme kapalı".into(),
        (MouseMessage::TextUnit(unit), English) => format!("Mouse text unit resolution {}", crate::choice_label(English, TEXT_UNIT, unit)),
        (MouseMessage::TextUnit(unit), Turkish) => format!("Fare metin birim çözünürlüğü {}", crate::choice_label(Turkish, TEXT_UNIT, unit)),
        // NVDA's words, as its catalog has them.
        (MouseMessage::LeftLock(true), English) => "Left mouse button lock".into(),
        (MouseMessage::LeftLock(false), English) => "Left mouse button unlock".into(),
        (MouseMessage::RightLock(true), English) => "Right mouse button locked".into(),
        (MouseMessage::RightLock(false), English) => "Right mouse button unlocked".into(),
        (MouseMessage::LeftLock(true), Turkish) => "Sol fare kilitli".into(),
        (MouseMessage::LeftLock(false), Turkish) => "Sol fare kilitli değil".into(),
        (MouseMessage::RightLock(true), Turkish) => "Sağ fare düğmesi kilitli".into(),
        (MouseMessage::RightLock(false), Turkish) => "Sağ fare düğmesinin kilidi açıldı".into(),
        (MouseMessage::Shape(name), English) => format!("{} cursor", shape(name)?.1),
        (MouseMessage::Shape(name), Turkish) => format!("{} imleci", shape(name)?.2),
    })
}

/// The shapes of the pointer: the names a cursor theme gives them (CSS's,
/// then the X cursor font's and Qt's), and what is said of each in English
/// and Turkish. Windows names the pointer's shapes itself for NVDA; these
/// follow its names ("edit" for the text cursor, as NVDA's catalog shows).
const SHAPES: &[(&[&str], &str, &str)] = &[
    (&["default", "left_ptr", "arrow", "top_left_arrow", "right_ptr", "center_ptr"], "normal", "normal"),
    (&["text", "xterm", "ibeam"], "edit", "düzenleme"),
    (&["vertical-text"], "vertical text", "dikey metin"),
    (&["pointer", "hand2", "hand", "pointing_hand"], "link", "bağlantı"),
    (&["wait", "watch"], "busy", "meşgul"),
    (&["progress", "left_ptr_watch", "half-busy"], "working in background", "arka planda çalışıyor"),
    (&["help", "question_arrow", "whats_this", "left_ptr_help"], "help", "yardım"),
    (&["crosshair", "cross", "tcross", "cross_reverse", "diamond_cross", "plus"], "precision select", "hassas seçim"),
    (&["not-allowed", "no-drop", "forbidden", "crossed_circle", "circle", "dnd-no-drop"], "unavailable", "kullanılamaz"),
    (&["move", "fleur", "all-scroll", "all-resize", "size_all", "dnd-move"], "move", "taşıma"),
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
        "dikey boyutlandırma",
    ),
    (
        &["ew-resize", "e-resize", "w-resize", "col-resize", "sb_h_double_arrow", "left_side", "right_side", "size_hor", "h_double_arrow", "split_h"],
        "horizontal resize",
        "yatay boyutlandırma",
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
        "çapraz boyutlandırma",
    ),
    (&["grab", "openhand", "hand1"], "grab", "tutma"),
    (&["grabbing", "closedhand", "fist"], "grabbing", "sürükleme"),
    (&["copy", "dnd-copy"], "copy", "kopyalama"),
    (&["alias", "link", "dnd-link"], "shortcut", "kısayol"),
    (&["context-menu", "dnd-ask"], "context menu", "bağlam menüsü"),
    (&["cell"], "cell", "hücre"),
    (&["zoom-in"], "zoom in", "yakınlaştırma"),
    (&["zoom-out"], "zoom out", "uzaklaştırma"),
];

/// The shape a cursor's name names: its names, English and Turkish words.
fn shape(name: &str) -> Option<&'static (&'static [&'static str], &'static str, &'static str)> {
    SHAPES.iter().find(|(names, _, _)| names.contains(&name))
}

/// Whether two names of cursors are of the same shape (a theme's link and its target).
pub fn same_shape(a: &str, b: &str) -> bool {
    a == b || shape(a).zip(shape(b)).is_some_and(|(x, y)| std::ptr::eq(x, y))
}

/// The setting of how much text under the pointer is said.
const TEXT_UNIT: &str = "mouse.text_unit";

const fn words(key: &'static str, category: &'static str, english: &'static str, turkish: &'static str, description: &'static str) -> Words {
    Words { key, category, label: (english, turkish), description }
}

/// The settings of the mouse: NVDA's labels and its Turkish catalog. The
/// Auri Cursor following the mouse is NVDA's Review Cursor setting.
pub(crate) const SETTINGS: &[Words] = &[
    words(
        "mouse.report_shape",
        "keyboard",
        "Report mouse shape changes",
        "Fare şekil değişikliklerini bildir",
        "Fare imlecinin şekli değiştiğinde yeni şeklin seslendirilip seslendirilmeyeceği.",
    ),
    words(
        "mouse.tracking",
        "keyboard",
        "Enable mouse tracking",
        "Fare izlemeyi etkinleştir",
        "Fare imleci hareket ettikçe altındaki metnin seslendirilip seslendirilmeyeceği. Auri+M de açıp kapatır (dizüstü düzeninde Auri+şift+M).",
    ),
    words(
        TEXT_UNIT,
        "keyboard",
        "Text unit resolution",
        "Metin birim çözünürlüğü",
        "Fare imlecinin altındaki metnin ne kadarının seslendirileceği: karakter, sözcük, satır veya paragraf.",
    ),
    words(
        "mouse.report_object",
        "keyboard",
        "Report object when mouse enters it",
        "Fare imlecinin üzerine geldiği nesneyi seslendir",
        "Fare imlecinin üzerine geldiği nesnenin, metninden önce seslendirilip seslendirilmeyeceği.",
    ),
    words(
        "mouse.ignore_injected",
        "keyboard",
        "Ignore mouse input from other applications",
        "Diğer uygulamalardan fare girdisini yok say",
        "Programların gönderdiği fare hareketlerinin ve tıklamalarının yok sayılıp yalnızca farenin kendisininkilerin izlenip izlenmeyeceği.",
    ),
    words(
        "review.follow_mouse",
        "presentation",
        "Follow mouse cursor",
        "Fare imlecini takip et",
        "Fare imleci hareket ettikçe Auri İmlecinin altındaki nesneye gidip gitmeyeceği.",
    ),
];

/// NVDA's units of text under the pointer, in the words of its unit labels.
pub(crate) const CHOICES: &[(&str, &str, &str, &str)] = &[
    (TEXT_UNIT, "character", "character", "karakter"),
    (TEXT_UNIT, "word", "word", "sözcük"),
    (TEXT_UNIT, "line", "line", "satır"),
    (TEXT_UNIT, "paragraph", "paragraph", "paragraf"),
];

#[cfg(test)]
mod tests {
    use super::*;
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
