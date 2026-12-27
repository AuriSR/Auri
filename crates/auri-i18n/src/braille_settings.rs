//! The words of NVDA's Braille settings and their choices, with the
//! labels of its Turkish catalog.

use crate::settings::{words, Words};

pub(crate) const SETTINGS: &[Words] = &[
    words(
        "braille.display",
        "braille",
        "Braille display",
        "Braille ekran",
        "Auri'nin okuduklarını BRLTTY'nin sürdüğü bir braille ekranda, ekran olduğunda gösterip göstermeyeceği.",
    ),
    words(
        "braille.table",
        "braille",
        "Output table",
        "Çıktı tablosu",
        "Braille'in yazıldığı liblouis tablosu, örneğin tr-g2.ctb. Ayarlanmamışsa Auri'nin dilinin tablosu.",
    ),
    words(
        "braille.input_table",
        "braille",
        "Input table",
        "Girdi tablosu",
        "Braille ekranın klavyesinde yazılanın okunduğu liblouis tablosu, örneğin tr-g2.ctb. Ayarlanmamışsa Auri'nin dilinin tablosu.",
    ),
    words(
        "braille.expand_at_cursor",
        "braille",
        "Expand to computer braille for the word at the cursor",
        "İmleç altındaki sözcüğü bilgisayar braille olarak genişlet",
        "İmlecin bulunduğu sözcüğün bilgisayar braille'i ile gösterilip gösterilmeyeceği.",
    ),
    words("braille.show_cursor", "braille", "Show cursor", "İmleci göster", "İmlecin ekranda gösterilip gösterilmeyeceği."),
    words("braille.cursor_blink", "braille", "Blink cursor", "İmleç sinyali", "İmlecin yanıp sönüp sönmeyeceği."),
    words(
        "braille.show_messages",
        "braille",
        "Show messages",
        "Mesajları göster",
        "Auri'nin mesajlarının nasıl gösterileceği: aşağıdaki süre boyunca, bir tuşa basılana kadar veya hiç.",
    ),
    words("braille.message_timeout", "braille", "Message timeout (sec)", "Mesaj zaman aşımı (san)", "Bir mesajın ekranda kaç saniye kalacağı."),
    words(
        "braille.tether",
        "braille",
        "Tether Braille",
        "Braille taşınsın",
        "Ekranın neyi izleyeceği: odağı ve düzenleme imlecini, Auri imlecini veya en son hangisi hareket ettiyse onu.",
    ),
    words("braille.text_wrap", "braille", "Text wrap", "Metin kaydırma", "Ekranın bir sözcüğün ortasında değil sözcük sınırında bitip bitmeyeceği."),
    words(
        "braille.focus_context",
        "braille",
        "Focus context presentation",
        "Odak içerik sunumu",
        "Odağın önünde nelerin gösterileceği: değişen kapsayıcılar, sığdığı kadarı veya yalnızca geri kaydırırken.",
    ),
    words("braille.show_selection", "braille", "Show selection", "Seçimi göster", "Seçili metnin 7 ve 8. noktalarla işaretlenip işaretlenmeyeceği."),
    words(
        "general.start_after_sign_in",
        "general",
        "Start Auri after I sign in",
        "Auri'yi oturum açtıktan sonra başlat",
        "Masaüstünün, oturum açtığınızda Auri'yi başlatıp başlatmayacağı.",
    ),
];

/// The labels of the braille settings' choices: (setting, value, English, Turkish).
pub(crate) const CHOICES: &[(&str, &str, &str, &str)] = &[
    ("braille.display", "automatic", "Automatic", "Otomatik"),
    ("braille.display", "off", "No braille", "Braille yok"),
    ("braille.table", "", "Automatic", "Otomatik"),
    ("braille.input_table", "", "Automatic", "Otomatik"),
    ("braille.show_messages", "timeout", "Use timeout", "Zaman aşımını kullan"),
    ("braille.show_messages", "indefinitely", "Show indefinitely", "Süresiz olarak göster"),
    ("braille.show_messages", "off", "Disabled", "Devre dışı"),
    ("braille.tether", "auto", "automatically", "otomatik olarak"),
    ("braille.tether", "focus", "to focus", "sistem odağı"),
    ("braille.tether", "review", "to review", "inceleme imleci"),
    ("braille.text_wrap", "word", "At word boundaries", "Sözcük sınırlarında"),
    ("braille.text_wrap", "off", "Off", "Kapalı"),
    ("braille.focus_context", "changed", "Fill display for context changes", "Bağlam değişimleri için ekranı doldur"),
    ("braille.focus_context", "fill", "Always fill display", "Her zaman ekranı doldur"),
    ("braille.focus_context", "scroll", "Only when scrolling back", "Sadece geri kaydırırken"),
];
