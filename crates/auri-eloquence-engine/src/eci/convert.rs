//! Translated from `src/eci/api/eci_convert.c`.

use super::env::ev_voiceParamRange;

pub const PARAM_PITCH: i32 = 2;
pub const PARAM_SPEED: i32 = 6;
pub const PARAM_VOLUME: i32 = 7;
pub const IN_REAL_WORLD: i32 = 1;

const eciToRealPitch: [i32; 101] = [
    40, 40, 40, 40, 40, 41, 41, 41, 42, 42, 42, 43, 43, 43, 44, 44, 44, 45, 45, 46, 46, 47, 47, 48, 49, 49, 50, 51, 51, 52, 53, 54, 54, 55, 56, 57,
    58, 59, 60, 62, 63, 64, 65, 67, 68, 70, 71, 73, 74, 76, 78, 80, 82, 84, 86, 89, 91, 94, 96, 99, 102, 105, 108, 111, 115, 118, 122, 126, 130, 134,
    139, 144, 148, 154, 159, 164, 170, 176, 183, 189, 196, 203, 211, 219, 227, 236, 244, 254, 264, 274, 285, 296, 307, 320, 332, 346, 360, 374, 389,
    405, 422,
];

const eciToRealVolume: [i32; 101] = [
    1, 655, 1310, 1965, 2620, 3275, 3930, 4585, 5240, 5895, 6550, 7205, 7860, 8515, 9170, 9825, 10480, 11135, 11790, 12445, 13100, 13755, 14410,
    15065, 15720, 16375, 17030, 17685, 18340, 18995, 19650, 20305, 20960, 21615, 22270, 22925, 23580, 24235, 24890, 25545, 26200, 26855, 27510,
    28165, 28820, 29475, 30130, 30785, 31440, 32095, 32750, 33405, 34060, 34715, 35370, 36025, 36680, 37335, 37990, 38645, 39300, 39955, 40610,
    41265, 41920, 42575, 43230, 43885, 44540, 45195, 45850, 46505, 47160, 47815, 48470, 49125, 49780, 50435, 51090, 51745, 52400, 53055, 53710,
    54365, 55020, 55675, 56330, 56985, 57640, 58295, 58950, 59605, 60260, 60915, 61570, 62225, 62880, 63535, 64190, 64845, 65535,
];

const SPEED_SQUARE: i32 = 14;
const SPEED_LINEAR: i32 = 1406;
const SPEED_BASE: i32 = 70250;
const SPEED_SCALE: i32 = 1000;

/// C: `src/eci/api/eci_convert.c`, `eci2RealWorld`.
pub fn eci2RealWorld(realWorld: i32, which: i32, value: i32) -> i32 {
    if realWorld != IN_REAL_WORLD {
        return value;
    }
    let range = ev_voiceParamRange[which as usize];
    let mut value = value;
    if value > range[1] {
        value = range[1];
    }
    if value < range[0] {
        value = range[0];
    }
    match which {
        PARAM_PITCH => eciToRealPitch[value as usize],
        PARAM_SPEED => {
            let t = value.wrapping_mul(SPEED_LINEAR).wrapping_add(SPEED_SQUARE.wrapping_mul(value).wrapping_mul(value)).wrapping_add(SPEED_BASE);
            (t + SPEED_SCALE / 2) / SPEED_SCALE
        }
        PARAM_VOLUME => eciToRealVolume[value as usize],
        _ => value,
    }
}

/// C: `src/eci/api/eci_convert.c`, `realWorld2eci`.
pub fn realWorld2eci(realWorld: i32, which: i32, target: i32, lo: i32, hi: i32) -> i32 {
    let range = ev_voiceParamRange[which as usize];
    let (mut lo, mut hi) = (lo, hi);
    if hi > range[1] {
        hi = range[1];
    }
    if lo < range[0] {
        lo = range[0];
    }
    if realWorld != IN_REAL_WORLD {
        return target;
    }
    if which != PARAM_PITCH && which != PARAM_SPEED && which != PARAM_VOLUME {
        return target;
    }
    if lo == hi {
        return lo;
    }
    if hi - lo == 1 {
        let above = eci2RealWorld(realWorld, which, hi);
        let below = eci2RealWorld(realWorld, which, lo);
        return if above - target >= target - below { lo } else { hi };
    }
    let mid = (lo + hi) / 2;
    let here = eci2RealWorld(realWorld, which, mid);
    if target < here {
        realWorld2eci(realWorld, which, target, lo, mid)
    } else {
        realWorld2eci(realWorld, which, target, mid, hi)
    }
}

/// C: `src/eci/api/eci_convert.c`, `errorIgnore`.
pub fn errorIgnore() -> i32 {
    0
}
