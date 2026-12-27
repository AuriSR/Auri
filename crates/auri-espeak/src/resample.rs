//! From the synthesizer's sample rate to the output's.

/// Below this many samples a second, a straight line between the samples is
/// heard as a hiss over the voice: its mirror image, from half the rate up.
/// Above it, what it leaves is too faint and too high for that.
const LOW: u32 = 22050;

pub struct Resampler(How);

enum How {
    Line(Line),
    Smooth(Smooth),
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Resampler {
        let step = f64::from(from.max(1)) / f64::from(to.max(1));
        Resampler(if from < LOW && to > from { How::Smooth(Smooth::new(step)) } else { How::Line(Line { step, at: 1.0, last: 0.0 }) })
    }

    /// The samples `made` next, as far as they are ready, at the end of `out`.
    pub fn push(&mut self, made: &[f32], out: &mut Vec<f32>) {
        match &mut self.0 {
            How::Line(line) => line.push(made, out),
            How::Smooth(smooth) => smooth.push(made, out),
        }
    }

    /// Nothing more comes: what was waiting for it.
    pub fn finish(&mut self, out: &mut Vec<f32>) {
        if let How::Smooth(smooth) = &mut self.0 {
            smooth.push(&[0.0; REACH], out);
        }
    }
}

/// Each written sample between two made ones on the straight line between them.
struct Line {
    /// Made samples for each written one.
    step: f64,
    /// Where the next written sample is, counted from the last made sample of the chunk before (0).
    at: f64,
    last: f32,
}

impl Line {
    fn push(&mut self, made: &[f32], out: &mut Vec<f32>) {
        let n = made.len();
        if n == 0 {
            return;
        }
        // Sample i of the line: the chunk before's last, then this chunk's.
        let x = |i: usize| if i == 0 { self.last } else { made[(i - 1).min(n - 1)] };
        while self.at <= n as f64 {
            let i = self.at.floor() as usize;
            let between = (self.at - i as f64) as f32;
            let (a, b) = (x(i), if i < n { x(i + 1) } else { x(i) });
            out.push(a + (b - a) * between);
            self.at += self.step;
        }
        self.at -= n as f64;
        self.last = made[n - 1];
    }
}

/// How many made samples on either side a written one is made of: at 11025 a second, it waits two milliseconds for them.
const REACH: usize = 24;
/// How finely the places between two made samples are told apart; those between are on the line.
const PLACES: usize = 128;
/// What is kept of the sound, of the half of the rate there is.
const KEPT: f64 = 0.94;

/// Each written sample from the made ones around it, by a windowed sinc: the
/// sound as it was made, without its mirror image.
struct Smooth {
    step: f64,
    /// The weights of the 2 × [`REACH`] made samples around each place, one place more than there are.
    weights: Vec<[f32; 2 * REACH]>,
    /// The made samples still needed: before the first there is silence.
    made: Vec<f32>,
    /// Where the next written sample is among them.
    at: f64,
}

impl Smooth {
    fn new(step: f64) -> Smooth {
        let weights = (0..=PLACES).map(|place| weights(place as f64 / PLACES as f64)).collect();
        Smooth { step, weights, made: vec![0.0; REACH], at: REACH as f64 }
    }

    fn push(&mut self, made: &[f32], out: &mut Vec<f32>) {
        self.made.extend_from_slice(made);
        while (self.at as usize) + REACH < self.made.len() {
            let first = self.at as usize + 1 - REACH;
            let place = self.at.fract() * PLACES as f64;
            let (whole, between) = (place as usize, place.fract() as f32);
            let around = &self.made[first..first + 2 * REACH];
            let (one, next) = (&self.weights[whole], &self.weights[whole + 1]);
            out.push(around.iter().zip(one.iter().zip(next)).map(|(x, (a, b))| x * (a + (b - a) * between)).sum());
            self.at += self.step;
        }
        let past = (self.at as usize + 1).saturating_sub(REACH);
        self.made.drain(..past);
        self.at -= past as f64;
    }
}

