//! NVDA's configuration profiles while Auri runs: the one place the settings
//! in force come from. The profiles (`auri_config::Profiles`: the normal
//! configuration, the profiles on the stack and the triggers) give them,
//! and the command line is laid over them last.
//!
//! What changes them is done here under one lock, in memory: a trigger the
//! state owner tells of, a change from the settings window, a setting a
//! command changed. What must follow at once (the pronouncer, the speech
//! queue) is done under that lock too, so that the speech queue is told in
//! the order the settings changed. Files are written outside it, with what
//! they are to hold as it is when they are written; what is slow and need
//! not come first (the keys of the keyboard, the voices of another
//! synthesizer) is left to a task of its own. Nothing here waits for the
//! state owner while it waits for an answer.

use super::{core_settings, layout_of, save, speech_settings, Configure, CORE_WAIT};
use crate::settings::Overrides;
use auri_config::{Settings, Value};
use auri_control::{CoreSettings, SettingValue};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;
use tokio::sync::mpsc;

/// How often the state owner is told the settings again when profiles
/// switched while it was being told them.
const CONVERGE_TRIES: usize = 3;

/// What follows a switch of profiles that nobody waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Later {
    /// The keys of the commands, the keys kept from the page or the time of a double press changed.
    Keyboard,
    /// Another synthesizer: the synth settings ring is told its voices.
    Voices,
}

/// The value a command gave a setting.
pub(super) fn value_of(value: SettingValue) -> Value {
    match value {
        SettingValue::Bool(b) => Value::Bool(b),
        SettingValue::Integer(i) => Value::Integer(i),
        SettingValue::Text(t) => Value::Text(t),
        SettingValue::List(l) => Value::List(l),
        SettingValue::Unset => Value::Unset,
    }
}

/// The files a change is to be written to: the normal configuration's,
/// for these settings, and the file of a profile, for those. What is
/// written is what they hold when it is written, so that writes that come
/// one after the other leave the newest; what a file holds otherwise (also
/// what was written into it by hand since Auri read it) stays.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Write {
    pub(crate) normal: Vec<&'static str>,
    pub(crate) profile: Option<(String, Vec<&'static str>)>,
}

/// The profiles, and the command line laid over them.
#[derive(Clone)]
pub(crate) struct Layers {
    pub(crate) engine: auri_config::Profiles,
    /// What the command line asked for. A setting the user changes while
    /// Auri runs is the user's from then on, as it was before profiles.
    pub(crate) line: Overrides,
}

impl Layers {
    /// The settings in force.
    pub(crate) fn settings(&self) -> Settings {
        crate::settings::effective(self.engine.effective().clone(), self.line.clone())
    }

