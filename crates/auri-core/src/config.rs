//! The settings the core is started with, and their defaults.

use super::*;

#[derive(Clone, Debug)]
pub struct CoreConfig {
    /// A repeated focus-gained event for the focused object within this window is a duplicate.
    pub duplicate_window: Duration,
    /// How often an unreadable focus target is read again before re-resolving.
    pub unreadable_retries: u32,
    pub retry_delay: Duration,
    /// How long a window activation waits for its focus event before the window is presented by itself.
    pub window_grace: Duration,
    /// Minimum time between "not responding" notices for one application.
    pub unresponsive_notice_interval: Duration,
    pub settings: Settings,
    /// The language of what Auri says by itself: messages, role and state words, character names.
    pub language: auri_i18n::Language,
    /// How the progress of progress bars in the application the user is in is reported.
    pub progress_bars: auri_control::ProgressOutput,
    /// New text in a terminal and the live regions of a page are said (NVDA's dynamic content changes).
    pub dynamic_content: bool,
    /// Programs that draw the terminal's screen themselves are read by what they show.
    pub terminal_programs: bool,
    /// The name of a key that types no character is said as it is pressed (NVDA's command keys).
    pub speak_command_keys: bool,
    /// A letter goes to the item it begins, in lists whose application does not do that.
    pub first_letter: bool,
    /// A sound for a word typed that is misspelt (NVDA's), where spelling errors are told at all.
    pub misspelt_sound: bool,
    /// A key pressed again within this is pressed twice (a display's key; the keyboard counts its own).
    pub multiple_press_timeout: Duration,
    /// Read a page from its top when it has finished loading.
    pub read_on_load: bool,
    /// The Auri Cursor goes to the object that gets the focus (NVDA's "Follow system focus").
    pub review_follow_focus: bool,
    /// The Auri Cursor goes to the caret when it moves (NVDA's "Follow system caret").
    pub review_follow_caret: bool,
    /// The Auri Cursor goes to the object under the mouse pointer (NVDA's "Follow mouse cursor").
    pub review_follow_mouse: bool,
    /// Object navigation passes over what is there for layout only (NVDA's "Simple review mode").
    pub review_simple: bool,
    /// How browse mode works.
    pub browse: auri_control::BrowseSettings,
    pub braille: auri_control::BrailleSettings,
    /// What is said as the mouse moves.
    pub mouse: auri_control::MouseSettings,
    /// The Screen Curtain: whether the screen is black from the start, and how it is made so.
    pub screen_curtain: auri_control::ScreenCurtainSettings,
    /// NVDA's Visual Highlight: what is framed on the screen.
    pub visual_highlight: auri_control::HighlightSettings,
    /// NVDA's Windows OCR settings, for Tesseract.
    pub ocr: auri_control::OcrSettings,
    /// How formulas are said, shown and copied.
    pub math: auri_control::MathSettings,
    /// Speech stopped by a game controller.
    pub controller: auri_control::ControllerSettings,
    /// The Resource Monitor.
    pub resources: auri_control::ResourceSettings,
    /// What is said of documents.
    pub formatting: auri_control::FormattingSettings,
    /// How Auri speaks, as the speech queue was told it.
    pub speech: auri_speech::SpeechSettings,
    /// When the sound of other programs is made lower (NVDA's audio ducking).
    pub audio_ducking: auri_control::AudioDucking,
    /// Speak "Auri ready" and "Auri exiting".
    pub announce_lifecycle: bool,
    /// The key that quits Auri asks what is to be done (NVDA's "Show exit options when exiting NVDA").
    pub exit_options: bool,
    /// How long after the Auri modifier is released a window's report of
    /// regaining focus is still attributed to the modifier.
    pub modifier_grace: Duration,
    /// Speak each character as it is typed.
    pub echo_characters: bool,
    /// Speak each word when it is finished.
    pub echo_words: bool,
    /// How a character that is spelled is told (NVDA's voice settings).
    pub spelling: auri_control::Spelling,
    /// How what was said is kept and copied.
    pub said: auri_control::SaidSettings,
    /// How long a window reported as left may be entered again, or receive
    /// focus, before Auri believes that the user left it.
    pub leave_grace: Duration,
    /// How long the exit announcement may take before the speech backend is closed.
    pub exit_grace: Duration,
    /// The session is one of Wayland. The pointer cannot be followed there,
    /// and Auri can use it only where the platform says so
    /// ([`Provider::has_pointer`]); on X11 it always can.
    pub wayland: bool,
    /// No key ever reaches Auri: the login screen of a Wayland desktop
    /// (see `login_screen.rs`).
    pub keyless: bool,
    /// Another session is in front as Auri starts ([`HostNews::InFront`] tells when that changes).
    pub away: bool,
    /// The desktop is kept from going idle while Auri reads on by itself
    /// (NVDA's "Prevent display from turning off during say all").
    pub keep_display_on: bool,
    /// Messages spoken once after start-up (for example, applications found to be inaccessible).
    pub startup_notices: Vec<String>,
    /// Messages spoken once after start-up that a key press must not silence:
    /// what the person at the computer has to know (that programs may listen
    /// in, for one). Spoken before the others.
    pub must_hear_notices: Vec<String>,
}

