//! What each part of Auri is started or set up with, from the settings:
//! speech, the core, browse mode, the keyboard.

use super::*;

/// How Auri is to be spoken, from the settings. A value that means "as the
/// speech server is set up" is not sent at all. With it goes how each other
/// synthesizer is to speak where it has to stand in for the one that is set.
pub fn speech_settings(s: &Settings) -> SpeechSettings {
    let stand_ins = auri_speech::Synthesizer::ALL.into_iter().filter_map(|other| super::synthesizer::as_stand_in(s, other));
    SpeechSettings { stand_ins: stand_ins.map(|s| of_the_one_set(&s)).collect(), ..of_the_one_set(s) }
}

/// What to ask the synthesizer to speak in where neither a language nor a
/// voice is set: Auri's own language. Not where that is English, which Auri
/// also speaks when it knows nothing of the user's language: the speech
/// server then speaks as it is set up.
fn own_language(s: &Settings) -> Option<String> {
    let language = crate::settings::language(s);
    (s.speech_voice.is_none() && language != auri_i18n::Language::English).then(|| language.tag())
}

fn of_the_one_set(s: &Settings) -> SpeechSettings {
    SpeechSettings {
        synthesizer: auri_speech::Synthesizer::from_key(&s.speech_synthesizer),
        output_module: s.speech_module.clone(),
        language: s.speech_language.clone().or_else(|| own_language(s)),
        voice: s.speech_voice.clone(),
        variant: s.speech_variant.clone(),
        rate: Some(s.speech_rate).filter(|r| *r != 0),
        pitch: Some(s.speech_pitch).filter(|p| *p != 0),
        volume: Some(s.speech_volume).filter(|v| *v != 100),
        rate_boost: s.speech_rate_boost,
        inflection: Some(s.speech_inflection).filter(|i| *i != auri_speech::NVDA_INFLECTION),
        eloquence: eloquence_settings(&s.eloquence),
        // Auri says the symbols itself (NVDA's symbol level): the speech server says none.
        punctuation: Some("none".into()),
        auto_language: s.speech_auto_language,
        auto_dialect: s.speech_auto_dialect,
        stand_ins: Vec::new(),
    }
}

fn eloquence_settings(e: &auri_config::EloquenceSettings) -> auri_speech::EloquenceSettings {
    auri_speech::EloquenceSettings {
        head_size: e.head_size,
        roughness: e.roughness,
        breathiness: e.breathiness,
        abbreviations: e.expand_abbreviations,
        phrase_prediction: e.phrase_prediction,
        shorten_pauses: match e.shorten_pauses.as_str() {
            "never" => auri_speech::ShortenPauses::Never,
            "always" => auri_speech::ShortenPauses::Always,
            _ => auri_speech::ShortenPauses::AtEnd,
        },
        voice_tags: e.voice_tags,
        sample_rate: e.sample_rate,
    }
}

/// What the state owner works by, from the settings.
pub fn core_settings(s: &Settings) -> CoreSettings {
    CoreSettings {
        language: crate::settings::language(s).code().to_string(),
        announce_lifecycle: s.announce_start_and_exit,
        exit_options: s.show_exit_options,
        keep_display_on: s.keep_display_on,
        progress_bars: auri_control::ProgressOutput::from_key(&s.progress_bar_output),
        dynamic_content: s.dynamic_content,
        terminal_programs: s.terminal_programs,
        speak_command_keys: s.speak_command_keys,
        first_letter: s.first_letter,
        misspelt_sound: s.alert_for_spelling_errors,
        multiple_press_timeout: s.multiple_press_timeout,
        read_on_load: s.read_pages_on_load,
        context: s.context,
        position: s.position,
        description: s.description,
        shortcut: s.shortcut_keys,
        echo_characters: matches!(s.echo, auri_config::Echo::Characters | auri_config::Echo::Both),
        echo_words: matches!(s.echo, auri_config::Echo::Words | auri_config::Echo::Both),
        spelling: crate::pronounce::spelling(s),
        said: said_settings(s),
        review_follow_focus: s.review_follow_focus,
        review_follow_caret: s.review_follow_caret,
        review_follow_mouse: s.review_follow_mouse,
        review_simple: s.review_simple,
        browse: browse_settings(s),
        formatting: formatting_settings(s),
        braille: braille_settings(s),
        mouse: mouse_settings(s),
        screen_curtain: screen_curtain_settings(s),
        visual_highlight: highlight_settings(s),
        ocr: ocr_settings(s),
        math: math_settings(s),
        controller: controller_settings(s),
        resources: resource_settings(s),
        speech: speech_settings(s),
        audio_ducking: auri_control::AudioDucking::from_key(&s.speech_audio_ducking),
        keyboard: None,
        announce_reset: false,
    }
}

/// How what Auri said is kept and copied, from the settings.
pub fn said_settings(s: &Settings) -> auri_control::SaidSettings {
    auri_control::SaidSettings {
        kept: usize::from(s.speech_announcements_kept),
        after_copying: auri_control::AfterCopying::from_key(&s.speech_after_copying),
        trim_start: s.speech_trim_start_when_copying,
        trim_end: s.speech_trim_end_when_copying,
    }
}

/// How browse mode works, from the settings.
pub fn browse_settings(s: &Settings) -> auri_control::BrowseSettings {
    auri_control::BrowseSettings {
        max_line_length: usize::from(s.browse_max_line_length),
        lines_per_page: usize::from(s.browse_lines_per_page),
        screen_layout: s.browse_screen_layout,
        on_page_load: s.browse_on_page_load,
        layout_tables: s.browse_layout_tables,
        focus_mode_on_focus_change: s.browse_focus_mode_on_focus_change,
        focus_mode_on_caret_move: s.browse_focus_mode_on_caret_move,
        mode_sounds: s.browse_mode_sounds,
        trap_keys: s.browse_trap_keys,
        find_history: s.browse_find_history,
        native_selection: s.browse_native_selection,
    }
}

pub fn layout_of(s: &Settings) -> Layout {
    Layout::parse(&s.layout).unwrap_or_default()
}

/// The keys of the commands, from the settings and the user's shortcuts:
/// those of the layout, and whether the keys that are no command in browse
/// mode are kept from the page.
pub fn bindings_of(s: &Settings, user: &[UserBinding]) -> Bindings {
    effective(layout_of(s), user).trapping(s.browse_trap_keys)
}

/// What the keyboard backend is started with, from the settings and the user's shortcuts.
pub fn keyboard_setup(s: &Settings, user: &[UserBinding]) -> Setup {
    Setup { auri_keys: s.auri_keys.clone(), bindings: bindings_of(s, user), double_press: Duration::from_millis(u64::from(s.multiple_press_timeout)) }
}
