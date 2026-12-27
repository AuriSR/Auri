//! The words of Auri's settings: the label of each, its description, the
//! labels of what it can be set to, and the categories the settings window
//! shows them in.
//!
//! A setting is known here by its key (`speech.rate`) only. The English
//! description is the one the configuration schema carries; this table
//! holds the labels and the Turkish. Turkish labels are those of NVDA's
//! Turkish catalog where NVDA has the same setting.

use crate::Language::{self, English, Turkish};

/// The categories of the settings window, in the order they are listed:
/// (key, English, Turkish). A new category is added as a row at the end.
pub const SETTING_CATEGORIES: &[(&str, &str, &str)] = &[
    ("general", "General", "Genel"),
    ("speech", "Speech", "Konuşma"),
    ("keyboard", "Keyboard and Mouse", "Klavye ve Fare"),
    ("presentation", "Objects and Auri Cursor", "Nesneler ve Auri İmleci"),
    ("browse", "Browse Mode", "Tarama Kipi"),
    ("formatting", "Documents", "Belgeler"),
    ("braille", "Braille", "Braille"),
    ("vision", "Vision and OCR", "Görsellik ve OCR"),
    ("remote", "Remote Access", "Uzaktan erişim"),
    ("agent", "Auri Agent", "Auri Ajanı"),
];

/// The categories there were once, each with the one its settings are in
/// now: a key or a link that opens the settings on one of them still does.
const FORMER_CATEGORIES: &[(&str, &str)] =
    &[("mouse", "keyboard"), ("review", "presentation"), ("tables", "formatting"), ("spelling", "formatting"), ("privacy", "vision"), ("ocr", "vision")];

/// The groups some settings are shown in inside their category: the start
/// of their keys, and the name of the group.
const SETTING_GROUPS: &[(&str, &str, &str)] = &[
    ("keyboard.controller_", "Game Controllers", "Oyun Kumandaları"),
    ("mouse.", "Mouse", "Fare"),
    ("review.", "Auri Cursor", "Auri İmleci"),
    ("tables.", "Tables", "Tablolar"),
    ("spelling.", "Spell Check", "Yazım Denetimi"),
    ("screen_curtain.", "Screen Curtain", "Ekran Perdesi"),
    ("visual_highlight.", "Visual Highlight", "Görsel Vurgu"),
    ("ocr.", "OCR", "OCR"),
    ("math.", "Math", "Matematik"),
];

/// The name of the group the setting `key` is shown in inside its
/// category, when it is in one.
pub fn setting_group_name(language: Language, key: &str) -> Option<&'static str> {
    SETTING_GROUPS.iter().find(|(start, _, _)| key.starts_with(start)).map(|(_, english, turkish)| match language {
        English => *english,
        Turkish => *turkish,
    })
}

/// The category `id` names: itself, or the one a former category went into.
pub fn setting_category_home(id: &str) -> &str {
    FORMER_CATEGORIES.iter().find(|(former, _)| *former == id).map_or(id, |(_, home)| home)
}

pub(crate) struct Words {
    pub(crate) key: &'static str,
    pub(crate) category: &'static str,
    pub(crate) label: (&'static str, &'static str),
    /// The Turkish description.
    pub(crate) description: &'static str,
}

pub(crate) const fn words(key: &'static str, category: &'static str, english: &'static str, turkish: &'static str, description: &'static str) -> Words {
    Words { key, category, label: (english, turkish), description }
}