impl<P: Provider> Core<P> {
    /// Work by these settings from now on. Everything is read where it is
    /// used, so the next thing Auri says already follows them; the words of
    /// roles and states are fetched anew when the language changed.
    pub(super) fn configure(&mut self, new: auri_control::CoreSettings) {
        self.addons_tell(auri_control::addon_wire::event::CONFIGURED, || Some(auri_control::addon_wire::Event::Configured));
        if let Some(language) = auri_i18n::Language::from_code(&new.language).filter(|l| *l != self.cfg.language) {
            self.cfg.language = language;
            self.lexicon = Lexicon::new(language);
        }
        self.cfg.announce_lifecycle = new.announce_lifecycle;
        self.cfg.exit_options = new.exit_options;
        self.cfg.keep_display_on = new.keep_display_on;
        self.cfg.progress_bars = new.progress_bars;
        self.cfg.dynamic_content = new.dynamic_content;
        self.cfg.terminal_programs = new.terminal_programs;
        self.cfg.speak_command_keys = new.speak_command_keys;
        self.cfg.first_letter = new.first_letter;
        self.cfg.misspelt_sound = new.misspelt_sound;
        self.cfg.multiple_press_timeout = Duration::from_millis(u64::from(new.multiple_press_timeout));
        self.cfg.read_on_load = new.read_on_load;
        self.cfg.settings = Settings { position: new.position, description: new.description, context: new.context, shortcut: new.shortcut };
        self.cfg.echo_characters = new.echo_characters;
        self.cfg.echo_words = new.echo_words;
        self.cfg.spelling = new.spelling;
        self.cfg.said = new.said;
        self.said_configured();
        self.cfg.review_follow_focus = new.review_follow_focus;
        self.cfg.review_follow_caret = new.review_follow_caret;
        self.cfg.review_follow_mouse = new.review_follow_mouse;
        self.cfg.mouse = new.mouse;
        self.cfg.screen_curtain = new.screen_curtain;
        self.cfg.visual_highlight = new.visual_highlight;
        if std::mem::replace(&mut self.cfg.ocr, new.ocr.clone()).auto_refresh != new.ocr.auto_refresh {
            self.recognition_configured();
        }
        if std::mem::replace(&mut self.cfg.controller, new.controller) != new.controller {
            self.controllers_configured();
        }
        self.cfg.resources = new.resources;
        self.cfg.math = new.math;
        self.cfg.review_simple = new.review_simple;
        self.cfg.browse = new.browse;
        self.cfg.formatting = new.formatting;
        self.cfg.speech = new.speech;
        if std::mem::replace(&mut self.cfg.audio_ducking, new.audio_ducking) != new.audio_ducking {
            self.ducking_configured();
        }
        self.cfg.braille = new.braille;
        self.braille_configured();
        // What was laid out of the piece the reading is in is laid out anew.
        self.browse.stale = true;
        // Said only when the keyboard was started anew or stopped: keys
        // captured anew end "released" and "lost", keys switched off do not.
        match new.keyboard {
            Some(true) if self.input.is_some() => self.keyboard = "on",
            Some(false) if self.keyboard == "on" => self.keyboard = "off",
            _ => {}
        }
        if new.announce_reset {
            self.say_result(&self.msg(Message::ConfigurationReset), None);
        }
    }

    /// A command changed the setting `key` to `value`, which is in force
    /// already: it is written to the configuration file, as NVDA keeps what
    /// its commands switch in its configuration.
    pub(super) fn keep_setting(&self, key: &'static str, value: auri_control::SettingValue) {
        if let Some(save) = &self.save {
            save(key, value);
        }
    }
}

impl Default for CoreConfig {
    fn default() -> Self {
        CoreConfig {
            duplicate_window: Duration::from_millis(150),
            unreadable_retries: 3,
            retry_delay: Duration::from_millis(40),
            window_grace: Duration::from_millis(250),
            unresponsive_notice_interval: Duration::from_secs(5),
            settings: Settings::default(),
            language: auri_i18n::Language::English,
            progress_bars: auri_control::ProgressOutput::Speak,
            dynamic_content: true,
            terminal_programs: true,
            speak_command_keys: false,
            first_letter: true,
            misspelt_sound: true,
            multiple_press_timeout: Duration::from_millis(500),
            read_on_load: true,
            review_follow_focus: true,
            review_follow_caret: true,
            review_follow_mouse: false,
            review_simple: true,
            browse: auri_control::BrowseSettings::default(),
            braille: auri_control::BrailleSettings::default(),
            mouse: auri_control::MouseSettings::default(),
            screen_curtain: auri_control::ScreenCurtainSettings::default(),
            visual_highlight: auri_control::HighlightSettings::default(),
            ocr: auri_control::OcrSettings::default(),
            math: auri_control::MathSettings::default(),
            controller: auri_control::ControllerSettings::default(),
            resources: auri_control::ResourceSettings::default(),
            formatting: auri_control::FormattingSettings::default(),
            speech: auri_speech::SpeechSettings::default(),
            audio_ducking: auri_control::AudioDucking::None,
            announce_lifecycle: true,
            exit_options: true,
            modifier_grace: Duration::from_millis(400),
            echo_characters: true,
            echo_words: false,
            spelling: auri_control::Spelling::default(),
            said: auri_control::SaidSettings::default(),
            leave_grace: Duration::from_millis(150),
            exit_grace: Duration::from_millis(1500),
            wayland: false,
            keyless: false,
            away: false,
            keep_display_on: true,
            startup_notices: Vec::new(),
            must_hear_notices: Vec::new(),
        }
    }
}
