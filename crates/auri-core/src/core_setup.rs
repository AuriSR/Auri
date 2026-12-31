//! The state owner made, and what it is given before it runs: the control server, the
//! input layer, the keys of browse mode, passing a key on, the clipboard,
//! the interface, the sounds, keeping settings, the configuration profiles
//! and the guardian.

use super::*;

impl<P: Provider> Core<P> {
    pub fn new(
        provider: Arc<P>,
        queue: Arc<EventQueue>,
        speech: SpeechHandle,
        speech_events: mpsc::UnboundedReceiver<SpeechEvent>,
        cfg: CoreConfig,
    ) -> Self {
        let login = login_screen::LoginScreen::new(cfg.away);
        Core {
            provider,
            queue,
            speech,
            speech_events,
            log: OutputLog::shared(2000),
            lexicon: Lexicon::new(cfg.language),
            review: review::Review::default(),
            braille: braille::Braille::default(),
            mouse: mouse::Mouse::default(),
            touch: None,
            pronounce_app: None,
            profiles: profile_switch::Switch::default(),
            cfg,
            tracker: Tracker::default(),
            pending_window: None,
            leaving: None,
            unresponsive_noticed: HashMap::new(),
            last_announcement: None,
            announced_together: Vec::new(),
            keys_unannounced: 0,
            last_alert: None,
            browse: browse::Browse::default(),
            layer: None,
            typed: Default::default(),
            typed_keys: Default::default(),
            pass: None,
            last_cell: None,
            row_reading: None,
            dialog_text: None,
            dialog_said: None,
            disconnected: false,
            first_look: None,
            awaited: None,
            focus_untold: None,
            pending_alert: None,
            last_appeared: None,
            last_progress: None,
            last_progress_beep: None,
            announcements: 0,
            input: None,
            heartbeat: None,
            last_said: None,
            said: Default::default(),
            symbol_level: None,
            capital_beeps: None,
            described: Default::default(),
            misspelt: Default::default(),
            marked: Vec::new(),
            commands_run: 0,
            modifier_spans: VecDeque::new(),
            text: None,
            terminal: None,
            prompts: HashMap::new(),
            sights: HashMap::new(),
            terminal_tables: Default::default(),
            terminal_quiet: Default::default(),
            last_key: None,
            say_all: None,
            clipboard: None,
            typing: None,
            display_keys: Default::default(),
            reading_on: None,
            pointer_at: None,
            screen_size: None,
            reading_was_on: false,
            interface: None,
            exit_asked: None,
            restart: None,
            open_address: None,
            speech_viewer: Default::default(),
            sounds: None,
            save: None,
            control: None,
            windows: false,
            remote: None,
            remote_outputs: None,
            agent: None,
            agent_asks: None,
            agent_application: None,
            host: None,
            host_news: None,
            plugged_in: None,
            shown_message: None,
            notifications: Default::default(),
            ducking: None,
            key_named: toggles::KeyNamed::default(),
            curtain: curtain::CurtainState::default(),
            highlight: highlight::HighlightState::default(),
            recognition: recognition::RecognitionState::default(),
            resources: Default::default(),
            by_letter: Default::default(),
            math: math::MathState::default(),
            secure: false,
            barriers: Vec::new(),
            waiters: Vec::new(),
            last_activity: (Tick::now(), Activity::Start),
            speech_in_flight: SpeechInFlight::default(),
            started: Instant::now(),
            keyboard: "off",
            window_title: None,
            plain_window: None,
            plain_wine: None,
            accessible_since: None,
            change_said: None,
            change_before: None,
            speech_mode: speech_ring::SpeechMode::default(),
            on_demand: false,
            ring: speech_ring::Ring::default(),
            asleep: std::collections::HashSet::new(),
            reported_focus: None,
            input_help: None,
            helping: false,
            lock: lock::Lock::default(),
            login,
            office: office::Office::default(),
            indent: line_indent::IndentState::default(),
            addons: Default::default(),
        }
    }

    /// Answer requests from the control server.
    pub fn with_control(mut self, requests: mpsc::Receiver<CoreRequest>) -> Self {
        self.control = Some(requests);
        self.windows = true;
        self
    }

    /// Answer requests from within Auri alone (a synthesizer that could not
    /// start), where there is no control server: no window of Auri's can
    /// be reached then.
    pub fn with_requests(mut self, requests: mpsc::Receiver<CoreRequest>) -> Self {
        self.control = Some(requests);
        self.windows = false;
        self
    }

    /// Accept commands from an input layer.
    pub fn with_input(mut self, input: mpsc::UnboundedReceiver<UserInput>) -> Self {
        self.input = Some(input);
        self.keyboard = "on";
        self
    }

    /// Give browse mode its keys: the function is told which groups of plain
    /// keys (letters, arrows, Tab, Escape) are Auri's from now on, a bit for
    /// each (see [`layers`]). Without it browse mode still follows the
    /// focus, and its commands can be run by name.
    pub fn with_layers(mut self, switch: impl Fn(u32) + Send + Sync + 'static) -> Self {
        self.layer = Some(Box::new(switch));
        self
    }

