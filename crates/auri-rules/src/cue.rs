//! Sound cues: short sounds that stand for a few words.
//!
//! A cue is a fragment of a presentation like any other. Auri's audio thread
//! plays it; when no sound can be heard (there is no audio output), it is
//! said in its words instead, so nothing a cue tells is ever lost.

use auri_i18n::Message;

/// One of Auri's sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    /// Browse mode is in force: the keys are Auri's.
    BrowseMode,
    /// Focus mode is in force: the keys go to the page.
    FocusMode,
    /// A key that types was pressed in browse mode, and it is no command:
    /// it was kept from the page.
    KeyTrapped,
    /// The word just typed is misspelt.
    Misspelt,
    /// Something would have been said, in the speech mode of beeps.
    SpeechBeep,
    /// A beep, as NVDA's `tones.beep` plays one: its pitch in thousandths
    /// of a hertz (NVDA's are not whole: line indentation beeps at 226.447 Hz
    /// for one space), its length in ms. Another computer's beeps (Remote
    /// Access) and the tones of line indentation are such beeps. `volume`
    /// is NVDA's, of 100 on each side: 50 unless something else is asked for.
    Beep { millihertz: u32, ms: u16, volume: u8 },
    /// A sound of a Remote Access session.
    Remote(RemoteSound),
    /// The screen was made black (`true`) or shows again (NVDA's Screen Curtain sounds).
    ScreenCurtain(bool),
}

/// The sounds of a Remote Access session, where NVDA plays one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RemoteSound {
    /// Joined as the controlling computer.
    Connected,
    Disconnected,
    /// Joined as the controlled computer.
    Controlled,
    /// Another computer came into the session.
    PeerJoined,
    PeerLeft,
    ClipboardSent,
    ClipboardReceived,
}

