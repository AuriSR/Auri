//! Choosing what speaks, as NVDA's Select Synthesizer dialog does: the
//! synthesizer is changed at once, each has voice settings of its own (NVDA
//! keeps them under the name of the synthesizer), and one that cannot start
//! leaves everything as it was.

use super::{speech_settings, Configure, Settings, Value};
use auri_control::SettingValue;
use auri_protocol::{ConfigSet, ConfigSetResult, SynthesizerChosen};
use auri_speech::Synthesizer;
use std::time::Duration;

/// How long a synthesizer that is chosen may take to start: the speech
/// server may have to be started first.
const START_WAIT: Duration = Duration::from_secs(10);

pub(super) const SYNTHESIZER: &str = "speech.synthesizer";
/// The settings that keep the voice settings of the synthesizers that do not speak.
const KEPT: &str = "speech.kept_";

/// What each synthesizer has of its own: the voice settings NVDA keeps for each.
pub(super) const ITS_OWN: [&str; 7] =
    ["speech.voice", "speech.variant", "speech.rate", "speech.rate_boost", "speech.pitch", "speech.inflection", "speech.volume"];

/// The setting that keeps the voice settings of the synthesizer `name` while another speaks.
fn kept_in(name: &str) -> Option<&'static str> {
    auri_config::specs().iter().map(|s| s.key).find(|key| key.strip_prefix(KEPT) == Some(name))
}

