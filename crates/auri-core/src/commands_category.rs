//! What each command is about: the groups the shortcuts window shows
//! commands in.

use super::CommandSpec;

/// What a command is about. The shortcuts window groups commands by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Speech,
    SystemFocus,
    SystemCaret,
    /// The time, the battery and the clipboard (NVDA's "System status").
    SystemStatus,
    BrowseMode,
    TextReview,
    /// NVDA's object navigation, the Touch Cursor, and the commands of every cursor (NVDA's "Object navigation").
    ObjectNavigation,
    /// Controlling another computer, and being controlled (NVDA's "Remote Access").
    RemoteAccess,
    Configuration,
    /// The window of NVDA's configuration profiles, and the command of each profile.
    ConfigurationProfiles,
    /// What of documents is said (NVDA's "Document formatting").
    DocumentFormatting,
    /// What Auri does in terminals: Auri's own.
    Terminals,
    /// NVDA's "Tools": what tells about what is under the caret beyond its words.
    Tools,
    /// Orca's "Notifications": the notifications said before.
    Notifications,
    /// NVDA's "Braille".
    Braille,
    /// NVDA's "Mouse": what is said as the mouse moves.
    Mouse,
    /// NVDA's "Vision": the Screen Curtain.
    Vision,
    /// NVDA's "Math navigation".
    Math,
    /// Auri Agent: Auri's own.
    Agent,
    /// What the computer has to do, and what it has left.
    ResourceMonitor,
    Miscellaneous,
}

impl Category {
    /// Every category, in the order they are shown.
    pub const ALL: &'static [Category] = &[
        Category::Speech,
        Category::SystemFocus,
        Category::SystemCaret,
        Category::SystemStatus,
        Category::BrowseMode,
        Category::TextReview,
        Category::ObjectNavigation,
        Category::RemoteAccess,
        Category::Configuration,
        Category::ConfigurationProfiles,
        Category::DocumentFormatting,
        Category::Terminals,
        Category::Tools,
        Category::Notifications,
        Category::Braille,
        Category::Mouse,
        Category::Vision,
        Category::Math,
        Category::Agent,
        Category::ResourceMonitor,
        Category::Miscellaneous,
    ];

    /// The stable name of the category: ASCII, never localized. Its words
    /// in each language are in `auri-i18n`.
    pub fn key(self) -> &'static str {
        match self {
            Category::Speech => "speech",
            Category::SystemFocus => "system-focus",
            Category::SystemCaret => "system-caret",
            Category::SystemStatus => "system-status",
            Category::BrowseMode => "browse-mode",
            Category::TextReview => "text-review",
            Category::ObjectNavigation => "object-navigation",
            Category::RemoteAccess => "remote-access",
            Category::Configuration => "configuration",
            Category::ConfigurationProfiles => "configuration-profiles",
            Category::DocumentFormatting => "document-formatting",
            Category::Terminals => "terminals",
            Category::Tools => "tools",
            Category::Notifications => "notifications",
            Category::Braille => "braille",
            Category::Mouse => "mouse",
            Category::Vision => "vision",
            Category::Math => "math",
            Category::Agent => "agent",
            Category::ResourceMonitor => "resource-monitor",
            Category::Miscellaneous => "miscellaneous",
        }
    }
}

