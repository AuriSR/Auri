//! A stand-in keeper of NVDA's configuration profiles for the tests of the
//! state owner: it writes down what it was told, and how much had been said
//! by then, and gives back the settings of the profile it was set up with.
#![allow(dead_code)]
use auri_control::{CoreSettings, ProfileAnswer, ProfileCommand, ProfileNews, Profiles};
use auri_core::SharedLog;
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};

/// Keeps profiles as the engine does for these tests: an application's
/// profile while it has the focus, and the say all profile while one is on.
#[derive(Default)]
pub struct Keeper {
    /// What each application's profile makes of the settings.
    pub apps: HashMap<String, CoreSettings>,
    /// What the say all profile makes of them.
    pub reading: Option<CoreSettings>,
    pub application: Mutex<Option<String>>,
    /// What was told, each with how many things had been said by then.
    pub told: Mutex<Vec<(String, usize)>>,
    /// What the commands of the profiles come to, one after the other.
    pub answers: Mutex<VecDeque<ProfileAnswer>>,
    pub log: OnceLock<SharedLog>,
}

impl Keeper {
    pub fn note(&self, what: String) {
        let said = self.log.get().map_or(0, |log| said_in(log).len());
        self.told.lock().unwrap().push((what, said));
    }
    pub fn told(&self) -> Vec<(String, usize)> {
        self.told.lock().unwrap().clone()
    }
    /// Only what concerns say all.
    pub fn readings(&self) -> Vec<(String, usize)> {
        self.told().into_iter().filter(|(what, _)| what.starts_with("say all")).collect()
    }
}

impl Profiles for Keeper {
    fn application(&self, name: &str) -> Option<CoreSettings> {
        self.note(format!("application {name}"));
        let before = self.application.lock().unwrap().replace(name.to_string());
        let left = before.is_some_and(|b| self.apps.contains_key(&b));
        self.apps.get(name).cloned().or_else(|| left.then(defaults))
    }
    fn say_all(&self, on: bool) -> Option<CoreSettings> {
        self.note(format!("say all {}", if on { "on" } else { "off" }));
        self.reading.as_ref().map(|reading| if on { reading.clone() } else { defaults() })
    }
    fn command(&self, command: ProfileCommand) -> ProfileAnswer {
        self.note(format!("{command:?}"));
        self.answers.lock().unwrap().pop_front().unwrap_or(ProfileAnswer { news: ProfileNews::Missing, settings: None })
    }
}

pub fn defaults() -> CoreSettings {
    CoreSettings {
        language: "en".into(),
        announce_lifecycle: false,
        exit_options: true,
        keep_display_on: true,
        progress_bars: auri_control::ProgressOutput::Speak,
        dynamic_content: true,
        terminal_programs: true,
        speak_command_keys: false,
        first_letter: true,
        misspelt_sound: true,
        multiple_press_timeout: 500,
        read_on_load: true,
        context: true,
        position: true,
        description: true,
        shortcut: true,
        echo_characters: true,
        echo_words: false,
        spelling: auri_control::Spelling::default(),
        said: Default::default(),
        review_follow_focus: true,
        review_follow_caret: true,
        review_follow_mouse: false,
        review_simple: true,
        browse: Default::default(),
        braille: Default::default(),
        mouse: Default::default(),
        screen_curtain: Default::default(),
        visual_highlight: Default::default(),
        ocr: Default::default(),
        math: Default::default(),
        controller: Default::default(),
        resources: Default::default(),
        formatting: Default::default(),
        speech: Default::default(),
        audio_ducking: Default::default(),
        keyboard: None,
        announce_reset: false,
    }
}

/// The same settings, with Auri's words in Turkish: what tells, in these
/// tests, that a profile's settings were in force when something was said.
pub fn turkish() -> CoreSettings {
    CoreSettings { language: "tr".into(), ..defaults() }
}

pub fn said_in(log: &SharedLog) -> Vec<String> {
    let t = log.lock().unwrap().transcript();
    t.lines().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
}
