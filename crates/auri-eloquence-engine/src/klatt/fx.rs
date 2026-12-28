//! Translated from `src/klatt/klatt_fx.h`, `src/klatt/klatt_fx.c`.

use crate::klatt::tables::tables;

/// C: `klatt_fx.h`, `mul32`.
#[inline]
pub fn mul32(a: i32, b: i32) -> i32 {
    a.wrapping_mul(b)
}

#[inline]
pub fn idiv(a: i32, b: i32) -> i32 {
    a.checked_div(b).unwrap_or(0)
}

#[inline]
pub fn irem(a: i32, b: i32) -> i32 {
    a.checked_rem(b).unwrap_or(0)
}

/// C: `klatt_fx.h`, `fx_pre`.
const FX_PRE: [u8; 8] = [15, 12, 8, 4, 0, 0, 0, 0];

/// C: `klatt_fx.h`, `fxmul_scaled`.
#[inline]
pub fn fxmul_scaled(coef: i32, x: i32) -> i32 {
    if (x.wrapping_add(0xffff) as u32) <= 0x1_fffe {
        return mul32(coef, x) >> 15;
    }
    let s = (x >> 31) as u32;
    let magnitude = ((x as u32) ^ s).wrapping_sub(s);
    let pre = i32::from(FX_PRE[(magnitude.leading_zeros() >> 2) as usize]);
    mul32(coef, x >> pre) >> (15 - pre)
}

/// C: `klatt_fx.h`, `fxmul_scaled`.
#[cfg(test)]
pub(crate) fn fxmul_scaled_plain(coef: i32, x: i32) -> i32 {
    let c = coef;
    if x > 0 {
        if x < 0x1_0000 {
            return mul32(c, x) >> 15;
        }
        if x < 0x10_0000 {
            return mul32(c, x >> 4) >> 11;
        }
        if x < 0x100_0000 {
            return mul32(c, x >> 8) >> 7;
        }
        if x < 0x1000_0000 {
            return mul32(c, x >> 12) >> 3;
        }
        return mul32(c, x >> 15);
    }
    let ux = x as u32;
    if ux > 0xffff_0000 {
        return mul32(c, x) >> 15;
    }
    if ux > 0xfff0_0000 {
        return mul32(c, x >> 4) >> 11;
    }
    if ux > 0xff00_0000 {
        return mul32(c, x >> 8) >> 7;
    }
    if ux > 0xf000_0000 {
        return mul32(c, x >> 12) >> 3;
    }
    mul32(c, x >> 15)
}

/// C: `klatt_fx.c`, `clr_vector`.
pub fn clr_vector(v: &mut [i32], at: usize, n: i32) {
    if n > 0 {
        v[at..at + n as usize].fill(0);
    }
}

/// C: `klatt_fx.c`, `klatt_rand`.
pub fn klatt_rand(out: &mut [i16], n: i32, mut seed: u32) -> u32 {
    for slot in out.iter_mut().take(n.max(0) as usize) {
        seed = seed.wrapping_mul(0x0019_660d).wrapping_add(0x3c6e_f35f);
        *slot = (seed & 0xffff) as u16 as i16;
    }
    seed
}

/// C: `klatt_fx.c`, `fxdivl`.
pub fn fxdivl(mut num: i32, mut den: i32) -> i16 {
    let mut positive = true;
    let mut result: i16;

    if den < 0 {
        den = den.wrapping_neg();
        num = num.wrapping_neg();
    }
    if num < 0 {
        positive = false;
        num = num.wrapping_neg();
    }

    if den == 0 || num >= den {
        result = 0x7fff;
    } else if num == 0 {
        result = 0;
    } else {
        let mut n = (num as u32) << 16;
        if n == 0 {
            let q = ((num as u32 as u64) << 31) / (den as u32 as u64);
            result = (q >> 16) as u16 as i16;
            if q & 0x8000 != 0 {
                result = result.wrapping_add(1);
            }
        } else {
            let mut shift = 16;
            while n & 0x8000_0000 == 0 {
                n <<= 1;
                shift += 1;
            }
            let mut q = n / (den as u32);
            q <<= 31 - shift;
            result = (q >> 16) as u16 as i16;
            if q & 0x8000 != 0 {
                result = result.wrapping_add(1);
            }
        }
    }

    if !positive && result != 0 {
        result = result.wrapping_neg();
    }
    result
}