/// Those of `values` that can be chosen on this computer: what is not
/// installed is not listed, as NVDA lists none of the kind. The one that is
/// set (`now`) always is.
pub(super) fn offered(values: &[&'static str], now: &str) -> Vec<&'static str> {
    let installed = |value: &str| match Synthesizer::from_key(value) {
        Synthesizer::SpeechServer => true,
        Synthesizer::Espeak => auri_espeak::installed(),
        Synthesizer::Eloquence => auri_eloquence::installed(),
    };
    values.iter().copied().filter(|value| *value == now || installed(value)).collect()
}

/// `settings` as they are kept: each voice setting by its name, but for those that are not set.
fn to_keep(settings: &Settings) -> Vec<String> {
    let kept = |key: &&str| {
        let value = match settings.value(key) {
            Value::Bool(b) => b.to_string(),
            Value::Integer(i) => i.to_string(),
            Value::Text(t) => t,
            Value::List(_) | Value::Unset => return None,
        };
        Some(format!("{}={value}", key.strip_prefix("speech.")?))
    };
    ITS_OWN.iter().filter_map(kept).collect()
}

/// The value `kept` holds for the setting `key`; its default when it holds none, or none that can be.
fn from_kept(kept: &[String], key: &'static str) -> Option<Value> {
    let default = auri_config::specs().iter().find(|s| s.key == key)?.default_value();
    let name = key.strip_prefix("speech.")?;
    let text = kept.iter().find_map(|k| k.strip_prefix(name)?.strip_prefix('='));
    let value = text.and_then(|text| {
        let value = match default {
            Value::Bool(_) => Value::Bool(text.parse().ok()?),
            Value::Integer(_) => Value::Integer(text.parse().ok()?),
            _ => Value::Text(text.to_string()),
        };
        auri_config::check(key, &value).ok().map(|(_, value)| value)
    });
    Some(value.unwrap_or(default))
}

/// Whether the voice settings of one are those of the other: Speech
/// Dispatcher's eSpeak NG and Auri's have the same voices, on the same scales.
fn alike(one: &str, other: &str) -> bool {
    let espeak = |name: &str| matches!(Synthesizer::from_key(name), Synthesizer::SpeechServer | Synthesizer::Espeak);
    espeak(one) && espeak(other)
}

/// `settings` as `other` speaks by them where it stands in for the synthesizer
/// they set: with the voice settings kept for it. `None`: it has none of its
/// own (it is the one that is set, or the same ones mean the same to it).
pub(super) fn as_stand_in(settings: &Settings, other: Synthesizer) -> Option<Settings> {
    let (set, other) = (settings.speech_synthesizer.as_str(), other.key());
    let own = match settings.value(kept_in(other)?) {
        Value::List(own) => own,
        _ => Vec::new(),
    };
    if set == other || (own.is_empty() && alike(set, other)) {
        return None;
    }
    let mut its: Vec<(&str, Value)> = ITS_OWN.iter().filter_map(|key| Some((*key, from_kept(&own, key)?))).collect();
    its.push((SYNTHESIZER, Value::Text(other.into())));
    Some(settings.with(&its))
}

/// `changes`, and where another synthesizer is among them, what that brings:
/// the voice settings of the one that speaks (`settings`) are kept, and those
/// kept for the other are in force again. One that never spoke takes them
/// over from the one before where they mean the same to it, and starts with
/// the defaults else, as NVDA's do. What is changed too is what the change
/// says. `None`: the synthesizer stays.
pub(super) fn with_its_own(settings: &Settings, changes: &[(&'static str, Value)]) -> Option<Vec<(&'static str, Value)>> {
    let mut all = changes.to_vec();
    let before = settings.speech_synthesizer.as_str();
    let Some(Value::Text(chosen)) = changes.iter().rev().find(|(key, _)| *key == SYNTHESIZER).map(|(_, value)| value) else { return None };
    let (keeps, kept) = (kept_in(before)?, kept_in(chosen)?);
    if chosen == before {
        return None;
    }
    let changed = |key: &str| changes.iter().any(|(changed, _)| *changed == key);
    if !changed(keeps) {
        all.push((keeps, Value::List(to_keep(settings))));
    }
    let own = match settings.value(kept) {
        Value::List(own) => own,
        _ => Vec::new(),
    };
    let takes_over = own.is_empty() && alike(before, chosen);
    for key in ITS_OWN.into_iter().filter(|key| !changed(key)) {
        let value = if takes_over { Some(settings.value(key)) } else { from_kept(&own, key) };
        all.extend(value.map(|value| (key, value)));
    }
    if !changed(kept) {
        all.push((kept, Value::List(Vec::new())));
    }
    Some(all)
}

impl Configure {
    /// The synthesizer that stands in for the one `settings` set, which could not start.
    fn stands_in(&self, settings: &Settings) -> Option<Synthesizer> {
        self.speaks.instead_of(Synthesizer::from_key(&settings.speech_synthesizer))
    }

    /// `settings` as a window shows them: the synthesizer is the one that
    /// speaks (NVDA's dialog shows that), with its own voice settings, also
    /// when it speaks because the one that is set could not start.
    pub(super) fn as_it_speaks(&self, mut settings: Settings) -> Settings {
        let Some(speaks) = self.stands_in(&settings) else { return settings };
        if let Some(own) = as_stand_in(&settings, speaks) {
            return own;
        }
        settings.speech_synthesizer = speaks.key().to_string();
        settings
    }

    /// `changes` of the settings `now`: while a synthesizer stands in for the
    /// one that is set, the voice settings among them are its own, as NVDA
    /// has them, and are kept for it. With a synthesizer among them they are that one's.
    pub(super) fn for_who_speaks(&self, now: &Settings, changes: Vec<(&'static str, Value)>) -> Vec<(&'static str, Value)> {
        let speaks = self.stands_in(now).filter(|_| changes.iter().all(|(key, _)| *key != SYNTHESIZER));
        let of_its_own = speaks.and_then(|speaks| Some((kept_in(speaks.key())?, as_stand_in(now, speaks)?)));
        let Some((kept, own)) = of_its_own else { return changes };
        let (its, mut all): (Vec<_>, Vec<_>) = changes.into_iter().partition(|(key, _)| ITS_OWN.contains(key));
        if !its.is_empty() {
            all.push((kept, Value::List(to_keep(&own.with(&its)))));
        }
        all
    }

    /// Where the change of the setting `key` a command made is kept: see [`Self::for_who_speaks`].
    pub(super) fn of_who_speaks(&self, key: &'static str, value: SettingValue) -> (&'static str, SettingValue) {
        if !ITS_OWN.contains(&key) {
            return (key, value);
        }
        let changes = self.for_who_speaks(&self.settings(), vec![(key, super::profiles::value_of(value.clone()))]);
        match changes.into_iter().next() {
            Some((kept, Value::List(own))) => (kept, SettingValue::List(own)),
            _ => (key, value),
        }
    }

    /// NVDA's Select Synthesizer dialog was answered. The synthesizer is
    /// started first, with the settings as they would be; only when it
    /// speaks are they changed, in force and in the files. One that cannot
    /// start changes nothing.
    pub(super) async fn choose_synthesizer(&self, wanted: ConfigSet) -> SynthesizerChosen {
        let mut problems = Vec::new();
        let changes = Self::checked(&wanted.values, &mut problems);
        // Without a voice of its own (a run that is recorded) nothing is to be waited for.
        if self.ssip.is_none() || !problems.is_empty() {
            let done = self.change(wanted, false).await;
            return SynthesizerChosen { loaded: done.applied, done };
        }
        let then = {
            let mut layers = self.profiles.lock().clone();
            layers.edit(&changes);
            layers.settings()
        };
        let chosen = Synthesizer::from_key(&then.speech_synthesizer);
        self.speaks.ask(chosen);
        // It is changed between utterances: what is being said ends here, as it does in NVDA.
        self.speech.cancel_all();
        // Settings that did not change are handed over all the same: one that failed before is tried again.
        self.speech.configure(speech_settings(&then));
        let loaded = self.speaks.answer(chosen, START_WAIT).await;
        let done = if loaded {
            self.change(wanted, false).await
        } else {
            tracing::warn!(synthesizer = chosen.key(), "the synthesizer that was chosen could not start: nothing is changed");
            ConfigSetResult { applied: true, ..ConfigSetResult::default() }
        };
        if !loaded || !done.applied {
            self.speech.configure(speech_settings(&self.settings()));
        }
        SynthesizerChosen { loaded: loaded && done.applied, done }
    }
}

#[cfg(test)]
#[path = "configure_synthesizer_tests.rs"]
mod tests;
