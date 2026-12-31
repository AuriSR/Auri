//! How Auri speaks, changed from the keyboard: NVDA's speech modes
//! (NVDA+S) and its synth settings ring (NVDA+Control+arrows).
//!
//! The speech modes are NVDA's, in its order and with its names: off, beeps,
//! talk, and on-demand, in which only the commands that report something
//! (read the line, the focus, the title, say all …: NVDA's scripts with
//! `speakOnDemand`) speak. Auri+S goes to the next of them, as
//! `script_speechMode` does, and says the mode it went to in talk. The mode
//! is not kept: Auri starts in talk, as NVDA does.
//!
//! The ring holds what the synthesizer lets be changed, in NVDA's order:
//! the voice (when the speech server lists the synthesizer's voices), the
//! variant (while the voice that is chosen has variants, as eSpeak NG's
//! have), the rate, the pitch and the volume, and starts at the rate; with
//! eSpeak NG in Auri itself, also its rate boost after the rate and its
//! inflection after the pitch, as NVDA's eSpeak NG has them
//! (`initialSettingsRingSetting`). A change is in force at once, said as
//! NVDA's `"%s %s"` says it ("Rate 30") in the new voice, and kept in the
//! configuration file as NVDA keeps it in its configuration. The numbers
//! are Auri's own, -100 to 100 as the settings window has them: a step is
//! a twentieth of that (NVDA's `normalStep` of 5 on its 0 to 100), a large
//! step four times as much (its `largeStep` twice).

use super::*;
use auri_speech::SpeechSettings;

/// A step of the rate, the pitch and the volume, on their scale of -100 to 100.
const STEP: i64 = 10;
/// A large step of them.
const LARGE_STEP: i64 = 40;
/// A large step through the voices or the variants: NVDA's `largeStep` of 10, twice.
const LARGE_VOICE_STEP: i64 = 20;
/// A step of the inflection, on its scale of 0 to 100 (NVDA's `normalStep`), and a large one.
const INFLECTION_STEP: i64 = 5;
const LARGE_INFLECTION_STEP: i64 = 20;

/// NVDA's speech modes, in its order (`SpeechMode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum SpeechMode {
    Off,
    Beeps,
    #[default]
    Talk,
    OnDemand,
}

impl SpeechMode {
    const ALL: [SpeechMode; 4] = [SpeechMode::Off, SpeechMode::Beeps, SpeechMode::Talk, SpeechMode::OnDemand];

    /// The mode after this one: the next in NVDA's order, the first after the last.
    fn next(self) -> SpeechMode {
        let at = SpeechMode::ALL.iter().position(|m| *m == self).unwrap_or(0);
        SpeechMode::ALL[(at + 1) % SpeechMode::ALL.len()]
    }

    /// Its name in the words of the messages.
    pub(super) fn key(self) -> &'static str {
        match self {
            SpeechMode::Off => "off",
            SpeechMode::Beeps => "beeps",
            SpeechMode::Talk => "talk",
            SpeechMode::OnDemand => "on-demand",
        }
    }
}

/// The commands that speak in on-demand mode: those of NVDA's that report
/// something (`speakOnDemand=True` in its global commands) that Auri has.
pub(super) fn speaks_on_demand(id: &str) -> bool {
    matches!(
        id,
        "read.line"
            | "read.selection"
            | "read.focus"
            | "read.window-title"
            | "read.status-bar"
            | "read.say-all"
            | "speech.repeat-last"
            | "speech.mode"
            | "read.time"
            | "read.battery"
            | "read.clipboard"
            | "read.link-destination"
            | "read.foreground"
            | "help.input"
            | "profiles.report"
            | "review.current-object"
            | "read.details"
            | "read.formatting"
            | "read.comment"
            | "read.formula"
            | "cursor.report"
            | "touch.current"
            // Orca's notification presenter, which reports what came before.
            | "notifications.last"
            | "notifications.previous"
            | "notifications.next"
            | "notifications.list"
            | "notifications.actions"
    ) || id.starts_with("review.current-")
        || id.starts_with("said.")
        || id.starts_with("math.read-")
        || id.starts_with("resources.")
        || id.starts_with("math.describe-")
}

/// One setting of the ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Voice,
    Variant,
    Rate,
    RateBoost,
    Pitch,
    Inflection,
    Volume,
}

