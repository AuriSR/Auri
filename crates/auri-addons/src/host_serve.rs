//! What passes between the add-ons that run and the state owner: commands
//! and events one way, what the add-ons tell and ask the other.
//!
//! An add-on is allowed what its manifest asked for, which the user saw
//! when the add-on was installed, and nothing more: what it asks beyond is
//! refused here, before the state owner hears of it.

use crate::host::{blocking, locked, Host, Inner};
use crate::process::{Answerer, FromAddon, Note, Source};
use auri_addon::proto::{self, method, permission, CommandCall, Event, EventNote, WireError};
use auri_control::{addon_command_parts, AddonAsk, AddonRun, Addons, ADDON_COMMAND};
use auri_protocol::AddonProblem;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::sync::{Arc, Weak};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

/// How long the state owner has to answer what an add-on asked.
pub(crate) const ANSWER_WAIT: Duration = Duration::from_secs(3);
/// The longest text an add-on may have said or shown in braille, in characters. What it
/// has shown in a window, or puts on the clipboard, is as long as one message may be.
pub(crate) const MAX_SAID: usize = 4000;
/// All the settings of one add-on together, as they are written, are no longer than this
/// in bytes: Auri's greeting, which brings them, has to fit one message.
pub(crate) const MAX_SETTINGS: usize = 16 * 1024;
/// The longest tone an add-on may play, in milliseconds.
const MAX_TONE_MS: u32 = 2000;

/// How loud a tone an add-on asks for is, of 100: as Auri's own (50) when
/// it does not say, or says what is no loudness.
fn volume_of(asked: Option<f64>) -> u8 {
    match asked {
        Some(volume) if volume.is_finite() => (volume.clamp(0.0, 1.0) * 100.0).round() as u8,
        _ => 50,
    }
}

pub(crate) fn cut(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

pub(crate) fn read<T: DeserializeOwned>(params: Value) -> Result<T, WireError> {
    serde_json::from_value(params).map_err(|e| WireError::new("invalid", e.to_string()))
}

pub(crate) fn denied(what: &str) -> WireError {
    WireError::new("denied", format!("the add-on's manifest does not ask for the permission {what:?}"))
}

pub(crate) fn busy() -> WireError {
    WireError::new("busy", "Auri has too much to do")
}

pub(crate) fn unavailable() -> WireError {
    WireError::new("unavailable", "Auri cannot answer this now")
}

/// Whether these settings of one add-on are few enough to keep.
pub(crate) fn settings_fit(values: &std::collections::BTreeMap<String, Value>) -> bool {
    serde_json::to_string(values).is_ok_and(|written| written.len() <= MAX_SETTINGS)
}

impl Addons for Host {
    fn running(&self) -> bool {
        self.0.runs()
    }

    fn generation(&self) -> u64 {
        self.0.started()
    }

    fn command(&self, id: &str, repeat: u8, application: &str) -> AddonRun {
        let Some((addon, command)) = addon_command_parts(id) else { return AddonRun::NotRunning };
        let running = locked(&self.0.running);
        let Some(entry) = running.get(addon) else { return AddonRun::NotRunning };
        let Some(declared) = entry.running.registration.commands.iter().find(|c| c.id == command) else { return AddonRun::NotRunning };
        if !proto::in_apps(&declared.apps, application) {
            return AddonRun::Elsewhere;
        }
        let call = CommandCall { id: command.to_string(), repeat: repeat.max(1) };
        // One that leaves what Auri tells it unread does not run for the user: the key says so.
        if entry.running.tell(method::COMMAND, serde_json::to_value(call).unwrap_or(Value::Null)) {
            AddonRun::Sent
        } else {
            AddonRun::NotRunning
        }
    }

    fn describe(&self, id: &str) -> Option<(String, String)> {
        let (addon, command) = addon_command_parts(id)?;
        let running = locked(&self.0.running);
        let declared = running.get(addon)?.running.registration.commands.iter().find(|c| c.id == command)?;
        Some((declared.name.clone(), declared.description.clone()))
    }

    fn listens(&self, kind: &str) -> bool {
        self.0.listens(kind)
    }

    fn event(&self, event: Event, application: &str) {
        let kind = event.kind();
        let Some((_, needed)) = proto::event::ALL.iter().find(|(k, _)| *k == kind) else { return };
        // With the application the user is in, and without: which one that is, is for
        // those allowed to know of the screen.
        let (mut named, mut unnamed) = (None, None);
        for entry in locked(&self.0.running).values() {
            let wanted = entry.running.registration.events.iter().any(|s| s.kind == kind && proto::in_apps(&s.apps, application));
            if !wanted || !entry.manifest.allows(needed) {
                continue;
            }
            let (params, application) = if entry.manifest.allows(permission::SCREEN) { (&mut named, application) } else { (&mut unnamed, "") };
            let params = params.get_or_insert_with(|| {
                serde_json::to_value(EventNote { event: event.clone(), application: application.to_string() }).unwrap_or(Value::Null)
            });
            entry.running.tell(method::EVENT, params.clone());
        }
    }

    fn key(&self, addon: &str, gesture: &str) -> bool {
        self.0.key(addon, gesture)
    }

    fn filters(&self) -> bool {
        self.0.filters()
    }

    fn filter(&self, text: &str) -> Option<String> {
        self.0.filter(text)
    }
}

/// Wait for the state owner's answer to what an add-on asked, and pass it on.
fn answer_later<T: Send + 'static>(answerer: Answerer, id: u64, answered: oneshot::Receiver<T>, shape: impl FnOnce(T) -> Value + Send + 'static) {
    tokio::spawn(async move {
        let result = match tokio::time::timeout(ANSWER_WAIT, answered).await {
            Ok(Ok(answer)) => Ok(shape(answer)),
            _ => Err(unavailable()),
        };
        answerer.answer(id, result);
    });
}