/// One row for each setting. A new setting is added as a row at the end.
const SETTINGS: &[Words] = &[
    words("general.language", "general", "Auri language", "Auri dili", "Auri'nin kendi mesajlarının dili: İngilizce veya Türkçe."),
    words(
        "general.announce_start_and_exit",
        "general",
        "Announce when Auri starts and exits",
        "Auri başlarken ve kapanırken bildir",
        "Auri'nin başladığını ve kapandığını söyleyip söylemeyeceği.",
    ),
    words(
        "general.keep_display_on",
        "general",
        "Prevent display from turning off during say all or reading with braille",
        "Tümünü okuma ve Braille ile okuma sırasında ekranın kapanmasını engelle",
        "Auri kendiliğinden okumayı sürdürürken (tümünü oku) masaüstünün boşta sayılıp ekranı kapatmasının veya kilitlemesinin engellenip engellenmeyeceği.",
    ),
    // The check box of NVDA's speech viewer, with the words of its Turkish catalog.
    words(
        "speech_viewer.show_at_startup",
        "general",
        "Show Speech Viewer on Startup",
        "Konuşma Görüntüleyiciyi Başlangıçta Göster",
        "Auri başladığında konuşma görüntüleyicinin, Auri'nin söylediklerini gösteren pencerenin, açılıp açılmayacağı.",
    ),
    // NVDA's updates, with the words of its Turkish catalog.
    words(
        "update.auto_check",
        "general",
        "Automatically check for updates to Auri",
        "Otomatik güncelleme kontrolü",
        "Auri'nin günde bir kez yeni bir sürüm olup olmadığına bakıp varsa bildirip bildirmeyeceği. Auri'nin sürümlerinin bulunduğu GitHub'a sorar; sizin ya da bilgisayarınızın hakkında bir şey göndermez.",
    ),
    words(
        "update.startup_notification",
        "general",
        "Notify for pending update on startup",
        "Auri başladığında bekleyen güncelleme varsa bildir",
        "Auri başladığında, indirilmiş ve kurulmayı bekleyen bir güncelleme varsa bildirip bildirmeyeceği.",
    ),
    // NVDA's synthesizer, with the word of its Turkish catalog.
    words(
        "speech.synthesizer",
        "speech",
        "Synthesizer",
        "Sentezleyici",
        "Neyin konuşacağı: Speech Dispatcher (konuşma sunucusu, çıkış modülüyle), NVDA'daki gibi Auri'nin içindeki eSpeak NG ya da OpenEVV'nin kitaplığı kuruluysa Eloquence (ikisi için konuşma sunucusu gerekmez).",
    ),
    words(
        "speech.module",
        "speech",
        "Output module",
        "Çıkış modülü",
        "Konuşmak için kullanılan Speech Dispatcher çıkış modülü. Varsayılan: konuşma sunucusu seçer.",
    ),
    words("speech.language", "speech", "Language", "Dil", "Konuşma dili, örneğin en veya tr. Boş: konuşma sunucusu seçer."),
    words("speech.rate", "speech", "Rate", "Hız", "Auri'nin konuşma hızı: -100 (en yavaş) ile 100 (en hızlı) arası."),
    // NVDA's eSpeak NG settings, with the labels of its Turkish catalog.
    words(
        "speech.rate_boost",
        "speech",
        "Rate boost",
        "Hız artırıcı",
        "Auri'nin kendi sentezleyicilerinin en yüksek hızlarını aşıp aşmayacağı: eSpeak NG üç katına, Eloquence 1,6 katına kadar.",
    ),
    words(
        "keyboard.enabled",
        "keyboard",
        "Capture keys for Auri commands",
        "Auri komutları için tuşları yakala",
        "Auri'nin komutları için tuşları yakalayıp yakalamayacağı. Kapalıyken Auri yine de odağı bildirir ve metni izler.",
    ),
    words(
        "keyboard.auri_keys",
        "keyboard",
        "Select Auri Modifier Keys",
        "Auri değişken tuşlarını seçin",
        "Auri tuşu olarak kullanılan tuşlar. Büyük harf kilidi seçilirse Auri çalıştığı sürece klavye tanımı değiştirilir.",
    ),
    words(
        "keyboard.layout",
        "keyboard",
        "Keyboard layout",
        "Klavye düzeni",
        "Varsayılan kısayolların seçildiği klavye: masa üstü (sayısal tuş takımlı) veya dizüstü.",
    ),
    words(
        "keyboard.echo",
        "keyboard",
        "Speak while typing",
        "Yazarken seslendir",
        "Yazarken neyin seslendirileceği. Parola alanlarında yalnızca \"yıldız\" denir.",
    ),
    words(
        "presentation.context",
        "presentation",
        "Announce containers that are entered",
        "Girilen kapsayıcıları bildir",
        "Yeni girilen kapsayıcıların (iletişim kutuları, gruplar, listeler) içlerindeki nesneden önce bildirilip bildirilmeyeceği.",
    ),
    words(
        "presentation.position",
        "presentation",
        "Report object position information",
        "Nesne konum bilgisini bildir",
        "Bir kümedeki konumun, örneğin \"2 bölü 5\", bildirilip bildirilmeyeceği.",
    ),
    words(
        "presentation.description",
        "presentation",
        "Report object descriptions",
        "Nesne açıklamalarını bildir",
        "Bir nesnenin açıklamasının durumlarından sonra bildirilip bildirilmeyeceği.",
    ),
    words(
        "presentation.shortcut_keys",
        "presentation",
        "Report object shortcut keys",
        "Nesne ile ilgili kısayol tuşlarını bildir",
        "Bir nesneyi çalıştıran tuşun (menü ögesinin kısayolu, düğmenin erişim tuşu) nesneden sonra bildirilip bildirilmeyeceği.",
    ),
    words(
        "presentation.progress_bar_output",
        "presentation",
        "Progress bar output",
        "Aşama Çubuğu bildirimi",
        "İçinde bulunduğunuz uygulamadaki aşama çubuklarının ilerlemesinin nasıl bildirileceği: kapalı; konuşarak, on saniyede bir ve bittiğinde; her yüzdede onunla yükselen bir bip sesiyle; ikisi birden.",
    ),
    words(
        "presentation.dynamic_content",
        "presentation",
        "Report dynamic content changes",
        "Dinamik içerik değişikliklerini bildir",
        "Bir uygulamanın kendiliğinden eklediklerinin söylenip söylenmeyeceği: bir uçbirimdeki yeni metin ve bir web sayfasının canlı bölgelerinin söyledikleri.",
    ),
    words(
        "presentation.terminal_programs",
        "presentation",
        "Read programs that draw the terminal's screen",
        "Uçbirim ekranını kendisi çizen programları oku",
        "Uçbirim ekranını kendisi çizen programların (iletişim kutuları, menüler, dosya yöneticileri, düzenleyiciler) gösterdikleriyle okunup okunmayacağı: çubuğun bulunduğu öğe, bir düğme, bir onay kutusu.",
    ),
    words(
        "presentation.read_pages_on_load",
        "browse",
        "Automatic Say All on page load",
        "Sayfa yüklendiğinde otomatik olarak hepsini okumaya başla",
        "Bir web sayfasının yüklenmesi bittiğinde baştan okunup okunmayacağı. Herhangi bir tuş okumayı durdurur.",
    ),
    words(
        "speech.voice",
        "speech",
        "Voice",
        "Ses",
        "Seçili sentezleyicinin seslerinden biri. Varsayılan: konuşma sunucusu dile göre seçer.",
    ),
    words(
        "speech.variant",
        "speech",
        "Variant",
        "Konuşucu",
        "Sesin konuşulacağı konuşucu; sentezleyicinin seslerinin konuşucuları varsa (eSpeak NG, Eloquence). Bir ses seçilmiş olmalıdır. Yok: ses olduğu gibi.",
    ),
    words("speech.pitch", "speech", "Pitch", "Ses Perdesi", "Sesin perdesi: -100 (en kalın) ile 100 (en ince) arası."),
    words(
        "speech.inflection",
        "speech",
        "Inflection",
        "Tonlama",
        "Auri'nin kendi sentezleyicileri konuşurken sesin perdesinin ne kadar inip çıkacağı: 0 (düz) ile 100 arası.",
    ),
    words("speech.volume", "speech", "Volume", "Ses seviyesi", "Konuşmanın ses seviyesi: -100 (en kısık) ile 100 (en yüksek) arası."),
    // NVDA's "Punctuation/symbol level", with the words of its Turkish catalog.
    words(
        "speech.symbol_level",
        "speech",
        "Punctuation/symbol level",
        "Noktalama Seslendirme Düzeyi",
        "Metin okunurken noktalama işaretleri ve sembollerin ne kadarının söyleneceği: hiçbiri, bazıları, çoğu ya da tümü. Auri+P de değiştirir.",
    ),
    words(
        "speech.trust_voice_language",
        "speech",
        "Trust voice's language when processing characters and symbols",
        "Karakter ve sembolleri işlerken sentezleyici ve sesin dilini dikkate al",
        "Açıkken semboller, ayarlanmışsa sesin dilinde söylenir; kapalıyken Auri'nin kendi dilinde.",
    ),
    // NVDA's list of extra symbol dictionaries, with the words of its Turkish catalog.
    words(
        "speech.symbol_dictionaries",
        "speech",
        "Extra dictionaries for character and symbol processing",
        "Karakter ve sembol işleme için ekstra sözlükler",
        "Karakterlerin ve sembollerin söylenişinde kullanılan ek sözlükler: Unicode Konsorsiyumu verisi, emojilerin ve başka karakterlerin adları.",
    ),
    // NVDA's voice settings, with the words of its Turkish catalog.
    words(
        "speech.unicode_normalization",
        "speech",
        "Unicode normalization",
        "Unikod normalleştirmesi",
        "Bir harfin ya da rakamın başka bir yazılışı olan karakterler (bitişik harfler, daire içindeki harfler, tam genişlikli ve birleşik karakterler) o harf ya da rakam olarak söylenir.",
    ),
    words(
        "speech.report_normalized_for_character_navigation",
        "speech",
        "Report 'Normalized' when navigating by character",
        "Karakter karakter dolaşırken 'Normal' de",
        "Kodlanan bir karakter Unikod normalleştirmesiyle değiştiyse ardından \"normal\" denir.",
    ),
    words(
        "speech.capital_pitch_change",
        "speech",
        "Capital pitch change percentage",
        "Büyük harflerde ses perdesi değişim yüzdesi",
        "Kodlanan büyük bir harfte sesin perdesinin ne kadar değişeceği: -100 ile 100 arası; 0: değişmez.",
    ),
    words(
        "speech.say_cap_for_capitals",
        "speech",
        "Say cap before capitals",
        "Büyük harflerden önce büyük de",
        "Kodlanan büyük bir harften önce \"büyük\" denir.",
    ),
    words(
        "speech.beep_for_capitals",
        "speech",
        "Beep for capitals",
        "Büyük harflerde bip sesi çıkar",
        "Kodlanan büyük bir harfte bip sesi çıkar.",
    ),
    words(
        "speech.delayed_character_descriptions",
        "speech",
        "Delayed descriptions for characters on cursor movement",
        "İmleç hareket ettiğinde imlecin üzerinde bulunan karakteri gecikmeli olarak açıkla",
        "İmleç bir harfin üzerine geldikten bir saniye sonra, başka bir şey yapılmadıysa, harfin kodlama sözcüğü (Adana, Bolu) söylenir.",
    ),
    words(
        "speech.auto_language",
        "speech",
        "Automatic language switching (when supported)",
        "Destekleniyorsa, konuşma dilini otomatik olarak değiştir",
        "Bir sayfanın başka bir dilde söylediklerinin, sentezleyicinin o dilde bir sesi varsa o sesle okunup okunmayacağı. Bir ses veya dil seçilmiş olmalıdır.",
    ),
    words(
        "speech.auto_dialect",
        "speech",
        "Automatic dialect switching (when supported)",
        "Destekleniyorsa, konuşma lehçesini otomatik olarak değiştir",
        "Sesin kendi dilinin başka bir lehçesinin (Britanya İngilizcesi bir ses için en-US) de o lehçenin bir sesiyle okunup okunmayacağı.",
    ),
    words(
        "keyboard.multiple_press_timeout",
        "keyboard",
        "Multiple key press timeout (ms)",
        "Çoklu tuş basımı süresi (ms)",
        "Bir kısayola iki veya üç kez basmanın, ya da Auri tuşuna iki kez basmanın sayılması için basışlar arasında geçebilecek en uzun süre, milisaniye.",
    ),
    // NVDA's label, in the words of its Turkish catalog.
    words(
        "keyboard.speak_command_keys",
        "keyboard",
        "Speak command keys",
        "Komut tuşlarını seslendir",
        "Karakter yazmayan her tuşun adının basıldığında söylenip söylenmeyeceği: aşağı ok, kontrol+C, Auri+T.",
    ),
    // NVDA's label, in the words of its Turkish catalog.
    words(
        "keyboard.alert_for_spelling_errors",
        "keyboard",
        "Play sound for spelling errors while typing",
        "Yazarken yazım hataları için ses çal",
        "Yazılan bir sözcüğü uygulama hatalı olarak işaretlediğinde kısa bir ses çalınıp çalınmayacağı. Yazım ve imla hataları seçeneği açık olmalıdır.",
    ),
    // NVDA's Review Cursor settings, with the labels of its Turkish catalog.
    words(
        "review.follow_focus",
        "presentation",
        "Follow system focus",
        "Sistem odağını takip et",
        "Odak bir nesneye geldiğinde Auri imlecinin de oraya gidip gitmeyeceği.",
    ),
    words(
        "review.follow_caret",
        "presentation",
        "Follow system caret",
        "Sistem düzenleme imlecini takip et",
        "Düzenleme imleci hareket ettiğinde Auri imlecinin de onunla gidip gitmeyeceği.",
    ),
    words(
        "review.simple_review_mode",
        "presentation",
        "Simple review mode",
        "Basit İnceleme kipi",
        "Nesne dolaşımının yalnızca yerleşim için var olan ve gösterilmeyen nesnelerin üzerinden geçip geçmeyeceği.",
    ),
    // Document formatting of edited text: NVDA's labels and its Turkish catalog.
    words("formatting.font_name", "formatting", "Font name", "Yazı tipi adı", "Bir ofis belgesinde imleç ilerlerken yazı tipinin adı değiştiği yerde söylenip söylenmeyeceği."),
    words("formatting.font_size", "formatting", "Font size", "Yazı tipi boyutu", "Bir ofis belgesinde imleç ilerlerken yazı tipinin boyutu değiştiği yerde söylenip söylenmeyeceği."),
    words("formatting.font_attributes", "formatting", "Font attributes", "Yazı tipi öznitelikleri", "Bir ofis belgesinde imleç ilerlerken kalın, italik, altı çizili ve üstü çizili metnin, bu değiştiği yerde öyle olduğunun söylenip söylenmeyeceği."),
    words("formatting.superscripts", "formatting", "Superscripts and subscripts", "Üst simgeler ve alt simgeler", "Bir ofis belgesinde imleç ilerlerken üst ve alt simge metnin, bu değiştiği yerde öyle olduğunun söylenip söylenmeyeceği."),
    words("formatting.colors", "formatting", "Colors", "Renkler", "Bir ofis belgesinde imleç ilerlerken metnin renklerinin değiştiği yerde söylenip söylenmeyeceği."),
    words("formatting.style", "formatting", "Style", "Stil", "Bir ofis belgesinde imleç ilerlerken paragraf stilinin (Başlık 1, Gövde Metni) değiştiği yerde söylenip söylenmeyeceği."),
    words("formatting.spelling_errors", "formatting", "Spelling or grammar errors", "Yazım ve imla hataları", "Bir ofis belgesinde imleç, yazım denetiminin hatalı olarak işaretlediği metne gelince bunun söylenip söylenmeyeceği."),
    words("formatting.alignment", "formatting", "Alignment", "Hizalama", "Bir ofis belgesinde imleç ilerlerken paragraf hizalamasının değiştiği yerde söylenip söylenmeyeceği."),
    words("formatting.line_spacing", "formatting", "Line spacing", "Satır aralığı", "Bir ofis belgesinde imleç ilerlerken paragrafın satır aralığının değiştiği yerde söylenip söylenmeyeceği."),
    words("formatting.paragraph_indentation", "formatting", "Paragraph indentation", "Paragraf girintileri", "Bir ofis belgesinde imleç ilerlerken paragraf girintisinin değiştiği yerde söylenip söylenmeyeceği."),
    words("formatting.pages", "formatting", "Pages", "Sayfalar", "Bir ofis belgesinde imleç başka bir sayfaya gelince sayfanın söylenip söylenmeyeceği."),
    words("formatting.line_numbers", "formatting", "Line numbers", "Satır numaraları", "Bir ofis belgesinde imleç ilerlerken satırın sayfadaki numarasının söylenip söylenmeyeceği."),
    words("formatting.links", "formatting", "Links", "Linkler", "Bir ofis belgesinde imleç bir linke gelince onun link olduğunun söylenip söylenmeyeceği."),
    words("formatting.comments", "formatting", "Comments", "Yorumlar", "Bir belgedeki yorumun ve bir hesap tablosu hücresindeki yorumun orada olduğunun söylenip söylenmeyeceği."),
    words("formatting.after_cursor", "formatting", "Report formatting changes after the cursor", "İmleçten sonraki yazı biçimi değişikliklerini bildir", "Bir satır okunurken satırın içinde değişen biçimin, yalnızca imlecin olduğu yerde değil, değiştiği yerde söylenip söylenmeyeceği."),
    // Tables and spell check: Orca's labels and its Turkish catalog (NVDA has no such settings).
    words("tables.spreadsheet_row", "formatting", "Speak full row in spreadsheets", "Hesap tablolarında satırın tümünü seslendir", "Bir hesap tablosunda başka bir satırın hücresine gelindiğinde satırın tümünün (ekranda olan hücrelerinin) okunup okunmayacağı."),
    words("tables.spreadsheet_range", "formatting", "Always speak selected spreadsheet range", "Seçilen hesap çizelgesi aralığını her zaman seslendir", "Bir hesap tablosunda seçim her değiştiğinde, ona eklenenin veya ondan çıkarılanın yerine seçilenin tümünün söylenip söylenmeyeceği."),
    words("spelling.spell_error", "formatting", "Spell error", "Yazım hatası", "Yazım denetimi penceresinin gösterdiği hatalı sözcüğün harf harf de söylenip söylenmeyeceği."),
    words("spelling.spell_suggestion", "formatting", "Spell suggestion", "Yazım önerisi", "Yazım denetimi penceresinin seçtiği önerinin harf harf de söylenip söylenmeyeceği."),
    words("spelling.present_context", "formatting", "Present context of error", "Hatanın bağlamını sun", "Hatalı sözcüğün içinde geçtiği cümlenin sözcükten sonra söylenip söylenmeyeceği."),
    // Remote Access: NVDA's labels and its Turkish catalog.
    words("remote.enabled", "remote", "Enable Remote Access", "Uzaktan Erişimi Etkinleştir", "Uzaktan erişimin, yani NVDA'nın protokolüyle başka bir bilgisayarı kontrol etmenin veya kontrol edilmenin kullanılıp kullanılamayacağı."),
    words(
        "remote.confirm_disconnect_as_follower",
        "remote",
        "Confirm before disconnecting when controlled",
        "Kontrol edilirken bağlantı kesilmeden önce onay iste",
        "Bu bilgisayarın kontrol edildiği bir oturumun bağlantısı kesilmeden önce sorulup sorulmayacağı.",
    ),
    words(
        "remote.mute_on_local_control",
        "remote",
        "Mute when controlling the local computer",
        "Yerel bilgisayar kontrol edilirken uzaktaki bilgisayarın sesini kapat",
        "Klavye bu bilgisayarı kontrol ederken kontrol edilen bilgisayarın konuşmasının susturulup susturulmayacağı.",
    ),
    words("remote.autoconnect", "remote", "Automatically connect after Auri starts", "Auri Başlatıldıktan sonra otomatik olarak bağlan", "Auri başlarken aşağıdaki oturuma katılıp katılmayacağı."),
    words("remote.mode", "remote", "Mode", "Mod", "Başlangıçta katılınan oturumda bu bilgisayarın rolü: kontrol edilen veya kontrol eden."),
    words("remote.server", "remote", "Server", "Sunucu", "O oturumun sunucusunun nerede olduğu: mevcut olan (aşağıdaki ana bilgisayar) veya yerel olarak barındırılan (aşağıdaki bağlantı noktasında)."),
    words("remote.host", "remote", "Host", "Ana bilgisayar", "Başlangıçta katılınan sunucu: ana bilgisayar veya ana bilgisayar:bağlantı noktası."),
    words("remote.port", "remote", "Port", "Bağlantı noktası", "Bu bilgisayarda barındırılan sunucunun dinlediği bağlantı noktası."),
    words("remote.key", "remote", "Key", "Anahtar", "Başlangıçta katılınan oturumun anahtarı."),
    // NVDA's words and those of its Turkish catalog.
    words(
        "general.use_during_sign_in",
        "general",
        "Use Auri during sign-in (requires administrator privileges)",
        "Oturum açma ekranında Auri'yi kullan (Yönetici yetkisi gerekir)",
        "Oturum açma ekranının Auri'yi, kaydedilmiş ayarlarınızla başlatıp başlatmayacağı.",
    ),
];

