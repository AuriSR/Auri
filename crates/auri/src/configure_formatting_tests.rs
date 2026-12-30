//! The settings of line indentation as the settings window gets them:
//! NVDA's order in its "Pages and spacing", what each requires, and what
//! the state owner is given.

use super::*;

#[tokio::test]
async fn line_indentation_has_nvdas_settings_in_nvdas_order() {
    let f = fixture("line-indentation", Some("[general]\nlanguage = \"tr\"\n"));
    let d: ConfigDescription = f.call("config.describe", Json::Null).await;
    let setting = |key: &str| d.settings.iter().find(|s| s.key == key).unwrap_or_else(|| panic!("{key}")).clone();
    let formatting: Vec<&str> = d.settings.iter().filter(|s| s.category == "formatting").map(|s| s.key.as_str()).collect();
    let at = formatting.iter().position(|k| *k == "formatting.pages").expect("pages");
    assert_eq!(
        formatting[at..at + 8],
        [
            "formatting.pages",
            "formatting.line_numbers",
            "formatting.line_indentation",
            "formatting.ignore_blank_lines",
            "formatting.indent_tone_duration",
            "formatting.paragraph_indentation",
            "formatting.line_spacing",
            "formatting.alignment",
        ],
        "NVDA's pages and spacing"
    );
    let mode = setting("formatting.line_indentation");
    assert_eq!((mode.kind.as_str(), mode.value.clone(), mode.label.as_str()), ("choice", json!("off"), "Satır girintilerinin bildirimi"));
    let labels: Vec<&str> = mode.choices.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["Kapalı", "Konuşma", "Ses çalarak", "Konuşarak ve Ses çalarak"]);
    let duration = setting("formatting.indent_tone_duration");
    assert_eq!((duration.kind.as_str(), duration.min, duration.max, duration.value.clone()), ("integer", Some(10), Some(2000), json!(40)));
    assert_eq!(setting("formatting.ignore_blank_lines").value, json!(false));
    // Ignoring blank lines needs indentation reported at all, the duration its tones.
    assert_eq!(setting("formatting.ignore_blank_lines").requires, vec![("formatting.line_indentation".to_string(), json!({"not": "off"}))]);
    assert_eq!(duration.requires, vec![("formatting.line_indentation".to_string(), json!(["tones", "speech-and-tones"]))]);
    assert!(mode.requires.is_empty() && setting("formatting.line_numbers").requires.is_empty());
}

#[tokio::test]
async fn line_indentation_set_in_the_window_is_in_force_and_kept() {
    let f = fixture("line-indentation-set", None);
    let done: ConfigSetResult = f
        .call(
            "config.set",
            json!({"values": {"formatting.line_indentation": "speech-and-tones", "formatting.ignore_blank_lines": true, "formatting.indent_tone_duration": 100}}),
        )
        .await;
    assert!(done.applied && done.saved, "{done:?}");
    let told = f.core.lock().unwrap().last().expect("the state owner is told").formatting.clone();
    assert_eq!(
        (told.line_indentation, told.ignore_blank_lines, told.indent_tone_duration),
        (auri_control::LineIndentation::SpeechAndTones, true, 100)
    );
    assert!(f.file().contains("line_indentation = \"speech-and-tones\""), "{}", f.file());
    assert!(f.file().contains("indent_tone_duration = 100"), "{}", f.file());
    // NVDA's limits: 10 to 2000 ms, and only its four ways.
    let refused: ConfigSetResult = f.call("config.set", json!({"values": {"formatting.indent_tone_duration": 5}})).await;
    assert!(!refused.applied, "{refused:?}");
    let refused: ConfigSetResult = f.call("config.set", json!({"values": {"formatting.line_indentation": "loud"}})).await;
    assert!(!refused.applied, "{refused:?}");
    assert_eq!(f.core.lock().unwrap().last().unwrap().formatting.indent_tone_duration, 100);
}

#[tokio::test]
async fn the_commands_of_line_indentation_are_on_the_input_gestures_page_without_keys() {
    let f = fixture("line-indentation-commands", Some("[general]\nlanguage = \"tr\"\n"));
    let (mut all, mut categories, mut offset) = (Vec::new(), Vec::new(), 0);
    loop {
        let piece: auri_protocol::KeymapDescription = f.call("keymap.describe", json!({"offset": offset})).await;
        all.extend(piece.commands);
        categories.extend(piece.categories);
        match piece.next {
            Some(next) => offset = next,
            None => break,
        }
    }
    assert!(categories.iter().any(|c| c.id == "document-formatting" && c.label == "Belge biçimlendirme"), "NVDA's category");
    let command = |id: &str| all.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("{id}")).clone();
    let cycle = command("formatting.cycle-line-indentation");
    assert_eq!((cycle.category.as_str(), cycle.listed), ("document-formatting", true));
    assert_eq!(cycle.description, "Satır girintilerinin bildirim seçenekleri arasında geçiş yapar");
    let toggle = command("formatting.toggle-ignore-blank-lines");
    assert_eq!((toggle.category.as_str(), toggle.listed), ("document-formatting", true));
    assert_eq!(toggle.description, "Satır girintilerinin bildiriminde boş satırların yok sayılması ayarını açar/kapatır");
    // As NVDA's: no key of their own.
    let keys: KeymapPreviewResult = f.call("keymap.preview", json!({"entries": []})).await;
    assert!(!keys.bindings.is_empty());
    assert!(
        keys.bindings.iter().all(|b| !b.command.starts_with("formatting.")),
        "{:?}",
        keys.bindings.iter().filter(|b| b.command.starts_with("formatting.")).collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn groups_of_settings_that_do_nothing_in_a_wayland_session_say_so() {
    let mut f = fixture("wayland-groups", None);
    let group = |d: &ConfigDescription, key: &str| d.settings.iter().find(|s| s.key == key).unwrap_or_else(|| panic!("{key}")).group.clone();
    let d: ConfigDescription = f.call("config.describe", Json::Null).await;
    assert_eq!(group(&d, "mouse.tracking"), "Mouse");
    f.configure.missing = vec!["screen_curtain.", "visual_highlight."];
    let d: ConfigDescription = f.call("config.describe", Json::Null).await;
    assert_eq!(group(&d, "mouse.tracking"), "Mouse", "this desktop tells of the pointer");
    assert_eq!(group(&d, "screen_curtain.enabled"), "Screen Curtain (not available in a Wayland session)");
    assert_eq!(group(&d, "visual_highlight.focus"), "Visual Highlight (not available in a Wayland session)");
    assert_eq!(group(&d, "ocr.language"), "OCR");
}
