//! The sounds themselves, made in code: no recording is shipped.
//!
//! The two mode sounds are in the character of NVDA's (browse mode a soft,
//! steady low tone; focus mode two quick clicks, a bright one and a lower
//! one), made anew here rather than copied. The beep for a key kept from the
//! page is 500 Hz for 30 ms, made the way NVDA's `generateBeep` makes a
//! beep; so is NVDA's beep for speech in the speech mode of beeps, 10000 Hz
//! for 15 ms. Everything is one channel, from -1 to 1, at the rate of the output.

use auri_rules::{Cue, RemoteSound};
use std::f32::consts::PI;

/// Loudest point of the browse mode sound.
const BROWSE_LEVEL: f32 = 0.4;
/// Loudest point of the focus mode sound.
const FOCUS_LEVEL: f32 = 0.5;
/// The beep, as loud as NVDA's: an amplitude of 14000 of 32767 at half volume on each side.
const BEEP_LEVEL: f32 = 7000.0 / 32768.0;

/// The sound of `cue` at `rate` frames per second.
pub fn samples(cue: Cue, rate: u32) -> Vec<f32> {
    match cue {
        Cue::BrowseMode => browse_mode(rate),
        Cue::FocusMode => focus_mode(rate),
        Cue::KeyTrapped => beep(rate, 500.0, 30, BEEP_LEVEL),
        Cue::Misspelt => misspelt(rate),
        // NVDA's beep for what would be said in the speech mode of beeps:
        // `beepSpeechModePitch` (10000 Hz) for `speechMode_beeps_ms` (15 ms).
        // Below half the rate of the output, where a slower one cannot make 10000 Hz.
        Cue::SpeechBeep => beep(rate, 10_000.0_f32.min(rate as f32 * 0.45), 15, BEEP_LEVEL),
        // As NVDA beeps: for another computer, or for line indentation.
        // Below what can be heard it is nothing (a pitch of 0 would make no end of frames).
        Cue::Beep { millihertz, .. } if millihertz < 20_000 => Vec::new(),
        Cue::Beep { millihertz, ms, volume } => {
            let hz = (millihertz as f32 / 1000.0).min(rate as f32 * 0.45);
            beep(rate, hz, u32::from(ms).min(2000), BEEP_LEVEL * f32::from(volume.min(100)) / f32::from(Cue::BEEP_VOLUME))
        }
        Cue::Remote(sound) => remote(rate, sound),
        Cue::ScreenCurtain(on) => curtain(rate, on),
    }
}

/// A misspelt word: a short buzz, made here in the place NVDA plays its own.
/// A low tone of 160 Hz with the partials that make it rough, 100 ms long.
fn misspelt(rate: u32) -> Vec<f32> {
    let r = rate as f32;
    let mut out: Vec<f32> = (0..frames(rate, 100))
        .map(|n| {
            let t = n as f32 / r;
            (1..=9u8).map(|k| (2.0 * PI * 160.0 * f32::from(k) * t).sin() / f32::from(k)).sum::<f32>() * envelope(t, 0.004, 0.070, 0.100)
        })
        .collect();
    normalize(&mut out, BROWSE_LEVEL);
    out
}

/// The Screen Curtain, made here: three notes going down as the screen goes
/// black, and up as it shows again. In the place NVDA plays its own.
fn curtain(rate: u32, on: bool) -> Vec<f32> {
    let notes: &[(f32, u32)] = if on { &[(659.25, 60), (493.88, 60), (329.63, 120)] } else { &[(329.63, 60), (493.88, 60), (659.25, 120)] };
    notes.iter().flat_map(|(hz, ms)| beep(rate, *hz, *ms, BEEP_LEVEL)).collect()
}

/// The sounds of a Remote Access session, made here: a rising pair of
/// notes for a coming, a falling one for a going, one short note for the
/// clipboard. In the place NVDA plays its own, not copies of them.
fn remote(rate: u32, sound: RemoteSound) -> Vec<f32> {
    let notes: &[(f32, u32)] = match sound {
        RemoteSound::Connected => &[(523.25, 70), (783.99, 110)],
        RemoteSound::Controlled => &[(392.0, 70), (587.33, 110)],
        RemoteSound::PeerJoined => &[(659.25, 60), (880.0, 80)],
        RemoteSound::Disconnected => &[(783.99, 70), (523.25, 110)],
        RemoteSound::PeerLeft => &[(880.0, 60), (659.25, 80)],
        RemoteSound::ClipboardSent => &[(1046.5, 50)],
        RemoteSound::ClipboardReceived => &[(698.46, 50)],
    };
    notes.iter().flat_map(|(hz, ms)| beep(rate, *hz, *ms, BEEP_LEVEL)).collect()
}