/// The weights of the made samples around a place `between` two of them (0 to 1).
fn weights(between: f64) -> [f32; 2 * REACH] {
    let weight = |i: usize| {
        let x = i as f64 + 1.0 - REACH as f64 - between;
        let sinc = if x.abs() < 1e-9 { KEPT } else { (std::f64::consts::PI * KEPT * x).sin() / (std::f64::consts::PI * x) };
        // Blackman's window over the whole reach.
        let phase = std::f64::consts::PI * (x / REACH as f64).clamp(-1.0, 1.0);
        sinc * (0.42 + 0.5 * phase.cos() + 0.08 * (2.0 * phase).cos())
    };
    let all: [f64; 2 * REACH] = std::array::from_fn(weight);
    // A steady sound stays as loud as it is, at every place.
    let sum: f64 = all.iter().sum();
    all.map(|w| (w / sum) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampling_keeps_the_length_and_joins_the_chunks() {
        let mut r = Resampler::new(22050, 48000);
        let mut out = Vec::new();
        for _ in 0..100 {
            r.push(&[0.5; 220], &mut out);
        }
        let expected = 22000.0 * 48000.0 / 22050.0;
        assert!((out.len() as f64 - expected).abs() <= 3.0, "{}", out.len());
        // Past the first sample (from silence), a steady sound stays steady across chunks.
        assert!(out[3..].iter().all(|s| (*s - 0.5).abs() < 1e-6));
        let mut same = Resampler::new(22050, 22050);
        let mut copy = Vec::new();
        same.push(&[0.1, 0.2, 0.3], &mut copy);
        assert_eq!(copy, [0.1, 0.2, 0.3]);
    }

    /// How strong the pitch `hertz` is in a sound of 48000 samples a second.
    fn strength(sound: &[f32], hertz: f64) -> f64 {
        let turn = |i: usize| 2.0 * std::f64::consts::PI * hertz * i as f64 / 48000.0;
        let (mut a, mut b) = (0.0, 0.0);
        for (i, s) in sound.iter().enumerate() {
            a += f64::from(*s) * turn(i).cos();
            b += f64::from(*s) * turn(i).sin();
        }
        2.0 * (a * a + b * b).sqrt() / sound.len() as f64
    }

    #[test]
    fn a_low_rate_is_raised_without_its_mirror_image() {
        let tone: Vec<f32> = (0..11025).map(|i| (2.0 * std::f64::consts::PI * 3000.0 * f64::from(i) / 11025.0).sin() as f32).collect();
        let mut r = Resampler::new(11025, 48000);
        let mut out = Vec::new();
        // Chunks of any size, one of nothing among them.
        for chunk in tone.chunks(37).chain([&[][..]]) {
            r.push(chunk, &mut out);
        }
        r.finish(&mut out);
        assert!(out.len().abs_diff(48000) <= 5, "as long as it was: {}", out.len());
        let middle = &out[4800..43200];
        assert!((strength(middle, 3000.0) - 1.0).abs() < 0.02, "the tone itself: {}", strength(middle, 3000.0));
        assert!(strength(middle, 8025.0) < 0.002, "its image: {}", strength(middle, 8025.0));
        // On the straight line it would be heard.
        let mut line = Vec::new();
        Line { step: 11025.0 / 48000.0, at: 1.0, last: 0.0 }.push(&tone, &mut line);
        assert!(strength(&line[4800..43200], 8025.0) > 0.05);
    }

    #[test]
    fn the_last_sound_is_not_left_out() {
        let mut r = Resampler::new(11025, 48000);
        let mut out = Vec::new();
        r.push(&[0.5; 300], &mut out);
        let before = out.len();
        r.finish(&mut out);
        assert!(out.len() > before + 80, "{before} then {}", out.len());
        assert!(out[200..1200].iter().all(|s| (s - 0.5).abs() < 0.001));
    }
}
