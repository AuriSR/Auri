//! What the speech server, or Auri's own eSpeak NG, offers while Auri runs:
//! the server's synthesizers, the voices of the one in use and the variants
//! of those voices, for the settings window and for the synth settings ring.
//!
//! A synthesizer that has variants of its voices is listed by the speech
//! server with every voice in every variant (eSpeak NG: fifteen thousand
//! entries). They are chosen from as NVDA has them: the voice from the
//! voices, the variant from the variants.

use super::{language, Configure};
use auri_config::Value;
use auri_control::{CoreRequest, SynthVoice, SynthVoices};
use auri_protocol::{ChoiceList, ConfigChoices, ErrorKind, Labelled, RpcError, MAX_LINE};
use auri_speech::ssip::{VoiceChoice, VoiceInfo};
use auri_speech::Synthesizer;
use std::time::Duration;

/// How long the speech server may take to list its synthesizers or voices.
const LIST_WAIT: Duration = Duration::from_secs(4);
/// How long the synthesizer the settings name is waited for, to speak: the queue
/// changes it between its utterances.
const ENGINE_WAIT: Duration = Duration::from_secs(3);
/// How long a list of voices is answered from before the speech server is asked again.
const LIST_KEPT: Duration = Duration::from_secs(60);
/// Room a list of choices may take on a line of the protocol.
const CHOICES_BUDGET: usize = MAX_LINE * 3 / 4;

/// The settings whose choices are listed when they are asked for, by the
/// synthesizer or, of the braille tables, from the files there are; each
/// with the settings its list depends on.
pub(super) fn depends_on(key: &str) -> Option<&'static [&'static str]> {
    match key {
        "speech.module" => Some(&["speech.synthesizer"]),
        "speech.voice" => Some(&["speech.synthesizer", "speech.module"]),
        "speech.variant" => Some(&["speech.synthesizer", "speech.module", "speech.voice"]),
        "braille.table" | "braille.input_table" | "speech.output_device" => Some(&[]),
        _ => None,
    }
}

/// Whose voices were listed: a synthesizer's, of the speech server also its output module's.
pub(crate) type ListedOf = (Synthesizer, Option<String>);

/// The words a voice is listed and said with: its name and its language.
/// A blank at the end of the name is part of what the voice is set with,
/// not of what is shown.
fn words(voice: &VoiceInfo) -> String {
    if voice.language.is_empty() {
        voice.name.trim().to_string()
    } else {
        format!("{}, {}", voice.name.trim(), voice.language)
    }
}

impl Configure {
    /// The voices of the synthesizer `module` (`None`: of the one the speech
    /// server uses by default) and their variants. None without a speech
    /// server, or when it does not list them in time.
    ///
    /// The speech queue asks the server, between its utterances: asked as
    /// an utterance is handed to it, the server may stop speaking (see
    /// `auri_speech::queue::LIST_QUIET`). What it listed is kept for a
    /// while, so that the window that shows voices and variants, and lists
    /// the variants anew for each voice that is chosen, asks once.
    ///
    /// Those in Auri itself list their voices themselves; so does the speech
    /// server while it is not the one that speaks.
    async fn voice_choice(&self, synthesizer: Synthesizer, module: Option<String>) -> VoiceChoice {
        let Some(config) = &self.ssip else { return VoiceChoice::default() };
        // A name goes on a line of the speech server's protocol: only a checked one does.
        let module = module.filter(|m| synthesizer == Synthesizer::SpeechServer && auri_config::check("speech.module", &Value::Text(m.clone())).is_ok());
        let of = (synthesizer, module.clone());
        let mut kept = self.listed.lock().await;
        if let Some((_, _, choice)) = kept.as_ref().filter(|(listed, at, _)| *listed == of && at.elapsed() < LIST_KEPT) {
            return choice.clone();
        }
        let named = |key: &str, name: &str| auri_config::check(key, &Value::Text(name.to_string())).is_ok();
        // The speech server says nothing meanwhile (another speaks, whatever the
        // settings ask): it is asked directly. Otherwise between its utterances.
        let server_quiet = self.speaks.now() != Synthesizer::SpeechServer;
        let listed = match synthesizer {
            Synthesizer::Espeak => tokio::task::spawn_blocking(auri_espeak::voices).await.ok().and_then(Result::ok).unwrap_or_default(),
            Synthesizer::Eloquence => tokio::task::spawn_blocking(auri_eloquence::voices).await.ok().and_then(Result::ok).unwrap_or_default(),
            Synthesizer::SpeechServer if server_quiet => {
                let asked = auri_speech::ssip::list_voices(config, module.as_deref());
                tokio::time::timeout(LIST_WAIT, asked).await.ok().and_then(Result::ok).unwrap_or_default()
            }
            Synthesizer::SpeechServer => tokio::time::timeout(LIST_WAIT, self.speech.voices(module.clone())).await.unwrap_or_default(),
        };
        let mut choice = auri_speech::ssip::by_variant(listed.into_iter().filter(|v| named("speech.voice", &v.name)).collect());
        choice.variants.retain(|v| named("speech.variant", v));
        // A server that listed nothing is asked again the next time.
        if !choice.voices.is_empty() {
            *kept = Some((of, std::time::Instant::now(), choice.clone()));
        }
        choice
    }

