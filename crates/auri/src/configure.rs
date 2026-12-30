//! Changing Auri while it runs: what the settings window and the shortcuts
//! window ask through the control socket is answered here.
//!
//! A change is checked, put in force in every part of Auri it concerns, and
//! written to the configuration file. When this returns, Auri works by the
//! new values. A value that is refused changes nothing at all.

use crate::keyboard::{Keyboard, Setup};
use auri_config::{Kind, Settings, Value};
use auri_control::{Configurator, CoreLink, CoreRequest, CoreSettings};
use auri_input::user::{effective, Bindings, UserBinding};
use auri_input::Layout;
use auri_protocol::{method, ConfigDescription, ConfigSet, ConfigSetResult, ErrorKind, Labelled, RpcError, SettingInfo, SettingProblem};
use auri_speech::ssip::SsipConfig;
use auri_speech::{SpeechHandle, SpeechSettings};
use serde_json::{json, Value as Json};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::Duration;

#[path = "configure_addons.rs"]
mod addons;
#[path = "configure_agent.rs"]
mod agent_requests;
pub(crate) use addons::{open_outside, ForAddons};
#[path = "configure_formatting.rs"]
mod formatting;
#[path = "configure_keymap.rs"]
mod keymap;
#[path = "configure_profile_methods.rs"]
mod profile_methods;
#[path = "configure_profiles.rs"]
mod profiles;
#[path = "configure_remote.rs"]
mod remote_settings;
#[path = "configure_sections.rs"]
mod sections;
use remote_settings::{remote_problem, requires};
pub use sections::{braille_settings, controller_settings, highlight_settings, math_settings, mouse_settings, ocr_settings, resource_settings, screen_curtain_settings};
#[path = "configure_synthesizer.rs"]
mod synthesizer;
#[path = "configure_voices.rs"]
mod voices;
pub use formatting::formatting_settings;
pub use keymap::load_user_keymap;
pub(crate) use profiles::Profiles;
use voices::depends_on;

/// How long the state owner may take to start working by new settings.
const CORE_WAIT: Duration = Duration::from_secs(5);

/// Everything that is needed to change Auri while it runs.
pub struct Configure {
    pub(crate) state: tokio::sync::Mutex<State>,
    /// NVDA's configuration profiles: where the settings in force come from.
    pub(crate) profiles: std::sync::Arc<Profiles>,
    pub(crate) speech: SpeechHandle,
    /// How the speech server is reached, to ask it what it offers; `None`
    /// when Auri does not speak through one.
    pub(crate) ssip: Option<SsipConfig>,
    /// The synthesizer that speaks now, whatever the settings ask for.
    pub(crate) speaks: crate::backend::Speaks,
    /// The voices listed last: of which synthesizer and output module, and
    /// when. The settings window asks for them several times while it is
    /// filled and changed, and the server is asked once.
    pub(crate) listed: tokio::sync::Mutex<Option<(voices::ListedOf, std::time::Instant, auri_speech::voices::VoiceChoice)>>,
    /// The voices of the synthesizer in use, by name, with the language each
    /// speaks: the symbols are said in that of the voice that is set.
    pub(crate) voice_languages: std::sync::Mutex<std::collections::HashMap<String, String>>,
    pub(crate) core: CoreLink,
    pub(crate) keyboard: Option<Keyboard>,
    /// The Remote Access session, for its Connect dialog.
    pub(crate) remote: Option<crate::remote::RemoteHandle>,
    /// Auri Agent's task, for its chat and its API keys; `None`: this Auri has none (the login screen).
    pub(crate) agent: Option<crate::agent::AgentHandle>,
    /// A speech dictionary that is coming in pieces.
    pub(crate) pending: std::sync::Mutex<Option<pronounce_requests::Pending>>,
    /// The braille display's keys, bound by the user's shortcuts too, and waited for by the window of input gestures.
    pub(crate) display_keys: auri_braille::DisplayKeys,
    /// NVDA's secure mode, on the login screen: nothing is saved, and some settings are not there.
    pub(crate) secure: bool,
    /// The settings that do nothing in this Wayland session, by how their keys begin: their group says so.
    pub(crate) missing: Vec<&'static str>,
    /// The icons in the system tray and the open windows.
    pub(crate) tray: crate::tray::Tray,
    /// The add-ons; `None`: this Auri has none (safe mode, secure mode).
    pub(crate) addons: Option<auri_addons::Host>,
    /// Auri's windows, for the one that asks whether to install an add-on.
    pub(crate) interface: Option<crate::interface::Interface>,
    /// Updates; `None`: this Auri is not updated from its releases.
    pub(crate) updates: Option<crate::update::Updates>,
    /// The bundle that window was last asked to show.
    pub(crate) addon_pending: std::sync::Mutex<std::collections::VecDeque<PathBuf>>,
}