    /// Make the changes, which were checked, as NVDA writes settings (into
    /// the edited profile; see [`auri_config::Profiles::edit`]). With
    /// another synthesizer come its own voice settings.
    pub(crate) fn edit(&mut self, changes: &[(&'static str, Value)]) -> Write {
        let brought = super::synthesizer::with_its_own(self.engine.effective(), changes);
        // A profile with a synthesizer of its own has all that synthesizer's voice settings.
        let whole: &[&str] = if brought.is_some() { &super::synthesizer::ITS_OWN } else { &[] };
        let changes = brought.as_deref().unwrap_or(changes);
        for (key, _) in changes {
            forget(&mut self.line, key);
        }
        let auri_config::Edit { normal, profile, profile_keys, .. } = self.engine.edit_whole(changes, whole);
        Write { normal: normal.iter().map(|(key, _)| *key).collect(), profile: profile.map(|(name, _)| (name, profile_keys)) }
    }

    /// NVDA's reset: the normal configuration takes the changes (every
    /// setting at its default, but for keys that could not be taken), and
    /// every profile is deactivated.
    fn reset(&mut self, changes: &[(&'static str, Value)]) -> Write {
        for (key, _) in changes {
            forget(&mut self.line, key);
        }
        let normal = self.engine.normal().with(changes);
        self.engine.reset(normal);
        Write { normal: changes.iter().map(|(key, _)| *key).collect(), profile: None }
    }
}

/// The user changed `key`: the command line no longer decides it.
fn forget(line: &mut Overrides, key: &str) {
    match key {
        "speech.module" => line.speech_module = None,
        "speech.language" => line.speech_language = None,
        "speech.rate" => line.speech_rate = None,
        "keyboard.enabled" => line.no_keyboard = false,
        "keyboard.auri_keys" => line.auri_keys.clear(),
        "keyboard.layout" => line.layout = None,
        "keyboard.echo" => line.echo = None,
        "general.announce_start_and_exit" => line.quiet_lifecycle = false,
        _ => {}
    }
}

/// The keyboard is to be given other keys, or another time of a double press.
fn keys_differ(a: &Settings, b: &Settings) -> bool {
    layout_of(a) != layout_of(b) || a.browse_trap_keys != b.browse_trap_keys || a.multiple_press_timeout != b.multiple_press_timeout
}

/// What a change of the settings window made of the settings.
pub(crate) struct Committed {
    /// The settings in force now.
    pub(crate) now: Settings,
    pub(crate) write: Write,
    /// The profiles' count of switches when they were made.
    pub(crate) generation: u64,
    /// The speech queue was handed how to speak, where that changed.
    pub(crate) spoken: bool,
}

/// The profiles while Auri runs, shared by the settings window's methods
/// and the commands that change a setting. The state owner's triggers reach
/// them through [`Configure`], which puts what they switch in force.
pub(crate) struct Profiles {
    layers: Mutex<Layers>,
    later: mpsc::UnboundedSender<Later>,
}

impl Profiles {
    pub(crate) fn new(engine: auri_config::Profiles, line: Overrides) -> (Arc<Self>, mpsc::UnboundedReceiver<Later>) {
        let (later, follow) = mpsc::unbounded_channel();
        (Arc::new(Profiles { layers: Mutex::new(Layers { engine, line }), later }), follow)
    }

    /// Have `what` done beside the state owner, after what is done now.
    pub(crate) fn then(&self, what: Later) {
        let _ = self.later.send(what);
    }

    /// Read the profiles and the triggers beside the configuration file
    /// `config`, with `file` (the settings as that file has them) as the
    /// normal configuration. What is wrong with them is logged. In safe mode
    /// (`config` is `None`) there are none, and nothing is read.
    pub(crate) fn open(config: Option<&Path>, file: Settings, line: Overrides) -> (Arc<Self>, mpsc::UnboundedReceiver<Later>) {
        let engine = match config {
            Some(config) => {
                let opened = auri_config::open_profiles(config, file);
                for problem in &opened.problems {
                    tracing::warn!("configuration profiles: {problem}");
                }
                opened.profiles
            }
            None => auri_config::Profiles::new(file),
        };
        Self::new(engine, line)
    }

    /// The profiles, for a change in memory. Never held across a wait.
    pub(crate) fn lock(&self) -> MutexGuard<'_, Layers> {
        self.layers.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The settings in force.
    pub(crate) fn settings(&self) -> Settings {
        self.lock().settings()
    }

    /// A command of the state owner changed the setting `key`, which is in
    /// force there already: the change is made at once, in the profile
    /// edited now. What is to be written then is returned.
    pub(crate) fn remember(&self, key: &'static str, value: SettingValue) -> Option<Write> {
        match auri_config::check(key, &value_of(value)) {
            Ok((spec, value)) => Some(self.lock().edit(&[(spec.key, value)])),
            Err(message) => {
                tracing::warn!(key, message, "a setting a command changed was refused");
                None
            }
        }
    }
}

/// NVDA's application and say all triggers, told by the state owner before
/// it says anything they concern.
impl auri_control::Profiles for Configure {
    fn application(&self, name: &str) -> Option<CoreSettings> {
        self.switched(|engine| engine.application(name)).map(|(settings, _)| settings)
    }

    fn say_all(&self, on: bool) -> Option<CoreSettings> {
        self.switched(|engine| engine.say_all(on)).map(|(settings, _)| settings)
    }

    fn command(&self, command: auri_control::ProfileCommand) -> auri_control::ProfileAnswer {
        self.run_profile_command(command)
    }
}

impl Configure {
    /// The settings in force.
    pub(crate) fn settings(&self) -> Settings {
        self.profiles.settings()
    }

    /// The changes of the settings window, which were checked; the keyboard
    /// was given what `given` asks for, `old` being the settings before. A
    /// reset deactivates every profile.
    pub(crate) fn commit(&self, old: &Settings, given: &Settings, changes: &[(&'static str, Value)], reset: bool) -> Committed {
        let mut layers = self.profiles.lock();
        let write = if reset { layers.reset(changes) } else { layers.edit(changes) };
        let now = layers.settings();
        let spoken = self.in_force(old, &now);
        // Profiles switched since the keyboard was given its keys: it is given those in force now.
        if keys_differ(given, &now) {
            let _ = self.profiles.later.send(Later::Keyboard);
        }
        Committed { generation: layers.engine.generation(), now, write, spoken }
    }

    /// Change which profiles are active (`act` says whether the settings in
    /// force changed, as the profiles' own calls do), and put the settings
    /// in force where that is done at once. What the state owner is to work
    /// by, and the count of switches then; `None` when nothing changed.
    pub(crate) fn switched(&self, act: impl FnOnce(&mut auri_config::Profiles) -> bool) -> Option<(CoreSettings, u64)> {
        let mut layers = self.profiles.lock();
        let old = layers.settings();
        let changed = act(&mut layers.engine);
        for problem in layers.engine.take_problems() {
            tracing::warn!("configuration profiles: {problem}");
        }
        if !changed {
            return None;
        }
        let new = layers.settings();
        if !self.in_force(&old, &new) {
            tracing::warn!("the speech settings of a profile could not be handed to the speech queue");
        }
        if keys_differ(&old, &new) {
            let _ = self.profiles.later.send(Later::Keyboard);
        }
        // Another synthesizer has other voices: the ring is told them.
        if (&old.speech_synthesizer, &old.speech_module) != (&new.speech_synthesizer, &new.speech_module) {
            let _ = self.profiles.later.send(Later::Voices);
        }
        // The language text is recognized in may be a profile's: the agent works by what is in force.
        if let Some(agent) = self.agent.as_ref().filter(|_| old.ocr.language != new.ocr.language) {
            agent.settings(new.agent.clone(), super::language(&new), new.ocr.language.clone());
        }
        Some((core_settings(&new), layers.engine.generation()))
    }

    /// The language the symbols are said in with these settings, as far as
    /// the voices of the synthesizer are known.
    fn symbol_language(&self, settings: &Settings) -> String {
        let languages = self.voice_languages.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let settings = &self.as_it_speaks(settings.clone());
        // A voice may be written with its variant, as the speech server lists the pair ("Turkish+Max").
        let of = |name: &String| languages.get(name).or_else(|| languages.get(name.rsplit_once('+')?.0));
        let voice = settings.speech_voice.as_ref().and_then(of).map(String::as_str);
        let language = crate::pronounce::symbol_language(settings, voice, super::language(settings).code());
        // With no voice chosen, a synthesizer in Auri itself speaks in that language, or in English where it has no voice of it.
        let main = |tag: &str| tag.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();
        let own = settings.speech_synthesizer != auri_speech::Synthesizer::SpeechServer.key();
        let english = own && settings.speech_trust_voice_language && voice.is_none() && !languages.is_empty();
        if english && !languages.values().any(|l| main(l) == main(&language)) {
            return "en".into();
        }
        language
    }

    /// The synthesizer in use has these voices, by name, each with the
    /// language it speaks: the symbols are said in that of the voice that is
    /// set from now on.
    pub(crate) fn voices_speak(&self, languages: std::collections::HashMap<String, String>) {
        // One that listed none, or not in time, has those it had.
        if !languages.is_empty() {
            *self.voice_languages.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = languages;
        }
        self.symbols_follow_voice();
        // Made ready now, not when the next words are said.
        if let Some(pronouncer) = self.speech.pronouncer() {
            pronouncer.read().unwrap_or_else(std::sync::PoisonError::into_inner).process(" ", None);
        }
    }

    /// Have the symbols said in the language they are to be said in with the settings in force.
    fn symbols_follow_voice(&self) {
        let Some(pronouncer) = self.speech.pronouncer() else { return };
        // The profiles locked, as in `in_force`: no switch of them comes between.
        let layers = self.profiles.lock();
        let language = self.symbol_language(&layers.settings());
        pronouncer.write().unwrap_or_else(std::sync::PoisonError::into_inner).set_default_locale(&language);
    }

    /// [`Profiles::remember`], for a setting that may be the voice: the
    /// symbols are said in its language from now on.
    fn keep(&self, key: &'static str, value: SettingValue) -> Option<Write> {
        let (kept_in, kept) = self.of_who_speaks(key, value);
        let write = self.profiles.remember(kept_in, kept);
        if key == "speech.voice" {
            self.symbols_follow_voice();
        }
        write
    }

    /// Put `new` in force where that is done at once, `old` being what was:
    /// NVDA's symbol level and the language the symbols are said in, where
    /// Auri says the symbols itself; the audio output; and how Auri speaks, where that changed.
    /// False when the speech queue could not be handed it. Called with the
    /// profiles locked.
    fn in_force(&self, old: &Settings, new: &Settings) -> bool {
        if let Some(pronouncer) = self.speech.pronouncer() {
            let mut p = pronouncer.write().unwrap_or_else(std::sync::PoisonError::into_inner);
            p.set_level(crate::pronounce::level(&new.speech_symbol_level));
            p.set_cldr(crate::pronounce::cldr(new));
            p.set_normalization(new.speech_unicode_normalization);
            p.set_default_locale(&self.symbol_language(new));
        }
        auri_sound::choose_output(new.speech_output_device.as_deref());
        speech_settings(old) == speech_settings(new) || self.speech.configure(speech_settings(new))
    }

    /// Change which profiles are active, as [`Configure::switched`] does,
    /// and have the state owner work by what is in force then. For the methods
    /// of the window of the configuration profiles. False when the state
    /// owner did not take the settings in time.
    pub(crate) async fn switch(&self, act: impl FnOnce(&mut auri_config::Profiles) -> bool) -> bool {
        let Some((settings, generation)) = self.switched(act) else { return true };
        self.core.configure(settings, CORE_WAIT).await && self.converge(generation).await
    }

    /// The state owner was told the settings of the profiles as they were at
    /// `seen` switches. When they switched since, it may have taken what it
    /// was told after the switch it made itself: it is told what is in force now.
    pub(crate) async fn converge(&self, mut seen: u64) -> bool {
        for _ in 0..CONVERGE_TRIES {
            let now = {
                let layers = self.profiles.lock();
                if layers.engine.generation() == seen {
                    return true;
                }
                seen = layers.engine.generation();
                layers.settings()
            };
            if !self.core.configure(core_settings(&now), CORE_WAIT).await {
                return false;
            }
        }
        true
    }

    /// Write what `write` names, as it is now, beside the configuration file
    /// at `path`. Called with the state locked: writes come one after the other.
    pub(crate) async fn write(&self, path: &Path, write: Write) -> Result<(), String> {
        let (normal, profile) = {
            let layers = self.profiles.lock();
            let normal: Vec<(&'static str, Value)> = write.normal.iter().map(|key| (*key, layers.engine.normal().value(key))).collect();
            // A profile deleted or renamed since is not written again.
            let profile = write.profile.and_then(|(name, keys)| layers.engine.overlay(&name).map(|overlay| (name, overlay.clone(), keys)));
            (normal, profile)
        };
        if !normal.is_empty() {
            save(path.to_path_buf(), normal).await?;
        }
        if let Some((name, overlay, keys)) = profile {
            let config = path.to_path_buf();
            // Only what was changed is written over the file. Writing waits for the disk: not on a thread that serves others.
            let written =
                tokio::task::spawn_blocking(move || auri_config::save_profile_keys(&config, &name, &overlay, &keys).map_err(|e| e.to_string()));
            written.await.unwrap_or_else(|_| Err("the profile could not be written".into()))?;
        }
        Ok(())
    }

    /// A command of the state owner changed a setting, which is in force
    /// there already: the settings in force say so, and it is written as
    /// [`Configure::set`] writes it. The state owner is not told again: it
    /// waits for nobody, so nothing here may wait for it. While Auri runs
    /// the two halves are apart (see [`Configure::keep_while_running`]).
    #[cfg(test)]
    pub(crate) async fn remember(&self, key: &'static str, value: SettingValue) {
        if let Some(write) = self.keep(key, value) {
            self.write_remembered(write).await;
        }
    }

    /// Write what a command changed, after what was written before it.
    async fn write_remembered(&self, write: Write) {
        let state = self.state.lock().await;
        let Some(path) = state.config_path.clone() else { return };
        if let Err(e) = self.write(&path, write).await {
            tracing::warn!(error = %e, "a setting a command changed was not saved");
        }
    }

    /// What follows a switch of profiles, with the settings in force when it is done.
    pub(crate) async fn later(&self, what: Later) {
        match what {
            Later::Keyboard => {
                let Some(keyboard) = &self.keyboard else { return };
                // The settings window and the shortcuts window give the keyboard its keys with the state locked too.
                let state = self.state.lock().await;
                let now = self.settings();
                keyboard.set_bindings(&self.keys(&now, &state.user));
                keyboard.set_double_press(Duration::from_millis(u64::from(now.multiple_press_timeout)));
            }
            Later::Voices => self.tell_core_voices().await,
        }
    }

    /// Start what keeps the settings while Auri runs, beside the state
    /// owner: what follows a switch of profiles (`later`), and the writing
    /// of what its commands change, one change after another in the order
    /// they were made. Returns how the state owner keeps a setting
    /// ([`auri_core::Core::with_saving`]): the change is made in the profiles
    /// at once, in the profile edited then, and written without waiting.
    pub(crate) fn keep_while_running(
        self: &Arc<Self>,
        mut later: mpsc::UnboundedReceiver<Later>,
    ) -> impl Fn(&'static str, SettingValue) + Send + Sync + 'static {
        let follower: Weak<Configure> = Arc::downgrade(self);
        tokio::spawn(async move {
            while let Some(what) = later.recv().await {
                let Some(configure) = follower.upgrade() else { return };
                configure.later(what).await;
            }
        });
        // Another synthesizer speaks, whatever made it: the ring is told its voices.
        let (follower, mut speaks) = (Arc::downgrade(self), self.speaks.follow());
        tokio::spawn(async move {
            while speaks.another().await {
                let Some(configure) = follower.upgrade() else { return };
                configure.profiles.then(Later::Voices);
            }
        });
        let (saving, mut to_save) = mpsc::unbounded_channel();
        let keeper = self.clone();
        tokio::spawn(async move {
            while let Some(write) = to_save.recv().await {
                keeper.write_remembered(write).await;
            }
        });
        let configure = self.clone();
        move |key, value| {
            if let Some(write) = configure.keep(key, value) {
                let _ = saving.send(write);
            }
        }
    }
}

#[cfg(test)]
#[path = "configure_profiles_tests.rs"]
mod tests;