impl Cue {
    /// Every cue.
    pub const ALL: &'static [Cue] = &[
        Cue::BrowseMode,
        Cue::FocusMode,
        Cue::KeyTrapped,
        Cue::Misspelt,
        Cue::SpeechBeep,
        Cue::Remote(RemoteSound::Connected),
        Cue::Remote(RemoteSound::Disconnected),
        Cue::Remote(RemoteSound::Controlled),
        Cue::Remote(RemoteSound::PeerJoined),
        Cue::Remote(RemoteSound::PeerLeft),
        Cue::Remote(RemoteSound::ClipboardSent),
        Cue::Remote(RemoteSound::ClipboardReceived),
        Cue::ScreenCurtain(true),
        Cue::ScreenCurtain(false),
    ];

    /// A beep of `hz` for `ms` milliseconds, within what can be played:
    /// up to 20000 Hz and 2000 ms (NVDA's longest indentation tone).
    pub fn beep(hz: f64, ms: u32) -> Cue {
        Cue::beep_at(hz, ms, Cue::BEEP_VOLUME)
    }

    /// As loud as NVDA's beeps are when nothing else is asked for.
    pub const BEEP_VOLUME: u8 = 50;

    /// [`Cue::beep`], as loud as `volume` of 100 (NVDA's `left` and `right`).
    pub fn beep_at(hz: f64, ms: u32, volume: u8) -> Cue {
        let hz = if hz.is_finite() { hz.clamp(0.0, 20_000.0) } else { 0.0 };
        Cue::Beep { millihertz: (hz * 1000.0).round() as u32, ms: ms.min(2000) as u16, volume: volume.min(100) }
    }

    /// What the output log records: its name; for a beep, with its pitch
    /// and length (`beep 226.45Hz 40ms`), so that a transcript tells them apart.
    pub fn logged(self) -> String {
        match self {
            Cue::Beep { millihertz, ms, volume: Cue::BEEP_VOLUME } => format!("beep {:.2}Hz {ms}ms", f64::from(millihertz) / 1000.0),
            Cue::Beep { millihertz, ms, volume } => format!("beep {:.2}Hz {ms}ms {volume}%", f64::from(millihertz) / 1000.0),
            other => other.name().to_string(),
        }
    }

    /// The name the output log records it by.
    pub fn name(self) -> &'static str {
        match self {
            Cue::BrowseMode => "browse-mode",
            Cue::FocusMode => "focus-mode",
            Cue::KeyTrapped => "key-trapped",
            Cue::Misspelt => "misspelt",
            Cue::SpeechBeep => "speech-beep",
            Cue::Beep { .. } => "beep",
            Cue::Remote(RemoteSound::Connected) => "remote-connected",
            Cue::Remote(RemoteSound::Disconnected) => "remote-disconnected",
            Cue::Remote(RemoteSound::Controlled) => "remote-controlled",
            Cue::Remote(RemoteSound::PeerJoined) => "remote-peer-joined",
            Cue::Remote(RemoteSound::PeerLeft) => "remote-peer-left",
            Cue::Remote(RemoteSound::ClipboardSent) => "remote-clipboard-sent",
            Cue::Remote(RemoteSound::ClipboardReceived) => "remote-clipboard-received",
            Cue::ScreenCurtain(true) => "screen-curtain-on",
            Cue::ScreenCurtain(false) => "screen-curtain-off",
        }
    }

    /// What is said instead when it cannot be heard. A key kept from the
    /// page has no words: a key without a command is never spoken of. Nor has
    /// a word that is misspelt: the words would come between those typed.
    pub fn words(self) -> Option<Message<'static>> {
        Some(match self {
            Cue::BrowseMode => Message::BrowseMode,
            Cue::FocusMode => Message::FocusMode,
            Cue::KeyTrapped | Cue::Misspelt => return None,
            // What a session's sound stands for is said by the session itself.
            // So is what the Screen Curtain's stands for.
            Cue::SpeechBeep | Cue::Beep { .. } | Cue::Remote(_) | Cue::ScreenCurtain(_) => Message::Beep,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{render_speech, Fragment, Lexicon, Presentation};
    use auri_i18n::Language;

    #[test]
    fn a_cue_that_is_rendered_as_speech_is_its_words() {
        let words = |cue: Cue, language: Language| render_speech(&Presentation { fragments: vec![Fragment::Cue(cue)] }, &Lexicon::new(language));
        assert_eq!(words(Cue::BrowseMode, Language::English), "Browse mode");
        assert_eq!(words(Cue::FocusMode, Language::Turkish), "Odak kipi");
        assert_eq!(words(Cue::KeyTrapped, Language::English), "", "a key without a command is not spoken of");
        let names: Vec<&str> = Cue::ALL.iter().map(|c| c.name()).collect();
        assert_eq!(names[..5], ["browse-mode", "focus-mode", "key-trapped", "misspelt", "speech-beep"]);
        assert_eq!(names.len(), 14);
    }

    #[test]
    fn a_beep_keeps_a_pitch_that_is_not_whole_and_the_log_tells_it() {
        let beep = Cue::beep(220.0 * 2f64.powf(1.0 / 24.0), 40);
        assert_eq!(beep, Cue::Beep { millihertz: 226_446, ms: 40, volume: 50 });
        assert_eq!(beep.logged(), "beep 226.45Hz 40ms");
        assert_eq!(Cue::beep(220.0, 2000).logged(), "beep 220.00Hz 2000ms");
        assert_eq!(Cue::beep(440.0, 5000), Cue::Beep { millihertz: 440_000, ms: 2000, volume: 50 }, "no longer than 2000 ms");
        assert_eq!(Cue::beep(50_000.0, 10), Cue::Beep { millihertz: 20_000_000, ms: 10, volume: 50 });
        assert_eq!(Cue::beep(-3.0, 10), Cue::Beep { millihertz: 0, ms: 10, volume: 50 });
        assert_eq!(Cue::beep(f64::NAN, 10), Cue::Beep { millihertz: 0, ms: 10, volume: 50 });
        // A beep that is not as loud as the others says so in the log; no louder than NVDA's loudest.
        assert_eq!(Cue::beep_at(880.0, 100, 25).logged(), "beep 880.00Hz 100ms 25%");
        assert_eq!(Cue::beep_at(880.0, 100, 250), Cue::Beep { millihertz: 880_000, ms: 100, volume: 100 });
        assert_eq!(Cue::BrowseMode.logged(), "browse-mode");
    }
}