impl Inner {
    /// Something an add-on told, which needs no answer.
    fn told(&self, addon: &str, name: &str, params: Value) {
        let ask = match name {
            method::SAY => read::<proto::Say>(params).ok().map(|say| AddonAsk::Say { text: cut(&say.text, MAX_SAID), priority: say.priority }),
            method::BRAILLE => read::<proto::Text>(params).ok().map(|t| AddonAsk::Braille(cut(&t.text, MAX_SAID))),
            method::BEEP => read::<proto::Beep>(params)
                .ok()
                .filter(|b| b.hz.is_finite() && (20.0..=20_000.0).contains(&b.hz) && b.ms > 0)
                .map(|b| AddonAsk::Beep { hz: b.hz, ms: b.ms.min(MAX_TONE_MS), volume: volume_of(b.volume) }),
            method::STOP_SPEECH => Some(AddonAsk::StopSpeech),
            method::LOG => {
                if let Ok(text) = read::<proto::Text>(params) {
                    tracing::info!(target: crate::SAID_BY_ADD_ONS, %addon, "{}", cut(&text.text, 400).replace(char::is_control, " "));
                }
                None
            }
            other => {
                tracing::debug!(%addon, method = %other, "an add-on told something Auri does not know");
                None
            }
        };
        if let Some(ask) = ask {
            // When the state owner is behind, what an add-on says is lost rather than kept for later.
            let _ = self.asks.try_send(ask);
        }
    }

    /// Something the add-on `from` asked: answered here, or by the state
    /// owner. One that was ended, or started anew since, is refused: it is
    /// answered, so that it does not wait, and nothing is done for it.
    fn asked(self: &Arc<Self>, from: &Source, id: u64, name: &str, params: Value, answerer: Answerer) {
        let addon = from.addon.as_str();
        let allows = {
            let running = locked(&self.running);
            running
                .get(addon)
                .filter(|e| e.running.instance == from.instance)
                .map(|e| [permission::SCREEN, permission::CLIPBOARD, permission::COMMANDS].map(|p| e.manifest.allows(p)))
        };
        let Some([screen, clipboard, commands]) = allows else { return answerer.answer(id, Err(unavailable())) };
        let sent = match name {
            method::FOCUS if !screen => Err(denied(permission::SCREEN)),
            method::CLIPBOARD_GET | method::CLIPBOARD_SET if !clipboard => Err(denied(permission::CLIPBOARD)),
            method::COMMAND_RUN if !commands => Err(denied(permission::COMMANDS)),
            method::FOCUS => {
                let (reply, answered) = oneshot::channel();
                self.asks.try_send(AddonAsk::Focus(reply)).map_err(|_| busy()).map(|()| answer_later(answerer.clone(), id, answered, |object| json!({ "object": object })))
            }
            method::CLIPBOARD_GET => {
                let (reply, answered) = oneshot::channel();
                self.asks.try_send(AddonAsk::ClipboardGet(reply)).map_err(|_| busy()).map(|()| answer_later(answerer.clone(), id, answered, |text| json!({ "text": text })))
            }
            method::CLIPBOARD_SET => read::<proto::Text>(params).and_then(|text| {
                let (reply, answered) = oneshot::channel();
                let ask = AddonAsk::ClipboardSet { text: text.text, reply };
                self.asks.try_send(ask).map_err(|_| busy()).map(|()| answer_later(answerer.clone(), id, answered, |done| json!({ "done": done })))
            }),
            method::COMMAND_RUN => read::<CommandCall>(params).and_then(|call| {
                // An add-on runs Auri's commands, not those of add-ons: none can set another going in circles.
                if call.id.starts_with(ADDON_COMMAND) {
                    return Err(WireError::new("invalid", "an add-on cannot run the command of an add-on"));
                }
                let (reply, answered) = oneshot::channel();
                let ask = AddonAsk::Run { id: call.id, repeat: call.repeat.clamp(1, 3), reply };
                self.asks.try_send(ask).map_err(|_| busy()).map(|()| answer_later(answerer.clone(), id, answered, |done| json!({ "done": done })))
            }),
            method::MESSAGE => read::<proto::ShowMessage>(params).and_then(|shown| {
                let (reply, answered) = oneshot::channel();
                let ask = AddonAsk::Message { title: cut(&shown.title, 200), text: shown.text, reply };
                self.asks.try_send(ask).map_err(|_| busy()).map(|()| answer_later(answerer.clone(), id, answered, |done| json!({ "done": done })))
            }),
            method::SETTING_SET => read::<proto::SettingSet>(params).map(|set| {
                let done = self.keep_setting(from, set);
                answerer.answer(id, Ok(json!({ "done": done })));
            }),
            other => self.reach(from, id, other, params, &answerer),
        };
        if let Err(refused) = sent {
            answerer.answer(id, Err(refused));
        }
    }

