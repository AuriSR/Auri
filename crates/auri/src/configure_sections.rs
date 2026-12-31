//! How braille, the mouse and the Screen Curtain work, from the settings.

use auri_config::Settings;

/// How braille works, from the settings.
pub fn braille_settings(s: &Settings) -> auri_control::BrailleSettings {
    let b = &s.braille;
    auri_control::BrailleSettings {
        enabled: b.display != "off",
        table: b.table.clone(),
        input_table: b.input_table.clone(),
        expand_at_cursor: b.expand_at_cursor,
        speech_output: b.mode == "speech_output",
        show_cursor: b.show_cursor,
        cursor_blink: b.cursor_blink.then_some(b.cursor_blink_rate),
        focus_cursor: auri_control::cursor_dots(&b.cursor_shape_focus),
        review_cursor: auri_control::cursor_dots(&b.cursor_shape_review),
        messages: match b.show_messages.as_str() {
            "off" => auri_control::BrailleMessages::Off,
            "indefinitely" => auri_control::BrailleMessages::Indefinitely,
            _ => auri_control::BrailleMessages::Timeout(b.message_timeout),
        },
        message_seconds: b.message_timeout,
        tether: auri_control::BrailleTether::from_key(&b.tether),
        routing_moves_caret: match b.routing_moves_caret.as_str() {
            "automatic" => auri_control::RoutingMovesCaret::Automatically,
            "always" => auri_control::RoutingMovesCaret::Always,
            _ => auri_control::RoutingMovesCaret::Never,
        },
        by_paragraph: b.read_by_paragraph,
        paragraph_marker: match b.paragraph_start_marker.as_str() {
            "space" => " ",
            "pilcrow" => "¶",
            _ => "",
        },
        focus_context: match b.focus_context.as_str() {
            "fill" => auri_control::FocusContext::Fill,
            "scroll" => auri_control::FocusContext::Scroll,
            _ => auri_control::FocusContext::Changed,
        },
        interrupt_speech: b.interrupt_speech,
        show_selection: b.show_selection,
        speak_on_routing: b.speak_on_routing,
        speak_on_navigating: b.speak_on_navigating,
        auto_scroll_rate: b.auto_scroll_rate,
        text_wrap: match b.text_wrap.as_str() {
            "off" => auri_control::TextWrap::Off,
            "mark" => auri_control::TextWrap::Mark,
            "syllable" => auri_control::TextWrap::Syllable,
            _ => auri_control::TextWrap::Word,
        },
        unicode_normalization: b.unicode_normalization,
        formatting_display: match b.formatting_display.as_str() {
            "liblouis" => auri_control::FormattingDisplay::Liblouis,
            "tags" => auri_control::FormattingDisplay::Tags,
            _ => auri_control::FormattingDisplay::Off,
        },
        spelling_errors: b.spelling_errors,
        live_regions: b.live_regions,
    }
}

/// How the mouse is followed, from the settings.
pub fn mouse_settings(s: &Settings) -> auri_control::MouseSettings {
    let m = &s.mouse;
    auri_control::MouseSettings {
        report_shape: m.report_shape,
        tracking: m.tracking,
        text_unit: auri_control::MouseTextUnit::from_key(&m.text_unit),
        report_object: m.report_object,
        ignore_injected: m.ignore_injected,
    }
}

/// What of a game controller stops speech, from the settings.
pub fn controller_settings(s: &Settings) -> auri_control::ControllerSettings {
    let mode = match s.controller_speech_interrupt.as_str() {
        "buttons" => auri_control::ControllerInterrupt::Buttons,
        "buttons_and_sticks" => auri_control::ControllerInterrupt::ButtonsAndSticks,
        _ => auri_control::ControllerInterrupt::Off,
    };
    auri_control::ControllerSettings { mode, dead_zone: s.controller_dead_zone }
}

/// The Resource Monitor's, from the settings.
pub fn resource_settings(s: &Settings) -> auri_control::ResourceSettings {
    let monitor = &s.resource_monitor;
    auri_control::ResourceSettings {
        lock_at_once: monitor.lock_layer != "repeatedly",
        fahrenheit: monitor.temperature_unit == "fahrenheit",
        wifi_notices: auri_control::WifiNotices::from_key(&monitor.wifi_notices),
        size_notation: monitor.size_notation.clone(),
    }
}

/// What NVDA's Visual Highlight frames, from the settings.
pub fn highlight_settings(s: &Settings) -> auri_control::HighlightSettings {
    let h = &s.visual_highlight;
    auri_control::HighlightSettings { enabled: h.enabled, focus: h.focus, navigator: h.navigator, browse_mode: h.browse_mode }
}

/// How formulas are said, shown and copied, from the settings.
pub fn math_settings(s: &Settings) -> auri_control::MathSettings {
    let m = &s.math;
    auri_control::MathSettings {
        language: m.language.clone(),
        speech_style: m.speech_style.clone(),
        speech_verbosity: m.speech_verbosity.clone(),
        navigation_mode: m.navigation_mode.clone(),
        navigation_verbosity: m.navigation_verbosity.clone(),
        auto_zoom_out: m.auto_zoom_out,
        copy_as: m.copy_as.clone(),
        braille_code: m.braille_code.clone(),
    }
}

/// How OCR works, from the settings.
pub fn ocr_settings(s: &Settings) -> auri_control::OcrSettings {
    auri_control::OcrSettings { language: s.ocr.language.clone(), auto_refresh: s.ocr.auto_refresh, auto_say_all: s.ocr.auto_say_all }
}

/// How the Screen Curtain works, from the settings.
pub fn screen_curtain_settings(s: &Settings) -> auri_control::ScreenCurtainSettings {
    let c = &s.screen_curtain;
    auri_control::ScreenCurtainSettings { enabled: c.enabled, warn_on_load: c.warn_on_load, play_toggle_sounds: c.play_toggle_sounds }
}
