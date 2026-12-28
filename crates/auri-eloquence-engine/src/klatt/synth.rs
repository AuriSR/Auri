//! Translated from `src/klatt/klatt_synth.c`.

use crate::klatt::fx::{
    clr_vector, db2lin, fxdivl, fxmul1_vector, fxmul_scaled, fxmul_vector, idiv, irem, mul32, parallel0_filter, pole_filter, zero_filter, FilterParms,
};
use crate::klatt::state::{compute_v_start, compute_voicing_size, noise, output_speech, verifyKlattHandle, KlattState, HEADROOM};
use crate::klatt::tables::tables;

const TILT: usize = 0;
const NASAL_ZERO: usize = 1;
const TRACHEAL_ZERO: usize = 2;
const NASAL_POLE: usize = 3;
const TRACHEAL_POLE: usize = 4;
const CASCADE_BASE: usize = 5;
const PARALLEL_BASE: usize = 13;

pub const FRAME_WORDS: usize = 62;

pub const P_UI: usize = 0;
pub const P_F0: usize = 1;
pub const P_AV: usize = 2;
pub const P_OQ: usize = 3;
pub const P_TL: usize = 4;
pub const P_FL: usize = 5;
pub const P_DI: usize = 6;
pub const P_AH: usize = 7;
pub const P_AF: usize = 8;
pub const P_F1: usize = 9;
pub const P_B1: usize = 10;
pub const P_F2: usize = 13;
pub const P_B2: usize = 14;
pub const P_F3: usize = 15;
pub const P_B3: usize = 16;
pub const P_F4: usize = 17;
pub const P_B4: usize = 18;
pub const P_F5: usize = 19;
pub const P_B5: usize = 20;
pub const P_F6: usize = 21;
pub const P_B6: usize = 22;
pub const P_F7: usize = 23;
pub const P_B7: usize = 24;
pub const P_F8: usize = 25;
pub const P_B8: usize = 26;
pub const P_FNP: usize = 27;
pub const P_BNP: usize = 28;
pub const P_FNZ: usize = 29;
pub const P_BNZ: usize = 30;
pub const P_FTP: usize = 31;
pub const P_BTP: usize = 32;
pub const P_FTZ: usize = 33;
pub const P_BTZ: usize = 34;
pub const P_A1F: usize = 35;
pub const P_AB: usize = 43;
pub const P_B1F: usize = 44;

#[inline]
fn flutter_sine_at(index: i32) -> i16 {
    if index >= 0 {
        tables().flutter_sine[index as usize]
    } else {
        tables().tilt11[(tables().tilt11.len() as i32 + index) as usize]
    }
}

/// C: `klatt_synth.c`, `glottal_pulse`.
fn glottal_pulse(k: &mut KlattState, at: i32, count: i32, period: i32) {
    if k.pulse_amp == 0 {
        clr_vector(&mut k.buf_a, (HEADROOM as i32 + at) as usize, count);
        return;
    }

    let slope = fxdivl(mul32(k.pulse_amp, 3), k.cp.sample_rate << 2);

    let mut i = at;
    while i < at.wrapping_add(count) {
        let frac = fxdivl(i - at, period);
        let mut v = fxmul_scaled(i32::from(frac), 0x5555 - i32::from(frac));
        v <<= 4;
        k.buf_a[(HEADROOM as i32 + i) as usize] = fxmul_scaled(i32::from(slope), v);
        i += 1;
    }
}

/// C: `klatt_synth.c`, `clamp`.
#[inline]
fn clamp(v: i32, lo: i32, hi: i32) -> i32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// `pole_filter(&k->filters[filter], k->ptr_a + at, n)`
#[inline]
fn run_pole_a(k: &mut KlattState, filter: usize, at: i32, n: i32) {
    let at = (HEADROOM as i32 + at) as usize;
    pole_filter(&mut k.filters[filter], &mut k.buf_a, at, n);
}

/// `pole_filter(&k->filters[filter], k->ptr_b, n)`
#[inline]
fn run_pole_b(k: &mut KlattState, filter: usize, n: i32) {
    pole_filter(&mut k.filters[filter], &mut k.buf_b, HEADROOM, n);
}

