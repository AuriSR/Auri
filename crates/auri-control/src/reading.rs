//! How pages and braille are read: NVDA's Browse Mode and Braille
//! settings.

/// How browse mode works: NVDA's Browse Mode settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowseSettings {
    /// The most characters on one line of a page.
    pub max_line_length: usize,
    /// The lines Page Up and Page Down move by.
    pub lines_per_page: usize,
    /// Links and controls are read in the line they are in on screen; off,
    /// each is a line of its own.
    pub screen_layout: bool,
    /// A page that is entered or loaded is in browse mode; off, in focus mode.
    pub on_page_load: bool,
    /// Tables that only lay the page out are tables to the reader.
    pub layout_tables: bool,
    /// Focus mode follows the focus.
    pub focus_mode_on_focus_change: bool,
    /// Focus mode is switched on when the reading is moved onto a field.
    pub focus_mode_on_caret_move: bool,
    /// A sound, not words, tells that the mode changed.
    pub mode_sounds: bool,
    /// Keys that are no command are kept from the page.
    pub trap_keys: bool,
    /// The texts looked for are kept until Auri exits.
    pub find_history: bool,
    /// What is selected in browse mode is selected in the page too (NVDA's native selection mode).
    pub native_selection: bool,
}

impl Default for BrowseSettings {
    fn default() -> Self {
        BrowseSettings {
            max_line_length: 100,
            lines_per_page: 25,
            screen_layout: true,
            on_page_load: true,
            layout_tables: false,
            focus_mode_on_focus_change: true,
            focus_mode_on_caret_move: false,
            mode_sounds: true,
            trap_keys: true,
            find_history: true,
            native_selection: false,
        }
    }
}

/// How braille works: NVDA's Braille settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrailleSettings {
    /// A display BRLTTY drives is used whenever there is one.
    pub enabled: bool,
    /// The liblouis table; `None`: the table of Auri's language.
    pub table: Option<String>,
    /// The liblouis table what is typed on the display is read in (NVDA's input table); `None`: the table of Auri's language.
    pub input_table: Option<String>,
    /// The word at the cursor is shown in computer braille.
    pub expand_at_cursor: bool,
    /// The display shows what Auri says, not what the cursors are on.
    pub speech_output: bool,
    pub show_cursor: bool,
    /// How long the cursor is shown, and then not, in milliseconds; `None`: it stays.
    pub cursor_blink: Option<u16>,
    /// The dots of the cursor while the display follows the focus.
    pub focus_cursor: u8,
    /// The same while it follows the Auri Cursor.
    pub review_cursor: u8,
    pub messages: BrailleMessages,
    /// How many seconds a message is shown for, also while messages are shown otherwise.
    pub message_seconds: u8,
    pub tether: BrailleTether,
    /// When a routing key that moves the Auri Cursor takes the caret along.
    pub routing_moves_caret: RoutingMovesCaret,
    /// What is shown is the paragraph at the cursor, not the line.
    pub by_paragraph: bool,
    /// Shown at the start of a paragraph then.
    pub paragraph_marker: &'static str,
    pub focus_context: FocusContext,
    /// The display's keys that pan stop speech, as its other keys do.
    pub interrupt_speech: bool,
    /// The selected text is marked with dots 7 and 8.
    pub show_selection: bool,
    /// The character a routing key goes to is said.
    pub speak_on_routing: bool,
    /// The line or paragraph the display's keys go to is said.
    pub speak_on_navigating: bool,
    /// How fast the display scrolls by itself, in cells a second.
    pub auto_scroll_rate: u8,
    pub text_wrap: TextWrap,
    /// Characters that are another way of writing letters are shown as those letters.
    pub unicode_normalization: bool,
    pub formatting_display: FormattingDisplay,
    /// Marks tell where misspelled text and grammar errors start and end.
    pub spelling_errors: bool,
    /// What a page announces by itself is shown as a message.
    pub live_regions: bool,
}

