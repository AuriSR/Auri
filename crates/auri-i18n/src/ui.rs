//! The words of Auri's own windows: the menu, the settings window, the
//! shortcuts window, and the windows of browse mode (the list of elements,
//! looking for text).
//!
//! As everywhere in this crate, a text is one complete piece per language
//! and a value put into it stands alone, without a suffix. The Turkish
//! wording is that of NVDA's Turkish catalog where NVDA has the same text;
//! the few it has no counterpart for are marked as Auri's own.

use crate::Language::{self, English, Turkish};

/// A text of the interface, with the values that go into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ui<'a> {
    MenuTitle,
    MenuSettings,
    MenuShortcuts,
    MenuReset,
    MenuAbout,
    MenuExit,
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
}

/// The words of `text` in `language`.
pub fn ui(language: Language, text: Ui<'_>) -> String {
    use Ui::*;
    let fixed = |english: &str, turkish: &str| match language {
        English => english.to_string(),
        Turkish => turkish.to_string(),
    };
    match text {
        MenuTitle => fixed("Auri menu", "Auri menüsü"),
        MenuSettings => fixed("Settings...", "Ayarlar..."),
        MenuShortcuts => fixed("Input gestures...", "Girdi Hareketleri..."),
        MenuReset => fixed("Reset configuration to factory defaults", "Fabrika ayarlarına dön"),
        MenuAbout => fixed("About Auri...", "Auri hakkında..."),
        MenuExit => fixed("Exit", "Çıkış"),
        Yes => fixed("Yes", "Evet"),
        No => fixed("No", "Hayır"),
        Ok => fixed("OK", "Tamam"),
        Cancel => fixed("Cancel", "İptal"),
        Apply => fixed("Apply", "Uygula"),
        Close => fixed("Close", "Kapat"),
        Copy => fixed("Copy", "Kopyala"),
        Clear => fixed("Clear", "Temizle"),
        Notifications => fixed("Notifications", "Bildirimler"),
        Error => fixed("Error", "Hata"),
        ResetConfigurationQuestion => fixed(
            "Are you sure you want to reset all settings to their factory defaults? This cannot be undone.",
            "Tüm ayarları fabrika varsayılanlarına sıfırlamak istediğinizden emin misiniz? Bu geri alınamaz.",
        ),
        ResetConfigurationTitle => fixed("Reset configuration", "Konfigürasyonu sıfırla"),
        AboutTitle => fixed("About Auri", "Auri hakkında"),
        AboutText { version } => match language {
            English => format!("Auri, version {version}. A screen reader for Linux. License: GNU General Public License, version 3 or later."),
            Turkish => format!("Auri, sürüm {version}. Linux için ekran okuyucu. Lisans: GNU Genel Kamu Lisansı, sürüm 3 veya sonrası."),
        },
        SettingsTitle { category, profile } => match language {
            English => format!("Auri Settings: {category} ({profile})"),
            Turkish => format!("Auri Ayarları: {category} ({profile})"),
        },
        Categories => fixed("Categories:", "Kategori:"),
        InvalidConfiguration => fixed("Invalid configuration", "Yanlış konfigürasyon"),
        InvalidSetting { category, setting, problem } => format!("{category}, {setting}: {problem}"),
        AtLeastOneAuriKey => fixed("At least one key must be used as the Auri key.", "En azından bir tuş Auri tuşu olarak belirlenmelidir."),
        RequiresRestart => fixed("requires restart", "yeniden başlatmak gerekir"),
        OpenFromAuri => fixed(
            "This window can only be opened from Auri. Press Auri+N for the Auri menu.",
            "Bu pencere yalnızca Auri'den açılabilir. Auri menüsü için Auri+N tuşlarına basın.",
        ),
        ConnectionLost => fixed("The connection to Auri was lost.", "Auri ile bağlantı kesildi."),
        NoAnswer => fixed("Auri did not answer.", "Auri yanıt vermedi."),
        ShortcutsTitle => fixed("Input Gestures", "Girdi Hareketleri"),
        FilterBy => fixed("Filter by:", "Anahtar ifade:"),
        Category => fixed("Category:", "Kategori:"),
        AllCategories => fixed("All categories", "Tüm kategoriler"),
        Commands => fixed("Commands", "Komutlar"),
        ShortcutsOfCommand => fixed("Shortcuts of the command", "Komutun kısayolları"),
        NoShortcuts => fixed("No shortcuts", "Kısayol yok"),
        Add => fixed("Add", "Ekle"),
        Change => fixed("Change", "Değiştir"),
        Remove => fixed("Remove", "Kaldır"),
        ResetToFactoryDefaults => fixed("Reset to factory defaults", "Fabrika ayarlarına sıfırla"),
        EnterGesture => fixed("Enter input gesture:", "Girdi hareketini girin:"),
        GestureWithSource { gesture, source } => format!("{gesture} ({source})"),
        ChooseKeyboards { gesture } => gesture.to_string(),
        AlreadyAssignedTitle => fixed("Shortcut already assigned", "Kısayol zaten atanmış"),
        AlreadyAssignedToThis => fixed("This shortcut is already assigned to this command.", "Bu kısayol zaten bu komuta atanmış."),
        AssignedToOther { gesture, other, command } => match language {
            English => format!("{gesture} is already assigned to this command: {other}. Assign it to this command instead: {command}?"),
            Turkish => format!("{gesture} kısayolu zaten şu komuta atanmış: {other}. Bunun yerine şu komuta atansın mı: {command}?"),
        },
        NeedsAuriKey => fixed(
            "This command needs a shortcut with the Auri key. A key without the Auri key can be assigned only to the commands of browse mode.",
            "Bu komut için Auri tuşunu içeren bir kısayol gerekir. Auri tuşu olmayan bir tuş yalnızca tarama kipi komutlarına atanabilir.",
        ),
        ShortcutsReadOnly => fixed("The shortcuts of this command cannot be changed.", "Bu komutun kısayolları değiştirilemez."),
        KeyNotUsable => fixed("This key cannot be used in a shortcut.", "Bu tuş bir kısayolda kullanılamaz."),
        CaptureUnavailable => fixed("The keyboard cannot be captured right now.", "Klavye şu anda yakalanamıyor."),
        ResetShortcutsTitle => fixed("Reset gestures", "Hareketleri sıfırla"),
        ResetShortcutsQuestion => fixed(
            "Are you sure you want to reset all gestures to their factory defaults? All of your user defined gestures, whether previously set or defined during this session, will be lost. This cannot be undone.",
            "Tüm hareketleri fabrika varsayılanlarına sıfırlamak istediğinizden emin misiniz? Bu oturum sırasında ya da önceden ayarlanmış veya tanımlanmış olsun, kullanıcı tanımlı tüm girdi hareketleri silinecektir. Bu geri alınamaz.",
        ),
        ElementsListTitle => fixed("Elements List", "Öge listesi"),
        ElementType => fixed("Type:", "Tür:"),
        ElementKind { kind } => match kind {
            "link" => fixed("Links", "Linkler"),
            "heading" => fixed("Headings", "Başlıklar"),
            "form-field" => fixed("Form fields", "Form alanları"),
            "button" => fixed("Buttons", "Düğmeler"),
            "landmark" => fixed("Landmarks", "Sınır imleri"),
            "annotation" => fixed("Annotations", "Bilgi notları"),
            "error" => fixed("Errors", "Hatalar"),
            other => other.to_string(),
        },
        ElementsFilterBy => fixed("Filter by:", "Filtreleme kriteri:"),
        Activate => fixed("Activate", "Etkinleştir"),
        MoveTo => fixed("Move to", "Git"),
        ElementAtLevel { label, level } => match language {
            English => format!("{label}, level {level}"),
            Turkish => format!("{label}, seviye {level}"),
        },
        MoreNotListed => fixed("There are more that are not listed.", "Listelenmeyen başka ögeler var."),
        FindTitle => fixed("Find", "Ara"),
        CaseSensitive => fixed("Case sensitive", "Büyük-küçük harf duyarlı"),
        NoMatches => fixed("0 matches", "Eşleşme yok"),
        MenuDictionaries => fixed("Speech dictionaries", "Konuşma sözlüğü"),
        MenuDefaultDictionary => fixed("Default dictionary...", "Varsayılan sözlük..."),
        MenuVoiceDictionary => fixed("Voice dictionary...", "Ses sözlüğü..."),
        MenuTemporaryDictionary => fixed("Temporary dictionary...", "Geçici sözlük..."),
        MenuApplicationDictionary => fixed("Application dictionary...", "Uygulama sözlüğü..."),
        MenuSymbols => fixed("Punctuation/symbol pronunciation...", "Noktalama/imla Sözlüğü..."),
        MenuTools => fixed("Tools", "Araçlar"),
        MenuSpeechViewer => fixed("Speech viewer", "Konuşma görüntüleyici"),
        MenuHelp => fixed("Help", "Yardım"),
        MenuUserGuide => fixed("User Guide", "Kullanıcı Rehberi"),
        UserGuideNotOpened { address } => match language {
            English => format!("The user guide could not be opened, because no web browser was found. You can read it at {address}"),
            Turkish => format!("Web tarayıcısı bulunamadığı için kullanıcı rehberi açılamadı. Rehberi şu adreste okuyabilirsiniz: {address}"),
        },
        SpeechViewerTitle => fixed("Auri Speech Viewer", "Auri konuşma görüntüleyici"),
        SpeechViewerAtStartup => fixed("_Show Speech Viewer on Startup", "_Konuşma Görüntüleyiciyi Başlangıçta Göster"),
        DefaultDictionaryTitle => fixed("Default Dictionary", "Varsayılan Sözlük"),
        VoiceDictionaryTitle { voice } => match language {
            English => format!("Voice dictionary ({voice})"),
            Turkish => format!("Ses sözlüğü ({voice})"),
        },
        TemporaryDictionaryTitle => fixed("Temporary dictionary", "Geçici sözlük"),
        ApplicationDictionaryTitle { application } => match language {
            English => format!("Application dictionary ({application})"),
            Turkish => format!("Uygulama sözlüğü ({application})"),
        },
        DictionaryEntries => fixed("Dictionary entries", "Sözlük kayıtları"),
        Edit => fixed("Edit", "Düzenle"),
        RemoveAll => fixed("Remove all", "Tümünü kaldır"),
        RemoveAllQuestion => fixed(
            "Are you sure you want to remove all the entries in this dictionary?",
            "Bu sözlükteki tüm girdileri kaldırmak istediğinizden emin misiniz?",
        ),
        AddDictionaryEntry => fixed("Add Dictionary Entry", "Sözlük girişi ekle"),
        EditDictionaryEntry => fixed("Edit Dictionary Entry", "Sözlük Kaydını düzenle"),
        Pattern => fixed("Pattern", "İfade"),
        Replacement => fixed("Replacement", "Olarak değiştir"),
        Comment => fixed("Comment", "Açıklama"),
        DictionaryCaseSensitive => fixed("Case sensitive", "Büyük-küçük harf duyarlı"),
        EntryType => fixed("Type", "Tür"),
        EntryKind { kind } => {
            let (en, tr) = match kind {
                "word" => ("Whole word", "Tam sözcük"),
                "part-of-word" => ("Part of word", "Sözcük parçası"),
                "start-of-word" => ("Start of word", "Sözcük başlangıcı"),
                "end-of-word" => ("End of word", "Sözcük sonu"),
                "regex" => ("Regular expression", "Kurallı ifade"),
                "unix" => ("Unix shell-style wildcards", "Unix kabuk stili joker karakterler"),
                _ => ("Anywhere", "Her koşulda"),
            };
            fixed(en, tr)
        }
        DictionaryEntryError => fixed("Dictionary Entry Error", "Sözlük giriş hatası"),
        PatternRequired => fixed("A pattern is required.", "Bir model gerekiyor."),
        PatternError { error } => match language {
            English => format!("Regular Expression error in the pattern field: \"{error}\"."),
            Turkish => format!("İfade alanında kurallı ifade (regexp) hatası: \"{error}\"."),
        },
        ReplacementError { error } => match language {
            English => format!("Regular Expression error in the replacement field: \"{error}\"."),
            Turkish => format!("Olarak değiştir alanında kurallı ifade (regexp) hatası: \"{error}\"."),
        },
        CaseColumn { on } => match (language, on) {
            (English, true) => "case on".into(),
            (English, false) => "case off".into(),
            (Turkish, true) => "büyük/küçük harf duyarlılığı açık".into(),
            (Turkish, false) => "büyük/küçük harf duyarlılığı kapalı".into(),
        },
        SymbolsTitle { language: name } => match language {
            English => format!("Symbol Pronunciation ({name})"),
            Turkish => format!("İmla telaffuzu ({name})"),
        },
        Symbols => fixed("Symbols", "İşaretler"),
        Symbol => fixed("Symbol", "İşaret"),
        Level => fixed("Level", "Düzey"),
        Preserve => fixed("Preserve", "Koru"),
        ChangeSelectedSymbol => fixed("Change selected symbol", "Seçili sembolün okunuşunu değiştir"),
        SendActualSymbol => fixed("Send actual symbol to synthesizer", "Sentezleyiciye asıl sembolü gönder"),
        SymbolLevelName { level } => {
            let (en, tr) = match level {
                "none" => ("none", "hiçbiri"),
                "most" => ("most", "çoğu"),
                "all" => ("all", "tümü"),
                "char" => ("character", "karakterler"),
                _ => ("some", "bazıları"),
            };
            fixed(en, tr)
        }
        PreserveName { preserve } => {
            let (en, tr) = match preserve {
                "always" => ("always", "her zaman"),
                "norep" => ("only below symbol's level", "yalnızca noktalama / imla düzeyinin altındaysa"),
                _ => ("never", "hiçbir zaman"),
            };
            fixed(en, tr)
        }
        SelectSynthesizer => fixed("Select Synthesizer", "Sentezleyici seçin"),
        ChangeSynthesizer => fixed("Change...", "Değiştir..."),
        SynthesizerError => fixed("Synthesizer Error", "Sentezleyici hatası"),
        AddSymbol => fixed("Add Symbol", "İşaret Ekle"),
        SymbolField => fixed("Symbol:", "Sembol:"),
        SymbolPresent { symbol } => match language {
            English => format!("Symbol \"{symbol}\" is already present."),
            Turkish => format!("\"{symbol}\" işareti zaten var."),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_use_the_words_of_the_catalog() {
        assert_eq!(ui(Turkish, Ui::MenuSettings), "Ayarlar...");
        assert_eq!(ui(Turkish, Ui::MenuShortcuts), "Girdi Hareketleri...");
        assert_eq!(ui(Turkish, Ui::ShortcutsTitle), "Girdi Hareketleri");
        assert_eq!(ui(Turkish, Ui::MenuExit), "Çıkış");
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
