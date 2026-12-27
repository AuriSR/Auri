//! Translated from `src/klatt/klatt_state.h`, `src/klatt/klatt_state.c`.

use std::sync::Arc;

use crate::klatt::fx::{idiv, klatt_rand, mul32, FilterParms, ZeroAbcs, KLATT_VERSION_STRING};
use crate::klatt::tables::tables;

pub const BLOCK: usize = 200;
pub const HEADROOM: usize = 2;
pub const FILTERS: usize = 21;
pub const SPANS: usize = 512;

#[derive(Debug, Clone, Default)]
pub enum Table {
    #[default]
    None,
    Ibm(&'static [i16]),
    Built(Arc<[i16]>),
}

impl Table {
    #[inline]
    pub fn of(&self, hz: i32) -> i16 {
        let index = (hz - 10) as usize;
        match self {
            Self::None => panic!("a resonator table was read before it was set"),
            Self::Ibm(table) => table[index],
            Self::Built(table) => table[index],
        }
    }
}

/// C: `klatt_state.h`, `KlattConstParms`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KlattConstParms {
    pub unknown_00: i32,
    pub sample_rate: i32,
    pub unknown_08: i32,
    pub n_formants: i32,
    pub unknown_10: i16,
    pub unknown_12: i16,
    pub unknown_14: i32,
    pub unknown_18: i32,
    pub unknown_1c: i32,
    pub unknown_20: i32,
    pub unknown_24: i32,
    pub unknown_28: i32,
    pub unknown_2c: i32,
    pub unknown_30: i32,
    pub unknown_34: i32,
    pub callback_mode: i32,
}

/// C: `klatt_state.h`, `klatt_state`.
#[derive(Debug, Clone)]
pub struct KlattState {
    pub version: &'static [u8],
    pub ex_table: Table,
    pub co_table: Table,
    pub unknown_0010: i32,
    pub const_parms_set: i32,
    pub volume: i32,
    pub open_state: i32,
    pub filters: [FilterParms; FILTERS],
    pub zeros: [ZeroAbcs; 3],
    pub out: [i32; BLOCK],
    pub cp: KlattConstParms,
    pub buf_a: [i32; HEADROOM + BLOCK],
    pub frication: [i32; BLOCK],
    pub buf_b: [i32; HEADROOM + BLOCK],
    pub ab_gain: i16,
    pub co: [i16; FILTERS],
    pub ex: [i16; FILTERS],
    pub unknown_1498: i32,
    pub unknown_149c: i32,
    pub unknown_14a0: i32,
    pub closed_pct: i32,
    pub di: i32,
    pub f0: i32,
    pub oq: i32,
    pub v_start: i32,
    pub pulse_amp: i32,
    pub pulse_amp_alt: i32,
    pub pulse_amp_base: i32,
    pub noise_count: i32,
    pub voicing_size: i32,
    pub diplo_shift: i32,
    pub open_len: i32,
    pub open_part: i32,
    pub closed_len: i32,
    pub closed_part: i32,
    pub carry_lead: i32,
    pub carry_open: i32,
    pub carry_period: i32,
    pub carry_amp: i32,
    pub carry_closed: i32,
    pub length: i32,
    pub max: i32,
    pub spans: [i32; SPANS],
    pub unknown_1818: i32,
    pub n_formants: i32,
    pub tilt: i32,
    pub av: i32,
    pub ah: i32,
    pub af: i32,
    pub unknown_1830: i32,
    pub unknown_1834: i32,
    pub unknown_1838: i32,
    pub unknown_183c: i32,
    pub smooth_span: i32,
    pub unknown_1844: i32,
    pub flutter: i32,
    pub noise_buf: [i16; BLOCK],
    pub unknown_19dc: i32,
    pub unknown_19e0: i32,
    pub diplo_on: i32,
    pub diplo_alt: i32,
    pub callback_result: i32,
    pub unknown_19f0: i32,
    pub unknown_19f4: i32,
    pub voiced_flags: [i32; BLOCK],
    pub unknown_1d18: i32,
    pub output_samples: i32,
    pub rate_code: i32,
    pub last_error: Option<(&'static str, &'static str)>,
}

/// C: `klatt_fx.c`, `verifyKlattHandle`.
pub fn verifyKlattHandle(k: &KlattState) -> bool {
    k.version == KLATT_VERSION_STRING
}