impl Default for BrailleSettings {
    fn default() -> Self {
        BrailleSettings {
            enabled: true,
            table: None,
            input_table: None,
            expand_at_cursor: true,
            speech_output: false,
            show_cursor: true,
            cursor_blink: Some(500),
            focus_cursor: 0xC0,
            review_cursor: 0x80,
            messages: BrailleMessages::Timeout(4),
            message_seconds: 4,
            tether: BrailleTether::Auto,
            routing_moves_caret: RoutingMovesCaret::Never,
            by_paragraph: false,
            paragraph_marker: "",
            focus_context: FocusContext::Changed,
            interrupt_speech: true,
            show_selection: true,
            speak_on_routing: false,
            speak_on_navigating: false,
            auto_scroll_rate: 10,
            text_wrap: TextWrap::Word,
            unicode_normalization: false,
            formatting_display: FormattingDisplay::Off,
            spelling_errors: false,
            live_regions: true,
        }
    }
}

/// The slowest and the fastest the display scrolls by itself, in cells a second.
pub const AUTO_SCROLL_RATES: std::ops::RangeInclusive<u8> = 1..=20;

/// Whether the display ends in a word (NVDA's "Text wrap").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextWrap {
    /// Every cell is used.
    Off,
    /// Every cell is used, and a row that ends in a word shows it with dots 7 and 8 in its last cell.
    Mark,
    /// A row ends after the last word that fits.
    #[default]
    Word,
    /// Or after the last syllable, which is shown as with `Mark`.
    Syllable,
}

/// How bold, italic, underlined and struck-through text is shown (NVDA's "Formatting display").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FormattingDisplay {
    #[default]
    Off,
    /// With the signs of the braille table, which has none for struck-through text.
    Liblouis,
    /// With marks where it starts and ends.
    Tags,
}

/// When a routing key over the line of the Auri Cursor takes the caret along
/// (NVDA's "Move system caret when routing review cursor").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoutingMovesCaret {
    #[default]
    Never,
    /// While the display follows whichever cursor moved last.
    Automatically,
    Always,
}

/// The dots of a cursor, by the value of its setting.
pub fn cursor_dots(shape: &str) -> u8 {
    match shape {
        "dot_8" => 0x80,
        "all_dots" => 0xFF,
        _ => 0xC0,
    }
}

/// How Auri's messages are shown in braille (NVDA's "Show messages").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrailleMessages {
    Off,
    /// For this many seconds.
    Timeout(u8),
    /// Until a key is pressed.
    Indefinitely,
}

/// What the display follows (NVDA's "Tether Braille").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BrailleTether {
    /// Whichever moved last: the focus and the caret, or the Auri Cursor.
    #[default]
    Auto,
    Focus,
    Review,
}

impl BrailleTether {
    /// The value of the setting.
    pub fn key(self) -> &'static str {
        match self {
            BrailleTether::Auto => "auto",
            BrailleTether::Focus => "focus",
            BrailleTether::Review => "review",
        }
    }

    /// From the value of the setting; an unknown one is automatic.
    pub fn from_key(key: &str) -> BrailleTether {
        match key {
            "focus" => BrailleTether::Focus,
            "review" => BrailleTether::Review,
            _ => BrailleTether::Auto,
        }
    }

    /// The next one, in the order of NVDA's command (NVDA+Control+T): automatically, to focus, to review.
    pub fn next(self) -> BrailleTether {
        match self {
            BrailleTether::Auto => BrailleTether::Focus,
            BrailleTether::Focus => BrailleTether::Review,
            BrailleTether::Review => BrailleTether::Auto,
        }
    }
}

/// What is shown before the focus (NVDA's "Focus context presentation").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FocusContext {
    /// The containers that changed, the display filled back as far as the first of them.
    #[default]
    Changed,
    /// As many containers as fit.
    Fill,
    /// None, until the display is scrolled back.
    Scroll,
}

/// How a character that is spelled is told: NVDA's voice settings for
/// capitals, for what Unicode normalization changed, and its delayed
/// character descriptions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spelling {
    /// By how much the pitch of the voice changes for a capital, of NVDA's
    /// scale of 0 to 100 (its "Capital pitch change percentage"); 0: not at all.
    pub capital_pitch_change: i8,
    /// "cap" is said before a capital.
    pub say_cap: bool,
    /// A beep is played for a capital.
    pub beep_for_capitals: bool,
    /// "normalized" is said after a character that is said as Unicode normalization made it.
    pub report_normalized: bool,
    /// The word that stands for a letter is said a second after the cursor moved onto it.
    pub delayed_descriptions: bool,
}

impl Default for Spelling {
    /// NVDA's defaults.
    fn default() -> Self {
        Spelling { capital_pitch_change: 30, say_cap: false, beep_for_capitals: false, report_normalized: true, delayed_descriptions: false }
    }
}
