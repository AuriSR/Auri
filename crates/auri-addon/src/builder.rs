//! Putting an add-on together: its commands, what it listens for, its settings.

use crate::proto::{self, Choice, CommandDecl, Event, EventSub, Object, SettingDecl, SettingKind};
use crate::Auri;
use serde_json::{json, Value};

/// A text in English and, where the author wrote them, in other languages.
#[derive(Clone, Debug, Default)]
pub(crate) struct Words {
    english: String,
    others: Vec<(String, String)>,
}

impl Words {
    fn new(english: &str) -> Words {
        Words { english: english.to_string(), others: Vec::new() }
    }

    fn also(&mut self, language: &str, text: &str) {
        self.others.retain(|(code, _)| code != language);
        self.others.push((language.to_string(), text.to_string()));
    }

    pub(crate) fn pick(&self, language: &str) -> String {
        self.others.iter().find(|(code, _)| code == language).map_or(&self.english, |(_, text)| text).clone()
    }
}

/// One press of a command's key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    /// How many times the key was pressed quickly: 1, then 2 for a double press.
    pub repeat: u8,
}

/// A command of the add-on: the user runs it with its key, and finds it in
/// Auri's window of input gestures under the add-on's name, where its key
/// can be changed.
#[derive(Clone, Debug)]
pub struct Command {
    pub(crate) id: String,
    pub(crate) name: Words,
    pub(crate) description: Words,
    pub(crate) gestures: Vec<String>,
    pub(crate) apps: Vec<String>,
}

impl Command {
    /// A command called `id` among the add-on's commands (lower case
    /// letters, digits and `-`), which the window of input gestures lists
    /// as `name`.
    pub fn new(id: &str, name: &str) -> Command {
        Command { id: id.to_string(), name: Words::new(name), description: Words::default(), gestures: Vec::new(), apps: Vec::new() }
    }

    /// What input help says the command does.
    pub fn description(mut self, text: &str) -> Command {
        self.description.english = text.to_string();
        self
    }

    /// The command's name in another language (`tr`).
    pub fn name_in(mut self, language: &str, name: &str) -> Command {
        self.name.also(language, name);
        self
    }

    /// The command's description in another language.
    pub fn description_in(mut self, language: &str, text: &str) -> Command {
        self.description.also(language, text);
        self
    }

    /// A key the command comes with: the Auri key and more, written as the
    /// window of input gestures writes them (`auri+shift+h`,
    /// `auri+control+f5`). A key that already runs something is left to
    /// that; the user can give the command another.
    pub fn gesture(mut self, gesture: &str) -> Command {
        self.gestures.push(gesture.to_string());
        self
    }

    /// Make it a command of one application only (by the name Auri says for
    /// it: "Firefox", "Pluma"); may be given more than once. Elsewhere its
    /// key does nothing.
    pub fn in_app(mut self, application: &str) -> Command {
        self.apps.push(application.to_string());
        self
    }

    pub(crate) fn declared(&self, language: &str) -> CommandDecl {
        CommandDecl {
            id: self.id.clone(),
            name: self.name.pick(language),
            description: self.description.pick(language),
            gestures: self.gestures.clone(),
            apps: self.apps.clone(),
        }
    }
}

/// A setting of the add-on. Auri shows the add-on's settings in a window of
/// its own, keeps what the user chooses, and tells the add-on.
#[derive(Clone, Debug)]
pub struct Setting {
    pub(crate) key: String,
    label: Words,
    description: Words,
    kind: SettingKind,
    /// The words of each choice in other languages: (language, value, words).
    choice_words: Vec<(String, String, String)>,
    pub(crate) default: Value,
}

impl Setting {
    fn new(key: &str, label: &str, kind: SettingKind, default: Value) -> Setting {
        Setting { key: key.to_string(), label: Words::new(label), description: Words::default(), kind, choice_words: Vec::new(), default }
    }