/// C: `klatt_state.c`, `noise`.
pub fn noise(k: &mut KlattState, mut seed: u32) -> u32 {
    seed = klatt_rand(&mut k.noise_buf, k.noise_count, seed);

    if k.av == 0 {
        return seed;
    }

    let mut i: i32 = 0;
    let mut limit = k.spans[0];

    for j in 0..(k.smooth_span / 2) {
        while i < limit {
            k.noise_buf[i as usize] >>= 1;
            i += 1;
        }
        i = i.wrapping_add(k.spans[(1 + 2 * j) as usize]);
        limit = i.wrapping_add(k.spans[(2 + 2 * j) as usize]);
    }
    seed
}

fn period_milli(k: &KlattState) -> i32 {
    idiv(mul32(k.cp.sample_rate, 10000), k.f0)
}

/// C: `klatt_state.c`, `compute_v_start`.
pub fn compute_v_start(k: &mut KlattState) {
    k.v_start = k.v_start.wrapping_add(mul32(k.voicing_size, 1000)).wrapping_sub(period_milli(k));
}

/// C: `klatt_state.c`, `compute_voicing_size`.
pub fn compute_voicing_size(k: &mut KlattState) {
    k.voicing_size = period_milli(k).wrapping_sub(k.v_start).wrapping_add(999) / 1000;

    k.open_len = idiv(mul32(mul32(k.cp.sample_rate, 100), k.oq).wrapping_add(mul32(499i32.wrapping_sub(k.v_start), k.f0)), mul32(k.f0, 1000));

    k.open_part = k.open_len;
    k.closed_len = k.voicing_size.wrapping_sub(k.open_len);
    k.closed_part = k.closed_len;
}

/// C: `klatt_state.c`, `output_speech`.
pub fn output_speech(k: &mut KlattState, n: i32, samples_fn: &mut dyn FnMut(&[i32]) -> i32) {
    if k.output_samples == 0 {
        return;
    }
    let count = n.max(0) as usize;

    if k.volume != 100 {
        for sample in &mut k.out[..count] {
            *sample = mul32(*sample, k.volume) / 100;
        }
    }

    if k.cp.callback_mode != 2 {
        return;
    }
    k.callback_result = samples_fn(&k.out[..count]);
}

/// C: `klatt_state.c`, `klatt_new`.
pub fn klatt_new() -> Box<KlattState> {
    Box::new(KlattState {
        version: KLATT_VERSION_STRING,
        ex_table: Table::None,
        co_table: Table::None,
        unknown_0010: 0,
        const_parms_set: 0,
        volume: 0,
        open_state: 0,
        filters: [FilterParms::default(); FILTERS],
        zeros: [ZeroAbcs::default(); 3],
        out: [0; BLOCK],
        cp: KlattConstParms::default(),
        buf_a: [0; HEADROOM + BLOCK],
        frication: [0; BLOCK],
        buf_b: [0; HEADROOM + BLOCK],
        ab_gain: 0,
        co: [0; FILTERS],
        ex: [0; FILTERS],
        unknown_1498: 0,
        unknown_149c: 0,
        unknown_14a0: 0,
        closed_pct: 0,
        di: 0,
        f0: 0,
        oq: 0,
        v_start: 0,
        pulse_amp: 0,
        pulse_amp_alt: 0,
        pulse_amp_base: 0,
        noise_count: 0,
        voicing_size: 0,
        diplo_shift: 0,
        open_len: 0,
        open_part: 0,
        closed_len: 0,
        closed_part: 0,
        carry_lead: 0,
        carry_open: 0,
        carry_period: 0,
        carry_amp: 0,
        carry_closed: 0,
        length: 0,
        max: 0,
        spans: [0; SPANS],
        unknown_1818: 0,
        n_formants: 0,
        tilt: 0,
        av: 0,
        ah: 0,
        af: 0,
        unknown_1830: 0,
        unknown_1834: 0,
        unknown_1838: 0,
        unknown_183c: 0,
        smooth_span: 0,
        unknown_1844: 0,
        flutter: 0,
        noise_buf: [0; BLOCK],
        unknown_19dc: 0,
        unknown_19e0: 0,
        diplo_on: 0,
        diplo_alt: 0,
        callback_result: 0,
        unknown_19f0: 0,
        unknown_19f4: 0,
        voiced_flags: [0; BLOCK],
        unknown_1d18: 0,
        output_samples: 1,
        rate_code: 0,
        last_error: None,
    })
}