/// What the files are written with. Locked while files are written, so
/// that writes come one after the other.
pub(crate) struct State {
    /// Where the settings are written; `None`: nowhere (safe mode).
    pub(crate) config_path: Option<PathBuf>,
    /// The user's changes to the shortcuts.
    pub(crate) user: Vec<UserBinding>,
    pub(crate) keymap_path: Option<PathBuf>,
}

#[path = "configure_from.rs"]
mod from_settings;
pub use from_settings::{bindings_of, browse_settings, core_settings, keyboard_setup, layout_of, said_settings, speech_settings};

pub(crate) use crate::settings::language;

fn to_json(value: &Value) -> Json {
    match value {
        Value::Bool(b) => json!(b),
        Value::Integer(i) => json!(i),
        Value::Text(t) => json!(t),
        Value::List(l) => json!(l),
        Value::Unset => Json::Null,
    }
}

fn from_json(value: &Json) -> Option<Value> {
    Some(match value {
        Json::Null => Value::Unset,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Integer(n.as_i64()?),
        // An empty text is how a window says "not set".
        Json::String(s) if s.is_empty() => Value::Unset,
        Json::String(s) => Value::Text(s.clone()),
        Json::Array(a) => Value::List(a.iter().map(|e| e.as_str().map(str::to_string)).collect::<Option<Vec<_>>>()?),
        Json::Object(_) => return None,
    })
}

pub(crate) fn params<T: serde::de::DeserializeOwned>(value: Json) -> Result<T, RpcError> {
    let value = if value.is_null() { json!({}) } else { value };
    serde_json::from_value(value).map_err(|e| ErrorKind::InvalidParams.error(e.to_string()))
}

pub(crate) fn result<T: serde::Serialize>(value: T) -> Result<Json, RpcError> {
    serde_json::to_value(value).map_err(|e| ErrorKind::Internal.error(e.to_string()))
}

impl Configure {
    async fn describe(&self) -> ConfigDescription {
        // The settings of the profile edited, and its name, as they are at one moment.
        let (effective, profile) = {
            let layers = self.profiles.lock();
            (layers.settings(), layers.engine.editing().map(str::to_string))
        };
        let effective = self.as_it_speaks(effective);
        let language = language(&effective);
        let mut categories: Vec<Labelled> = Vec::new();
        let mut settings = Vec::new();
        // What Auri keeps for itself is no setting of a window; nor is how it is updated, where it is not.
        let shown = |key: &str| self.updates.is_some() || !key.starts_with("update.");
        for spec in auri_config::specs().iter().filter(|s| s.kind != Kind::Kept && shown(s.key)) {
            let category = auri_i18n::setting_category(spec.key);
            if !categories.iter().any(|c| c.id == category) {
                categories.push(Labelled { id: category.to_string(), label: auri_i18n::setting_category_name(language, category) });
            }
            let labelled = |values: &[&str]| {
                values.iter().map(|v| Labelled { id: v.to_string(), label: auri_i18n::choice_label(language, spec.key, v) }).collect()
            };
            let (kind, min, max, choices) = match spec.kind {
                Kind::Bool => ("bool", None, None, Vec::new()),
                Kind::Integer { min, max } => ("integer", Some(min), Some(max), Vec::new()),
                Kind::Word => ("word", None, None, Vec::new()),
                Kind::Name => ("name", None, None, Vec::new()),
                Kind::Folder => ("folder", None, None, Vec::new()),
                Kind::Choice(values) if spec.key == synthesizer::SYNTHESIZER => {
                    ("choice", None, None, labelled(&synthesizer::offered(values, &effective.speech_synthesizer)))
                }
                Kind::Choice(values) => ("choice", None, None, labelled(values)),
                Kind::Choices(values) | Kind::AnyOf(values) => ("choices", None, None, labelled(values)),
                Kind::Kept => continue,
            };
            settings.push(SettingInfo {
                key: spec.key.to_string(),
                category: category.to_string(),
                kind: kind.to_string(),
                min,
                max,
                choices,
                dynamic: depends_on(spec.key).is_some(),
                depends_on: depends_on(spec.key).unwrap_or(&[]).iter().map(|k| k.to_string()).collect(),
                default: to_json(&spec.default_value()),
                value: to_json(&effective.value(spec.key)),
                label: auri_i18n::setting_label(language, spec.key),
                description: auri_i18n::setting_description(language, spec.description),
                // Every setting is in force when it is applied.
                restart: false,
                requires: requires(spec.key).iter().map(|(k, v)| (k.to_string(), v.clone())).collect(),
                group: self.group_of(language, spec.key),
            });
        }
        crate::login_screen::describe(self.secure, language, &mut settings, &mut categories);
        // In the order the categories are listed in, those without words of their own last.
        let place = |id: &str| auri_i18n::SETTING_CATEGORIES.iter().position(|(key, _)| *key == id).unwrap_or(usize::MAX);
        categories.sort_by_key(|c| place(&c.id));
        let (base_only_categories, version) = (profile_methods::base_only(&categories), env!("CARGO_PKG_VERSION").to_string());
        let (secure, updates) = (self.secure, self.updates.as_ref().map(crate::update::Updates::describe));
        ConfigDescription { settings, categories, language: language.code().to_string(), version, profile, base_only_categories, updates, secure }
    }