    /// A check box.
    pub fn toggle(key: &str, label: &str, default: bool) -> Setting {
        Setting::new(key, label, SettingKind::Toggle, json!(default))
    }

    /// One of a few values: each a value and the words shown for it.
    pub fn choice(key: &str, label: &str, choices: &[(&str, &str)], default: &str) -> Setting {
        let choices = choices.iter().map(|(value, label)| Choice { value: value.to_string(), label: label.to_string() }).collect();
        Setting::new(key, label, SettingKind::Choice { choices }, json!(default))
    }

    /// A whole number from `min` to `max`.
    pub fn number(key: &str, label: &str, min: i64, max: i64, default: i64) -> Setting {
        Setting::new(key, label, SettingKind::Number { min, max }, json!(default))
    }

    /// A number with `places` digits after the point (at most 6), from
    /// `min` to `max`: `Setting::decimal("temperature", "Temperature", 0.0, 2.0, 1, 0.7)`.
    pub fn decimal(key: &str, label: &str, min: f64, max: f64, places: u8, default: f64) -> Setting {
        let places = places.min(6);
        let scale = 10f64.powi(i32::from(places));
        let whole = |n: f64| (n * scale).round() as i64;
        Setting::new(key, label, SettingKind::Decimal { min: whole(min), max: whole(max), places }, json!(whole(default) as f64 / scale))
    }

    /// A line of text.
    pub fn text(key: &str, label: &str, default: &str) -> Setting {
        Setting::new(key, label, SettingKind::Text, json!(default))
    }

    /// What the setting is for, said after its label.
    pub fn description(mut self, text: &str) -> Setting {
        self.description.english = text.to_string();
        self
    }

    /// The setting's label in another language.
    pub fn label_in(mut self, language: &str, label: &str) -> Setting {
        self.label.also(language, label);
        self
    }

    /// The setting's description in another language.
    pub fn description_in(mut self, language: &str, text: &str) -> Setting {
        self.description.also(language, text);
        self
    }

    /// The words of the choice `value` in another language.
    pub fn choice_in(mut self, language: &str, value: &str, label: &str) -> Setting {
        self.choice_words.push((language.to_string(), value.to_string(), label.to_string()));
        self
    }

    pub(crate) fn declared(&self, language: &str) -> SettingDecl {
        let kind = match &self.kind {
            SettingKind::Choice { choices } => SettingKind::Choice {
                choices: choices
                    .iter()
                    .map(|c| {
                        let words = self.choice_words.iter().find(|(code, value, _)| code == language && *value == c.value);
                        Choice { value: c.value.clone(), label: words.map_or(&c.label, |(_, _, label)| label).clone() }
                    })
                    .collect(),
            },
            other => other.clone(),
        };
        SettingDecl {
            key: self.key.clone(),
            label: self.label.pick(language),
            description: self.description.pick(language),
            kind,
            default: self.default.clone(),
        }
    }
}

pub(crate) type CommandHandler<S> = Box<dyn FnMut(&mut S, &Auri, Press)>;
pub(crate) type EventHandler<S> = Box<dyn FnMut(&mut S, &Auri, &Event)>;
pub(crate) type Hook<S> = Box<dyn FnMut(&mut S, &Auri)>;
pub(crate) type WakeHandler<S> = Box<dyn FnMut(&mut S, &Auri, &str)>;
pub(crate) type AnswerHandler<S> = Box<dyn FnMut(&mut S, &Auri, &crate::proto::DialogAnswer)>;
pub(crate) type SpeechHandler<S> = Box<dyn FnMut(&mut S, &Auri, &str) -> Speech>;

pub(crate) type TaskHandler<S> = Box<dyn FnOnce(&mut S, &Installing)>;

/// Where an add-on is while it is installed or removed (see [`Addon::on_install`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installing {
    /// Where the add-on is installed: the files it came with are here.
    pub dir: std::path::PathBuf,
    /// The folder of the add-on's own files, which stays when it is updated.
    pub data_dir: Option<std::path::PathBuf>,
}

