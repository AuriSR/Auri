//! The words of every message, in each language.

use super::*;

#[path = "wording_addons.rs"]
mod addons;
#[path = "wording_cursor.rs"]
mod cursor;
#[path = "wording_notifications.rs"]
mod notifications;
#[path = "wording_toggles.rs"]
mod toggles;

/// "3 characters", "1 character"; Turkish does not mark the plural after a number.
pub(super) fn characters(language: Language, count: i32) -> String {
    match (language, count) {
        (English, 1) => "1 character".into(),
        (English, n) => format!("{n} characters"),
        (Turkish, n) => format!("{n} karakter"),
    }
}

/// The name of a kind of element in "no next …" messages.
pub(crate) fn element_name(element: &str) -> (&'static str, &'static str) {
    match element {
        "heading" => ("heading", "başlık"),
        "link" => ("link", "link"),
        "visited-link" => ("visited link", "ziyaret edilmiş link"),
        "unvisited-link" => ("unvisited link", "ziyaret edilmemiş link"),
        "button" => ("button", "düğme"),
        "form-field" => ("form field", "form alanı"),
        "edit" => ("edit field", "yazı alanı"),
        "check-box" => ("check box", "onay kutusu"),
        "radio-button" => ("radio button", "seçim düğmesi"),
        "combo-box" => ("combo box", "seçim kutusu"),
        "list" => ("list", "liste"),
        "list-item" => ("list item", "liste ögesi"),
        "table" => ("table", "tablo"),
        "landmark" => ("landmark", "sınır imi"),
        "graphic" => ("graphic", "grafik"),
        "block-quote" => ("block quote", "alıntı bloğu"),
        "separator" => ("separator", "ayraç"),
        "frame" => ("frame", "çerçeve"),
        "embedded-object" => ("embedded object", "gömülü nesne"),
        "annotation" => ("annotation", "bilgi notu"),
        "error" => ("error", "hata"),
        "slider" => ("slider", "sürgü"),
        "article" => ("article", "makale"),
        "grouping" => ("grouping", "gruplandırma"),
        "tab" => ("tab", "sekme"),
        "figure" => ("figure", "figür"),
        "menu-item" => ("menu item", "menü ögesi"),
        "toggle-button" => ("toggle button", "geçiş düğmesi"),
        "progress-bar" => ("progress bar", "aşama çubuğu"),
        "math" => ("math formula", "matematik formülü"),
        "text-paragraph" => ("text paragraph", "metin paragrafı"),
        "clickable" => ("clickable element", "tıklanabilir öge"),
        "vertical-paragraph" => ("vertically aligned paragraph", "dik hizalanmış paragraf"),
        "same-style" => ("same style text", "aynı biçimde metin"),
        "different-style" => ("different style text", "farklı biçimde metin"),
        "reference" => ("reference", "referans"),
        "focusable" => ("element that takes focus", "odaklanabilir öge"),
        _ => ("element", "öge"),
    }
}

/// What a kind of container is called, as the established Windows screen
/// reader calls it: "list", "block quote", "main landmark".
fn container_name(language: Language, kind: &str) -> String {
    let landmark = |en: &str, tr: &str| match language {
        English => format!("{en} landmark"),
        Turkish => format!("{tr} sınır imi"),
    };
    let (en, tr) = match kind {
        "landmark-banner" => return landmark("banner", "benır"),
        "landmark-complementary" => return landmark("complementary", "tamamlayıcı"),
        "landmark-contentinfo" => return landmark("content info", "içerik bilgisi"),
        "landmark-main" => return landmark("main", "ana"),
        "landmark-navigation" => return landmark("navigation", "dolaşım"),
        "landmark-search" => return landmark("search", "arama"),
        "landmark-form" => return landmark("form", "form"),
        "landmark" => ("landmark", "sınır imi"),
        "list" => ("list", "liste"),
        "list-item" => ("list item", "liste ögesi"),
        "table" => ("table", "tablo"),
        "region" => ("region", "bölge"),
        "form" => ("form", "form"),
        "block-quote" => ("block quote", "alıntı"),
        "article" => ("article", "makale"),
        "figure" => ("figure", "figür"),
        "caption" => ("caption", "resim yazısı"),
        "frame" => ("frame", "çerçeve"),
        "grouping" => ("grouping", "grup"),
        "tool-bar" => ("tool bar", "araç çubuğu"),
        "menu-bar" => ("menu bar", "menü çubuğu"),
        "menu" => ("menu", "menü"),
        "edit" => ("edit", "yazı alanı"),
        other => (other, other),
    };
    match language {
        English => en.to_string(),
        Turkish => tr.to_string(),
    }
}