    /// The name of the group the setting `key` is shown in; empty where it is in none.
    fn group_of(&self, language: auri_i18n::Language, key: &str) -> String {
        let group = auri_i18n::setting_group_name(language, key).unwrap_or_default();
        if self.missing.iter().any(|start| key.starts_with(start)) {
            return auri_i18n::text(language, &auri_i18n::Message::GroupNotInWayland { group });
        }
        group.to_string()
    }

    /// The command `gesture` runs as the keys are now: a chord by the
    /// shortcuts, a plain key by the groups of keys that are on (`mask`, a
    /// bit for each). For input help, from a thread of its own.
    pub(crate) fn command_for(&self, gesture: &auri_input::Gesture, mask: u32) -> Option<String> {
        let state = self.state.blocking_lock();
        let bindings = self.keys(&self.settings(), &state.user);
        if gesture.mods.auri {
            return bindings.chords.command(gesture).map(str::to_string);
        }
        let on = |i: usize| u32::try_from(i).ok().and_then(|i| 1u32.checked_shl(i)).is_some_and(|bit| mask & bit != 0);
        bindings.layers.iter().enumerate().filter(|(i, _)| on(*i)).find_map(|(_, layer)| layer.keymap.command(gesture).map(str::to_string))
    }

    /// What `config.set` and `config.reset` do.
    async fn change(&self, wanted: ConfigSet, reset: bool) -> ConfigSetResult {
        let synthesizer = |s: &Settings| (s.speech_synthesizer.clone(), s.speech_module.clone());
        let before = synthesizer(&self.settings());
        let done = self.set(wanted, reset).await;
        // Another synthesizer has other voices: the ring is told them, once it speaks.
        if synthesizer(&self.settings()) != before {
            self.profiles.then(profiles::Later::Voices);
        }
        self.addons_follow_language();
        done
    }

    /// The changes `values` ask for, checked; what cannot be is told in `problems`.
    fn checked(values: &std::collections::BTreeMap<String, Json>, problems: &mut Vec<SettingProblem>) -> Vec<(&'static str, Value)> {
        let mut changes = Vec::new();
        for (key, value) in values {
            let checked = from_json(value).ok_or_else(|| "is not a value a setting can have".to_string()).and_then(|v| auri_config::check(key, &v));
            match checked {
                Ok((spec, value)) => changes.push((spec.key, value)),
                Err(message) => problems.push(SettingProblem { key: key.clone(), message }),
            }
        }
        changes
    }