/// C: `klatt_fx.c`, `fxmul_vector`.
pub fn fxmul_vector(src: &[i32], coef: i16, acc: &mut [i32], n: i32) {
    let n = n.max(0) as usize;
    for (a, s) in acc[..n].iter_mut().zip(&src[..n]) {
        *a = a.wrapping_add(fxmul_scaled(i32::from(coef), *s));
    }
}

/// C: `klatt_fx.c`, `fxmul1_vector`.
pub fn fxmul1_vector(src: &[i16], coef: i16, acc: &mut [i32], n: i32) {
    let n = n.max(0) as usize;
    for (a, s) in acc[..n].iter_mut().zip(&src[..n]) {
        *a = a.wrapping_add(fxmul_scaled(i32::from(coef), i32::from(*s) << 4));
    }
}

/// C: `klatt_fx.c`, `db2lin`.
pub fn db2lin(db: i32) -> i32 {
    if db <= 0 {
        return 0;
    }
    let mut t = mul32(db, 299) / 90;
    if t >= 400 {
        t = 400;
    }
    let quot = t / 20;
    let rem = t % 20;
    fxmul_scaled(i32::from(tables().fxl2[rem as usize]), 2 << quot)
}

/// C: `klatt_fx.c`, `KlattVersionString`.
pub const KLATT_VERSION_STRING: &[u8] = b"\r\nKlattID version 4.0 \xa9 International Business Machines, Inc. 1996, 1997 \r\n";

/// C: `klatt_fx.h`, `filter_parms`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FilterParms {
    pub sa: i16,
    pub sb: i16,
    pub sc: i16,
    pub sa_scale: i8,
    pub sb_scale: i8,
    pub unknown_08: i32,
    pub a: [i16; 3],
    pub b: [i16; 3],
    pub c: [i16; 3],
    pub unknown_1e: [i16; 3],
    pub d1: i32,
    pub d2: i32,
    pub prev_freq: i32,
    pub prev_bw: i32,
    pub unknown_34: i32,
    pub unknown_38: i32,
    pub old_sa: i16,
    pub old_sb: i16,
    pub old_sc: i16,
    pub old_sa_scale: i8,
    pub old_sb_scale: i8,
    pub old_unknown_08: i32,
    pub enabled: i32,
    pub ramp: i32,
    pub frames: i32,
}

/// C: `klatt_fx.h`, `zero_ABCs`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ZeroAbcs {
    pub a: i16,
    pub b: i16,
    pub c: i16,
}

/// C: `klatt_fx.c`, `pole_filter`.
pub fn pole_filter(fp: &mut FilterParms, buf: &mut [i32], at: usize, n: i32) {
    if fp.enabled == 0 {
        return;
    }
    buf[at - 2] = fp.d2;
    buf[at - 1] = fp.d1;
    let mut i: i32 = 0;

    if fp.ramp != 0 {
        let count = fp.ramp.min(n);
        let mut k = 3 - fp.ramp;
        while i < count {
            let p = at + i as usize;
            let t1 = fxmul_scaled(i32::from(fp.c[k as usize]), buf[p - 2]);
            let t2 = fxmul_scaled(i32::from(fp.b[k as usize]), buf[p - 1]);
            let t3 = fxmul_scaled(i32::from(fp.a[k as usize]), buf[p]);
            buf[p] = t1.wrapping_add(t2.wrapping_mul(2)).wrapping_add(t3.wrapping_mul(4));
            k += 1;
            i += 1;
        }
        fp.ramp -= count;
    }

    if i < n {
        let start = at + i as usize;
        let (mut p2, mut p1) = (buf[start - 2], buf[start - 1]);
        let (a, b, c) = (i32::from(fp.sa), i32::from(fp.sb), i32::from(fp.sc));
        for x in &mut buf[start..at + n as usize] {
            let y = fxmul_scaled(c, p2).wrapping_add(fxmul_scaled(b, p1).wrapping_mul(2)).wrapping_add(fxmul_scaled(a, *x).wrapping_mul(4));
            *x = y;
            p2 = p1;
            p1 = y;
        }
        i = n;
    }

    save_history(fp, buf, at, i, n);
}