/// "No next heading", "No previous heading at level 2".
fn no_more(language: Language, element: &str, forward: bool) -> String {
    if let Some(level) = element.strip_prefix("heading-") {
        return match (language, forward) {
            (English, true) => format!("No next heading at level {level}"),
            (English, false) => format!("No previous heading at level {level}"),
            (Turkish, true) => format!("İleride {level}. seviyede başlık yok"),
            (Turkish, false) => format!("Geride {level}. seviyede başlık yok"),
        };
    }
    if element == "text-after-links" {
        return match (language, forward) {
            (English, true) => "No more text after a block of links".into(),
            (English, false) => "No more text before a block of links".into(),
            (Turkish, true) => "bir grup link sonrasında metin bulunamadı".into(),
            (Turkish, false) => "bir grup link öncesinde metin bulunamadı".into(),
        };
    }
    let (en, tr) = element_name(element);
    // NVDA's Turkish catalog writes these two with a capital.
    if matches!(element, "same-style" | "different-style") && language == Turkish {
        return format!("{} {tr} yok", if forward { "İleride" } else { "Geride" });
    }
    match (language, forward) {
        (English, true) => format!("No next {en}"),
        (English, false) => format!("No previous {en}"),
        (Turkish, true) => format!("ileride {tr} yok"),
        (Turkish, false) => format!("geride {tr} yok"),
    }
}

