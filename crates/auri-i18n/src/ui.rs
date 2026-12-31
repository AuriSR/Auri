//! The words of Auri's own windows: the menu, the settings window, the
//! shortcuts window, and the windows of browse mode (the list of elements,
//! looking for text).
//!
//! As everywhere in this crate, a text is one complete piece per language
//! and a value put into it stands alone, without a suffix. The Turkish
//! wording is that of NVDA's Turkish catalog where NVDA has the same text;
//! the few it has no counterpart for are marked as Auri's own.

use crate::catalog::get;
use crate::{context, say};
use crate::Language;

/// A text of the interface, with the values that go into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ui<'a> {
    MenuTitle,
    MenuSettings,
    MenuShortcuts,
    MenuReset,
    MenuAbout,
    MenuExit,
    /// NVDA's exit dialog: its title, its question, and what can be chosen.
    ExitTitle,
    ExitQuestion,
    ExitAction,
    RestartAction,
    /// Auri started again, writing what it does into a file.
    RestartDebugAction,
    /// The button beside the name of a folder that opens a window for choosing one.
    Browse,
    Yes,
    No,
    Ok,
    Cancel,
    Apply,
    Close,
    /// The button that copies the text of a message window (NVDA's browseable message).
    Copy,
    /// The button that empties Orca's list of notifications, and the list's name.
    Clear,
    Notifications,
    Error,
    /// The question before the configuration is reset. Auri's own wording.
    ResetConfigurationQuestion,
    ResetConfigurationTitle,
    AboutTitle,
    AboutText {
        version: &'a str,
    },
    /// The title of the settings window: the category shown, and the
    /// configuration profile its settings are those of (NVDA's).
    SettingsTitle {
        category: &'a str,
        profile: &'a str,
    },
    Categories,
    InvalidConfiguration,
    /// A value that was refused: where it is, and why.
    InvalidSetting {
        category: &'a str,
        setting: &'a str,
        problem: &'a str,
    },
    AtLeastOneAuriKey,
    RequiresRestart,
    /// Shown when the window was not started by Auri. Auri's own wording.
    OpenFromAuri,
    ConnectionLost,
    NoAnswer,
    ShortcutsTitle,
    FilterBy,
    Category,
    AllCategories,
    Commands,
    ShortcutsOfCommand,
    NoShortcuts,
    Add,
    Change,
    Remove,
    ResetToFactoryDefaults,
    EnterGesture,
    /// A shortcut with the keyboards it is for: "Auri+T (keyboard, all layouts)".
    GestureWithSource {
        gesture: &'a str,
        source: &'a str,
    },
    /// The title of the question which keyboards a new shortcut is for.
    ChooseKeyboards {
        gesture: &'a str,
    },
    /// Auri's own wording (NVDA has no Turkish for it).
    AlreadyAssignedTitle,
    /// Auri's own wording (NVDA has no Turkish for it).
    AlreadyAssignedToThis,
    /// Auri's own wording (NVDA does not ask this).
    AssignedToOther {
        gesture: &'a str,
        other: &'a str,
        command: &'a str,
    },
    NeedsAuriKey,
    ShortcutsReadOnly,
    KeyNotUsable,
    CaptureUnavailable,
    ResetShortcutsTitle,
    ResetShortcutsQuestion,
    ElementsListTitle,
    ElementType,
    /// A kind of element, by its name in the control protocol: "link", "heading", …
    ElementKind {
        kind: &'a str,
    },
    /// The label of the filter of the list of elements (another text than the one of the shortcuts window).
    ElementsFilterBy,
    Activate,
    MoveTo,
    /// An element of the list with how deep it lies: what the tree of the
    /// established screen reader shows by nesting.
    ElementAtLevel {
        label: &'a str,
        level: u32,
    },
    /// Auri's own wording: the page holds more than the list does.
    MoreNotListed,
    FindTitle,
    CaseSensitive,
    /// The title of the message that a text was not found; the message is
    /// [`crate::Message::NotFound`], as Auri says it where no window is shown.
    NoMatches,
    // NVDA's speech dictionaries and its symbol pronunciation dialog.
    MenuDictionaries,
    MenuDefaultDictionary,
    MenuVoiceDictionary,
    MenuTemporaryDictionary,
    /// Auri's own (NVDA has no application dictionary).
    MenuApplicationDictionary,
    MenuSymbols,
    /// NVDA's Tools menu, and its item that turns the speech viewer on and off.
    MenuTools,
    MenuSpeechViewer,
    /// NVDA's Help menu: its user guide, and About.
    MenuHelp,
    MenuUserGuide,
    /// Auri's own: no program opened the guide; `address` is where it is on the web.
    UserGuideNotOpened {
        address: &'a str,
    },
    /// NVDA's speech viewer: its title, and its check box, with its mnemonic.
    SpeechViewerTitle,
    SpeechViewerAtStartup,
    DefaultDictionaryTitle,
    VoiceDictionaryTitle {
        voice: &'a str,
    },
    TemporaryDictionaryTitle,
    /// Auri's own wording.
    ApplicationDictionaryTitle {
        application: &'a str,
    },
    DictionaryEntries,
    Edit,
    RemoveAll,
    RemoveAllQuestion,
    AddDictionaryEntry,
    EditDictionaryEntry,
    Pattern,
    Replacement,
    Comment,
    DictionaryCaseSensitive,
    EntryType,
    /// A kind of entry, by its name in the control protocol: `anywhere`, `word`, …
    EntryKind {
        kind: &'a str,
    },
    DictionaryEntryError,
    PatternRequired,
    PatternError {
        error: &'a str,
    },
    ReplacementError {
        error: &'a str,
    },
    /// The column "case" with its value: on or off.
    CaseColumn {
        on: bool,
    },
    SymbolsTitle {
        language: &'a str,
    },
    Symbols,
    Symbol,
    Level,
    Preserve,
    ChangeSelectedSymbol,
    SendActualSymbol,
    /// A symbol level, by its name in the control protocol: `none`, `some`, `most`, `all`, `char`.
    SymbolLevelName {
        level: &'a str,
    },
    /// When the symbol itself is sent: `never`, `always`, `norep`.
    PreserveName {
        preserve: &'a str,
    },
    /// NVDA's dialog in which what speaks is chosen, the button of the speech settings that opens it, and
    /// the title of the message that the one chosen could not be loaded.
    SelectSynthesizer,
    ChangeSynthesizer,
    SynthesizerError,
    AddSymbol,
    SymbolField,
    SymbolPresent {
        symbol: &'a str,
    },
    /// The icons in the system tray, and the open windows: NVDA's add-on SysTray List.
    TrayTitle,
    TrayIcons,
    TrayLeftClick,
    TrayDoubleClick,
    TrayRightClick,
    NoTrayIcons,
    TrayIconSilent,
    OpenWindows,
    NoOpenWindows,
    WindowsNotTold,
}

