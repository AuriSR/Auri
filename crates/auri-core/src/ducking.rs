//! NVDA's audio ducking: the sound of other programs is made lower so that
//! Auri is heard over it, never, while Auri speaks, or as long as it runs.
//! How is the platform's (the desktop's sound server); the core tells it
//! the mode, as it is configured and as NVDA+Shift+D goes through the modes.

use super::*;
use auri_control::{AudioDucking, SettingValue};

/// Makes the sound of other programs lower.
pub trait Ducking: Send + Sync {
    /// Whether it can be done here: a sound server answers.
    fn supported(&self) -> bool;
    /// When to make it lower from now on.
    fn set_mode(&self, mode: AudioDucking);
}

/// The setting of the mode.
const KEY: &str = "speech.audio_ducking";

impl<P: Provider> Core<P> {
    /// The sound of other programs is made lower by `ducking`, in the mode configured.
    pub fn with_ducking(mut self, ducking: Arc<dyn Ducking>) -> Self {
        ducking.set_mode(self.cfg.audio_ducking);
        self.ducking = Some(ducking);
        self
    }

    /// The mode was configured anew.
    pub(super) fn ducking_configured(&self) {
        if let Some(ducking) = &self.ducking {
            ducking.set_mode(self.cfg.audio_ducking);
        }
    }

    /// NVDA's `script_cycleAudioDuckingMode`: the next mode, said and kept;
    /// where it cannot be done, said so.
    pub(super) fn cycle_audio_ducking(&mut self, at: Instant) {
        let Some(ducking) = self.ducking.clone().filter(|d| d.supported()) else {
            return self.say_result(auri_i18n::ducking_not_supported(self.cfg.language), Some(at));
        };
        let next = self.cfg.audio_ducking.next();
        self.cfg.audio_ducking = next;
        ducking.set_mode(next);
        self.say_result(&auri_i18n::choice_label(self.cfg.language, KEY, next.key()), Some(at));
        self.keep_setting(KEY, SettingValue::Text(next.key().to_string()));
    }
}
