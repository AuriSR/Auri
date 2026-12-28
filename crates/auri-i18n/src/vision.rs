//! The settings of NVDA's Visual Highlight, in its Vision category: NVDA's
//! labels and its Turkish catalog.

use crate::settings::Words;

const fn words(key: &'static str, label: &'static str) -> Words {
    Words { key, category: "vision", label }
}

pub(crate) const SETTINGS: &[Words] = &[
    words("visual_highlight.enabled", "Enable Highlighting"),
    words("visual_highlight.focus", "Highlight system focus"),
    words("visual_highlight.navigator", "Highlight navigator object"),
    words("visual_highlight.browse_mode", "Highlight browse mode cursor"),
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