    /// Check, apply and save. `reset` puts every setting back to its default.
    async fn set(&self, mut wanted: ConfigSet, reset: bool) -> ConfigSetResult {
        let mut problems = Vec::new();
        let use_during_sign_in = crate::login_screen::take(&mut wanted.values, &mut problems, self.secure);
        let start_after_sign_in = crate::sign_in::take(&mut wanted.values, &mut problems);
        let mut changes: Vec<(&'static str, Value)> = Vec::new();
        if reset {
            changes = auri_config::specs().iter().map(|s| (s.key, s.default_value())).collect();
        }
        changes.extend(Self::checked(&wanted.values, &mut problems));
        if !problems.is_empty() {
            return ConfigSetResult { applied: false, saved: false, problems };
        }
        let state = self.state.lock().await;
        let old = self.settings();
        if !reset {
            changes = self.for_who_speaks(&old, changes);
        }
        let mut new = old.with(&changes);
        // NVDA does not take an automatic connection that lacks what it needs. Only
        // a change of Remote Access is refused: a file that already lacks it must not
        // keep every other setting from being changed.
        if let Some(problem) = remote_problem(&new, language(&old)).filter(|_| old.remote != new.remote) {
            return ConfigSetResult { applied: false, saved: false, problems: vec![problem] };
        }
        // Once nothing can refuse what is asked: the session is changed with the rest.
        problems.extend(start_after_sign_in.and_then(crate::sign_in::apply));

        // The keyboard first: whether keys are captured afterwards is part of what the state owner is told.
        let keyboard = self.apply_keyboard(&old, &new, &state.user).await;
        problems.extend(keyboard.problem);
        if let Some(why) = &keyboard.refused {
            // The keys captured are those of before, or none: the settings say so, and the file keeps what it holds.
            problems.extend(keep_keys(&old, &mut new, &mut changes, why));
        }
        // Into the edited profile, as NVDA writes settings; the symbol level and the speech queue at once.
        let committed = self.commit(&old, &new, &changes, reset);
        if !committed.spoken {
            problems.push(SettingProblem { key: "speech".into(), message: "the speech settings could not be handed to the speech queue".into() });
        }
        // Only keys captured anew, or let go, are news: another setting does not end "released" or "lost".
        let capturing = self.keyboard.as_ref().filter(|_| keyboard.restarted).map(Keyboard::is_running);
        let for_core = CoreSettings { keyboard: capturing, announce_reset: reset, ..core_settings(&committed.now) };
        // Profiles that switched meanwhile are in force too.
        if !self.core.configure(for_core, CORE_WAIT).await || !self.converge(committed.generation).await {
            problems.push(SettingProblem { key: String::new(), message: "Auri did not take the new settings in time".into() });
        }
        if let Some(remote) = self.remote.as_ref().filter(|_| old.remote != committed.now.remote) {
            remote.settings(committed.now.remote.clone());
        }
        if let Some(updates) = &self.updates {
            updates.settings(&committed.now);
        }
        let for_agent = |s: &Settings| (s.agent.clone(), language(s), s.ocr.language.clone());
        if let Some(agent) = self.agent.as_ref().filter(|_| for_agent(&old) != for_agent(&committed.now)) {
            let (settings, language, ocr_language) = for_agent(&committed.now);
            agent.settings(settings, language, ocr_language);
        }

        let saved = match &state.config_path {
            // As NVDA's: in secure mode the settings are in force and that is all.
            None if self.secure => false,
            None => {
                problems.push(SettingProblem {
                    key: String::new(),
                    message: "Auri was started without a configuration file: the settings are not saved".into(),
                });
                false
            }
            // Only what was changed is written: what the files hold otherwise, also what was written into them since Auri started, stays.
            Some(path) => match self.write(path, committed.write).await {
                Ok(()) => true,
                Err(e) => {
                    tracing::warn!(error = %e, "the configuration file was not written");
                    problems.push(SettingProblem { key: String::new(), message: format!("The settings are in force but were not saved: {e}") });
                    false
                }
            },
        };
        // The login screen gets the settings as they are saved now; the administrator's password is
        // waited for with nothing else held, as shortcuts and profiles change meanwhile.
        if let Some(on) = use_during_sign_in {
            let config = state.config_path.clone();
            drop(state);
            problems.extend(crate::login_screen::apply(on, config.as_deref()).await);
        }
        ConfigSetResult { applied: true, saved, problems }
    }

    /// Bring the keyboard backend in line with the settings, and say what became of it.
    async fn apply_keyboard(&self, old: &Settings, new: &Settings, user: &[UserBinding]) -> KeyboardChange {
        let restart = old.auri_keys != new.auri_keys || old.keyboard_enabled != new.keyboard_enabled;
        let Some(keyboard) = self.keyboard.clone() else {
            let wanted = restart && new.keyboard_enabled;
            let problem =
                wanted.then(|| SettingProblem { key: "keyboard.enabled".into(), message: "keys cannot be captured in this session".into() });
            return KeyboardChange { problem, ..KeyboardChange::default() };
        };
        if !restart {
            if layout_of(old) != layout_of(new) || old.browse_trap_keys != new.browse_trap_keys {
                keyboard.set_bindings(&self.keys(new, user));
            }
            if old.multiple_press_timeout != new.multiple_press_timeout {
                keyboard.set_double_press(Duration::from_millis(u64::from(new.multiple_press_timeout)));
            }
            return KeyboardChange::default();
        }
        let with_addons = |s: &Settings| Setup { bindings: self.keys(s, user), ..keyboard_setup(s, user) };
        let (setup, fallback) = (with_addons(new), with_addons(old));
        let (enable, was_enabled) = (new.keyboard_enabled, old.keyboard_enabled);
        // Starting the backend runs a program and waits for a thread: not on a thread that serves others.
        let outcome = tokio::task::spawn_blocking(move || {
            if !enable {
                keyboard.stop();
                return Ok(Vec::new());
            }
            keyboard.start(&setup).inspect_err(|_| {
                // The keys that worked before are better than none.
                if was_enabled && keyboard.start(&fallback).is_err() {
                    tracing::error!("keys are no longer captured: neither the new nor the old Auri keys could be taken");
                }
            })
        })
        .await;
        let refused = |why: String| KeyboardChange { restarted: true, refused: Some(why), problem: None };
        match outcome {
            Ok(Ok(warnings)) => KeyboardChange {
                restarted: true,
                refused: None,
                problem: (!warnings.is_empty()).then(|| SettingProblem { key: "keyboard.auri_keys".into(), message: warnings.join(". ") }),
            },
            Ok(Err(e)) => refused(format!("the Auri keys could not be taken: {e}")),
            Err(_) => refused("the keyboard could not be started anew".into()),
        }
    }
}

/// Write `changes` into the configuration file at `path`, and keep the file
/// as the last good one when it reads without any problem. On a thread for
/// blocking work: writing waits for the disk.
async fn save(path: PathBuf, changes: Vec<(&'static str, Value)>) -> Result<(), String> {
    let written = tokio::task::spawn_blocking(move || {
        auri_config::save(&path, &changes).map_err(|e| e.to_string())?;
        if auri_config::inspect(&path).problems.is_empty() {
            if let Some(dir) = last_good_dir(&path) {
                if let Err(e) = auri_config::keep_last_good(&path, &dir) {
                    tracing::debug!(error = %e, "the configuration was not kept as the last good one");
                }
            }
        }
        Ok(())
    });
    written.await.unwrap_or_else(|_| Err("the file could not be written".into()))
}

/// Where the last good copy of the configuration at `config` is kept:
/// Auri's state directory. Under test, a directory beside `config`, so that
/// no test touches the copy of the person who runs it.
fn last_good_dir(config: &Path) -> Option<PathBuf> {
    if cfg!(test) {
        return config.parent().map(|dir| dir.join("state"));
    }
    auri_config::state_dir()
}

/// The settings that say which keys are captured: they are in force only
/// once the keyboard backend has taken the keys.
const KEY_SETTINGS: [&str; 2] = ["keyboard.auri_keys", "keyboard.enabled"];

/// What became of the keyboard when the settings changed.
#[derive(Default)]
struct KeyboardChange {
    /// The backend was started anew or stopped: whether keys are captured
    /// is news for the state owner.
    restarted: bool,
    /// Why the keys the new settings ask for are not captured. Those of
    /// before are, when they could be taken again.
    refused: Option<String>,
    /// What else the user is told: a key that could not be used, or that
    /// keys cannot be captured in this session.
    problem: Option<SettingProblem>,
}

/// Keep the settings of the keys captured as they were in `old`, in the
/// settings in force (`new`) and in the `changes` that are saved, because
/// the keys asked for could not be taken (`why`). Returns what the user is
/// told for each of them that was to change.
fn keep_keys(old: &Settings, new: &mut Settings, changes: &mut Vec<(&'static str, Value)>, why: &str) -> Vec<SettingProblem> {
    let told = KEY_SETTINGS
        .iter()
        .filter(|key| old.value(key) != new.value(key))
        .map(|key| SettingProblem { key: key.to_string(), message: format!("{why}; it stays as it was") })
        .collect();
    changes.retain(|(key, _)| !KEY_SETTINGS.contains(key));
    *new = new.with(&KEY_SETTINGS.map(|key| (key, old.value(key))));
    told
}

impl Configurator for Configure {
    fn call<'a>(&'a self, name: &'a str, value: Json) -> Pin<Box<dyn Future<Output = Result<Json, RpcError>> + Send + 'a>> {
        Box::pin(async move {
            if self.secure && crate::login_screen::refused_method(name) {
                return Err(ErrorKind::Unavailable.error(crate::login_screen::SECURE));
            }
            match name {
                method::CONFIG_DESCRIBE => result(self.describe().await),
                method::CONFIG_CHOICES => result(self.choices(params(value)?).await?),
                method::CONFIG_SET => result(self.change(params(value)?, false).await),
                method::CONFIG_RESET => result(self.change(ConfigSet::default(), true).await),
                method::SYNTHESIZER_CHOOSE => result(self.choose_synthesizer(params(value)?).await),
                method::KEYMAP_DESCRIBE => result(self.keymap_describe(params(value)?).await),
                method::KEYMAP_PREVIEW => result(self.keymap_preview(params(value)?).await?),
                method::KEYMAP_SET => result(self.keymap_set(params(value)?, false).await),
                method::KEYMAP_RESET => result(self.keymap_set(auri_protocol::KeymapSet::default(), true).await),
                method::KEYMAP_CAPTURE => result(self.keymap_capture(params(value)?).await),
                method::DICTIONARY_DESCRIBE => result(self.dictionary_describe(params(value)?).await?),
                method::DICTIONARY_SET => result(self.dictionary_set(params(value)?).await),
                method::SYMBOLS_DESCRIBE => result(self.symbols_describe(params(value)?).await?),
                method::SYMBOLS_SET => result(self.symbols_set(params(value)?).await),
                name if name.starts_with("remote.") => remote_settings::call(self.remote.as_ref(), name, value).await,
                name if name.starts_with("agent.") => agent_requests::call(self.agent.as_ref(), name, value).await,
                name if name.starts_with("profiles.") => self.profiles_call(name, value).await,
                name if name.starts_with("addons.") => self.addons_call(name, value).await,
                name if name.starts_with("tray.") || name.starts_with("windows.") => self.tray.call(name, value).await,
                // A question of the interface waits for an answer: Auri says that the window asked for does not open.
                method::INTERFACE_DIALOG_PENDING | method::INTERFACE_EXIT_SHOWN | method::INTERFACE_WINDOW_BEHIND => {
                    let news = match name {
                        method::INTERFACE_EXIT_SHOWN => CoreRequest::ExitShown,
                        method::INTERFACE_WINDOW_BEHIND => CoreRequest::WindowBehind,
                        _ => CoreRequest::DialogPending,
                    };
                    if !self.core.try_send(news) {
                        tracing::debug!("the state owner had no room for what the interface tells");
                    }
                    Ok(Json::Null)
                }
                method::INTERFACE_RESTART if self.updates.is_some() => crate::restart::start_again(false).await.map(|_| Json::Null).map_err(|e| ErrorKind::Internal.error(e)),
                // The warning before the screen is made black was answered.
                method::INTERFACE_CURTAIN_ANSWER => {
                    #[derive(serde::Deserialize)]
                    struct Answer {
                        yes: bool,
                    }
                    let Answer { yes } = params(value)?;
                    if !self.core.try_send(CoreRequest::CurtainAnswer(yes)) {
                        tracing::warn!("the state owner had no room for the answer to the Screen Curtain's warning");
                    }
                    Ok(Json::Null)
                }
                _ => Err(ErrorKind::MethodNotFound.error(format!("no method {name:?}"))),
            }
        })
    }
}

#[path = "configure_pronounce.rs"]
mod pronounce_requests;

#[cfg(test)]
#[path = "configure_tests.rs"]
mod tests;