/// What the handler given to [`Addon::on_speech`] has Auri do with what it was about to say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Speech {
    /// Say it as it is.
    Keep,
    /// Say this instead.
    Replace(String),
    /// Say nothing.
    Silence,
}

/// An add-on: its state, and what it does with it when a command is asked
/// for or something happens. Put it together, then [`Addon::run`] it.
///
/// `S` is whatever the add-on remembers between one call and the next;
/// every handler is given it to read and to change. Use `()` when there is
/// nothing to remember.
pub struct Addon<S> {
    pub(crate) state: S,
    pub(crate) commands: Vec<(Command, CommandHandler<S>)>,
    pub(crate) events: Vec<(EventSub, EventHandler<S>)>,
    pub(crate) settings: Vec<Setting>,
    pub(crate) on_start: Option<Hook<S>>,
    pub(crate) on_stop: Option<Hook<S>>,
    pub(crate) on_settings: Option<Hook<S>>,
    pub(crate) on_wake: Option<WakeHandler<S>>,
    pub(crate) on_answer: Option<AnswerHandler<S>>,
    pub(crate) on_speech: Option<SpeechHandler<S>>,
    pub(crate) on_install: Option<TaskHandler<S>>,
    pub(crate) on_uninstall: Option<TaskHandler<S>>,
}

impl<S> Addon<S> {
    /// An add-on that remembers `state`.
    pub fn new(state: S) -> Addon<S> {
        Addon { state, commands: Vec::new(), events: Vec::new(), settings: Vec::new(), on_start: None, on_stop: None, on_settings: None, on_wake: None, on_answer: None, on_speech: None, on_install: None, on_uninstall: None }
    }

    /// Called on the add-on's own loop when the add-on woke itself with
    /// `Auri::wake` or `Auri::wake_after`, with the tag given there: how a
    /// thread of the add-on, or a timer, gets to what the add-on remembers.
    pub fn on_wake(mut self, then: impl FnMut(&mut S, &Auri, &str) + 'static) -> Addon<S> {
        self.on_wake = Some(Box::new(then));
        self
    }

    /// Called once when the add-on was installed or updated, before it is
    /// started: the place for what is done once (bringing over what an
    /// older version kept, making files). It is called in a run of the
    /// program of its own, without Auri to talk to, and only when the
    /// manifest says `install_tasks = true`. NVDA's `installTasks.onInstall`.
    pub fn on_install(mut self, then: impl FnOnce(&mut S, &Installing) + 'static) -> Addon<S> {
        self.on_install = Some(Box::new(then));
        self
    }

    /// Called once before the add-on is removed, as [`Addon::on_install`]
    /// is when it was installed: the place to take away what the add-on
    /// put outside its own folders. NVDA's `installTasks.onUninstall`.
    pub fn on_uninstall(mut self, then: impl FnOnce(&mut S, &Installing) + 'static) -> Addon<S> {
        self.on_uninstall = Some(Box::new(then));
        self
    }

    /// Called with what the user answered in a window the add-on asked for
    /// (`Auri::ask_question`, `Auri::ask_text`, `Auri::ask_choice`): the
    /// tag given there, and the button, the text or the item chosen, or
    /// none of them when the user closed the window.
    pub fn on_answer(mut self, then: impl FnMut(&mut S, &Auri, &crate::proto::DialogAnswer) + 'static) -> Addon<S> {
        self.on_answer = Some(Box::new(then));
        self
    }

    /// Called with everything Auri is about to say, before it is said: the
    /// handler has it said as it is, replaced or left out. Needs the
    /// permission `speech`. NVDA's `filter_speechSequence`.
    ///
    /// Auri waits for the answer before it speaks, and only for a moment:
    /// a handler that does not answer within some hundredths of a second
    /// has the words said as they are, and one that keeps doing so is not
    /// asked for a while. Answer from what the add-on already knows, and
    /// do what takes long on a thread of its own. What the add-on itself
    /// has Auri say does not come here. Where a rule does, prefer
    /// `Auri::set_speech_rules`, which costs no waiting.
    pub fn on_speech(mut self, then: impl FnMut(&mut S, &Auri, &str) -> Speech + 'static) -> Addon<S> {
        self.on_speech = Some(Box::new(then));
        self
    }