    /// Give browse mode a way to pass a key on to the application, which
    /// it does as the Windows screen reader does (the context menu key,
    /// Tab past the last element). It must not wait for the key to go.
    pub fn with_key_passing(mut self, pass: impl Fn(KeyPass) + Send + Sync + 'static) -> Self {
        self.pass = Some(Box::new(pass));
        self
    }

    /// Tell `on` when Auri starts reading on by itself (say all of a
    /// document, a text, a row of a table) and when it stops, for keeping
    /// the desktop from going idle meanwhile, as NVDA keeps the display on.
    /// It must not wait.
    pub fn with_reading_on(mut self, on: impl Fn(bool) + Send + Sync + 'static) -> Self {
        self.reading_on = Some(Box::new(on));
        self
    }

    /// Give the Auri Cursor a way to ask where the pointer is on the screen,
    /// to start there. It must answer at once; `None`
    /// where the session tells only of moves (Wayland).
    pub fn with_pointer_position(mut self, at: impl Fn() -> Option<(i32, i32)> + Send + Sync + 'static) -> Self {
        self.pointer_at = Some(Box::new(at));
        self
    }

    /// Give the reports of locations the size of the screen. It must answer
    /// at once; `None` where the session does not tell (Wayland).
    pub fn with_screen_size(mut self, size: impl Fn() -> Option<(i32, i32)> + Send + Sync + 'static) -> Self {
        self.screen_size = Some(Box::new(size));
        self
    }

    /// Give the copy commands a clipboard. The function returns false when it could not take it.
    pub fn with_clipboard(mut self, set: impl Fn(&str) -> bool + Send + Sync + 'static) -> Self {
        self.clipboard = Some(Box::new(set));
        self
    }

    /// Give Auri a way to open an address (of a page, of mail) with the
    /// program the desktop has for it: where a link of an office document
    /// leads. The function returns false when it could not start it.
    pub fn with_addresses(mut self, open: impl Fn(&str) -> bool + Send + Sync + 'static) -> Self {
        self.open_address = Some(Box::new(open));
        self
    }

    /// The commands the braille display's keys run, shared with whoever sets
    /// them from the user's shortcuts (NVDA's keys when it is not given).
    pub fn with_display_keys(mut self, keys: auri_braille::DisplayKeys) -> Self {
        self.display_keys = keys;
        self
    }

    /// Give braille input the keyboard's typing: the function types text or
    /// presses a key as the keyboard would, and returns false when it could
    /// not (a character on no key of the layout).
    pub fn with_typing(mut self, typing: impl Fn(Typing) -> bool + Send + Sync + 'static) -> Self {
        self.typing = Some(Box::new(typing));
        self
    }

    /// Give the commands that open Auri's menu and windows a way to start
    /// the interface, which is a program of its own. The function is told
    /// which window is wanted and returns false when it could not start it.
    /// It must not wait for the window.
    pub fn with_interface(mut self, open: impl Fn(&str) -> bool + Send + Sync + 'static) -> Self {
        self.interface = Some(Box::new(open));
        self
    }

    /// NVDA's speech viewer, for the control server its window asks: the
    /// state owner turns it on and off, and tells it of the lock screen.
    pub fn speech_viewer(&self) -> auri_control::SpeechViewer {
        self.speech_viewer.clone()
    }

    /// Give the cues a way to be heard: the function plays one without
    /// waiting, and returns false when it cannot be heard (there is no audio
    /// output). A cue that is not heard is said in its words.
    pub fn with_sounds(mut self, play: impl Fn(Cue) -> bool + Send + Sync + 'static) -> Self {
        self.sounds = Some(Box::new(play));
        self
    }

    /// Give the commands that change a setting (Auri+V, the layout tables
    /// switch) a way to keep it: the function writes the new value to the
    /// configuration file without waiting for it. The change is in force
    /// before it is called.
    pub fn with_saving(mut self, save: impl Fn(&'static str, auri_control::SettingValue) + Send + Sync + 'static) -> Self {
        self.save = Some(Box::new(save));
        self
    }

    /// Give the state owner NVDA's configuration profiles: it tells them when
    /// the focus comes to another application and when a say all starts and
    /// ends, and works by the settings they give back before it speaks.
    /// Without them it works by the settings it is configured with, as before.
    pub fn with_profiles(mut self, profiles: Arc<dyn auri_control::Profiles>) -> Self {
        self.profiles.keeper = Some(profiles);
        self
    }

    /// Give input help (NVDA+1) a way to have every key: the function is
    /// told to start (true) or stop holding the keyboard for it, and returns
    /// false when it cannot. Keys held then come as `UserInput::Help`.
    pub fn with_input_help(mut self, switch: impl Fn(bool) -> bool + Send + Sync + 'static) -> Self {
        self.input_help = Some(Box::new(switch));
        self
    }

    /// Say that keys are not captured although an input layer is attached
    /// (it was switched off in the settings and may be switched on later).
    pub fn with_keyboard_off(mut self) -> Self {
        self.keyboard = "off";
        self
    }

    /// Prove liveness to a guardian.
    pub fn with_heartbeat(mut self, heartbeat: Arc<Heartbeat>) -> Self {
        self.heartbeat = Some(heartbeat);
        self
    }
}