/// C: `klatt_synth.c`, `set_coefficients`.
fn set_coefficients(fp: &mut FilterParms, ex: i16, co: i16) {
    let neg_ex = i32::from(ex).wrapping_neg() as i16;
    fp.sc = fxmul_scaled(i32::from(neg_ex), i32::from(ex)) as i16;
    fp.sb = fxmul_scaled(i32::from(ex), i32::from(co)) as i16;
    fp.sb_scale = 1;
    fp.sb &= !1;
    fp.sc &= !3;
    fp.sa = (0x2000 - (i32::from(fp.sb) >> 1) - (i32::from(fp.sc) >> 2)) as i16;
    fp.sa_scale = 2;
    fp.unknown_08 = 1;
}

/// C: `klatt_synth.c`, `KlattSynth`.
pub fn KlattSynth(k: &mut KlattState, parms: &[i32], samples_fn: &mut dyn FnMut(&[i32]) -> i32) -> i32 {
    let mut freq = [0i32; 21];
    let mut bw = [0i32; 21];
    let mut amp = [0i32; 21];

    if !verifyKlattHandle(k) {
        return 0;
    }

    k.unknown_0010 = k.unknown_0010.wrapping_add(1);

    let n_samples = mul32(mul32(parms[P_UI], k.cp.unknown_00), k.cp.sample_rate) / 100_000;

    k.av = parms[P_AV];
    k.ah = parms[P_AH];
    k.af = parms[P_AF];

    if k.av != 0 || k.ah != 0 {
        k.unknown_1498 = 20;
    }
    if k.af != 0 {
        k.unknown_149c = 20;
    }

    let mut first: usize = 1;
    let mut setup_pending = true;
    k.unknown_19f0 = 0;

    freq[NASAL_POLE] = parms[P_FNP];
    bw[NASAL_POLE] = parms[P_BNP];
    freq[NASAL_ZERO] = parms[P_FNZ];
    bw[NASAL_ZERO] = parms[P_BNZ];
    freq[TRACHEAL_POLE] = parms[P_FTP];
    bw[TRACHEAL_POLE] = parms[P_BTP];
    freq[TRACHEAL_ZERO] = parms[P_FTZ];
    bw[TRACHEAL_ZERO] = parms[P_BTZ];

    for n in 0..5 {
        freq[PARALLEL_BASE + n] = parms[if n == 0 { P_F1 } else { P_F2 + 2 * (n - 1) }];
        freq[CASCADE_BASE + n] = freq[PARALLEL_BASE + n];
        bw[CASCADE_BASE + n] = parms[if n == 0 { P_B1 } else { P_B2 + 2 * (n - 1) }];
        bw[PARALLEL_BASE + n] = parms[P_B1F + n];
        amp[PARALLEL_BASE + n] = parms[P_A1F + n];
    }

    if k.n_formants > 5 {
        for n in 5..8 {
            freq[PARALLEL_BASE + n] = parms[P_F2 + 2 * (n - 1)];
            freq[CASCADE_BASE + n] = freq[PARALLEL_BASE + n];
            bw[CASCADE_BASE + n] = parms[P_B2 + 2 * (n - 1)];
            bw[PARALLEL_BASE + n] = parms[P_B1F + n];
            amp[PARALLEL_BASE + n] = parms[P_A1F + n];
        }
    }

    if k.unknown_1498 > 0 {
        for (pole, zero) in [(NASAL_POLE, NASAL_ZERO), (TRACHEAL_POLE, TRACHEAL_ZERO)] {
            if freq[pole] == freq[zero] && bw[pole] == bw[zero] {
                k.filters[zero].enabled = 0;
                k.filters[pole].enabled = 0;
            } else {
                k.filters[zero].enabled = k.unknown_1498;
                k.filters[pole].enabled = k.filters[zero].enabled;

                freq[pole] = clamp(freq[pole], 10, 5000);
                freq[zero] = clamp(freq[zero], 10, 5000);
                bw[pole] = clamp(bw[pole], 10, 4000);
                bw[zero] = clamp(bw[zero], 10, 4000);

                k.co[pole] = k.co_table.of(freq[pole]);
                k.co[zero] = k.co_table.of(freq[zero]);
                k.ex[pole] = k.ex_table.of(bw[pole]);
                k.ex[zero] = k.ex_table.of(bw[zero]);
            }
        }
    }

    let cascade_end = k.n_formants.wrapping_add(CASCADE_BASE as i32).max(0) as usize;
    let parallel_end = k.n_formants.wrapping_add(PARALLEL_BASE as i32).max(0) as usize;
    for i in CASCADE_BASE..cascade_end {
        k.filters[i].enabled = k.unknown_1498;

        freq[i] = clamp(freq[i], 10, 5000);
        bw[i] = clamp(bw[i], 10, 4000);

        k.co[i] = k.co_table.of(freq[i]);
        k.ex[i] = k.ex_table.of(bw[i]);

        if k.unknown_149c > 0 {
            if amp[i + 8] != 0 {
                k.filters[i + 8].enabled = k.unknown_149c;
            }
            k.co[i + 8] = k.co[i];

            bw[i + 8] = clamp(bw[i + 8], 10, 4000);
            k.ex[i + 8] = k.ex_table.of(bw[i + 8]);
        } else {
            k.filters[i + 8].enabled = 0;
        }
    }

    for i in first..cascade_end {
        let (ex, co) = (k.ex[i], k.co[i]);
        let fp = &mut k.filters[i];

        if fp.enabled == 0 {
            continue;
        }

        set_coefficients(fp, ex, co);

        if fp.prev_freq != 0 && (freq[i] != fp.prev_freq || bw[i] != fp.prev_bw) {
            let db = ((i32::from(fp.sb) - i32::from(fp.old_sb)) >> 2) as i16;
            let dc = ((i32::from(fp.sc) - i32::from(fp.old_sc)) >> 2) as i16;

            fp.ramp = 3;
            for j in 0..3 {
                let step = j as i32 + 1;
                fp.c[j] = (i32::from(fp.old_sc) + step * i32::from(dc)) as i16;
                fp.b[j] = (i32::from(fp.old_sb) + step * i32::from(db)) as i16;
                fp.c[j] &= !3;
                fp.b[j] &= !1;
                fp.a[j] = (0x2000 - (i32::from(fp.b[j]) >> 1) - (i32::from(fp.c[j]) >> 2)) as i16;
            }
        } else {
            fp.ramp = 0;
        }
    }

    let mut four: i16 = 4;
    let ab_base = k.af.wrapping_add(k.unknown_1834).wrapping_add(k.unknown_183c);

    if parms[P_AB] != 0 {
        k.ab_gain = fxmul_scaled(i32::from(four.wrapping_neg()), db2lin(ab_base.wrapping_add(parms[P_AB]))) as i16;
    }

    for i in PARALLEL_BASE..parallel_end {
        let (ex, co) = (k.ex[i], k.co[i]);
        let fp = &mut k.filters[i];

        if fp.enabled != 0 {
            let neg_ex = i32::from(ex).wrapping_neg() as i16;
            fp.sc = fxmul_scaled(i32::from(neg_ex), i32::from(ex)) as i16;
            fp.sb = fxmul_scaled(i32::from(ex), i32::from(co)) as i16;
            fp.sb_scale = 1;
            fp.sa_scale = 2;

            if amp[i] != 0 {
                let gain = fxmul_scaled(i32::from(four), db2lin(ab_base.wrapping_add(amp[i]))) as i16;

                fp.sb &= !1;
                fp.sc &= !3;
                fp.sa = (0x2000 - (i32::from(fp.sb) >> 1) - (i32::from(fp.sc) >> 2)) as i16;
                fp.sa = fxmul_scaled(i32::from(fp.sa), i32::from(gain)) as i16;
            } else {
                fp.sa = 0;
            }

            fp.unknown_08 = 1;
        }

        four = four.wrapping_neg();
    }

    if k.unknown_1498 > 0 {
        for i in NASAL_ZERO..=TRACHEAL_ZERO {
            let fp = &mut k.filters[i];

            if fp.enabled == 0 {
                continue;
            }

            let sa = i32::from(fp.sa);
            k.zeros[i].b = idiv((i32::from(fp.sb) << 3).wrapping_neg(), sa) as i16;
            k.zeros[i].c = idiv((i32::from(fp.sc) << 2).wrapping_neg(), sa) as i16;
            k.zeros[i].a = (16 - i32::from(k.zeros[i].b) - i32::from(k.zeros[i].c)) as i16;

            if fp.ramp == 0 {
                continue;
            }

            for j in 0..3 {
                let sa = i32::from(fp.a[j]);
                fp.b[j] = idiv((i32::from(fp.b[j]) << 3).wrapping_neg(), sa) as i16;
                fp.c[j] = idiv((i32::from(fp.c[j]) << 2).wrapping_neg(), sa) as i16;
                fp.a[j] = (16 - i32::from(fp.b[j]) - i32::from(fp.c[j])) as i16;
            }
        }
    }

    k.f0 = parms[P_F0];
    k.di = parms[P_DI];
    k.oq = parms[P_OQ];

    k.noise_count = if n_samples > 200 { 200 } else { n_samples };

    let mut asp_gain: i16 = 0;
    if k.ah != 0 {
        asp_gain = fxmul_scaled(0x3200, db2lin(k.unknown_1834.wrapping_add(k.unknown_1838).wrapping_add(k.ah))) as i16;
    }

    let mut remaining = n_samples;
    while remaining > 0 {
        let block = if k.noise_count < remaining { k.noise_count } else { remaining };

        k.noise_count = block;
        k.unknown_14a0 = idiv(mul32(k.noise_count, 1000), k.cp.sample_rate);
        remaining -= k.noise_count;

        if k.unknown_1498 <= 0 && k.unknown_149c <= 0 && k.carry_lead == 0 && k.carry_closed == 0 && k.carry_open == 0 {
            for i in 0..k.noise_count.max(0) as usize {
                k.out[i] = 0;
            }
        } else {
            synth_block(k, parms, block, &mut freq, &mut bw, &amp, &mut first, &mut setup_pending, asp_gain);
        }

        output_speech(k, k.noise_count, samples_fn);
    }

    k.length = k.length.wrapping_add(n_samples);

    for i in first..21 {
        let fp = &mut k.filters[i];

        if fp.enabled != 0 {
            fp.prev_freq = freq[i];
            fp.prev_bw = bw[i];
            fp.old_sa = fp.sa;
            fp.old_sb = fp.sb;
            fp.old_sc = fp.sc;
            fp.old_sa_scale = fp.sa_scale;
            fp.old_sb_scale = fp.sb_scale;
            fp.old_unknown_08 = fp.unknown_08;
            fp.frames = fp.frames.wrapping_add(1);
        } else {
            fp.prev_freq = 0;
            fp.prev_bw = 0;
            fp.d1 = 0;
            fp.d2 = 0;
            fp.old_sa = 0;
            fp.old_sb = 0;
            fp.old_sc = 0;
            fp.old_sa_scale = 0;
            fp.old_sb_scale = 0;
            fp.unknown_08 = 1;
            fp.frames = 0;
        }
    }

    1
}