/// C: `klatt_state.c`, `klatt_delete`.
pub fn klatt_delete(k: Box<KlattState>) {
    drop(k);
}

/// C: `klatt_state.c`, `KlattOpen`.
pub fn KlattOpen(k: &mut KlattState) -> i32 {
    if !verifyKlattHandle(k) {
        return 0;
    }

    if k.const_parms_set != 1 {
        k.last_error = Some((" KlattOpen error", "Call KlattSetConstParms at least once before KlattOpen!"));
        return 0;
    }

    if k.open_state == 2 {
        k.last_error = Some((" KlattOpen error", "Synthesizer is already open!"));
        return 0;
    }

    k.open_state = 2;
    k.unknown_14a0 = 0;

    for filter in &mut k.filters {
        filter.d1 = 0;
        filter.d2 = 0;
        filter.prev_freq = 0;
        filter.unknown_34 = -1;
        filter.unknown_38 = -1;
        filter.enabled = 0;
        filter.ramp = 0;
        filter.frames = 0;
    }

    k.unknown_0010 = 0;
    k.unknown_1498 = 0;
    k.unknown_149c = 0;
    k.carry_lead = 0;
    k.carry_open = 0;
    k.carry_closed = 0;
    k.length = 0;
    k.output_samples = 1;
    k.max = 0;
    k.diplo_on = 0;
    k.diplo_alt = 0;

    1
}

/// C: `klatt_state.c`, `KlattClose`.
pub fn KlattClose(k: &mut KlattState) {
    if verifyKlattHandle(k) {
        k.open_state = 0;
    }
}

/// C: `klatt_state.c`, `KlattLength`.
pub fn KlattLength(k: &KlattState) -> i32 {
    if verifyKlattHandle(k) {
        k.length
    } else {
        0
    }
}

/// C: `klatt_state.c`, `KlattMax`.
pub fn KlattMax(k: &KlattState) -> i32 {
    if verifyKlattHandle(k) {
        k.max
    } else {
        0
    }
}

/// C: `klatt_state.c`, `KlattSetOutputSamplesOption`.
pub fn KlattSetOutputSamplesOption(k: &mut KlattState, option: i32) {
    if verifyKlattHandle(k) {
        k.output_samples = option;
    }
}

/// C: `klatt_state.c`, `klattSetVolumeMultiplier`.
pub fn klattSetVolumeMultiplier(k: &mut KlattState, volume: i32) {
    if verifyKlattHandle(k) {
        k.volume = volume;
    }
}

/// C: `klatt_state.c`, `errorKlattIgnore`.
pub fn errorKlattIgnore() -> i32 {
    0
}

/// C: `klatt_state.c`, `KlattSetRateTables`.
pub fn KlattSetRateTables(k: &mut KlattState, ex: Arc<[i16]>, co: Arc<[i16]>) {
    if !verifyKlattHandle(k) {
        return;
    }
    k.ex_table = Table::Built(ex);
    k.co_table = Table::Built(co);
}

/// C: `klatt_state.c`, `KlattSetConstParms`.
pub fn KlattSetConstParms(k: &mut KlattState, parms: KlattConstParms) {
    if !verifyKlattHandle(k) {
        return;
    }

    if k.open_state == 2 {
        KlattClose(k);
    }

    k.cp = parms;

    k.unknown_19dc = i32::from(k.cp.unknown_10);
    k.unknown_19e0 = k.unknown_19dc;

    if k.cp.sample_rate == 11025 {
        k.ex_table = Table::Ibm(&tables().ex11);
        k.co_table = Table::Ibm(&tables().co11);
    } else if k.cp.sample_rate == 8000 {
        k.ex_table = Table::Ibm(&tables().ex8);
        k.co_table = Table::Ibm(&tables().co8);
    }

    k.v_start = 0;
    k.n_formants = k.cp.n_formants;
    k.unknown_1d18 = 0;
    k.unknown_1830 = k.cp.unknown_20;
    k.unknown_1834 = k.cp.unknown_2c;
    k.unknown_1838 = k.cp.unknown_24;
    k.unknown_183c = k.cp.unknown_28;

    k.rate_code = if k.cp.sample_rate == 11025 {
        1
    } else if k.cp.sample_rate == 8000 {
        0
    } else {
        2
    };

    k.const_parms_set = 1;
}