/// Browse mode: a round tone of 440 Hz with a little of its octave and of
/// the fifth above that, 150 ms long: it rises in 5 ms, holds, and fades
/// out over its last 70 ms.
fn browse_mode(rate: u32) -> Vec<f32> {
    let r = rate as f32;
    let partials = [(440.0, 1.0), (880.0, 0.18), (1320.0, 0.035)];
    let mut out: Vec<f32> = (0..frames(rate, 150))
        .map(|n| {
            let t = n as f32 / r;
            partials.iter().map(|(hz, gain)| gain * (2.0 * PI * hz * t).sin()).sum::<f32>() * envelope(t, 0.005, 0.080, 0.150)
        })
        .collect();
    normalize(&mut out, BROWSE_LEVEL);
    out
}

/// Focus mode: two clicks 70 ms apart, each a burst of noise with the ring
/// of what was struck: the first bright (2800 Hz, with 1400 Hz), the second
/// lower and softer (660 Hz, with 440 Hz). 150 ms in all.
fn focus_mode(rate: u32) -> Vec<f32> {
    let mut out = vec![0.0; frames(rate, 150)];
    strike(&mut out, rate, 0.0, 1.0, &[(2800.0, 1.0, 0.018), (1400.0, 0.4, 0.010)], 0.6);
    strike(&mut out, rate, 0.070, 0.5, &[(660.0, 1.0, 0.014), (440.0, 0.6, 0.020)], 0.4);
    // Whatever still rings at the end goes quiet over the last 10 ms.
    let tail = frames(rate, 10);
    let start = out.len().saturating_sub(tail);
    for (i, s) in out[start..].iter_mut().enumerate() {
        *s *= 1.0 - i as f32 / tail as f32;
    }
    normalize(&mut out, FOCUS_LEVEL);
    out
}

/// NVDA's beep (`generateBeep`): a sine wave made twice as loud and then
/// clipped, which makes it a little brighter than a pure tone; `ms` long and
/// then to the end of a whole cycle more, as it counts it.
fn beep(rate: u32, hz: f32, ms: u32, level: f32) -> Vec<f32> {
    let per_cycle = rate as f32 / hz;
    let whole = (per_cycle as usize).max(1);
    let mut total = frames(rate, ms);
    total += whole - total % whole;
    (0..total).map(|n| ((n as f32 * 2.0 * PI / per_cycle).sin() * 2.0).clamp(-1.0, 1.0) * level).collect()
}

/// Frames in `ms` milliseconds.
fn frames(rate: u32, ms: u32) -> usize {
    (u64::from(rate) * u64::from(ms) / 1000) as usize
}

/// Up in `rise` seconds, held until `hold`, and down to nothing at `end`,
/// both along half a cosine, which starts and stops without a click.
fn envelope(t: f32, rise: f32, hold: f32, end: f32) -> f32 {
    if t < rise {
        0.5 - 0.5 * (PI * t / rise).cos()
    } else if t < hold {
        1.0
    } else if t < end {
        0.5 + 0.5 * (PI * (t - hold) / (end - hold)).cos()
    } else {
        0.0
    }
}

/// Add a click at `start` seconds: damped sines (frequency, gain, time in
/// which each dies to a third) and a burst of noise of 1.5 ms. The noise is
/// the same every time.
fn strike(out: &mut [f32], rate: u32, start: f32, gain: f32, partials: &[(f32, f32, f32)], noise: f32) {
    let r = rate as f32;
    let first = (start * r) as usize;
    let mut seed: u32 = 0x9e37_79b9;
    for (n, s) in out.iter_mut().enumerate().skip(first) {
        let t = (n - first) as f32 / r;
        // Not quite at once: in a fifth of a millisecond.
        let onset = (t / 0.0002).min(1.0);
        let ring: f32 = partials.iter().map(|(hz, g, decay)| g * (-t / decay).exp() * (2.0 * PI * hz * t).sin()).sum();
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let white = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
        let burst = if t < 0.0015 { noise * white * (1.0 - t / 0.0015) } else { 0.0 };
        *s += gain * onset * (ring + burst);
    }
}

