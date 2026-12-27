//! The words of NVDA's Browse Mode settings, with the labels of its
//! Turkish catalog.

use crate::settings::{words, Words};

pub(crate) const SETTINGS: &[Words] = &[
    words(
        "browse.max_line_length",
        "browse",
        "Maximum number of characters on one line",
        "Satır başına Maksimum karakter sayısı",
        "Tarama kipinde bir satırdaki en fazla karakter sayısı; daha uzun bir satır bir sözcük sonunda bölünür.",
    ),
    words(
        "browse.lines_per_page",
        "browse",
        "Number of lines per page",
        "Sayfa başına satır sayısı",
        "Tarama kipinde Page Up ve Page Down tuşlarının kaç satır gideceği.",
    ),
    words(
        "browse.screen_layout",
        "browse",
        "Use screen layout (when supported)",
        "(Destekleniyorsa) ekran düzenini kullan",
        "Bağlantıların ve kontrollerin ekranda bulundukları satırda okunup okunmayacağı. Kapalıyken her biri ayrı bir satırdır.",
    ),
    words(
        "browse.on_page_load",
        "browse",
        "Enable browse mode on page load",
        "Sayfa yüklendiğinde tarama kipini etkinleştir",
        "Girilen veya yüklenen bir sayfanın tarama kipinde olup olmayacağı. Kapalıyken odak kipinde başlar.",
    ),
    words(
        "browse.layout_tables",
        "browse",
        "Include layout tables",
        "Düzen tablolarını göster",
        "Sayfanın yalnızca yerleşim için kullandığı tabloların tablo tuşlarına, T tuşuna ve söylenenlere dahil edilip edilmeyeceği.",
    ),
    words(
        "browse.focus_mode_on_focus_change",
        "browse",
        "Automatic focus mode for focus changes",
        "Odak değiştiğinde otomatik olarak odak kipine geç",
        "Odak bir kontrole gelince veya oradan ayrılınca odak kipinin kendiliğinden açılıp kapanıp kapanmayacağı.",
    ),
    words(
        "browse.focus_mode_on_caret_move",
        "browse",
        "Automatic focus mode for caret movement",
        "Sistem düzenleme imleci hareket ettiğinde otomatik olarak Odak kipine geç",
        "Okuma ok tuşlarıyla yazı yazılan bir kontrole getirildiğinde odak kipinin açılıp açılmayacağı.",
    ),
    words(
        "browse.mode_sounds",
        "browse",
        "Audio indication of focus and browse modes",
        "Odak kipi ile tarama kipi arasındaki geçişi ses çalarak bildir",
        "Tarama kipine veya odak kipine geçildiğinin söz yerine bir sesle bildirilip bildirilmeyeceği.",
    ),
    words(
        "browse.trap_keys",
        "browse",
        "Trap all non-command gestures from reaching the document",
        "Komut tuşu olmayan tuşların belgeye ulaşmasını engelle",
        "Tarama kipinde komut olmayan tuşların sayfaya ulaşmasının engellenip engellenmeyeceği. Kapalıyken sayfaya ulaşırlar.",
    ),
    words(
        "browse.find_history",
        "browse",
        "Keep search history",
        "Arama geçmişini sakla",
        "Aranan metinlerin Auri kapanana kadar yeniden seçilmek üzere saklanıp saklanmayacağı.",
    ),
    words(
        "browse.native_selection",
        "browse",
        "Native selection mode",
        "Yerel seçim kipi",
        "Tarama kipinde seçilenin sayfanın kendisinde de seçilip seçilmeyeceği; seçim orada gösterilir ve kopyalama onu oradan alır.",
    ),
    words(
        "formatting.clickable",
        "formatting",
        "Clickable",
        "Tıklanabilir",
        "Sayfada tıklanınca bir şey yapan bir ögenin tıklanabilir olduğunun söylenip söylenmeyeceği.",
    ),
    words(
        "formatting.table_headers",
        "formatting",
        "Headers",
        "başlıklar",
        "Bir tablo hücresine gelindiğinde hangi başlıkların söyleneceği: satırının ve sütununun, satırının, sütununun ya da hiçbiri.",
    ),
    words(
        "formatting.cell_coordinates",
        "formatting",
        "Cell coordinates",
        "Hücre koordinatları",
        "Bir tablo hücresine gelindiğinde satırının ve sütununun söylenip söylenmeyeceği.",
    ),
    words(
        "formatting.revisions",
        "formatting",
        "Editor revisions",
        "Editör düzenlemeleri",
        "Bir sayfanın eklenmiş veya silinmiş olarak işaretlediği metnin öyle olduğunun söylenip söylenmeyeceği.",
    ),
    words(
        "formatting.highlight",
        "formatting",
        "Highlighted (marked) text",
        "Vurgulanan (işaretlenmiş) metin",
        "Bir sayfanın vurguladığı (işaretlediği) metnin öyle olduğunun söylenip söylenmeyeceği.",
    ),
];