#[inline]
fn clear_a(k: &mut KlattState, written: i32, n: i32) {
    clr_vector(&mut k.buf_a, (HEADROOM as i32 + written) as usize, n);
}

/// `spans[smooth_span] += n`
#[inline]
fn span_add(k: &mut KlattState, n: i32) {
    let at = k.smooth_span as usize;
    k.spans[at] = k.spans[at].wrapping_add(n);
}

/// `smooth_span++; spans[smooth_span] = value`
#[inline]
fn span_next(k: &mut KlattState, value: i32) {
    k.smooth_span += 1;
    k.spans[k.smooth_span as usize] = value;
}

/// C: `klatt_synth.c`, `KlattSynth`.
#[allow(clippy::too_many_arguments)]
fn synth_block(
    k: &mut KlattState,
    parms: &[i32],
    block: i32,
    freq: &mut [i32; 21],
    bw: &mut [i32; 21],
    amp: &[i32; 21],
    first: &mut usize,
    setup_pending: &mut bool,
    asp_gain: i16,
) {
    let mut left = block;
    let mut written: i32 = 0;
    let mut filtered: i32 = 0;

    k.smooth_span = 0;
    k.spans[0] = 0;

    if k.carry_lead != 0 {
        let n = k.carry_lead.min(left);

        clear_a(k, written, n);
        k.carry_lead -= n;
        left -= n;
        written += n;
        span_add(k, n);
    }

    span_next(k, 0);

    if k.carry_open != 0 {
        let slope = fxdivl(mul32(k.carry_amp, 3), k.cp.sample_rate << 2);

        k.open_part = k.carry_open.min(left);
        let at = written;

        let mut i2 = at;
        while i2 < at.wrapping_add(k.open_part) {
            let frac = fxdivl(k.carry_period.wrapping_sub(k.carry_open).wrapping_add(i2).wrapping_sub(at), k.carry_period);
            let mut v = fxmul_scaled(i32::from(frac), 0x5555 - i32::from(frac));

            v <<= 4;
            k.buf_a[(HEADROOM as i32 + i2) as usize] = fxmul_scaled(i32::from(slope), v);
            i2 += 1;
        }

        k.carry_open -= k.open_part;
        left -= k.open_part;
        written += k.open_part;
        let n = k.open_part;
        span_add(k, n);
    }

    span_next(k, 0);

    if k.carry_closed != 0 && left != 0 {
        k.closed_part = k.carry_closed.min(left);
        let n = k.closed_part;
        clear_a(k, written, n);
        k.carry_closed -= n;
        left -= n;
        written += n;
        span_add(k, n);
    }

    if written > 0 {
        filtered = written;
        if k.filters[TILT].enabled != 0 {
            run_pole_a(k, TILT, 0, written);
        }
    }

    if left > 0 {
        if k.f0 != 0 && k.av != 0 {
            if *setup_pending {
                *setup_pending = false;
                voiced_setup(k, parms, freq, bw, first);
            }
        } else {
            if k.ah != 0 {
                k.voicing_size = left;
                k.open_len = left;
                span_next(k, left);
                k.closed_len = 0;
                span_next(k, 0);
            } else {
                k.open_len = 0;
                span_next(k, 0);
                k.voicing_size = left;
                k.closed_len = left;
                span_next(k, left);
            }

            clear_a(k, written, left);
            k.v_start = 0;
            left = 0;
        }

        if left > 0 {
            compute_voicing_size(k);
        }

        while left >= k.voicing_size && left > 0 {
            if k.diplo_on != 0 {
                if k.diplo_alt != 0 {
                    k.pulse_amp = k.pulse_amp_alt;
                    k.closed_part = k.closed_len.wrapping_sub(k.diplo_shift);
                    let shift = k.diplo_shift;
                    clear_a(k, written, shift);
                    written = written.wrapping_add(shift);
                    span_add(k, shift);
                } else {
                    k.pulse_amp = k.pulse_amp_base;
                    k.closed_part = k.closed_len;
                }
                k.diplo_alt = i32::from(k.diplo_alt == 0);
            }

            span_next(k, 0);

            let open_len = k.open_len;
            glottal_pulse(k, written, open_len, open_len);
            written = written.wrapping_add(open_len);
            span_add(k, open_len);

            span_next(k, 0);

            let closed_part = k.closed_part;
            clear_a(k, written, closed_part);
            written = written.wrapping_add(closed_part);
            span_add(k, closed_part);

            left = left.wrapping_sub(k.voicing_size);
            compute_v_start(k);
            compute_voicing_size(k);
        }

        if left > 0 {
            if k.diplo_on != 0 {
                if k.diplo_alt != 0 {
                    k.pulse_amp = k.pulse_amp_alt;
                    k.closed_part = k.closed_part.wrapping_sub(k.diplo_shift);
                    let n = k.diplo_shift.min(left);
                    clear_a(k, written, n);
                    k.carry_lead = k.diplo_shift.wrapping_sub(n);
                    written = written.wrapping_add(n);
                    left = left.wrapping_sub(n);
                    span_add(k, n);
                } else {
                    k.pulse_amp = k.pulse_amp_base;
                    k.closed_part = k.closed_len;
                    k.carry_lead = 0;
                }
                k.diplo_alt = i32::from(k.diplo_alt == 0);
            }

            span_next(k, 0);

            k.open_part = k.open_len.min(left);

            let (open_part, open_len) = (k.open_part, k.open_len);
            glottal_pulse(k, written, open_part, open_len);

            k.carry_open = k.open_len.wrapping_sub(k.open_part);
            k.carry_period = k.open_len;
            k.carry_amp = k.pulse_amp;

            written = written.wrapping_add(k.open_part);
            left = left.wrapping_sub(k.open_part);
            span_add(k, open_part);

            span_next(k, 0);

            let n = k.closed_part.min(left);
            clear_a(k, written, n);
            k.carry_closed = k.closed_part.wrapping_sub(n);
            span_add(k, n);

            compute_v_start(k);
        } else {
            k.carry_closed = 0;
            k.carry_open = 0;
            k.carry_lead = 0;
        }
    }

    span_next(k, 0);
    span_next(k, 0);

    if k.unknown_19f0 != 0 {
        let mut upto: i32 = 0;
        let mut m: i32 = 0;

        for i in 0..(k.smooth_span / 2) {
            upto = upto.wrapping_add(k.spans[(i * 2) as usize]);
            while m < upto {
                k.voiced_flags[m as usize] = 0;
                m += 1;
            }
            upto = upto.wrapping_add(k.spans[(i * 2 + 1) as usize]);
            while m < upto {
                k.voiced_flags[m as usize] = 1;
                m += 1;
            }
        }
    }

    if k.filters[TILT].enabled != 0 {
        let n = k.noise_count - filtered;
        run_pole_a(k, TILT, filtered, n);
    }

    let count = k.noise_count;
    let samples = count.max(0) as usize;

    if k.cp.unknown_1c == 0 {
        if k.unknown_1498 > 0 {
            if k.ah != 0 {
                k.unknown_19dc = noise(k, k.unknown_19dc as u32) as i32;
                fxmul1_vector(&k.noise_buf, asp_gain, &mut k.buf_a[HEADROOM..], count);
            }

            if k.filters[NASAL_POLE].enabled != 0 {
                run_pole_a(k, NASAL_POLE, 0, count);
            }
            if k.filters[NASAL_ZERO].enabled != 0 {
                let zero = k.zeros[NASAL_ZERO];
                zero_filter(&mut k.filters[NASAL_ZERO], &zero, &mut k.buf_a, HEADROOM, count);
            }
            if k.filters[TRACHEAL_POLE].enabled != 0 {
                run_pole_a(k, TRACHEAL_POLE, 0, count);
            }
            if k.filters[TRACHEAL_ZERO].enabled != 0 {
                let zero = k.zeros[TRACHEAL_ZERO];
                zero_filter(&mut k.filters[TRACHEAL_ZERO], &zero, &mut k.buf_a, HEADROOM, count);
            }

            let mut i = k.n_formants + 4;
            while i > CASCADE_BASE as i32 {
                if k.filters[i as usize].enabled != 0 {
                    run_pole_a(k, i as usize, 0, count);
                }
                i -= 1;
            }

            if k.filters[CASCADE_BASE].enabled != 0 {
                run_pole_a(k, CASCADE_BASE, 0, count);
            }

            if k.ah == 0 && k.av == 0 {
                k.unknown_1498 = k.unknown_1498.wrapping_sub(k.unknown_14a0);
                if k.unknown_1498 < 0 {
                    k.unknown_1498 = 0;
                }
            }
        }

        if k.unknown_149c > 0 {
            if k.af != 0 {
                k.unknown_19e0 = noise(k, k.unknown_19e0 as u32) as i32;
                for i in 0..samples {
                    k.frication[i] = i32::from(k.noise_buf[i]) << 4;
                }
            }

            if parms[P_AB] != 0 && k.af != 0 {
                fxmul_vector(&k.frication, k.ab_gain, &mut k.buf_a[HEADROOM..], count);
            }

            let parallel_end = k.n_formants.wrapping_add(PARALLEL_BASE as i32).max(0) as usize;
            for i in PARALLEL_BASE..parallel_end {
                if k.filters[i].enabled == 0 {
                    continue;
                }

                if k.af != 0 && amp[i] != 0 {
                    k.buf_b[HEADROOM..HEADROOM + samples].copy_from_slice(&k.frication[..samples]);
                    run_pole_b(k, i, count);
                } else {
                    parallel0_filter(&mut k.filters[i], &mut k.buf_b, HEADROOM, count);
                }

                if amp[i] == 0 {
                    k.filters[i].enabled = k.filters[i].enabled.wrapping_sub(k.unknown_14a0);
                    if k.filters[i].enabled < 0 {
                        k.filters[i].enabled = 0;
                    }
                }

                for m in 0..samples {
                    k.buf_a[HEADROOM + m] = k.buf_a[HEADROOM + m].wrapping_add(k.buf_b[HEADROOM + m]);
                }
            }

            if k.af == 0 {
                k.unknown_149c = k.unknown_149c.wrapping_sub(k.unknown_14a0);
                if k.unknown_149c < 0 {
                    k.unknown_149c = 0;
                }
            }
        }
    }

    for i in 0..samples {
        k.out[i] = k.buf_a[HEADROOM + i] >> 4;
        let mut v = k.out[i];
        if v < 0 {
            v = (v as u32).wrapping_neg() as i32;
        }
        if v > k.max {
            k.max = v;
        }
    }
}