/// The labels of the values a setting can be chosen from:
/// (setting, value, English, Turkish). The value `""` is "not set". A
/// value without a row is shown as it is written.
const CHOICES: &[(&str, &str, &str, &str)] = &[
    ("general.language", "en", "English", "İngilizce"),
    ("general.language", "tr", "Turkish", "Türkçe"),
    ("keyboard.auri_keys", "insert", "Insert", "insört"),
    ("keyboard.auri_keys", "kp-insert", "Numpad insert", "numaratör insört"),
    ("keyboard.auri_keys", "capslock", "Caps lock", "büyük harf kilidi"),
    ("keyboard.layout", "desktop", "desktop", "masa üstü"),
    ("keyboard.layout", "laptop", "laptop", "dizüstü"),
    ("keyboard.echo", "characters", "Characters", "Karakterler"),
    ("keyboard.echo", "words", "Words", "Sözcükler"),
    ("keyboard.echo", "both", "Characters and words", "Karakterler ve sözcükler"),
    ("keyboard.echo", "none", "Off", "Kapalı"),
    // NVDA's choices of progress bar output, in the words of its Turkish catalog.
    ("presentation.progress_bar_output", "off", "Off", "Kapalı"),
    ("presentation.progress_bar_output", "speak", "Speak", "Konuş"),
    ("presentation.progress_bar_output", "beep", "Beep", "Bip sesi çıkar"),
    ("presentation.progress_bar_output", "both", "Speak and beep", "Konuş ve bip sesi çıkar"),
    ("speech.symbol_level", "none", "none", "hiçbiri"),
    ("speech.symbol_level", "some", "some", "bazıları"),
    ("speech.symbol_level", "most", "most", "çoğu"),
    ("speech.symbol_level", "all", "all", "tümü"),
    ("speech.symbol_dictionaries", "cldr", "Unicode Consortium data (including emoji)", "Unicode Konsorsiyumu verisi (emoji dahil)"),
    ("formatting.table_headers", "rows-and-columns", "Rows and columns", "Satırlar ve sütunlar"),
    ("formatting.table_headers", "rows", "Rows", "Satırlar"),
    ("formatting.table_headers", "columns", "Columns", "Sütunlar"),
    ("formatting.table_headers", "off", "Off", "Kapalı"),
    ("speech.synthesizer", "speech_dispatcher", "Speech Dispatcher", "Speech Dispatcher"),
    ("speech.synthesizer", "espeak", "eSpeak NG", "eSpeak NG"),
    ("speech.synthesizer", "eloquence", "Eloquence (OpenEVV)", "Eloquence (OpenEVV)"),
    ("speech.module", "", "Default", "Varsayılan"),
    ("speech.voice", "", "Default", "Varsayılan"),
    ("speech.variant", "", "None", "Yok"),
    ("remote.mode", "follower", "Allow this computer to be controlled", "Bu bilgisayarın kontrol edilmesine izin ver"),
    ("remote.mode", "leader", "Control another computer", "Başka bilgisayarı kontrol et"),
    ("remote.server", "existing", "Use existing", "Mevcut olanı kullan"),
    ("remote.server", "local", "Host locally", "Yerel olarak barındır"),
];