/// The message in `language`, complete.
pub fn text(language: Language, message: &Message<'_>) -> String {
    use Message::*;
    let fixed = |en: &str, tr: &str| match language {
        English => en.to_string(),
        Turkish => tr.to_string(),
    };
    let chars = |n: i32| characters(language, n);
    match *message {
        Ready => fixed("Auri ready", "Auri hazır"),
        Exiting => fixed("Auri exiting", "Auri kapanıyor"),
        ConnectionLost => fixed("Accessibility connection lost", "Erişilebilirlik bağlantısı koptu"),
        ConnectionRestored => fixed("Accessibility connection restored", "Erişilebilirlik bağlantısı yeniden kuruldu"),
        CapsLock { on: true } => fixed("Caps Lock on", "Büyük harf kilidi açık"),
        CapsLock { on: false } => fixed("Caps Lock off", "Büyük harf kilidi kapalı"),
        NumLock { on: true } => fixed("Num Lock on", "Numara kilidi açık"),
        NumLock { on: false } => fixed("Num Lock off", "Numara kilidi kapalı"),
        ScrollLock { on: true } => fixed("Scroll Lock on", "Scrol lock açık"),
        ScrollLock { on: false } => fixed("Scroll Lock off", "Scrol lock kapalı"),
        KeyboardReleased => fixed(
            "Keyboard released. Auri commands are off until Auri is restarted",
            "Klavye serbest bırakıldı. Auri yeniden başlatılana kadar Auri komutları kapalı",
        ),
        KeyboardLost => fixed("Auri lost the keyboard. Auri commands are off", "Auri klavyeyi kaybetti. Auri komutları kapalı"),
        KeyboardBack => fixed("Auri commands are on", "Auri komutları açık"),
        KeyHelperUnavailable => fixed(
            "Auri keyboard commands are not available: the key helper, auri-inputd, is not running in this Wayland session",
            "Auri klavye komutları kullanılamıyor: bu Wayland oturumunda tuş yardımcısı auri-inputd çalışmıyor",
        ),
        NotInWayland => fixed("Not available in a Wayland session", "Wayland oturumunda kullanılamaz"),
        PassNextKey => fixed("Pass next key through", "Sonraki tuşu görmezden gel"),
        KeyboardUnavailableInSession => {
            fixed("Auri keyboard commands are not available in this session", "Auri klavye komutları bu oturumda kullanılamıyor")
        }
        KeyboardUnavailable => fixed("Auri keyboard commands are not available", "Auri klavye komutları kullanılamıyor"),
        UnknownCommand => fixed("Unknown command", "Bilinmeyen komut"),
        NothingToRepeat => fixed("Nothing to repeat", "Tekrarlanacak bir şey yok"),
        MenuNotAvailable => fixed("The Auri menu is not available in this version", "Auri menüsü bu sürümde yok"),
        InterfaceNotStarted => fixed("The Auri menu could not be opened", "Auri menüsü açılamadı"),
        // NVDA's words when one of its questions waits for an answer (blockAction).
        DialogRequiresResponse => {
            fixed("Action unavailable while a dialog requires a response", "İletişim kutusu yanıt gerektirirken eylem kullanılamıyor")
        }
        // NVDA's words when the synthesizer chosen cannot be loaded, and those of its Turkish catalog.
        SynthesizerNotLoaded { name } => match language {
            English => format!("Could not load the {name} synthesizer."),
            Turkish => format!("{name} Sentezleyicisi yüklenemiyor."),
        },
        // NVDA's words and those of its Turkish catalog.
        SpeechViewerEnabled => fixed("speech viewer enabled", "konuşma izleyici etkin"),
        SpeechViewerDisabled => fixed("speech viewer disabled", "konuşma izleyici devre dışı"),
        SecureContext => fixed("Action unavailable in secure context", "Eylem güvenli bağlamda kullanılamıyor"),
        AddonNotRunning | AddonFailed { .. } => addons::text(language, message),
        NoNotifications | NotificationsTop | NotificationsBottom | Ago { .. } | NotificationsCount { .. } => notifications::text(language, message),
        ConfigurationReset => fixed("Configuration restored to factory defaults", "Fabrika ayarlarına dönüldü"),
        CommandNotAvailable => fixed("That command is not available in this version", "Bu komut bu sürümde yok"),
        NotResponding { application: Some(name) } => match language {
            English => format!("{name} is not responding"),
            Turkish => format!("{name} yanıt vermiyor"),
        },
        NotResponding { application: None } => fixed("Application is not responding", "Uygulama yanıt vermiyor"),
        ApplicationNotResponding => fixed("The application is not responding", "Uygulama şu anda yanıt vermiyor"),
        NoTitle => fixed("No title", "Başlık yok"),
        NoStatusBar => fixed("No status bar found", "Durum satırı bulunamadı"),
        StatusBarEmpty => fixed("The status bar is empty", "Durum çubuğu bilgisi mevcut değil"),
        NoName => fixed("No name", "Ad yok"),
        Copied => fixed("Copied to clipboard", "Panoya kopyalandı"),
        ClipboardUnavailable => fixed("The clipboard is not available", "Pano kullanılamıyor"),
        NoFocus => fixed("No focus", "Odak yok"),
        Blank => fixed("blank", "boş"),
        Hidden => fixed("hidden", "gizli"),
        HiddenCount { count } => match language {
            English => format!("hidden, {}", chars(count)),
            Turkish => format!("gizli, {}", chars(count)),
        },
        Inserted { count } => match language {
            English => format!("{} inserted", chars(count)),
            Turkish => format!("{} eklendi", chars(count)),
        },
        Deleted { count } => match language {
            English => format!("{} deleted", chars(count)),
            Turkish => format!("{} silindi", chars(count)),
        },
        Selected { text } => match language {
            English => format!("{text} selected"),
            Turkish => format!("{text} seçildi"),
        },
        Unselected { text } => match language {
            English => format!("{text} unselected"),
            Turkish => format!("{text} seçili değil"),
        },
        BlankSelected => fixed("blank selected", "boş seçildi"),
        BlankUnselected => fixed("blank unselected", "boş seçili değil"),
        CountSelected { count } => match language {
            English => format!("{} selected", chars(count)),
            Turkish => format!("{} seçildi", chars(count)),
        },
        CountUnselected { count } => match language {
            English => format!("{} unselected", chars(count)),
            Turkish => format!("{} seçili değil", chars(count)),
        },
        SelectionIs { text } => match language {
            English => format!("selected {text}"),
            Turkish => format!("{text} seçili"),
        },
        SelectionIsBlank => fixed("selected blank", "boş seçili"),
        Percent { value } => match language {
            English => format!("{value} percent"),
            Turkish => format!("{value} yüzde"),
        },
        BrowseMode => fixed("Browse mode", "Tarama kipi"),
        FocusMode => fixed("Focus mode", "Odak kipi"),
        NotInDocument => fixed("Not in a document", "Bir belgede değil"),
        NotInTableCell => fixed("Not in a table cell", "Bir tablo hücresinde değil"),
        EdgeOfTable => fixed("Edge of table", "Tablo sınırı"),
        Row { number } => match language {
            English => format!("row {number}"),
            Turkish => format!("satır {number}"),
        },
        Column { number } => match language {
            English => format!("column {number}"),
            Turkish => format!("sütun {number}"),
        },
        ThroughRow { last } => match language {
            English => format!("through {last}"),
            Turkish => format!("{last} satırına kadar"),
        },
        ThroughColumn { last } => match language {
            English => format!("through {last}"),
            Turkish => format!("{last} sütununa kadar"),
        },
        ThroughRowColumn { row, column } => match language {
            English => format!("through row {row} column {column}"),
            Turkish => format!("satır {row} sütun {column} boyunca"),
        },
        TableSize { rows, columns } => match language {
            English => {
                format!("with {rows} {} and {columns} {}", if rows == 1 { "row" } else { "rows" }, if columns == 1 { "column" } else { "columns" })
            }
            Turkish => format!("{rows} satır ve {columns} sütun"),
        },
        NothingToActivate => fixed("Nothing to activate here", "Burada etkinleştirilecek bir şey yok"),
        WithItems { count } => match (language, count) {
            (English, 1) => "with 1 item".into(),
            (English, n) => format!("with {n} items"),
            (Turkish, n) => format!("{n} öge"),
        },
        NoNext { element } => no_more(language, element, true),
        NoPrevious { element } => no_more(language, element, false),
        NoTextHere => fixed("No text here", "Burada metin yok"),
        NoSelection => fixed("No selection", "Seçim yok"),
        MoreSelected { count } => match language {
            English => format!("more than {count} characters selected"),
            Turkish => format!("{count} karakterden fazla seçildi"),
        },
        MoreUnselected { count } => match language {
            English => format!("more than {count} characters unselected"),
            Turkish => format!("{count} karakterden fazlası seçili değil"),
        },
        SelectionRemoved => fixed("selection removed", "seçim iptal edildi"),
        CopiedFirst { count } => match language {
            English => format!("Copied the first {count} characters to the clipboard"),
            Turkish => format!("İlk {count} karakter panoya kopyalandı"),
        },
        SingleLetterNavigation { on: true } => fixed("Single letter navigation on", "Tek tuşla dolaşım açık"),
        SingleLetterNavigation { on: false } => fixed("Single letter navigation off", "Tek tuşla dolaşım kapalı"),
        NotInContainer => fixed("Not in a container", "Bir öge bloğunun içinde değilsiniz"),
        Bottom => fixed("Bottom", "Alt"),
        // Text to edit says, where it is entered, that it has more than one line.
        Container { kind: "edit" } => match language {
            English => format!("{} multi line", container_name(language, "edit")),
            Turkish => format!("{} çok satırlı", container_name(language, "edit")),
        },
        Container { kind } => container_name(language, kind),
        OutOf { kind } => match language {
            English => format!("out of {}", container_name(language, kind)),
            Turkish => format!("{} dışı", container_name(language, kind)),
        },
        Clickable => fixed("clickable", "tıklanabilir"),
        ScreenLayout { on: true } => fixed("Use screen layout on", "Ekran düzenini kullan, açık"),
        ScreenLayout { on: false } => fixed("Use screen layout off", "Ekran düzenini kullan, kapalı"),
        ElementsList => fixed("Elements list", "Öge listesi"),
        ElementsKind { kind, count } => {
            let (en, tr) = match kind {
                "link" => ("Links", "Linkler"),
                "heading" => ("Headings", "Başlıklar"),
                "form-field" => ("Form fields", "Form alanları"),
                "button" => ("Buttons", "Düğmeler"),
                "annotation" => ("Annotations", "Bilgi notları"),
                "error" => ("Errors", "Hatalar"),
                _ => ("Landmarks", "Sınır imleri"),
            };
            match (language, count) {
                (English, 0) => format!("{en}, no items"),
                (English, 1) => format!("{en}, 1 item"),
                (English, n) => format!("{en}, {n} items"),
                (Turkish, 0) => format!("{tr}, öge yok"),
                (Turkish, n) => format!("{tr}, {n} öge"),
            }
        }
        NoItems => fixed("No items", "Öge yok"),
        FindPrompt => fixed("Type the text you wish to find", "Aramak istediğiniz metni giriniz"),
        NotFound { text } => match language {
            English => format!("text \"{text}\" not found"),
            Turkish => format!("metin \"{text}\" bulunamadı"),
        },
        NotSupportedInDocument => fixed("Not supported in this document", "Bu belge için desteklenmiyor"),
        NoLongDescription => fixed("No long description", "Uzun tarif mevcut değil"),
        NoDetails => fixed("No additional details", "Ek ayrıntı yok"),
        // The words of DSR's Touch Cursor and DSR Cursor (called the Auri Cursor here).
        TouchCursor => fixed("touch cursor", "dokunma imleci"),
        PcCursor => fixed("PC cursor", "PC imleci"),
        TouchCursorUnavailable => fixed("touch cursor not available", "dokunma imleci kullanılamıyor"),
        CannotActivate => fixed("cannot activate", "etkinleştirilemiyor"),
        NoNextElement => fixed("no next", "sonraki yok"),
        NoPreviousElement => fixed("no previous", "önceki yok"),
        NoParentElement => fixed("no parent", "üst öge yok"),
        NoChildElement => fixed("no child", "alt öge yok"),
        AdvancedNavigation { on: true } => fixed("advanced navigation on", "gelişmiş gezinme açık"),
        AdvancedNavigation { on: false } => fixed("advanced navigation off", "gelişmiş gezinme kapalı"),
        UnnamedElement => fixed("unnamed element", "adsız öge"),
        TouchKind { kind } => {
            let (en, tr) = match kind {
                "region" => ("regions", "bölgeler"),
                "heading" => ("headings", "başlıklar"),
                "list-item" => ("list items", "liste ögeleri"),
                "button" => ("buttons", "düğmeler"),
                "link" => ("links", "linkler"),
                "group" => ("groups", "gruplar"),
                "landmark" => ("landmarks", "sınır imleri"),
                _ => ("form fields", "form alanları"),
            };
            fixed(en, tr)
        }
        CouldNotRoute => fixed("could not route", "taşınamadı"),
        ActiveCursor { cursor } => {
            let (en, tr) = match cursor {
                "browse" => ("virtual cursor active", "sanal imleç etkin"),
                "forms" => ("forms mode, PC cursor active", "form kipi, PC imleci etkin"),
                "touch" => ("touch cursor active", "dokunma imleci etkin"),
                "touch-advanced" => ("touch cursor active, advanced navigation on", "dokunma imleci etkin, gelişmiş gezinme açık"),
                _ => ("PC cursor active", "PC imleci etkin"),
            };
            fixed(en, tr)
        }
        LayoutTables { on: true } => fixed("layout tables on", "düzen tabloları açık"),
        LayoutTables { on: false } => fixed("layout tables off", "düzen tabloları kapalı"),
        NativeSelectionUnsupported => {
            fixed("Native selection mode unsupported in this browse mode document", "Yerel seçim kipi bu tarama kipi belgesinde desteklenmiyor")
        }
        Beep => fixed("beep", "bip"),
        // NVDA's "Speech mode {mode}", with its names of the modes (`speechModes`).
        SpeechMode { mode } => {
            let (en, tr) = match mode {
                "off" => ("off", "kapalı"),
                "beeps" => ("beeps", "bipleme"),
                "on-demand" => ("on-demand", "isteğe bağlı"),
                _ => ("talk", "konuşma"),
            };
            match language {
                English => format!("Speech mode {en}"),
                Turkish => format!("Konuşma modu, {tr}"),
            }
        }
        // NVDA's "%s %s": the setting's name ("synth setting") and its value.
        RingSetting { setting, value } => {
            let (en, tr) = match setting {
                "voice" => ("Voice", "Ses"),
                "variant" => ("Variant", "Konuşucu"),
                "rate-boost" => ("Rate boost", "Hız artırıcı"),
                "pitch" => ("Pitch", "Ses Perdesi"),
                "inflection" => ("Inflection", "Tonlama"),
                "volume" => ("Volume", "Ses seviyesi"),
                _ => ("Rate", "Hız"),
            };
            match language {
                English => format!("{en} {value}"),
                Turkish => format!("{tr} {value}"),
            }
        }
        NativeSelectionFailed => fixed("Native selection mode unsupported in this document", "Yerel seçim kipi Bu belge için desteklenmiyor"),
        NativeSelection { on: true } => fixed("Native app selection mode enabled", "Yerel uygulama seçim kipi etkin"),
        NativeSelection { on: false } => fixed("Native app selection mode disabled", "Yerel uygulama seçim kipi devre dışı"),
        SearchStopped => fixed("The search stopped before the end; repeat it to go on", "Arama sona ulaşmadan durdu; sürdürmek için yineleyin"),
        MoreNotListed => fixed("there are more that are not listed", "listelenmeyen başka ögeler var"),
        TextCutOff => fixed("the rest of this text is too long to be read here", "bu metnin devamı burada okunamayacak kadar uzun"),
        LoadingDocument => fixed("Loading document...", "Belge yükleniyor..."),
        StillLoading => fixed("Loading", "Yükleniyor"),
        Refreshed => fixed("Refreshed", "Güncellendi"),
        ReviewNotIn
        | WhiteSpace
        | Top
        | Left
        | Right
        | ReviewMode { .. }
        | NoNextReviewMode
        | NoPreviousReviewMode
        | MoveToFocus
        | MoveToPointer
        | NoContainingObject
        | NoObjectsInside
        | NoNextObject
        | NoPreviousObject
        | NoNavigatorObject
        | Activate
        | NoAction
        | CopiedToClipboard => cursor::text(language, message),
        // NVDA's "Symbol level %s", with its names of the levels (pgettext "symbolLevel").
        NoSynthSettings
        | SleepMode { .. }
        | InputHelp { .. }
        | Time { .. }
        | Date { .. }
        | DefaultVoice
        | NoVariant
        | OnOff { .. }
        | SymbolLevel { .. }
        | CldrReporting { .. }
        | DelayedDescriptions { .. }
        | TypedCharacters { .. }
        | TypedWords { .. }
        | SpeakCommandKeys { .. }
        | DynamicContent { .. }
        | ProgressBarOutput { .. }
        | FollowCaret { .. }
        | FollowFocus { .. }
        | BrailleTethered { .. }
        | OrcaAlongside { .. }
        | NotALink
        | LinkNoDestination
        | LinkDestinationUnavailable
        | Graphic
        | LinkDestinationTitle { .. }
        | PowerUnknown
        | NoSystemBattery
        | PluggedIn
        | Unplugged
        | BatteryLeft { .. }
        | NoClipboardText
        | ClipboardTooLong { .. }
        | NothingToReview
        | ReviewPartial
        | ReviewCopied
        | ReviewAppended
        | LocationUnchanged
        | Unicode { .. } => toggles::text(language, message),
        StartMarked | NoStartMarker | PressTwiceToCopy | NoTextToCopy | CannotSelectText | SimpleReviewMode { .. } => cursor::text(language, message),
        NoLocation | ObjectEdges { .. } | TextLocation { .. } | TextPercent { .. } | CopiedText { .. } | UnableToCopy => cursor::text(language, message),
        LeftClick | RightClick | PointerUnavailable => cursor::text(language, message),
        AutomationObserve => {
            fixed("Automation is on: programs may read what Auri says", "Otomasyon açık: programlar Auri'nin söylediklerini okuyabilir")
        }
        AutomationControl => fixed("Automation is on: programs may control Auri", "Otomasyon açık: programlar Auri'yi denetleyebilir"),
        SafeMode => {
            fixed("Auri started in safe mode: the configuration file was not read", "Auri güvenli kipte başladı: yapılandırma dosyası okunmadı")
        }
        ConfigurationProblems { count } => match (language, count) {
            (English, 1) => "The configuration file has 1 problem. Run auri config check to hear it".into(),
            (English, n) => format!("The configuration file has {n} problems. Run auri config check to hear them"),
            (Turkish, n) => format!("Yapılandırma dosyasında {n} sorun var. Dinlemek için auri config check komutunu çalıştırın"),
        },
        StartedBeforeAuri { application } => match language {
            English => format!("{application} is not accessible because it was started before Auri. Close it and start it again."),
            Turkish => format!("{application} erişilebilir değil çünkü Auri'den önce başlatıldı. Kapatıp yeniden başlatın."),
        },
        NoAccessibility { application } => match language {
            English => format!("{application} does not provide accessibility information."),
            Turkish => format!("{application} erişilebilirlik bilgisi sağlamıyor."),
        },
    }
}