/// The category of the commands whose identifier starts like this. The
/// first row that fits decides; a command that fits none is miscellaneous.
/// A new family of commands is added as a row at the end.
const CATEGORIES: &[(&str, Category)] = &[
    ("speech.", Category::Speech),
    ("read.focus", Category::SystemFocus),
    ("read.window-title", Category::SystemFocus),
    ("read.status-bar", Category::SystemFocus),
    // NVDA's system status: the time, the battery, the clipboard.
    ("read.time", Category::SystemStatus),
    ("read.battery", Category::SystemStatus),
    ("read.clipboard", Category::SystemStatus),
    ("read.link-destination", Category::Tools),
    ("read.window-text", Category::Tools),
    ("read.", Category::SystemCaret),
    ("mode.", Category::BrowseMode),
    ("table.", Category::BrowseMode),
    ("browse.", Category::BrowseMode),
    ("nav.", Category::BrowseMode),
    ("select.", Category::BrowseMode),
    ("elements.", Category::BrowseMode),
    ("find.", Category::BrowseMode),
    ("modal.", Category::BrowseMode),
    ("settings.", Category::Configuration),
    ("shortcuts.", Category::Configuration),
    // NVDA's object navigation and what brings its navigator object somewhere.
    ("object.", Category::ObjectNavigation),
    ("review.current-object", Category::ObjectNavigation),
    ("review.to-focus", Category::ObjectNavigation),
    ("review.focus-here", Category::ObjectNavigation),
    ("review.to-pointer", Category::ObjectNavigation),
    ("review.route-pointer", Category::ObjectNavigation),
    // NVDA's report of the review cursor's location and its simple review mode are of object navigation.
    ("review.location", Category::ObjectNavigation),
    ("review.simple-mode", Category::ObjectNavigation),
    // NVDA+7: the focus moving the navigator object is of object navigation.
    ("review.follow-focus", Category::ObjectNavigation),
    ("review.", Category::TextReview),
    ("focus.", Category::SystemFocus),
    ("touch.", Category::ObjectNavigation),
    ("cursor.", Category::ObjectNavigation),
    ("remote.", Category::RemoteAccess),
    ("dictionary.", Category::Configuration),
    ("symbols.", Category::Configuration),
    // NVDA's add-on store is a tool.
    ("addons.", Category::Tools),
    // NVDA's: its dialog is of the configuration profiles, its toggle of the triggers and its report of the configuration.
    ("profiles.open", Category::ConfigurationProfiles),
    ("profiles.", Category::Configuration),
    ("formatting.", Category::DocumentFormatting),
    ("braille.", Category::Braille),
    ("mouse.", Category::Mouse),
    ("screen-curtain.", Category::Vision),
    ("ocr.", Category::Vision),
    ("result.", Category::Vision),
    ("tools.", Category::Tools),
    ("terminal.", Category::Terminals),
    ("tray.", Category::Tools),
    ("notifications.", Category::Notifications),
    ("agent.", Category::Agent),
    ("math.", Category::Math),
    ("resources.", Category::ResourceMonitor),
    ("said.", Category::Speech),
];

impl CommandSpec {
    /// What the command is about.
    pub fn category(&self) -> Category {
        Category::of(self.id)
    }
}

impl Category {
    /// What the command `id` is about; the command of a profile too, which is in no list.
    pub fn of(id: &str) -> Category {
        if super::profile_of(id).is_some() {
            return Category::ConfigurationProfiles;
        }
        CATEGORIES.iter().find(|(prefix, _)| id.starts_with(prefix)).map_or(Category::Miscellaneous, |(_, c)| *c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{lookup, COMMANDS};

    #[test]
    fn every_command_has_a_category_and_its_words_in_both_languages() {
        use auri_i18n::Language::{English, Turkish};
        for c in COMMANDS {
            let category = c.category();
            assert!(Category::ALL.contains(&category), "{}", c.id);
            for language in [English, Turkish] {
                assert!(!auri_i18n::category_name(language, category.key()).is_empty(), "{} in {language:?}", category.key());
                assert!(!auri_i18n::command_name(language, c.name).is_empty(), "{}", c.id);
                assert!(!auri_i18n::command_description(language, c.description).is_empty(), "{}", c.id);
            }
            assert_eq!(auri_i18n::command_name(English, c.name), c.name);
        }
        let of = |id: &str| lookup(id).unwrap().category();
        assert_eq!(of("speech.stop"), Category::Speech);
        assert_eq!(of("said.copy"), Category::Speech);
        assert_eq!(of("read.focus"), Category::SystemFocus);
        assert_eq!(of("read.line"), Category::SystemCaret);
        assert_eq!(of("nav.heading.next"), Category::BrowseMode);
        assert_eq!(of("settings.open"), Category::Configuration);
        assert_eq!(of("auri.quit"), Category::Miscellaneous);
        assert_eq!(of("tray.open"), Category::Tools);
        assert_eq!(of("formatting.cycle-line-indentation"), Category::DocumentFormatting);
        // NVDA's: the dialog and each profile's command apart, the toggle of the triggers and the report with the configuration.
        assert_eq!(of("profiles.open"), Category::ConfigurationProfiles);
        assert_eq!((of("profiles.toggle-triggers"), of("profiles.report")), (Category::Configuration, Category::Configuration));
        assert_eq!(Category::of("profile:Say all"), Category::ConfigurationProfiles);
        assert_eq!(auri_i18n::category_name(Turkish, Category::ConfigurationProfiles.key()), "Konfigürasyon profilleri");
        // Every category has a name of its own.
        for language in [English, Turkish] {
            let names: std::collections::HashSet<_> = Category::ALL.iter().map(|c| auri_i18n::category_name(language, c.key())).collect();
            assert_eq!(names.len(), Category::ALL.len());
        }
    }
}