/// The words of every setting, those kept beside their other words too.
fn rows() -> impl Iterator<Item = &'static Words> {
    [
        SETTINGS,
        crate::browse_settings::SETTINGS,
        crate::braille_settings::SETTINGS,
        crate::indent::SETTINGS,
        crate::mouse::SETTINGS,
        crate::curtain::SETTINGS,
        crate::controller::SETTINGS,
        crate::vision::SETTINGS,
        crate::recognition::SETTINGS,
        crate::ducking::DEVICE,
        crate::ducking::SETTINGS,
        crate::agent::SETTINGS,
        crate::math::SETTINGS,
        crate::eloquence::SETTINGS,
    ]
    .into_iter()
    .flatten()
}

/// The labels of every setting's choices.
fn choices() -> impl Iterator<Item = &'static (&'static str, &'static str, &'static str, &'static str)> {
    [CHOICES, crate::eloquence::CHOICES, crate::braille_settings::CHOICES, crate::indent::CHOICES, crate::mouse::CHOICES, crate::controller::CHOICES, crate::ducking::CHOICES, crate::agent::CHOICES, crate::math::CHOICES].into_iter().flatten()
}

fn row(key: &str) -> Option<&'static Words> {
    rows().find(|w| w.key == key)
}

/// The label of a setting. One that has no row is labelled by its key.
pub fn setting_label(language: Language, key: &str) -> String {
    match (row(key), language) {
        (Some(w), English) => w.label.0.to_string(),
        (Some(w), Turkish) => w.label.1.to_string(),
        (None, _) => key.to_string(),
    }
}