impl Item {
    fn key(self) -> &'static str {
        match self {
            Item::Voice => "voice",
            Item::Variant => "variant",
            Item::Rate => "rate",
            Item::RateBoost => "rate-boost",
            Item::Pitch => "pitch",
            Item::Inflection => "inflection",
            Item::Volume => "volume",
        }
    }
}

/// The synth settings ring: where it is, and the voices it goes through.
#[derive(Debug)]
pub(super) struct Ring {
    current: Item,
    /// The voices of the synthesizer in use and their variants. No voices:
    /// the ring has no voice.
    voices: auri_control::SynthVoices,
}

impl Default for Ring {
    fn default() -> Self {
        Ring { current: Item::Rate, voices: auri_control::SynthVoices::default() }
    }
}

impl Ring {
    /// The voices the speech server lists for the synthesizer in use.
    pub(super) fn set_voices(&mut self, voices: auri_control::SynthVoices) {
        self.voices = voices;
    }

    /// The synthesizer that speaks, where another than the one of `settings` does.
    fn speaks(&self, settings: &SpeechSettings) -> auri_speech::Synthesizer {
        self.voices.synthesizer.unwrap_or(settings.synthesizer)
    }

    /// Whether the voice `chosen` can be spoken in the variants.
    fn varied(&self, chosen: Option<&str>) -> bool {
        !self.voices.variants.is_empty() && self.voices.voices.iter().any(|v| v.varied && Some(v.name.as_str()) == chosen)
    }

    /// The settings it holds while the voice `chosen` is set, in NVDA's
    /// order; those of eSpeak NG's own while it speaks in Auri itself
    /// (`espeak`). Where the ring was on one it holds no longer, it goes to
    /// the rate, where it starts.
    fn items(&mut self, chosen: Option<&str>, boosts: bool) -> Vec<Item> {
        let voice = (!self.voices.voices.is_empty()).then_some(Item::Voice);
        let variant = self.varied(chosen).then_some(Item::Variant);
        let own = |item: Item| boosts.then_some(item);
        let items: Vec<Item> = voice
            .into_iter()
            .chain(variant)
            .chain([Some(Item::Rate), own(Item::RateBoost), Some(Item::Pitch), own(Item::Inflection), Some(Item::Volume)].into_iter().flatten())
            .collect();
        if !items.contains(&self.current) {
            self.current = Item::Rate;
        }
        items
    }
}

/// How the ring moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RingMove {
    Next,
    Previous,
    /// The value of the setting up (true) or down, by a step or a large one.
    Change {
        up: bool,
        large: bool,
    },
}

impl RingMove {
    pub(super) fn of_command(id: &str) -> Option<RingMove> {
        Some(match id {
            "speech.ring-next" => RingMove::Next,
            "speech.ring-previous" => RingMove::Previous,
            "speech.ring-increase" => RingMove::Change { up: true, large: false },
            "speech.ring-decrease" => RingMove::Change { up: false, large: false },
            "speech.ring-increase-large" => RingMove::Change { up: true, large: true },
            "speech.ring-decrease-large" => RingMove::Change { up: false, large: true },
            _ => return None,
        })
    }
}

impl<P: Provider> Core<P> {
    /// Auri+S: the next speech mode. Speech stops, the new mode is said in
    /// talk, and then is in force (NVDA's `script_speechMode`).
    pub(super) fn cycle_speech_mode(&mut self, at: Instant) {
        let next = self.speech_mode.next();
        self.speech.cancel_all();
        self.speech_mode = SpeechMode::Talk;
        self.say_result(&self.msg(Message::SpeechMode { mode: next.key() }), Some(at));
        self.speech_mode = next;
    }

    /// Whether what is about to be said is spoken, in the speech mode in force.
    pub(super) fn speaks(&self) -> bool {
        match self.speech_mode {
            SpeechMode::Talk => true,
            SpeechMode::Off | SpeechMode::Beeps => false,
            // A command that reports, and a reading of all that one started.
            SpeechMode::OnDemand => self.on_demand || self.say_all.is_some() || self.browse.reading.is_some(),
        }
    }

    /// In the speech mode of beeps, what would have been said is a beep.
    pub(super) fn beeps_instead(&self) -> bool {
        self.speech_mode == SpeechMode::Beeps
    }

