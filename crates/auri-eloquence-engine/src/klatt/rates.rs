//! Translated from `src/klatt/klatt_rates.h`, `src/klatt/klatt_rates.c`.

pub const KLATT_EX_FIRST: i32 = 10;
pub const KLATT_EX_LAST: i32 = 4000;
pub const KLATT_CO_FIRST: i32 = 10;
pub const KLATT_CO_LAST: i32 = 5000;
pub const KLATT_EX_COUNT: usize = (KLATT_EX_LAST - KLATT_EX_FIRST + 1) as usize;
pub const KLATT_CO_COUNT: usize = (KLATT_CO_LAST - KLATT_CO_FIRST + 1) as usize;

pub const KLATT_RATE_MIN: i32 = 8000;
pub const KLATT_RATE_MAX: i32 = 44100;

/// C: `klatt_rates.c`, `q15`.
fn q15(v: f64) -> i16 {
    let scaled = v * 32768.0;

    if scaled >= 32767.0 {
        return 32767;
    }
    if scaled <= -32768.0 {
        return -32768;
    }
    (if scaled < 0.0 { -(-scaled + 0.5).floor() } else { (scaled + 0.5).floor() }) as i16
}

/// C: `klatt_rates.c`, `klatt_buildRateTables`.
pub fn klatt_buildRateTables(rate: i32, ex: &mut [i16], co: &mut [i16]) -> i32 {
    let pi: f64 = std::f64::consts::PI;

    if !(KLATT_RATE_MIN..=KLATT_RATE_MAX).contains(&rate) || ex.len() < KLATT_EX_COUNT || co.len() < KLATT_CO_COUNT {
        return 0;
    }

    for hz in KLATT_EX_FIRST..=KLATT_EX_LAST {
        ex[(hz - KLATT_EX_FIRST) as usize] = q15((-pi * f64::from(hz) / f64::from(rate)).exp());
    }

    for hz in KLATT_CO_FIRST..=KLATT_CO_LAST {
        co[(hz - KLATT_CO_FIRST) as usize] = q15((2.0 * pi * f64::from(hz) / f64::from(rate)).cos());
    }

    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::klatt::tables::tables;

    #[test]
    fn the_formulae_give_ibms_own_tables() {
        if !crate::testing::tables_are_loaded() {
            return;
        }
        let mut ex = vec![0i16; KLATT_EX_COUNT];
        let mut co = vec![0i16; KLATT_CO_COUNT];

        assert_eq!(klatt_buildRateTables(11025, &mut ex, &mut co), 1);
        assert_eq!(ex[..], tables().ex11[..KLATT_EX_COUNT]);
        assert_eq!(co[..], tables().co11[..KLATT_CO_COUNT]);

        assert_eq!(klatt_buildRateTables(8000, &mut ex, &mut co), 1);
        assert_eq!(ex[..], tables().ex8[..KLATT_EX_COUNT]);
        let different = (0..KLATT_CO_COUNT).filter(|&i| co[i] != tables().co8[i]).count();
        assert_eq!(different, 2);
    }

    #[test]
    fn rates_out_of_range_are_refused() {
        let mut ex = vec![7i16; KLATT_EX_COUNT];
        let mut co = vec![7i16; KLATT_CO_COUNT];
        assert_eq!(klatt_buildRateTables(7999, &mut ex, &mut co), 0);
        assert_eq!(klatt_buildRateTables(44101, &mut ex, &mut co), 0);
        assert_eq!(klatt_buildRateTables(22050, &mut ex, &mut co[1..]), 0);
        assert!(ex.iter().chain(co.iter()).all(|&v| v == 7));
    }
}
