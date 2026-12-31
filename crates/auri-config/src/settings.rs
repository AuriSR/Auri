//! The settings as the rest of Auri reads them: typed, complete, valid.

use crate::schema::{specs, Value};
use crate::sections::{AgentSettings, BrailleSettings, EloquenceSettings, MathSettings, MouseSettings, OcrSettings, RemoteSettings, ResourceMonitorSettings, ScreenCurtainSettings, VisualHighlightSettings};
use auri_i18n::Language;
use std::collections::BTreeMap;

#[path = "settings_from.rs"]
mod from;

/// What is spoken while typing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Echo {
    Characters,
    Words,
    Both,
    None,
}

/// Every setting, with a valid value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// The language of Auri's own messages; `None` is that of the session.
    pub language: Option<Language>,
    /// Quitting Auri asks what is to be done.
    pub show_exit_options: bool,
    pub announce_start_and_exit: bool,
    /// Where the log of debug mode is saved; `None`: in Auri's own folder.
    pub debug_log_folder: Option<String>,
    /// The desktop is kept from going idle while Auri reads on by itself.
    pub keep_display_on: bool,
    /// NVDA's speech viewer is shown when Auri starts.
    pub speech_viewer_at_startup: bool,
    /// NVDA's automatic check for updates, and its notice of one that waits as Auri starts.
    pub update_auto_check: bool,
    pub update_startup_notification: bool,
    /// `speech_dispatcher`, or a synthesizer Auri runs itself: `espeak` or `eloquence`.
    pub speech_synthesizer: String,
    pub speech_module: Option<String>,
    pub speech_language: Option<String>,
    pub speech_rate: i8,
    /// eSpeak NG speaks up to three times as fast (NVDA's rate boost).
    pub speech_rate_boost: bool,
    /// A voice of the output module, by the name the speech server gives it.
    pub speech_voice: Option<String>,
    /// The variant the voice is spoken in, by the name the speech server gives it.
    pub speech_variant: Option<String>,
    pub speech_pitch: i8,
    /// How much eSpeak NG's pitch rises and falls, 0 to 100 (NVDA's inflection).
    pub speech_inflection: u8,
    pub speech_volume: i8,
    /// NVDA's symbol level: `none`, `some`, `most` or `all`.
    pub speech_symbol_level: String,
    /// Symbols in the voice's language, else in Auri's own (NVDA's "Trust voice's language").
    pub speech_trust_voice_language: bool,
    /// NVDA's extra symbol dictionaries in force: `cldr` (the Unicode Consortium's names, emoji among them).
    pub speech_symbol_dictionaries: Vec<String>,
    /// NVDA's Unicode normalization of what is spoken.
    pub speech_unicode_normalization: bool,
    /// "normalized" after a character spelled as normalization made it.
    pub speech_report_normalized: bool,
    /// By how much the pitch changes for a capital that is spelled, -100 to 100 (NVDA's capital pitch change).
    pub speech_capital_pitch_change: i8,
    /// "cap" before a capital that is spelled.
    pub speech_say_cap_for_capitals: bool,
    /// A beep for a capital that is spelled.
    pub speech_beep_for_capitals: bool,
    /// The word of a letter a second after the cursor moves onto it.
    pub speech_delayed_character_descriptions: bool,
    /// How many of the things Auri said are kept to go back through.
    pub speech_announcements_kept: u16,
    /// `nothing`, `beep`, `speak` or `both`: what tells that one of them was copied.
    pub speech_after_copying: String,
    /// Blanks at the start, and at the end, of what is copied are left out.
    pub speech_trim_start_when_copying: bool,
    pub speech_trim_end_when_copying: bool,
    /// What a page says in another language is spoken by a voice of it.
    pub speech_auto_language: bool,
    /// Another dialect of the voice's own language counts as another language.
    pub speech_auto_dialect: bool,
    /// NVDA's audio ducking mode: `none`, `outputting` or `always`.
    pub speech_audio_ducking: String,
    /// The output Auri's own speech and sounds play through; `None`: the desktop's.
    pub speech_output_device: Option<String>,
    /// What only Eloquence has.
    pub eloquence: EloquenceSettings,
    /// What each synthesizer that does not speak now is given when it is chosen again, by the setting that keeps it.
    pub speech_kept: BTreeMap<&'static str, Vec<String>>,
    pub keyboard_enabled: bool,
    pub auri_keys: Vec<String>,
    /// `desktop` or `laptop`.
    pub layout: String,
    pub echo: Echo,
    /// The longest gap, in milliseconds, between presses that count as repeated.
    pub multiple_press_timeout: u16,
    /// The name of a key that types no character is said as it is pressed (NVDA's command keys).
    pub speak_command_keys: bool,
    pub first_letter: bool,
    /// A sound is played for a word typed that is misspelt.
    pub alert_for_spelling_errors: bool,
    /// `off`, `buttons` or `buttons_and_sticks`: what of a game controller stops speech.
    pub controller_speech_interrupt: String,
    /// How far, in percent, a stick is pushed before it stops speech.
    pub controller_dead_zone: u8,
    pub context: bool,
    pub position: bool,
    pub description: bool,
    /// Say the key that operates an object after it.
    pub shortcut_keys: bool,
    /// How progress bars are reported: "off", "speak", "beep", "both" (NVDA's progress bar output).
    pub progress_bar_output: String,
    /// New text in a terminal and the live regions of a page are said (NVDA's "Report dynamic content changes").
    pub dynamic_content: bool,
    /// Programs that draw the terminal's screen themselves are read by what they show.
    pub terminal_programs: bool,
    /// Read a web page from its top when it has finished loading.
    pub read_pages_on_load: bool,
    /// The Auri Cursor goes to the object that gets the focus (NVDA's "Follow system focus").
    pub review_follow_focus: bool,
    /// The Auri Cursor goes to the caret when it moves (NVDA's "Follow system caret").
    pub review_follow_caret: bool,
    /// The Auri Cursor goes to the object under the mouse pointer (NVDA's "Follow mouse cursor").
    pub review_follow_mouse: bool,
    /// Object navigation passes over objects there for layout only (NVDA's "Simple review mode").
    pub review_simple: bool,
    /// The most characters on one line of a page in browse mode.
    pub browse_max_line_length: u16,
    /// The lines Page Up and Page Down move by in browse mode.
    pub browse_lines_per_page: u16,
    /// Links and controls are read in the line they are in on screen.
    pub browse_screen_layout: bool,
    /// A page that is entered or loaded is in browse mode.
    pub browse_on_page_load: bool,
    /// Tables that only lay the page out are tables to the reader.
    pub browse_layout_tables: bool,
    /// Focus mode follows the focus.
    pub browse_focus_mode_on_focus_change: bool,
    /// Focus mode is switched on when the reading comes to a field.
    pub browse_focus_mode_on_caret_move: bool,
    /// A sound tells that the mode changed.
    pub browse_mode_sounds: bool,
    /// Keys that are no command in browse mode are kept from the page.
    pub browse_trap_keys: bool,
    /// The texts looked for are kept.
    pub browse_find_history: bool,
    /// What is selected in browse mode is selected in the page too.
    pub browse_native_selection: bool,
    /// An element of a page that does something when it is clicked is said to be clickable.
    pub formatting_clickable: bool,
    /// Which headers of a table are said: "rows-and-columns", "rows", "columns", "off".
    pub formatting_table_headers: String,
    /// The row and column of a cell are said.
    pub formatting_cell_coordinates: bool,
    /// Text marked as inserted or deleted is said to be so.
    pub formatting_revisions: bool,
    /// Text a page highlights is said to be so.
    pub formatting_highlight: bool,
    /// Whether the name of the font is said where it changes, as the caret moves through text being edited, and by the command that reports formatting.
    pub formatting_font_name: bool,
    /// Whether the size of the font is said where it changes, as the caret moves through text being edited.
    pub formatting_font_size: bool,
    /// Whether bold, italic, underlined and struck-through text is said to be so where that changes, as the caret moves through text being edited.
    pub formatting_font_attributes: bool,
    /// Whether superscript and subscript text is said to be so where that changes, as the caret moves through text being edited.
    pub formatting_superscripts: bool,
    /// Whether the colors of text are said where they change, as the caret moves through text being edited.
    pub formatting_colors: bool,
    /// Whether the style of a paragraph (Heading 1, Body Text) is said where it changes, as the caret moves through text being edited.
    pub formatting_style: bool,
    /// Whether text the spelling checker marks as misspelled is said to be so, as the caret comes to it in text being edited.
    pub formatting_spelling_errors: bool,
    /// Whether the alignment of a paragraph is said where it changes, as the caret moves through text being edited.
    pub formatting_alignment: bool,
    /// Whether the line spacing of a paragraph is said where it changes, as the caret moves through text being edited.
    pub formatting_line_spacing: bool,
    /// Whether the indentation of a paragraph is said where it changes, as the caret moves through text being edited.
    pub formatting_paragraph_indentation: bool,
    /// Whether the page is said when the caret comes to another page of an office document.
    pub formatting_pages: bool,
    /// Whether the number of the line on its page is said as the caret moves through an office document.
    pub formatting_line_numbers: bool,
    /// How the indentation of a line is reported: "off", "speech", "tones", "speech-and-tones".
    pub formatting_line_indentation: String,
    /// Blank lines are passed over when line indentation is reported.
    pub formatting_ignore_blank_lines: bool,
    /// How long the tone of line indentation lasts, in milliseconds (10 to 2000).
    pub formatting_indent_tone_duration: u16,
    /// Whether a link in text being edited is said to be one where the caret comes to it.
    pub formatting_links: bool,
    /// Whether a comment in a document, and a comment on a cell of a spreadsheet, is said to be there.
    pub formatting_comments: bool,
    /// Whether formatting that changes inside a line is said where it changes when the line is read, not only where the caret is.
    pub formatting_after_cursor: bool,
    /// Whether all of the row (the cells of it that are on screen) is read when a cell of another row of a spreadsheet is come to, as Orca reads it.
    pub tables_spreadsheet_row: bool,
    /// Whether all of what is selected in a spreadsheet is said whenever the selection changes, instead of what was added to it or taken from it.
    pub tables_spreadsheet_range: bool,
    /// Whether the misspelled word a spelling checker's window shows is also spelled letter by letter.
    pub spelling_spell_error: bool,
    /// Whether the suggestion a spelling checker's window chose is also spelled letter by letter.
    pub spelling_spell_suggestion: bool,
    /// Whether the sentence the misspelled word is in is said after the word.
    pub spelling_present_context: bool,
    pub remote: RemoteSettings,
    pub agent: AgentSettings,
    pub braille: BrailleSettings,
    pub mouse: MouseSettings,
    pub screen_curtain: ScreenCurtainSettings,
    pub visual_highlight: VisualHighlightSettings,
    pub ocr: OcrSettings,
    pub math: MathSettings,
    pub resource_monitor: ResourceMonitorSettings,
}

