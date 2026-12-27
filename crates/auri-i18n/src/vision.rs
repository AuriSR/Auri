//! The settings of NVDA's Visual Highlight, in its Vision category: NVDA's
//! labels and its Turkish catalog.

use crate::settings::Words;

const fn words(key: &'static str, english: &'static str, turkish: &'static str, description: &'static str) -> Words {
    Words { key, category: "vision", label: (english, turkish), description }
}

pub(crate) const SETTINGS: &[Words] = &[
    words(
        "visual_highlight.enabled",
        "Enable Highlighting",
        "Vurgulamayı Etkinleştir",
        "Odağın, nesne sunucusunun ve tarama kipi imlecinin çevresine ekranda çerçeve çizilip çizilmeyeceği (görsel vurgu; X11 oturumunda).",
    ),
    words(
        "visual_highlight.focus",
        "Highlight system focus",
        "Sistem odağını vurgula",
        "Odaktaki nesnenin çerçevelenip çerçevelenmeyeceği: kesikli mavi; aynı zamanda nesne sunucusuysa düz mavi.",
    ),
    words(
        "visual_highlight.navigator",
        "Highlight navigator object",
        "Nesne sunucusunu vurgula",
        "Nesne sunucusunun çerçevelenip çerçevelenmeyeceği: düz pembe.",
    ),
    words(
        "visual_highlight.browse_mode",
        "Highlight browse mode cursor",
        "Tarama kipi imlecini vurgula",
        "Tarama kipi imlecinin çerçevelenip çerçevelenmeyeceği: sarı.",
    ),
];

#[cfg(test)]
mod tests {
    use crate::Language::Turkish;
    use crate::{setting_category, setting_category_name, setting_label};

    #[test]
    fn the_visual_highlight_is_of_vision_in_nvda_s_words() {
        assert_eq!(setting_label(Turkish, "visual_highlight.navigator"), "Nesne sunucusunu vurgula");
        assert_eq!(setting_category("visual_highlight.enabled"), "vision");
        assert_eq!(setting_category_name(Turkish, "vision"), "Görsellik ve OCR");
    }
}