    /// A command, and what it does.
    pub fn command(mut self, command: Command, run: impl FnMut(&mut S, &Auri, Press) + 'static) -> Addon<S> {
        self.commands.push((command, Box::new(run)));
        self
    }

    pub(crate) fn on(mut self, kind: &str, apps: &[&str], handler: EventHandler<S>) -> Addon<S> {
        self.events.push((EventSub { kind: kind.to_string(), apps: apps.iter().map(|a| a.to_string()).collect() }, handler));
        self
    }

    /// Called when the focus moves, with what has it now. Needs the permission `screen`.
    pub fn on_focus(self, mut then: impl FnMut(&mut S, &Auri, &Object) + 'static) -> Addon<S> {
        self.on_focus_in(&[], move |state, auri, object| then(state, auri, object))
    }

    /// [`Addon::on_focus`], while the focus is in one of `apps` only (by the
    /// names Auri says for them).
    pub fn on_focus_in(self, apps: &[&str], mut then: impl FnMut(&mut S, &Auri, &Object) + 'static) -> Addon<S> {
        self.on(
            proto::event::FOCUS,
            apps,
            Box::new(move |state, auri, event| {
                if let Event::Focus { object } = event {
                    then(state, auri, object)
                }
            }),
        )
    }

    /// Called when another window comes to the front, with its title and
    /// the name of its application. Needs the permission `screen`.
    pub fn on_window(self, mut then: impl FnMut(&mut S, &Auri, &str, &str) + 'static) -> Addon<S> {
        self.on(
            proto::event::WINDOW,
            &[],
            Box::new(move |state, auri, event| {
                if let Event::Window { title, application } = event {
                    then(state, auri, title, application)
                }
            }),
        )
    }

    /// Called when the focus comes into another application, with its name
    /// (empty when it has none). Needs the permission `screen`.
    pub fn on_application(self, mut then: impl FnMut(&mut S, &Auri, &str) + 'static) -> Addon<S> {
        self.on(
            proto::event::APPLICATION,
            &[],
            Box::new(move |state, auri, event| {
                if let Event::Application { name } = event {
                    then(state, auri, name)
                }
            }),
        )
    }

    /// Called with everything Auri says, as it says it. Needs the
    /// permission `speech`. What the add-on itself asks Auri to say comes
    /// here too: an add-on that answers speech with speech must take care
    /// not to answer itself.
    pub fn on_spoken(self, mut then: impl FnMut(&mut S, &Auri, &str) + 'static) -> Addon<S> {
        self.on(
            proto::event::SPOKEN,
            &[],
            Box::new(move |state, auri, event| {
                if let Event::Spoken { text } = event {
                    then(state, auri, text)
                }
            }),
        )
    }

    /// A setting of the add-on.
    pub fn setting(mut self, setting: Setting) -> Addon<S> {
        self.settings.push(setting);
        self
    }

    /// Called when the user changed the add-on's settings; read them with [`Auri::setting`].
    pub fn on_settings(mut self, then: impl FnMut(&mut S, &Auri) + 'static) -> Addon<S> {
        self.on_settings = Some(Box::new(then));
        self
    }

    /// Called once, when Auri has started the add-on.
    pub fn on_start(mut self, then: impl FnMut(&mut S, &Auri) + 'static) -> Addon<S> {
        self.on_start = Some(Box::new(then));
        self
    }

    /// Called once, when Auri ends the add-on (it is disabled, removed, or
    /// Auri exits). There is little time: Auri waits half a second.
    pub fn on_stop(mut self, then: impl FnMut(&mut S, &Auri) + 'static) -> Addon<S> {
        self.on_stop = Some(Box::new(then));
        self
    }
}