    /// Hand the state owner the voices of the synthesizer in use, for the
    /// synth settings ring (it is not waited for), and have the symbols said
    /// in the language of the voice that is set.
    pub(crate) async fn tell_core_voices(&self) {
        let settings = self.settings();
        // The one that speaks, as NVDA's ring has the synthesizer it fell back to: the one the
        // settings name once the queue has changed to it, or the one before, which goes on when
        // it could not start.
        self.speaks.wait_for(Synthesizer::from_key(&settings.speech_synthesizer), ENGINE_WAIT).await;
        self.tell_voices().await;
    }

    /// The same, of the synthesizer that speaks now, whatever the settings
    /// ask for: as Auri starts, when what speaks has been decided.
    pub(crate) async fn tell_voices(&self) {
        let speaks = self.speaks.now();
        let choice = self.voice_choice(speaks, self.settings().speech_module).await;
        self.voices_speak(choice.voices.iter().map(|v| (v.name.clone(), v.language.clone())).collect());
        let voices =
            choice.voices.iter().zip(&choice.varied).map(|(v, varied)| SynthVoice { name: v.name.clone(), words: words(v), varied: *varied });
        let voices = SynthVoices { synthesizer: Some(speaks), voices: voices.collect(), variants: choice.variants };
        if !self.core.try_send(CoreRequest::Voices(voices)) {
            tracing::debug!("the state owner had no room for the list of voices");
        }
    }

    /// What a setting can be chosen from, where it is listed on request.
    pub(super) async fn choices(&self, asked: ConfigChoices) -> Result<ChoiceList, RpcError> {
        if depends_on(&asked.key).is_none() {
            return Err(ErrorKind::InvalidParams.error(format!("{} has no list of choices to ask for", asked.key)));
        }
        let (language, current, synthesizer, module, voice) = {
            let effective = self.as_it_speaks(self.settings());
            // As the user has it in the window, not applied yet; otherwise as it is in force.
            let given = |key: &str, in_force: &Option<String>| match asked.given.get(key) {
                Some(value) => value.as_str().filter(|v| !v.is_empty()).map(str::to_string),
                None => in_force.clone(),
            };
            let synthesizer = Synthesizer::from_key(&given("speech.synthesizer", &Some(effective.speech_synthesizer.clone())).unwrap_or_default());
            let module = given("speech.module", &effective.speech_module);
            let voice = given("speech.voice", &effective.speech_voice);
            (language(&effective), effective.value(&asked.key), synthesizer, module, voice)
        };
        let listed: Vec<Labelled> = match (&self.ssip, asked.key.as_str()) {
            (_, "braille.table" | "braille.input_table") => {
                let typed = asked.key == "braille.input_table";
                let tables = tokio::task::spawn_blocking(move || auri_braille::tables::listed(typed)).await.unwrap_or_default();
                let named = |file: &str| auri_config::check(&asked.key, &Value::Text(file.to_string())).is_ok();
                tables.into_iter().filter(|(file, _)| named(file)).map(|(id, label)| Labelled { id, label }).collect()
            }
            (_, "speech.output_device") => {
                let outputs = crate::ducking_pactl::outputs().await;
                outputs.into_iter().filter(|(name, _)| auri_config::check(&asked.key, &Value::Text(name.clone())).is_ok()).map(|(id, label)| Labelled { id, label }).collect()
            }
            (None, _) => Vec::new(),
            // Only the speech server has output modules.
            (Some(_), "speech.module") if synthesizer != Synthesizer::SpeechServer => Vec::new(),
            (Some(config), "speech.module") => {
                let modules = tokio::time::timeout(LIST_WAIT, auri_speech::ssip::list_output_modules(config)).await;
                modules.ok().and_then(Result::ok).unwrap_or_default().into_iter().map(|m| Labelled { id: m.clone(), label: m }).collect()
            }
            (Some(_), "speech.voice") => {
                self.voice_choice(synthesizer, module).await.voices.iter().map(|v| Labelled { label: words(v), id: v.name.clone() }).collect()
            }
            // The variants of the voice that is chosen: none for a voice that has none, or while no voice is chosen.
            (Some(_), _) => {
                let choice = self.voice_choice(synthesizer, module).await;
                let varied = choice.voices.iter().zip(&choice.varied).any(|(v, varied)| *varied && Some(&v.name) == voice.as_ref());
                choice.variants.into_iter().filter(|_| varied).map(|v| Labelled { id: v.clone(), label: v }).collect()
            }
        };
        // "Not set" first; then what is set now, also when the server does not list it (any more).
        let mut choices = vec![Labelled { id: String::new(), label: auri_i18n::choice_label(language, &asked.key, "") }];
        if let Value::Text(now) = current {
            if !listed.iter().any(|c| c.id == now) {
                choices.push(Labelled { id: now.clone(), label: now });
            }
        }
        let (mut used, mut more) = (0usize, false);
        for choice in listed {
            used += choice.id.len() + choice.label.len() + 24;
            if used > CHOICES_BUDGET {
                more = true;
                break;
            }
            if !choices.iter().any(|c| c.id == choice.id) {
                choices.push(choice);
            }
        }
        Ok(ChoiceList { choices, more })
    }
}

#[cfg(test)]
#[path = "configure_voices_tests.rs"]
mod tests;