    /// A key of the synth settings ring.
    pub(super) fn ring_command(&mut self, how: RingMove, at: Instant) {
        let chosen = self.spoken_by().voice;
        let own = self.ring.speaks(&self.cfg.speech).boosts_and_inflects();
        let items = self.ring.items(chosen.as_deref(), own);
        if items.is_empty() {
            return self.say_result(&self.msg(Message::NoSynthSettings), Some(at));
        }
        let at_item = items.iter().position(|i| *i == self.ring.current).unwrap_or(0);
        match how {
            RingMove::Next => self.ring.current = items[(at_item + 1) % items.len()],
            RingMove::Previous => self.ring.current = items[(at_item + items.len() - 1) % items.len()],
            RingMove::Change { up, large } => self.change_ring_setting(up, large),
        }
        let item = self.ring.current;
        let value = self.ring_value(item);
        self.say_result(&self.msg(Message::RingSetting { setting: item.key(), value: &value }), Some(at));
    }

    /// How the synthesizer that speaks is to speak: one that stands in for
    /// the one that is set has voice settings of its own, as in NVDA.
    fn spoken_by(&self) -> SpeechSettings {
        self.cfg.speech.for_synthesizer(self.ring.speaks(&self.cfg.speech))
    }

    /// What the setting `item` is set to, as it is said.
    fn ring_value(&self, item: Item) -> String {
        let s = self.spoken_by();
        match item {
            Item::Voice => {
                let chosen = s.voice.as_deref();
                match self.ring.voices.voices.iter().find(|v| Some(v.name.as_str()) == chosen) {
                    Some(voice) => voice.words.clone(),
                    None => chosen.map_or_else(|| self.msg(Message::DefaultVoice), str::to_string),
                }
            }
            Item::Variant => s.variant.clone().unwrap_or_else(|| self.msg(Message::NoVariant)),
            Item::Rate => s.rate.unwrap_or(0).to_string(),
            Item::RateBoost => self.msg(Message::OnOff { on: s.rate_boost }),
            Item::Pitch => s.pitch.unwrap_or(0).to_string(),
            Item::Inflection => s.inflection.unwrap_or(auri_speech::NVDA_INFLECTION).to_string(),
            Item::Volume => s.volume.unwrap_or(100).to_string(),
        }
    }

    /// Change the setting the ring is on, up or down by a step (`large`: a
    /// large one), within its bounds: in force at once, and kept.
    fn change_ring_setting(&mut self, up: bool, large: bool) {
        let before = self.spoken_by();
        let mut new = before.clone();
        let item = self.ring.current;
        let (key, kept) = match item {
            Item::Voice | Item::Variant => {
                // "Not set" first (the voice as the speech server is set up, no variant), then what is listed.
                let listed: Vec<&str> = match item {
                    Item::Voice => self.ring.voices.voices.iter().map(|v| v.name.as_str()).collect(),
                    _ => self.ring.voices.variants.iter().map(String::as_str).collect(),
                };
                let (value, key) = if item == Item::Voice { (&mut new.voice, "speech.voice") } else { (&mut new.variant, "speech.variant") };
                let names: Vec<Option<&str>> = std::iter::once(None).chain(listed.into_iter().map(Some)).collect();
                let at = names.iter().position(|n| *n == value.as_deref()).unwrap_or(0) as i64;
                let step = if large { LARGE_VOICE_STEP } else { 1 };
                let to = (if up { at + step } else { at - step }).clamp(0, names.len() as i64 - 1) as usize;
                *value = names[to].map(str::to_string);
                let kept = value.clone().map_or(auri_control::SettingValue::Unset, auri_control::SettingValue::Text);
                (key, kept)
            }
            // NVDA's boolean setting of the ring: up is on, down is off.
            Item::RateBoost => {
                new.rate_boost = up;
                ("speech.rate_boost", auri_control::SettingValue::Bool(up))
            }
            Item::Inflection => {
                let now = i64::from(new.inflection.unwrap_or(auri_speech::NVDA_INFLECTION));
                let step = if large { LARGE_INFLECTION_STEP } else { INFLECTION_STEP };
                let to = (if up { now + step } else { now - step }).clamp(0, 100);
                new.inflection = Some(to as u8).filter(|v| *v != auri_speech::NVDA_INFLECTION);
                ("speech.inflection", auri_control::SettingValue::Integer(to))
            }
            Item::Rate | Item::Pitch | Item::Volume => {
                let (value, unset, key): (&mut Option<i8>, i8, &str) = match item {
                    Item::Rate => (&mut new.rate, 0, "speech.rate"),
                    Item::Pitch => (&mut new.pitch, 0, "speech.pitch"),
                    _ => (&mut new.volume, 100, "speech.volume"),
                };
                let now = i64::from(value.unwrap_or(unset));
                let step = if large { LARGE_STEP } else { STEP };
                let to = (if up { now + step } else { now - step }).clamp(-100, 100);
                // The value that means "as the speech server is set up" is not sent, as the settings say.
                *value = Some(to as i8).filter(|v| *v != unset);
                (key, auri_control::SettingValue::Integer(to))
            }
        };
        // A voice that has no variants cannot be spoken in the one that was set for another.
        let unvaried = new.variant.is_some() && new.voice.is_some() && new.voice != before.voice && !self.ring.varied(new.voice.as_deref());
        if unvaried {
            new.variant = None;
        }
        if new != before {
            self.apply_speech(self.cfg.speech.with_synthesizer(self.ring.speaks(&self.cfg.speech), new));
            self.keep_setting(key, kept);
            if unvaried {
                self.keep_setting("speech.variant", auri_control::SettingValue::Unset);
            }
        }
    }