/// Scale so that the loudest point is at `level`.
fn normalize(samples: &mut [f32], level: f32) {
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if peak > 0.0 {
        samples.iter_mut().for_each(|s| *s *= level / peak);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peak(s: &[f32]) -> f32 {
        s.iter().fold(0.0f32, |m, x| m.max(x.abs()))
    }

    /// The strongest frequency of a stretch, by counting where it crosses zero upwards.
    fn pitch(s: &[f32], rate: u32) -> f32 {
        let crossings = s.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        crossings as f32 * rate as f32 / s.len() as f32
    }

    #[test]
    fn the_beep_is_500_hz_for_30_ms_to_the_end_of_a_cycle() {
        // At 44.1 kHz the beep has 1408 frames: 1323 for 30 ms, and the rest of a cycle of 88.
        assert_eq!(samples(Cue::KeyTrapped, 44_100).len(), 1408);
        let beep = samples(Cue::KeyTrapped, 48_000);
        assert_eq!(beep.len(), 1536, "15 cycles of 96 frames, and one more");
        assert!((peak(&beep) - BEEP_LEVEL).abs() < 1e-3);
        assert!((pitch(&beep, 48_000) - 500.0).abs() < 40.0, "{}", pitch(&beep, 48_000));
        // Clipped: a good part of each cycle is at the loudest point.
        let flat = beep.iter().filter(|s| s.abs() > BEEP_LEVEL * 0.999).count();
        assert!(flat > beep.len() / 3, "{flat} of {}", beep.len());
        assert!(beep[0].abs() < 1e-6, "it starts where a cycle starts");
    }

    #[test]
    fn a_beep_of_a_pitch_that_is_not_whole_is_as_long_as_nvdas() {
        // NVDA's lengths at 44.1 kHz for 40 ms (indent-tone pitches): whole cycles, rounded up.
        let len = |hz: f64| samples(Cue::beep(hz, 40), 44_100).len();
        assert_eq!(len(220.0), 1800);
        assert_eq!(len(226.447), 1940);
        assert_eq!(len(246.942), 1780);
        assert_eq!(len(277.183), 1908);
        assert_eq!(len(440.0), 1800);
        assert_eq!(len(1760.0), 1775);
        let tone = samples(Cue::beep(246.942, 400), 48_000);
        assert!((pitch(&tone, 48_000) - 246.942).abs() < 3.0, "{}", pitch(&tone, 48_000));
        assert!((peak(&tone) - BEEP_LEVEL).abs() < 1e-3);
        assert_eq!(samples(Cue::beep(220.0, 5000), 48_000).len(), 96_138, "2000 ms at most, to the end of a cycle");
        assert!(samples(Cue::beep(19.9, 40), 48_000).is_empty(), "below what can be heard, nothing");
    }

    #[test]
    fn browse_mode_is_a_soft_low_tone_that_starts_and_ends_quietly() {
        let rate = 48_000;
        let tone = samples(Cue::BrowseMode, rate);
        assert_eq!(tone.len(), 7200, "150 ms");
        assert!((peak(&tone) - BROWSE_LEVEL).abs() < 1e-3);
        assert!(peak(&tone[..48]) < 0.05 && peak(&tone[tone.len() - 48..]) < 0.01, "no click at either end");
        // Held at its level in the middle, at 440 Hz.
        assert!(peak(&tone[960..3840]) > 0.35);
        assert!((pitch(&tone[960..3840], rate) - 440.0).abs() < 20.0, "{}", pitch(&tone[960..3840], rate));
    }

    #[test]
    fn focus_mode_is_two_clicks_the_first_brighter_and_louder() {
        let rate = 48_000;
        let clicks = samples(Cue::FocusMode, rate);
        assert_eq!(clicks.len(), 7200, "150 ms");
        assert!((peak(&clicks) - FOCUS_LEVEL).abs() < 1e-3);
        let ms = |a: usize, b: usize| &clicks[a * 48..b * 48];
        let (first, between, second, end) = (peak(ms(0, 10)), peak(ms(55, 69)), peak(ms(70, 80)), peak(ms(140, 150)));
        assert!(first > 0.45 && second > 0.15 && second < first, "{first} {second}");
        assert!(between < second / 3.0, "quiet between the clicks: {between}");
        assert!(end < 0.01, "quiet at the end: {end}");
        // The first rings high, the second low.
        assert!(pitch(ms(2, 12), rate) > 1500.0 && pitch(ms(72, 90), rate) < 900.0, "{} {}", pitch(ms(2, 12), rate), pitch(ms(72, 90), rate));
    }

    #[test]
    fn every_sound_is_made_at_any_rate_and_stays_within_range() {
        for rate in [8_000, 22_050, 44_100, 48_000, 96_000] {
            for cue in Cue::ALL {
                let s = samples(*cue, rate);
                assert!(!s.is_empty() && s.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "{cue:?} at {rate}");
            }
        }
        assert_eq!(samples(Cue::FocusMode, 48_000), samples(Cue::FocusMode, 48_000), "the same every time");
    }
}
