//! Translated from `src/eci_pcm.c`, `src/eci_pcm.h` as they were at OpenEVV's commit 7f0e804, before it changed them to
//! whole numbers.

pub const CVT_HOLD: i32 = 0;
pub const CVT_ZEROS: i32 = 1;
pub const CVT_LINEAR: i32 = 2;
pub const CVT_CUBIC: i32 = 3;
pub const CVT_SINC: i32 = 4;

const SINC_CUTOFF: f64 = 0.98;
const SINC_TAPS: i32 = 192;
const SINC_PHASES: i32 = 128;
const SINC_BETA: f64 = 8.0;
/// `SINC_TAPS_MAX`.
const SINC_TAPS_MAX: i32 = 256;
const CVT_HISTORY: usize = SINC_TAPS_MAX as usize;

/// C: `src/eci_pcm.h`, `PcmResampler`.
#[derive(Debug, Clone)]
pub struct PcmResampler {
    pub from: i32,
    pub to: i32,
    /// `CVT_*`.
    pub method: i32,
    pub at: i32,
    pub history: [i32; CVT_HISTORY],
    pub half: i32,
    pub sinc: Vec<f64>,
}

impl Default for PcmResampler {
    fn default() -> Self {
        Self { from: 0, to: 0, method: 0, at: 0, history: [0; CVT_HISTORY], half: 0, sinc: Vec::new() }
    }
}

fn cvt_i0(x: f64) -> f64 {
    let mut term = 1.0f64;
    let mut sum = 1.0f64;
    let half = x / 2.0;

    for k in 1..40 {
        term *= (half / f64::from(k)) * (half / f64::from(k));
        sum += term;
        if term < sum * 1e-16 {
            break;
        }
    }
    sum
}

fn cvt_draw(r: &mut PcmResampler) -> i32 {
    let edge = cvt_i0(SINC_BETA);
    let half = SINC_TAPS / 2;
    let count = 2 * half * SINC_PHASES + 1;

    r.sinc = vec![0.0; count as usize];
    r.half = half;

    for i in 0..count {
        let t = f64::from(i - half * SINC_PHASES) / f64::from(SINC_PHASES);
        let x = t / f64::from(half);

        if !(-1.0..=1.0).contains(&x) {
            r.sinc[i as usize] = 0.0;
            continue;
        }
        let w = cvt_i0(SINC_BETA * (1.0 - x * x).sqrt()) / edge;

        let v = if t == 0.0 {
            SINC_CUTOFF
        } else {
            let a = std::f64::consts::PI * SINC_CUTOFF * t;
            SINC_CUTOFF * a.sin() / a
        };
        r.sinc[i as usize] = v * w;
    }
    1
}

fn cvt_weight(r: &PcmResampler, t: f64) -> f64 {
    let at = (t + f64::from(r.half)) * f64::from(SINC_PHASES);
    let top = f64::from(2 * r.half * SINC_PHASES);

    if at <= 0.0 || at >= top {
        return 0.0;
    }
    let i = at as i32 as usize;
    let f = at - i as f64;
    r.sinc[i] + (r.sinc[i + 1] - r.sinc[i]) * f
}

pub fn pcm_resample_start(r: &mut PcmResampler, from: i32, to: i32, method: i32) -> i32 {
    *r = PcmResampler { from, to, method, ..PcmResampler::default() };
    if method == CVT_SINC {
        return cvt_draw(r);
    }
    1
}

/// C: `pcm_resample_end`.
pub fn pcm_resample_end(r: &mut PcmResampler) {
    r.sinc = Vec::new();
    r.half = 0;
}

/// Ready for another run. C: `pcm_resample_clear`, of the later OpenEVV.
pub fn pcm_resample_clear(r: &mut PcmResampler) {
    r.at = 0;
    r.history = [0; CVT_HISTORY];
}

/// How many samples the sound made is behind the one that comes in.
pub fn pcm_resample_delay(r: &PcmResampler) -> i32 {
    match r.method {
        CVT_LINEAR => 1,
        CVT_CUBIC => 2,
        CVT_SINC => r.half,
        _ => 0,
    }
}

pub fn pcm_resample_count(r: &PcmResampler, n: u32) -> u32 {
    let span = i64::from(n) * i64::from(r.to) - i64::from(r.at);

    if span <= 0 || r.from <= 0 {
        return 0;
    }
    ((span + i64::from(r.from) - 1) / i64::from(r.from)) as u32
}