/// The description of a setting. `english` is the one it was defined
/// with, which is also what a language without words for it falls back to.
pub fn setting_description(language: Language, key: &str, english: &str) -> String {
    match (row(key), language) {
        (Some(w), Turkish) => w.description.to_string(),
        _ => english.to_string(),
    }
}

/// The category of the settings window a setting is shown in. One that has
/// no row is shown in a category named like its section.
pub fn setting_category(key: &str) -> &str {
    row(key).map_or_else(|| key.split('.').next().unwrap_or(key), |w| w.category)
}

/// The words of a category of settings. An unknown one is said by its key.
pub fn setting_category_name(language: Language, category: &str) -> String {
    match (SETTING_CATEGORIES.iter().find(|(key, _, _)| *key == category), language) {
        (Some((_, english, _)), English) => english.to_string(),
        (Some((_, _, turkish)), Turkish) => turkish.to_string(),
        (None, _) => category.to_string(),
    }
}

/// The label of one of the values a setting can be chosen from.
pub fn choice_label(language: Language, key: &str, value: &str) -> String {
    match (choices().find(|(k, v, _, _)| *k == key && *v == value), language) {
        (Some((_, _, english, _)), English) => english.to_string(),
        (Some((_, _, _, turkish)), Turkish) => turkish.to_string(),
        (None, _) => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_labelled_with_the_words_of_the_catalog() {
        assert_eq!(setting_label(Turkish, "speech.rate"), "Hız");
        assert_eq!(setting_label(English, "speech.synthesizer"), "Synthesizer");
        assert_eq!(setting_label(Turkish, "speech.synthesizer"), "Sentezleyici");
        assert_eq!(choice_label(Turkish, "speech.synthesizer", "espeak"), "eSpeak NG");
        assert_eq!(setting_label(Turkish, "keyboard.layout"), "Klavye düzeni");
        assert_eq!(choice_label(Turkish, "keyboard.layout", "desktop"), "masa üstü");
        assert_eq!(choice_label(Turkish, "keyboard.layout", "laptop"), "dizüstü");
        assert_eq!(setting_category_name(Turkish, setting_category("presentation.position")), "Nesneler ve Auri İmleci");
        assert_eq!(setting_group_name(Turkish, "mouse.tracking"), Some("Fare"));
        assert_eq!(setting_group_name(English, "keyboard.controller_dead_zone"), Some("Game Controllers"));
        assert_eq!(setting_group_name(English, "keyboard.layout"), None);
        assert_eq!(setting_category_home("mouse"), "keyboard");
        assert_eq!(setting_category_home("speech"), "speech");
        assert!(FORMER_CATEGORIES.iter().all(|(former, home)| setting_category(former) == *former && SETTING_CATEGORIES.iter().any(|(key, _, _)| key == home)));
        assert_eq!(setting_category_name(Turkish, setting_category("presentation.read_pages_on_load")), "Tarama Kipi");
        assert_eq!(setting_description(English, "speech.rate", "How fast."), "How fast.");
        assert!(setting_description(Turkish, "speech.rate", "How fast.").contains("hız"));
    }

    #[test]
    fn a_setting_without_words_falls_back_to_its_key_and_its_section() {
        assert_eq!(setting_label(Turkish, "later.thing"), "later.thing");
        assert_eq!(setting_category("later.thing"), "later");
        assert_eq!(setting_category_name(English, "later"), "later");
        assert_eq!(setting_description(Turkish, "later.thing", "English words."), "English words.");
        assert_eq!(choice_label(Turkish, "speech.module", "espeak-ng"), "espeak-ng");
    }

    #[test]
    fn every_row_names_a_listed_category_and_no_setting_twice() {
        let all: Vec<&Words> = rows().collect();
        for (i, w) in all.iter().enumerate() {
            assert!(SETTING_CATEGORIES.iter().any(|(key, _, _)| *key == w.category), "{}", w.key);
            assert!(!w.label.0.is_empty() && !w.label.1.is_empty() && !w.description.is_empty(), "{}", w.key);
            assert!(all[i + 1..].iter().all(|o| o.key != w.key), "{} twice", w.key);
        }
    }
}