    /// An add-on changed one of its own settings: kept when it is a value the setting can have.
    fn keep_setting(self: &Arc<Self>, from: &Source, set: proto::SettingSet) -> bool {
        let addon = from.addon.as_str();
        {
            let mut running = locked(&self.running);
            let Some(entry) = running.get_mut(addon).filter(|e| e.running.instance == from.instance) else { return false };
            let Some(declared) = entry.running.registration.settings.iter().find(|s| s.key == set.key) else { return false };
            if !crate::settings::fits(declared, &set.value) {
                return false;
            }
            let mut values = entry.values.clone();
            if set.value == declared.default {
                values.remove(&set.key);
            } else {
                values.insert(set.key, set.value);
            }
            // What it has already is not written again.
            if values == entry.values {
                return true;
            }
            if !settings_fit(&values) {
                return false;
            }
            entry.values = values;
            self.to_save(addon, entry.values.clone());
        }
        let (host, id) = (self.clone(), addon.to_string());
        tokio::spawn(async move {
            if let Some(Err(e)) = blocking(move || host.save_settings(&id)).await {
                tracing::warn!(error = %e, "the settings of an add-on were not saved");
            }
        });
        true
    }

    /// An add-on's program ended by itself.
    fn exited(&self, addon: &str, instance: u64) {
        let was = {
            let mut running = locked(&self.running);
            if running.get(addon).is_none_or(|e| e.running.instance != instance) {
                return;
            }
            running.remove(addon).map(|e| (e.name, e.place))
        };
        let Some((name, place)) = was else { return };
        tracing::warn!(%addon, "an add-on stopped working");
        locked(&self.failed).insert(addon.to_string(), (place, std::time::Instant::now()));
        locked(&self.problems).insert(addon.to_string(), AddonProblem::Stopped);
        self.tell_changed();
        self.tell_failed(&name, true);
    }
}

/// Look at what the add-ons do, for as long as there is a host.
pub(crate) async fn serve(host: Weak<Inner>, mut notes: mpsc::Receiver<Note>) {
    while let Some(note) = notes.recv().await {
        let Some(host) = host.upgrade() else { return };
        let (addon, instance) = (note.from.addon.as_str(), note.from.instance);
        // What an add-on that was ended, or started anew, still had to say is not listened to.
        let current = || locked(&host.running).get(addon).is_some_and(|e| e.running.instance == instance);
        match note.what {
            FromAddon::Log(line) => tracing::info!(target: crate::SAID_BY_ADD_ONS, %addon, "{line}"),
            FromAddon::Tell { method, params } if current() => host.told(addon, &method, params),
            FromAddon::Ask { id, method, params, answerer } => host.asked(&note.from, id, &method, params, answerer),
            FromAddon::Exited { asked: false } => host.exited(addon, instance),
            _ => {}
        }
    }
}