fn cvt_tap(r: &PcmResampler, src: &[i32], i: i32) -> i32 {
    if i < 0 {
        return r.history[(CVT_HISTORY as i32 + i) as usize];
    }
    if i as usize >= src.len() {
        return src[src.len() - 1];
    }
    src[i as usize]
}

fn cvt_clamp(v: f64) -> i32 {
    if v >= 32767.0 {
        return 32767;
    }
    if v <= -32768.0 {
        return -32768;
    }
    if v < 0.0 {
        -((-v + 0.5) as i64 as f64) as i32
    } else {
        (v + 0.5) as i64 as f64 as i32
    }
}

pub fn pcm_resample(r: &mut PcmResampler, src: &[i32], out: &mut [i32]) -> u32 {
    let n = src.len() as u32;
    let mut made: u32 = 0;
    let mut at = r.at;
    let mut last_i: i32 = -1;

    if r.to <= 0 {
        return 0;
    }
    while i64::from(at) < i64::from(n) * i64::from(r.to) {
        let i = at / r.to;
        let rem = at - i * r.to;
        let f = f64::from(rem) / f64::from(r.to);

        out[made as usize] = match r.method {
            CVT_ZEROS => {
                if i == last_i {
                    0
                } else {
                    cvt_tap(r, src, i)
                }
            }
            CVT_LINEAR => {
                let a = f64::from(cvt_tap(r, src, i - 1));
                let b = f64::from(cvt_tap(r, src, i));
                cvt_clamp(a + (b - a) * f)
            }
            CVT_CUBIC => {
                let p0 = f64::from(cvt_tap(r, src, i - 3));
                let p1 = f64::from(cvt_tap(r, src, i - 2));
                let p2 = f64::from(cvt_tap(r, src, i - 1));
                let p3 = f64::from(cvt_tap(r, src, i));
                cvt_clamp(p1 + 0.5 * f * ((p2 - p0) + f * ((2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) + f * (3.0 * (p1 - p2) + p3 - p0))))
            }
            CVT_SINC => {
                let mut acc = 0.0f64;
                let mut weight = 0.0f64;
                let mut j = -2 * r.half + 1;
                while j <= 0 {
                    let w = cvt_weight(r, f64::from(j + r.half) - f);
                    acc += w * f64::from(cvt_tap(r, src, i + j));
                    weight += w;
                    j += 1;
                }
                cvt_clamp(if weight != 0.0 { acc / weight } else { 0.0 })
            }
            _ => cvt_tap(r, src, i),
        };

        last_i = i;
        made += 1;
        at = at.wrapping_add(r.from);
    }

    r.at = at.wrapping_sub((i64::from(n) * i64::from(r.to)) as i32);
    for k in 0..CVT_HISTORY {
        let want = n as i32 - CVT_HISTORY as i32 + k as i32;
        r.history[k] = if want >= 0 { src[want as usize] } else { r.history[(CVT_HISTORY as i32 + want) as usize] };
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_in_pieces_is_the_run_whole() {
        let signal: Vec<i32> = (0..3000).map(|i| ((i * 7919) % 2001) - 1000).collect();
        for method in [CVT_HOLD, CVT_ZEROS, CVT_LINEAR, CVT_CUBIC, CVT_SINC] {
            let mut whole = PcmResampler::default();
            pcm_resample_start(&mut whole, 11025, 22050, method);
            let mut a = vec![0; pcm_resample_count(&whole, 3000) as usize];
            let n = pcm_resample(&mut whole, &signal, &mut a);
            a.truncate(n as usize);

            let mut parts = PcmResampler::default();
            pcm_resample_start(&mut parts, 11025, 22050, method);
            let mut b = Vec::new();
            let mut at = 0;
            for size in [1usize, 2, 199, 200, 7, 600, 3, 1988] {
                let mut out = vec![0; pcm_resample_count(&parts, size as u32) as usize];
                let made = pcm_resample(&mut parts, &signal[at..at + size], &mut out);
                b.extend_from_slice(&out[..made as usize]);
                at += size;
            }
            assert_eq!(a, b, "method {method}");
            assert_eq!(a.len(), 6000);
        }
    }

    #[test]
    fn holding_repeats_every_sample() {
        let mut r = PcmResampler::default();
        pcm_resample_start(&mut r, 11025, 22050, CVT_HOLD);
        let mut out = [0; 6];
        assert_eq!(pcm_resample(&mut r, &[5, -7, 9], &mut out), 6);
        assert_eq!(out, [5, 5, -7, -7, 9, 9]);
        assert_eq!(pcm_resample_delay(&r), 0);
    }
}