    /// Speak by `settings` from now on: the speech queue is told before
    /// anything more is said.
    fn apply_speech(&mut self, settings: SpeechSettings) {
        if !self.speech.configure(settings.clone()) {
            tracing::warn!("the speech settings could not be handed to the speech queue");
        }
        self.cfg.speech = settings;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_speech_modes_go_round_in_nvda_s_order() {
        let mut mode = SpeechMode::Talk;
        let mut seen = Vec::new();
        for _ in 0..4 {
            mode = mode.next();
            seen.push(mode.key());
        }
        assert_eq!(seen, ["on-demand", "off", "beeps", "talk"]);
    }

    #[test]
    fn what_speaks_on_demand_is_what_reports() {
        assert!(speaks_on_demand("read.line") && speaks_on_demand("read.say-all") && speaks_on_demand("speech.mode"));
        assert!(speaks_on_demand("review.current-line") && speaks_on_demand("read.foreground") && speaks_on_demand("read.time"));
        assert!(!speaks_on_demand("browse.next") && !speaks_on_demand("nav.heading.next") && !speaks_on_demand("browse.screen-layout"));
    }

    #[test]
    fn the_ring_has_the_voice_only_when_there_are_voices_and_the_variant_only_for_a_voice_that_has_variants() {
        let voice = |name: &str, varied: bool| auri_control::SynthVoice { name: name.into(), words: name.into(), varied };
        let mut ring = Ring::default();
        assert_eq!(ring.items(None, false), [Item::Rate, Item::Pitch, Item::Volume]);
        ring.set_voices(auri_control::SynthVoices {
            voices: vec![voice("Turkish", true), voice("mbrola", false)],
            variants: vec!["Alex".into()],
            ..Default::default()
        });
        assert_eq!(ring.items(None, false), [Item::Voice, Item::Rate, Item::Pitch, Item::Volume]);
        assert_eq!(ring.items(Some("Turkish"), false), [Item::Voice, Item::Variant, Item::Rate, Item::Pitch, Item::Volume]);
        assert_eq!(ring.items(Some("mbrola"), false), [Item::Voice, Item::Rate, Item::Pitch, Item::Volume]);
        // Where it was on a setting it holds no longer, it is on the rate.
        ring.current = Item::Variant;
        ring.items(Some("mbrola"), false);
        assert_eq!(ring.current, Item::Rate);
        ring.current = Item::Voice;
        ring.set_voices(auri_control::SynthVoices::default());
        ring.items(None, false);
        assert_eq!(ring.current, Item::Rate);
    }

    #[test]
    fn with_espeak_ng_in_auri_itself_the_ring_has_its_rate_boost_and_inflection_in_nvda_s_order() {
        let mut ring = Ring::default();
        let items = ring.items(None, true);
        assert_eq!(items, [Item::Rate, Item::RateBoost, Item::Pitch, Item::Inflection, Item::Volume]);
        // Left for the speech server, the ring is no longer on eSpeak NG's own.
        ring.current = Item::Inflection;
        ring.items(None, false);
        assert_eq!(ring.current, Item::Rate);
    }
}