/// The words of `text` in `language`.
pub fn ui(language: Language, text: Ui<'_>) -> String {
    use Ui::*;
    let fixed = |text: &'static str| get(language, text).to_string();
    match text {
        MenuTitle => fixed("Auri menu"),
        MenuSettings => fixed("Settings..."),
        MenuShortcuts => fixed("Input gestures..."),
        MenuReset => fixed("Reset configuration to factory defaults"),
        MenuAbout => fixed("About Auri..."),
        MenuExit => fixed("Exit"),
        ExitTitle => fixed("Exit Auri"),
        ExitQuestion => fixed("What would you like to do?"),
        // Beside Restart, as something to do: NVDA's translations have another word for it than in the menu.
        ExitAction => fixed(context!("exit options", "Exit")),
        RestartAction => fixed("Restart"),
        RestartDebugAction => fixed("Restart in debug mode"),
        Browse => fixed("Browse..."),
        Yes => fixed("Yes"),
        No => fixed("No"),
        Ok => fixed("OK"),
        Cancel => fixed("Cancel"),
        Apply => fixed("Apply"),
        Close => fixed("Close"),
        Copy => fixed("Copy"),
        Clear => fixed("Clear"),
        Notifications => fixed("Notifications"),
        Error => fixed("Error"),
        ResetConfigurationQuestion => fixed("Are you sure you want to reset all settings to their factory defaults? This cannot be undone."),
        ResetConfigurationTitle => fixed("Reset configuration"),
        AboutTitle => fixed("About Auri"),
        AboutText { version } => say!(language, "Auri, version {version}. A screen reader for Linux. License: GNU General Public License, version 3 or later.", version),
        SettingsTitle { category, profile } => say!(language, "Auri Settings: {category} ({profile})", category, profile),
        Categories => fixed("Categories:"),
        InvalidConfiguration => fixed("Invalid configuration"),
        InvalidSetting { category, setting, problem } => format!("{category}, {setting}: {problem}"),
        AtLeastOneAuriKey => fixed("At least one key must be used as the Auri key."),
        RequiresRestart => fixed("requires restart"),
        OpenFromAuri => fixed("This window can only be opened from Auri. Press Auri+N for the Auri menu."),
        ConnectionLost => fixed("The connection to Auri was lost."),
        NoAnswer => fixed("Auri did not answer."),
        ShortcutsTitle => fixed("Input Gestures"),
        FilterBy => fixed("Filter by:"),
        Category => fixed("Category:"),
        AllCategories => fixed("All categories"),
        Commands => fixed("Commands"),
        ShortcutsOfCommand => fixed("Shortcuts of the command"),
        NoShortcuts => fixed("No shortcuts"),
        Add => fixed("Add"),
        Change => fixed("Change"),
        Remove => fixed("Remove"),
        ResetToFactoryDefaults => fixed("Reset to factory defaults"),
        EnterGesture => fixed("Enter input gesture:"),
        GestureWithSource { gesture, source } => format!("{gesture} ({source})"),
        ChooseKeyboards { gesture } => gesture.to_string(),
        AlreadyAssignedTitle => fixed("Shortcut already assigned"),
        AlreadyAssignedToThis => fixed("This shortcut is already assigned to this command."),
        AssignedToOther { gesture, other, command } => say!(language, "{gesture} is already assigned to this command: {other}. Assign it to this command instead: {command}?", gesture, other, command),
        NeedsAuriKey => fixed("This command needs a shortcut with the Auri key. A key without the Auri key can be assigned only to the commands of browse mode."),
        ShortcutsReadOnly => fixed("The shortcuts of this command cannot be changed."),
        KeyNotUsable => fixed("This key cannot be used in a shortcut."),
        CaptureUnavailable => fixed("The keyboard cannot be captured right now."),
        ResetShortcutsTitle => fixed("Reset gestures"),
        ResetShortcutsQuestion => fixed("Are you sure you want to reset all gestures to their factory defaults? All of your user defined gestures, whether previously set or defined during this session, will be lost. This cannot be undone."),
        ElementsListTitle => fixed("Elements List"),
        ElementType => fixed("Type:"),
        ElementKind { kind } => match kind {
            "link" => fixed("Links"),
            "heading" => fixed("Headings"),
            "form-field" => fixed("Form fields"),
            "button" => fixed("Buttons"),
            "landmark" => fixed("Landmarks"),
            "annotation" => fixed("Annotations"),
            "error" => fixed("Errors"),
            other => other.to_string(),
        },
        ElementsFilterBy => fixed(context!("elements list", "Filter by:")),
        Activate => fixed("Activate"),
        MoveTo => fixed("Move to"),
        ElementAtLevel { label, level } => say!(language, "{label}, level {level}", label, level),
        MoreNotListed => fixed("There are more that are not listed."),
        FindTitle => fixed("Find"),
        CaseSensitive => fixed("Case sensitive"),
        NoMatches => fixed("0 matches"),
        MenuDictionaries => fixed("Speech dictionaries"),
        MenuDefaultDictionary => fixed("Default dictionary..."),
        MenuVoiceDictionary => fixed("Voice dictionary..."),
        MenuTemporaryDictionary => fixed("Temporary dictionary..."),
        MenuApplicationDictionary => fixed("Application dictionary..."),
        MenuSymbols => fixed("Punctuation/symbol pronunciation..."),
        MenuTools => fixed("Tools"),
        MenuSpeechViewer => fixed("Speech viewer"),
        MenuHelp => fixed("Help"),
        MenuUserGuide => fixed("User Guide"),
        UserGuideNotOpened { address } => say!(language, "The user guide could not be opened, because no web browser was found. You can read it at {address}", address),
        SpeechViewerTitle => fixed("Auri Speech Viewer"),
        SpeechViewerAtStartup => fixed("_Show Speech Viewer on Startup"),
        DefaultDictionaryTitle => fixed("Default Dictionary"),
        VoiceDictionaryTitle { voice } => say!(language, "Voice dictionary ({voice})", voice),
        TemporaryDictionaryTitle => fixed("Temporary dictionary"),
        ApplicationDictionaryTitle { application } => say!(language, "Application dictionary ({application})", application),
        DictionaryEntries => fixed("Dictionary entries"),
        Edit => fixed("Edit"),
        RemoveAll => fixed("Remove all"),
        RemoveAllQuestion => fixed("Are you sure you want to remove all the entries in this dictionary?"),
        AddDictionaryEntry => fixed("Add Dictionary Entry"),
        EditDictionaryEntry => fixed("Edit Dictionary Entry"),
        Pattern => fixed("Pattern"),
        Replacement => fixed("Replacement"),
        Comment => fixed("Comment"),
        DictionaryCaseSensitive => fixed("Case sensitive"),
        EntryType => fixed("Type"),
        EntryKind { kind } => {
            match kind {
                "word" => fixed("Whole word"),
                "part-of-word" => fixed("Part of word"),
                "start-of-word" => fixed("Start of word"),
                "end-of-word" => fixed("End of word"),
                "regex" => fixed("Regular expression"),
                "unix" => fixed("Unix shell-style wildcards"),
                _ => fixed("Anywhere"),
            }
        }
        DictionaryEntryError => fixed("Dictionary Entry Error"),
        PatternRequired => fixed("A pattern is required."),
        PatternError { error } => say!(language, "Regular Expression error in the pattern field: \"{error}\".", error),
        ReplacementError { error } => say!(language, "Regular Expression error in the replacement field: \"{error}\".", error),
        CaseColumn { on: true } => fixed("case on"),
        CaseColumn { on: false } => fixed("case off"),
        SymbolsTitle { language: name } => say!(language, "Symbol Pronunciation ({name})", name),
        Symbols => fixed("Symbols"),
        Symbol => fixed("Symbol"),
        Level => fixed("Level"),
        Preserve => fixed("Preserve"),
        ChangeSelectedSymbol => fixed("Change selected symbol"),
        SendActualSymbol => fixed("Send actual symbol to synthesizer"),
        SymbolLevelName { level } => {
            match level {
                "none" => fixed(context!("symbol level", "none")),
                "most" => fixed(context!("symbol level", "most")),
                "all" => fixed(context!("symbol level", "all")),
                "char" => fixed(context!("symbol level", "character")),
                _ => fixed(context!("symbol level", "some")),
            }
        }
        PreserveName { preserve } => {
            match preserve {
                "always" => fixed("always"),
                "norep" => fixed("only below symbol's level"),
                _ => fixed("never"),
            }
        }
        SelectSynthesizer => fixed("Select Synthesizer"),
        ChangeSynthesizer => fixed("Change..."),
        SynthesizerError => fixed("Synthesizer Error"),
        AddSymbol => fixed("Add Symbol"),
        SymbolField => fixed("Symbol:"),
        SymbolPresent { symbol } => say!(language, "Symbol \"{symbol}\" is already present.", symbol),
        TrayTitle => fixed("System tray list"),
        TrayIcons => fixed("Icons in the system tray"),
        TrayLeftClick => fixed("Left click"),
        TrayDoubleClick => fixed("Left double click"),
        TrayRightClick => fixed("Right click"),
        NoTrayIcons => fixed("There are no icons in the system tray"),
        TrayIconSilent => fixed("The icon did not respond"),
        OpenWindows => fixed("Open windows"),
        NoOpenWindows => fixed("There are no open windows"),
        WindowsNotTold => fixed("This desktop does not tell which windows are open"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};

    #[test]
    fn the_windows_use_the_words_of_the_catalog() {
        assert_eq!(ui(Turkish, Ui::MenuSettings), "Ayarlar...");
        assert_eq!(ui(Turkish, Ui::MenuShortcuts), "Girdi Hareketleri...");
        assert_eq!(ui(Turkish, Ui::ShortcutsTitle), "Girdi Hareketleri");
        assert_eq!(ui(Turkish, Ui::MenuExit), "Çıkış");
        assert_eq!([Ui::ExitTitle, Ui::ExitQuestion, Ui::ExitAction, Ui::RestartAction].map(|t| ui(Turkish, t)), ["Auri'den çık", "Ne yapmak istersiniz?", "Kapat", "Yeniden başlat"]);
        assert_eq!(ui(Turkish, Ui::SelectSynthesizer), "Sentezleyici seçin");
        assert_eq!(ui(Turkish, Ui::ChangeSynthesizer), "Değiştir...");
        assert_eq!(ui(Turkish, Ui::SynthesizerError), "Sentezleyici hatası");
        assert_eq!(ui(Turkish, Ui::Categories), "Kategori:");
        assert_eq!(ui(Turkish, Ui::FilterBy), "Anahtar ifade:");
        assert_eq!(ui(Turkish, Ui::EnterGesture), "Girdi hareketini girin:");
        assert_eq!(ui(Turkish, Ui::ResetToFactoryDefaults), "Fabrika ayarlarına sıfırla");
        assert_eq!(ui(Turkish, Ui::InvalidConfiguration), "Yanlış konfigürasyon");
        assert_eq!(ui(English, Ui::SettingsTitle { category: "Speech", profile: "Gedit" }), "Auri Settings: Speech (Gedit)");
        let normal = crate::normal_configuration(Turkish);
        assert_eq!(ui(Turkish, Ui::SettingsTitle { category: "Konuşma", profile: normal }), "Auri Ayarları: Konuşma (normal konfigürasyon)");
    }

    #[test]
    fn the_windows_of_browse_mode_use_the_words_of_the_catalog() {
        assert_eq!(ui(Turkish, Ui::ElementsListTitle), "Öge listesi");
        assert_eq!(ui(Turkish, Ui::ElementType), "Tür:");
        assert_eq!(ui(Turkish, Ui::ElementKind { kind: "landmark" }), "Sınır imleri");
        assert_eq!(ui(Turkish, Ui::ElementsFilterBy), "Filtreleme kriteri:");
        assert_eq!(ui(Turkish, Ui::MoveTo), "Git");
        assert_eq!(ui(Turkish, Ui::NoMatches), "Eşleşme yok");
        let not_found = crate::text(Turkish, &crate::Message::NotFound { text: "yazı" });
        assert_eq!(not_found, "metin \"yazı\" bulunamadı");
        assert_eq!(ui(English, Ui::ElementAtLevel { label: "Modes", level: 2 }), "Modes, level 2");
        assert_eq!(ui(Turkish, Ui::ElementAtLevel { label: "Kipler", level: 2 }), "Kipler, seviye 2");
        // Every kind the list has is named in both languages.
        for kind in ["link", "heading", "form-field", "button", "landmark", "annotation", "error"] {
            for language in [English, Turkish] {
                assert_ne!(ui(language, Ui::ElementKind { kind }), kind, "{kind}");
            }
        }
    }

    #[test]
    fn values_stand_alone_in_the_texts_they_are_put_into() {
        let question = ui(Turkish, Ui::AssignedToOther { gesture: "Auri+T", other: "Pencere başlığını oku", command: "Yinele" });
        assert_eq!(question, "Auri+T kısayolu zaten şu komuta atanmış: Pencere başlığını oku. Bunun yerine şu komuta atansın mı: Yinele?");
        assert_eq!(ui(English, Ui::GestureWithSource { gesture: "Auri+T", source: "keyboard, all layouts" }), "Auri+T (keyboard, all layouts)");
        assert!(ui(Turkish, Ui::AboutText { version: "0.1.0" }).contains("sürüm 0.1.0."));
    }
}