/// How the settings that keep a synthesizer's voice settings begin: the synthesizer's name follows.
pub(crate) const KEPT: &str = "speech.kept_";

impl Default for Settings {
    fn default() -> Self {
        Settings::from_values(&defaults())
    }
}

/// The default of every setting, by key.
pub(crate) fn defaults() -> BTreeMap<&'static str, Value> {
    specs().iter().map(|s| (s.key, s.default_value())).collect()
}

impl Settings {
    /// The value of the setting `key`, as the schema types it. `Unset` for a
    /// key the schema does not have.
    pub fn value(&self, key: &str) -> Value {
        let text = |t: &str| Value::Text(t.to_string());
        let optional = |t: &Option<String>| t.as_deref().map_or(Value::Unset, text);
        match key {
            "general.language" => text(self.language.map_or(auri_i18n::SESSION, Language::code)),
            "general.show_exit_options" => Value::Bool(self.show_exit_options),
            "general.announce_start_and_exit" => Value::Bool(self.announce_start_and_exit),
            "general.debug_log_folder" => optional(&self.debug_log_folder),
            "general.keep_display_on" => Value::Bool(self.keep_display_on),
            "speech_viewer.show_at_startup" => Value::Bool(self.speech_viewer_at_startup),
            "update.auto_check" => Value::Bool(self.update_auto_check),
            "update.startup_notification" => Value::Bool(self.update_startup_notification),
            "speech.synthesizer" => text(&self.speech_synthesizer),
            "speech.module" => optional(&self.speech_module),
            "speech.language" => optional(&self.speech_language),
            "speech.rate" => Value::Integer(i64::from(self.speech_rate)),
            "speech.rate_boost" => Value::Bool(self.speech_rate_boost),
            "speech.voice" => optional(&self.speech_voice),
            "speech.variant" => optional(&self.speech_variant),
            "speech.pitch" => Value::Integer(i64::from(self.speech_pitch)),
            "speech.inflection" => Value::Integer(i64::from(self.speech_inflection)),
            "speech.volume" => Value::Integer(i64::from(self.speech_volume)),
            "speech.symbol_level" => text(&self.speech_symbol_level),
            "speech.trust_voice_language" => Value::Bool(self.speech_trust_voice_language),
            "speech.symbol_dictionaries" => Value::List(self.speech_symbol_dictionaries.clone()),
            "speech.unicode_normalization" => Value::Bool(self.speech_unicode_normalization),
            "speech.report_normalized_for_character_navigation" => Value::Bool(self.speech_report_normalized),
            "speech.capital_pitch_change" => Value::Integer(i64::from(self.speech_capital_pitch_change)),
            "speech.say_cap_for_capitals" => Value::Bool(self.speech_say_cap_for_capitals),
            "speech.beep_for_capitals" => Value::Bool(self.speech_beep_for_capitals),
            "speech.delayed_character_descriptions" => Value::Bool(self.speech_delayed_character_descriptions),
            "speech.announcements_kept" => Value::Integer(i64::from(self.speech_announcements_kept)),
            "speech.after_copying" => text(&self.speech_after_copying),
            "speech.trim_start_when_copying" => Value::Bool(self.speech_trim_start_when_copying),
            "speech.trim_end_when_copying" => Value::Bool(self.speech_trim_end_when_copying),
            "speech.auto_language" => Value::Bool(self.speech_auto_language),
            "speech.auto_dialect" => Value::Bool(self.speech_auto_dialect),
            "speech.audio_ducking" => text(&self.speech_audio_ducking),
            "speech.output_device" => optional(&self.speech_output_device),
            key if key.starts_with(KEPT) => self.speech_kept.get(key).map_or(Value::Unset, |kept| Value::List(kept.clone())),
            "keyboard.multiple_press_timeout" => Value::Integer(i64::from(self.multiple_press_timeout)),
            "keyboard.speak_command_keys" => Value::Bool(self.speak_command_keys),
            "keyboard.first_letter_navigation" => Value::Bool(self.first_letter),
            "keyboard.alert_for_spelling_errors" => Value::Bool(self.alert_for_spelling_errors),
            "keyboard.controller_speech_interrupt" => text(&self.controller_speech_interrupt),
            "keyboard.controller_dead_zone" => Value::Integer(i64::from(self.controller_dead_zone)),
            "keyboard.enabled" => Value::Bool(self.keyboard_enabled),
            "keyboard.auri_keys" => Value::List(self.auri_keys.clone()),
            "keyboard.layout" => text(&self.layout),
            "keyboard.echo" => text(match self.echo {
                Echo::Characters => "characters",
                Echo::Words => "words",
                Echo::Both => "both",
                Echo::None => "none",
            }),
            "presentation.context" => Value::Bool(self.context),
            "presentation.position" => Value::Bool(self.position),
            "presentation.description" => Value::Bool(self.description),
            "presentation.shortcut_keys" => Value::Bool(self.shortcut_keys),
            "presentation.progress_bar_output" => text(&self.progress_bar_output),
            "presentation.dynamic_content" => Value::Bool(self.dynamic_content),
            "presentation.terminal_programs" => Value::Bool(self.terminal_programs),
            "presentation.read_pages_on_load" => Value::Bool(self.read_pages_on_load),
            "review.follow_focus" => Value::Bool(self.review_follow_focus),
            "review.follow_caret" => Value::Bool(self.review_follow_caret),
            "review.follow_mouse" => Value::Bool(self.review_follow_mouse),
            "review.simple_review_mode" => Value::Bool(self.review_simple),
            "browse.max_line_length" => Value::Integer(i64::from(self.browse_max_line_length)),
            "browse.lines_per_page" => Value::Integer(i64::from(self.browse_lines_per_page)),
            "browse.screen_layout" => Value::Bool(self.browse_screen_layout),
            "browse.on_page_load" => Value::Bool(self.browse_on_page_load),
            "browse.layout_tables" => Value::Bool(self.browse_layout_tables),
            "browse.focus_mode_on_focus_change" => Value::Bool(self.browse_focus_mode_on_focus_change),
            "browse.focus_mode_on_caret_move" => Value::Bool(self.browse_focus_mode_on_caret_move),
            "browse.mode_sounds" => Value::Bool(self.browse_mode_sounds),
            "browse.trap_keys" => Value::Bool(self.browse_trap_keys),
            "browse.find_history" => Value::Bool(self.browse_find_history),
            "browse.native_selection" => Value::Bool(self.browse_native_selection),
            "formatting.clickable" => Value::Bool(self.formatting_clickable),
            "formatting.table_headers" => text(&self.formatting_table_headers),
            "formatting.cell_coordinates" => Value::Bool(self.formatting_cell_coordinates),
            "formatting.revisions" => Value::Bool(self.formatting_revisions),
            "formatting.highlight" => Value::Bool(self.formatting_highlight),
            "formatting.font_name" => Value::Bool(self.formatting_font_name),
            "formatting.font_size" => Value::Bool(self.formatting_font_size),
            "formatting.font_attributes" => Value::Bool(self.formatting_font_attributes),
            "formatting.superscripts" => Value::Bool(self.formatting_superscripts),
            "formatting.colors" => Value::Bool(self.formatting_colors),
            "formatting.style" => Value::Bool(self.formatting_style),
            "formatting.spelling_errors" => Value::Bool(self.formatting_spelling_errors),
            "formatting.alignment" => Value::Bool(self.formatting_alignment),
            "formatting.line_spacing" => Value::Bool(self.formatting_line_spacing),
            "formatting.paragraph_indentation" => Value::Bool(self.formatting_paragraph_indentation),
            "formatting.pages" => Value::Bool(self.formatting_pages),
            "formatting.line_numbers" => Value::Bool(self.formatting_line_numbers),
            "formatting.line_indentation" => text(&self.formatting_line_indentation),
            "formatting.ignore_blank_lines" => Value::Bool(self.formatting_ignore_blank_lines),
            "formatting.indent_tone_duration" => Value::Integer(i64::from(self.formatting_indent_tone_duration)),
            "formatting.links" => Value::Bool(self.formatting_links),
            "formatting.comments" => Value::Bool(self.formatting_comments),
            "formatting.after_cursor" => Value::Bool(self.formatting_after_cursor),
            "tables.spreadsheet_row" => Value::Bool(self.tables_spreadsheet_row),
            "tables.spreadsheet_range" => Value::Bool(self.tables_spreadsheet_range),
            "spelling.spell_error" => Value::Bool(self.spelling_spell_error),
            "spelling.spell_suggestion" => Value::Bool(self.spelling_spell_suggestion),
            "spelling.present_context" => Value::Bool(self.spelling_present_context),
            "remote.enabled" => Value::Bool(self.remote.enabled),
            "remote.confirm_disconnect_as_follower" => Value::Bool(self.remote.confirm_disconnect_as_follower),
            "remote.mute_on_local_control" => Value::Bool(self.remote.mute_on_local_control),
            "remote.autoconnect" => Value::Bool(self.remote.autoconnect),
            "remote.mode" => text(&self.remote.mode),
            "remote.server" => text(&self.remote.server),
            "remote.host" => optional(&self.remote.host),
            "remote.port" => Value::Integer(i64::from(self.remote.port)),
            "remote.key" => optional(&self.remote.key),
            key if key.starts_with("agent.") => self.agent.value(key),
            "braille.display" => text(&self.braille.display),
            "braille.table" => optional(&self.braille.table),
            "braille.input_table" => optional(&self.braille.input_table),
            "braille.expand_at_cursor" => Value::Bool(self.braille.expand_at_cursor),
            "braille.mode" => text(&self.braille.mode),
            "braille.show_cursor" => Value::Bool(self.braille.show_cursor),
            "braille.cursor_blink" => Value::Bool(self.braille.cursor_blink),
            "braille.cursor_blink_rate" => Value::Integer(i64::from(self.braille.cursor_blink_rate)),
            "braille.cursor_shape_focus" => text(&self.braille.cursor_shape_focus),
            "braille.cursor_shape_review" => text(&self.braille.cursor_shape_review),
            "braille.show_messages" => text(&self.braille.show_messages),
            "braille.message_timeout" => Value::Integer(i64::from(self.braille.message_timeout)),
            "braille.tether" => text(&self.braille.tether),
            "braille.routing_moves_caret" => text(&self.braille.routing_moves_caret),
            "braille.read_by_paragraph" => Value::Bool(self.braille.read_by_paragraph),
            "braille.paragraph_start_marker" => text(&self.braille.paragraph_start_marker),
            "braille.focus_context" => text(&self.braille.focus_context),
            "braille.interrupt_speech" => Value::Bool(self.braille.interrupt_speech),
            "braille.show_selection" => Value::Bool(self.braille.show_selection),
            "braille.speak_on_routing" => Value::Bool(self.braille.speak_on_routing),
            "braille.speak_on_navigating" => Value::Bool(self.braille.speak_on_navigating),
            "braille.auto_scroll_rate" => Value::Integer(i64::from(self.braille.auto_scroll_rate)),
            "braille.text_wrap" => text(&self.braille.text_wrap),
            "braille.unicode_normalization" => Value::Bool(self.braille.unicode_normalization),
            "braille.formatting_display" => text(&self.braille.formatting_display),
            "braille.spelling_errors" => Value::Bool(self.braille.spelling_errors),
            "braille.live_regions" => Value::Bool(self.braille.live_regions),
            "mouse.report_shape" => Value::Bool(self.mouse.report_shape),
            "mouse.tracking" => Value::Bool(self.mouse.tracking),
            "mouse.text_unit" => text(&self.mouse.text_unit),
            "mouse.report_object" => Value::Bool(self.mouse.report_object),
            "mouse.ignore_injected" => Value::Bool(self.mouse.ignore_injected),
            "screen_curtain.enabled" => Value::Bool(self.screen_curtain.enabled),
            "screen_curtain.warn_on_load" => Value::Bool(self.screen_curtain.warn_on_load),
            "screen_curtain.play_toggle_sounds" => Value::Bool(self.screen_curtain.play_toggle_sounds),
            "visual_highlight.enabled" => Value::Bool(self.visual_highlight.enabled),
            "visual_highlight.focus" => Value::Bool(self.visual_highlight.focus),
            "visual_highlight.navigator" => Value::Bool(self.visual_highlight.navigator),
            "visual_highlight.browse_mode" => Value::Bool(self.visual_highlight.browse_mode),
            "ocr.language" if self.ocr.language.is_empty() => Value::Unset,
            "ocr.language" => text(&self.ocr.language),
            "ocr.auto_refresh" => Value::Bool(self.ocr.auto_refresh),
            "ocr.auto_say_all" => Value::Bool(self.ocr.auto_say_all),
            _ if key.starts_with("math.") => self.math.value(key),
            "resource_monitor.lock_layer" => text(&self.resource_monitor.lock_layer),
            "resource_monitor.temperature_unit" => text(&self.resource_monitor.temperature_unit),
            "resource_monitor.wifi_notices" => text(&self.resource_monitor.wifi_notices),
            "resource_monitor.size_notation" => text(&self.resource_monitor.size_notation),
            _ => self.eloquence.value(key).unwrap_or(Value::Unset),
        }
    }

    /// The settings with the settings in `changes` set to the values given
    /// there, which must have been validated. A key the schema does not have
    /// changes nothing.
    pub fn with(&self, changes: &[(&'static str, Value)]) -> Settings {
        let mut values: BTreeMap<&'static str, Value> = specs().iter().map(|s| (s.key, self.value(s.key))).collect();
        for (key, value) in changes {
            if values.contains_key(key) {
                values.insert(key, value.clone());
            }
        }
        Settings::from_values(&values)
    }
}