/// C: `klatt_synth.c`, `KlattSynth`.
fn voiced_setup(k: &mut KlattState, parms: &[i32], freq: &mut [i32; 21], bw: &mut [i32; 21], first: &mut usize) {
    if parms[P_FL] != 0 {
        const RATE: [i16; 3] = [0xa37, 0x5b6, 0x3c8];
        let mut sine: i16 = 0;

        for rate in RATE {
            let ph = fxdivl(irem(mul32(i32::from(rate), k.length), k.cp.sample_rate), k.cp.sample_rate);
            let ph32 = i32::from(ph);

            if ph32 > 0x6000 {
                let q = fxmul_scaled(i32::from((ph32 - 0x6000) as i16), 50);
                sine = sine.wrapping_sub(flutter_sine_at(50 - q));
            } else if ph32 > 0x4000 {
                let q = fxmul_scaled(i32::from((ph32 - 0x4000) as i16), 50);
                sine = sine.wrapping_sub(flutter_sine_at(q));
            } else if ph32 > 0x2000 {
                let q = fxmul_scaled(i32::from((ph32 - 0x2000) as i16), 50);
                sine = sine.wrapping_add(flutter_sine_at(50 - q));
            } else {
                let q = fxmul_scaled(ph32, 50);
                sine = sine.wrapping_add(flutter_sine_at(q));
            }
        }

        k.flutter = fxmul_scaled(i32::from(sine), k.f0);
        k.flutter = fxmul_scaled(parms[P_FL], k.flutter);
        k.f0 = k.f0.wrapping_add(k.flutter);
        if k.f0 <= 0 {
            k.f0 = 1;
        }
    }

    if k.oq > 0 {
        let v = k.av.wrapping_add(k.unknown_1830).wrapping_add(k.unknown_1834);

        k.pulse_amp_base = if v > 0 { mul32(db2lin(v), 0x24f) >> 5 } else { 0 };
    }

    if k.diplo_on != 0 {
        if k.di == 0 {
            k.diplo_alt = 0;
            k.diplo_on = 0;
        }
    } else if k.di > 0 {
        k.diplo_on = 1;
        k.diplo_alt = 0;
    }

    if k.diplo_on != 0 {
        k.closed_pct = 100i32.wrapping_sub(k.di);
        k.diplo_shift = idiv(mul32(mul32(k.di, k.cp.sample_rate), 100i32.wrapping_sub(k.oq)), mul32(k.f0, 1000));
        k.pulse_amp_alt = if k.closed_pct > 0 { mul32(k.pulse_amp_base, k.closed_pct) / 100 } else { 0 };
    } else {
        k.pulse_amp = k.pulse_amp_base;
    }

    k.tilt = if parms[P_TL] > 0x23 { 0x23 } else { parms[P_TL] };

    if k.tilt != 0 && k.unknown_1498 > 0 {
        *first = 0;
        k.filters[TILT].enabled = k.unknown_1498;
        k.filters[TILT].ramp = 0;
        bw[TILT] = tables().tl_table[k.tilt as usize];
        freq[TILT] = mul32(bw[TILT], 3) >> 3;
        k.filters[TILT].unknown_08 = 1;

        if k.rate_code == 1 || k.rate_code == 0 {
            let t: &[i16] = if k.rate_code == 1 { &tables().tilt11 } else { &tables().tilt8 };
            let row = k.tilt as usize * 4;
            let tp = &mut k.filters[TILT];

            tp.sa = t[row];
            tp.sb = t[row + 1];
            tp.sc = t[row + 2];
            tp.sa_scale = (t[row + 3] as u16 & 0xff) as u8 as i8;
            tp.sb_scale = (t[row + 3] as u16 >> 8) as u8 as i8;

            if tp.sa_scale < 2 {
                tp.sa >>= 2 - i32::from(tp.sa_scale);
                tp.sa_scale = 2;
            }
            if tp.sb_scale < 1 {
                tp.sb >>= 1 - i32::from(tp.sb_scale);
                tp.sb_scale = 1;
            }
            tp.sb &= !1;
            tp.sc &= !3;
        } else {
            freq[TILT] = clamp(freq[TILT], 10, 5000);
            bw[TILT] = clamp(bw[TILT], 10, 4000);
            if k.filters[TILT].enabled != 0 {
                let ex = k.ex_table.of(bw[TILT]);
                let co = k.co_table.of(freq[TILT]);
                set_coefficients(&mut k.filters[TILT], ex, co);
            }
        }
    } else {
        k.filters[TILT].enabled = 0;
    }
}