#[inline]
fn save_history(fp: &mut FilterParms, buf: &[i32], at: usize, i: i32, n: i32) {
    let end = (at as i64 + i64::from(i)) as usize;
    if n > 1 {
        fp.d2 = buf[end - 2];
        fp.d1 = buf[end - 1];
    } else {
        fp.d2 = fp.d1;
        fp.d1 = buf[end - 1];
    }
}

/// C: `klatt_fx.c`, `parallel0_filter`.
pub fn parallel0_filter(fp: &mut FilterParms, buf: &mut [i32], at: usize, n: i32) {
    buf[at - 2] = fp.d2;
    buf[at - 1] = fp.d1;

    let count = n.max(0);
    let (mut p2, mut p1) = (fp.d2, fp.d1);
    let (b, c) = (i32::from(fp.sb), i32::from(fp.sc));
    for x in &mut buf[at..at + count as usize] {
        let y = fxmul_scaled(c, p2).wrapping_add(fxmul_scaled(b, p1).wrapping_mul(2));
        *x = y;
        p2 = p1;
        p1 = y;
    }

    save_history(fp, buf, at, count, n);
}

/// C: `klatt_fx.c`, `zero_filter`.
pub fn zero_filter(fp: &mut FilterParms, z: &ZeroAbcs, buf: &mut [i32], at: usize, n: i32) {
    if fp.enabled == 0 {
        return;
    }
    let mut p2 = fp.d2;
    let mut p1 = fp.d1;
    let mut i: i32 = 0;

    if fp.ramp != 0 {
        let count = fp.ramp.min(n);
        let mut k = 3 - fp.ramp;
        while i < count {
            let p = at + i as usize;
            let x = buf[p];
            buf[p] = (mul32(i32::from(fp.a[k as usize]), x) >> 4)
                .wrapping_add(mul32(i32::from(fp.b[k as usize]), p1) >> 4)
                .wrapping_add(mul32(i32::from(fp.c[k as usize]), p2) >> 4);
            k += 1;
            p2 = p1;
            p1 = x;
            i += 1;
        }
        fp.ramp -= count;
    }

    while i < n {
        let p = at + i as usize;
        let x = buf[p];
        buf[p] = (mul32(i32::from(z.a), x) >> 4).wrapping_add(mul32(i32::from(z.b), p1) >> 4).wrapping_add(mul32(i32::from(z.c), p2) >> 4);
        p2 = p1;
        p1 = x;
        i += 1;
    }

    if n > 1 {
        fp.d2 = p2;
        fp.d1 = p1;
    } else {
        fp.d2 = fp.d1;
        fp.d1 = p1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_forms_of_the_scaled_multiply_agree() {
        let coefs = [0, 1, -1, 2, 50, 0x2000, -0x2000, 0x3200, 0x5555, 0x7fff, -0x7fff, -0x8000, 12345, -23456, 4, -4];
        let mut x: u32 = 1;
        for _ in 0..200_000 {
            x = x.wrapping_mul(0x0019_660d).wrapping_add(0x3c6e_f35f);
            for shift in [0, 4, 9, 13, 17, 20] {
                let value = (x as i32) >> shift;
                for coef in coefs {
                    assert_eq!(fxmul_scaled(coef, value), fxmul_scaled_plain(coef, value));
                }
            }
        }
        for value in [
            0,
            1,
            -1,
            0xffff,
            0x1_0000,
            -0xffff,
            -0x1_0000,
            0xf_ffff,
            0x10_0000,
            0xff_ffff,
            0x100_0000,
            0xfff_ffff,
            0x1000_0000,
            i32::MAX,
            i32::MIN,
            i32::MIN + 1,
            -0x10_0000,
            -0x100_0000,
            -0x1000_0000,
        ] {
            for coef in coefs {
                assert_eq!(fxmul_scaled(coef, value), fxmul_scaled_plain(coef, value));
            }
        }
    }

    #[test]
    fn division_saturates_and_keeps_its_sign() {
        assert_eq!(fxdivl(1, 2), 0x4000);
        assert_eq!(fxdivl(-1, 2), -0x4000);
        assert_eq!(fxdivl(1, -2), -0x4000);
        assert_eq!(fxdivl(5, 5), 0x7fff);
        assert_eq!(fxdivl(-5, 5), -0x7fff);
        assert_eq!(fxdivl(7, 0), 0x7fff);
        assert_eq!(fxdivl(0, 9), 0);
        assert_eq!(fxdivl(1, 3), 10923);
        assert_eq!(fxdivl(0x1_0000, 0x4_0000), 0x2000);
    }

    #[test]
    fn decibels_become_gains() {
        if !crate::testing::tables_are_loaded() {
            return;
        }
        assert_eq!(db2lin(0), 0);
        assert_eq!(db2lin(-3), 0);
        assert_eq!(db2lin(6), 1);
        assert_eq!(db2lin(60), 989);
        assert_eq!(db2lin(1000), 1 << 20);
    }

    fn plain_filter(fp: &mut FilterParms, buf: &mut [i32], at: usize, n: i32, input: bool) {
        buf[at - 2] = fp.d2;
        buf[at - 1] = fp.d1;
        for i in 0..n.max(0) as usize {
            let p = at + i;
            let (mut a, mut b, mut c) = (fp.sa, fp.sb, fp.sc);
            if input && fp.ramp > 0 {
                let k = (3 - fp.ramp) as usize;
                (a, b, c) = (fp.a[k], fp.b[k], fp.c[k]);
                fp.ramp -= 1;
            }
            let mut y = fxmul_scaled(i32::from(c), buf[p - 2]).wrapping_add(fxmul_scaled(i32::from(b), buf[p - 1]).wrapping_mul(2));
            if input {
                y = y.wrapping_add(fxmul_scaled(i32::from(a), buf[p]).wrapping_mul(4));
            }
            buf[p] = y;
        }
        let end = at + n.max(0) as usize;
        fp.d2 = if n > 1 { buf[end - 2] } else { fp.d1 };
        fp.d1 = buf[end - 1];
    }

    #[test]
    fn the_filters_match_their_plain_form() {
        let mut x: u32 = 7;
        let mut next = move || {
            x = x.wrapping_mul(0x0019_660d).wrapping_add(0x3c6e_f35f);
            (x >> 3) as i32
        };
        for round in 0..400 {
            for n in [0, 1, 2, 3, 5, 71] {
                for ramp in 0..=3 {
                    let mut table = || [next() as i16, next() as i16, next() as i16];
                    let (a, b, c, steady) = (table(), table(), table(), table());
                    let first = FilterParms {
                        sa: steady[0],
                        sb: steady[1],
                        sc: steady[2],
                        a,
                        b,
                        c,
                        d1: next() >> (round % 20),
                        d2: next() >> (round % 20),
                        enabled: 1,
                        ramp,
                        ..FilterParms::default()
                    };
                    let mut ours = [0i32; 80];
                    for value in &mut ours {
                        *value = next() >> (round % 20);
                    }
                    let mut plain = ours;
                    for input in [true, false] {
                        let (mut one, mut two) = (first, first);
                        if input {
                            pole_filter(&mut one, &mut ours, 4, n);
                        } else {
                            parallel0_filter(&mut one, &mut ours, 4, n);
                        }
                        plain_filter(&mut two, &mut plain, 4, n, input);
                        assert_eq!(ours, plain, "{n} {ramp} {input}");
                        assert_eq!(one, two, "{n} {ramp} {input}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_resonator_keeps_its_history_in_the_buffer() {
        let mut fp = FilterParms { sa: 0x2000, enabled: 1, d1: 7, d2: 9, ..FilterParms::default() };
        let mut buf = [0i32; 6];
        buf[2] = 100;
        buf[3] = 200;
        pole_filter(&mut fp, &mut buf, 2, 2);
        assert_eq!(&buf[..4], &[9, 7, 100, 200]);
        assert_eq!((fp.d2, fp.d1), (100, 200));
        buf[2] = 8;
        pole_filter(&mut fp, &mut buf, 2, 1);
        assert_eq!((fp.d2, fp.d1), (200, 8));
    }
}
