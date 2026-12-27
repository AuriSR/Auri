//! Translated from `src/delta/delta_flags.h`.

/// `delta_flags`
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Flags {
    pub zf: bool,
    pub sf: bool,
    pub cf: bool,
    pub of: bool,
}

pub const C_E: u8 = 0;
pub const C_NE: u8 = 1;
pub const C_A: u8 = 2;
pub const C_AE: u8 = 3;
pub const C_B: u8 = 4;
pub const C_BE: u8 = 5;
pub const C_G: u8 = 6;
pub const C_GE: u8 = 7;
pub const C_L: u8 = 8;
pub const C_LE: u8 = 9;
pub const C_S: u8 = 10;
pub const C_NS: u8 = 11;

pub const CMP_TESTL: u8 = 0;
pub const CMP_TESTW: u8 = 1;
pub const CMP_TESTB: u8 = 2;
pub const CMP_CMPL: u8 = 3;
pub const CMP_CMPW: u8 = 4;
pub const CMP_CMPB: u8 = 5;

pub const A_ADDL: u8 = 0;
pub const A_ADDW: u8 = 1;
pub const A_SUBL: u8 = 2;
pub const A_SUBW: u8 = 3;
pub const A_ANDL: u8 = 4;
pub const A_ANDW: u8 = 5;
pub const A_ORL: u8 = 6;
pub const A_ORW: u8 = 7;
pub const A_INCL: u8 = 8;
pub const A_INCW: u8 = 9;
pub const A_DECL: u8 = 10;
pub const A_DECW: u8 = 11;
pub const A_SHLL: u8 = 12;
pub const A_SHLW: u8 = 13;
pub const A_SARL: u8 = 14;
pub const A_SARW: u8 = 15;
pub const A_NEGL: u8 = 16;
pub const A_NEGW: u8 = 17;
pub const A_SBBL: u8 = 18;
pub const A_IMULL: u8 = 19;
pub const A_IMULW: u8 = 20;

const ALU_WIDTH: [u8; 21] = [4, 2, 4, 2, 4, 2, 4, 2, 4, 2, 4, 2, 4, 2, 4, 2, 4, 2, 4, 4, 2];

pub fn alu_width(kind: u8) -> u8 {
    ALU_WIDTH.get(usize::from(kind)).copied().unwrap_or(4)
}

fn mask_to(v: u32, w: u8) -> u32 {
    match w {
        1 => v & 0xff,
        2 => v & 0xffff,
        _ => v,
    }
}

fn sign_of(v: u32, w: u8) -> bool {
    match w {
        1 => (v >> 7) & 1 != 0,
        2 => (v >> 15) & 1 != 0,
        _ => (v >> 31) & 1 != 0,
    }
}

fn flags_logic(f: &mut Flags, r: u32, w: u8) {
    let r = mask_to(r, w);
    f.zf = r == 0;
    f.sf = sign_of(r, w);
    f.cf = false;
    f.of = false;
}

/// `b - a`
fn flags_sub(f: &mut Flags, a: u32, b: u32, w: u8, keepcf: bool) -> u32 {
    let ma = mask_to(a, w);
    let mb = mask_to(b, w);
    let r = mask_to(mb.wrapping_sub(ma), w);
    f.zf = r == 0;
    f.sf = sign_of(r, w);
    if !keepcf {
        f.cf = mb < ma;
    }
    f.of = (sign_of(mb, w) != sign_of(ma, w)) && (sign_of(r, w) != sign_of(mb, w));
    r
}

fn flags_add(f: &mut Flags, a: u32, b: u32, w: u8, keepcf: bool) -> u32 {
    let ma = mask_to(a, w);
    let mb = mask_to(b, w);
    let r = mask_to(mb.wrapping_add(ma), w);
    f.zf = r == 0;
    f.sf = sign_of(r, w);
    if !keepcf {
        f.cf = r < mb;
    }
    f.of = (sign_of(mb, w) == sign_of(ma, w)) && (sign_of(r, w) != sign_of(mb, w));
    r
}

pub fn delta_rule_alu(f: &mut Flags, kind: u8, ain: i32, bin: i32) -> i32 {
    let w = alu_width(kind);
    let a = ain as u32;
    let b = bin as u32;
    let r = match kind {
        A_ADDL | A_ADDW => flags_add(f, a, b, w, false),
        A_SUBL | A_SUBW => flags_sub(f, a, b, w, false),
        A_ANDL | A_ANDW => {
            let r = mask_to(a & b, w);
            flags_logic(f, r, w);
            r
        }
        A_ORL | A_ORW => {
            let r = mask_to(a | b, w);
            flags_logic(f, r, w);
            r
        }
        A_INCL | A_INCW => flags_add(f, 1, b, w, true),
        A_DECL | A_DECW => flags_sub(f, 1, b, w, true),
        A_SHLL | A_SHLW => {
            let r = mask_to(b.wrapping_shl(a & 31), w);
            f.zf = r == 0;
            f.sf = sign_of(r, w);
            r
        }
        A_SARL | A_SARW => {
            let sv = if w == 2 { b as u16 as i16 as i32 } else { b as i32 };
            let r = mask_to(sv.wrapping_shr(a & 31) as u32, w);
            f.zf = r == 0;
            f.sf = sign_of(r, w);
            r
        }
        A_NEGL | A_NEGW => {
            let r = flags_sub(f, b, 0, w, false);
            f.cf = mask_to(b, w) != 0;
            r
        }
        A_SBBL => {
            let carry = u32::from(f.cf);
            let r = mask_to(b.wrapping_sub(a).wrapping_sub(carry), w);
            flags_sub(f, a.wrapping_add(carry), b, w, false);
            r
        }
        A_IMULL | A_IMULW => mask_to(a.wrapping_mul(b), w),
        _ => b,
    };
    r as i32
}

pub fn delta_rule_cmp(f: &mut Flags, kind: u8, ain: i32, bin: i32) {
    let w = match kind {
        CMP_TESTB | CMP_CMPB => 1,
        CMP_TESTW | CMP_CMPW => 2,
        _ => 4,
    };
    let a = ain as u32;
    let b = bin as u32;
    if kind <= CMP_TESTB {
        flags_logic(f, a & b, w);
    } else {
        flags_sub(f, a, b, w, false);
    }
}

pub fn delta_condition(f: &Flags, cond: u8) -> bool {
    match cond {
        C_E => f.zf,
        C_NE => !f.zf,
        C_A => !f.cf && !f.zf,
        C_AE => !f.cf,
        C_B => f.cf,
        C_BE => f.cf || f.zf,
        C_G => !f.zf && (f.sf == f.of),
        C_GE => f.sf == f.of,
        C_L => f.sf != f.of,
        C_LE => f.zf || (f.sf != f.of),
        C_S => f.sf,
        C_NS => !f.sf,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comparison_is_the_second_operand_minus_the_first() {
        let mut f = Flags::default();
        delta_rule_cmp(&mut f, CMP_CMPL, 5, 3);
        assert!(delta_condition(&f, C_L));
        assert!(delta_condition(&f, C_B));
        assert!(!delta_condition(&f, C_E));
        delta_rule_cmp(&mut f, CMP_CMPL, 3, 3);
        assert!(delta_condition(&f, C_E));
        assert!(delta_condition(&f, C_GE));
        delta_rule_cmp(&mut f, CMP_CMPL, 1, -1);
        assert!(delta_condition(&f, C_L));
        assert!(delta_condition(&f, C_A));
    }

    #[test]
    fn narrow_operations_only_see_their_own_width() {
        let mut f = Flags::default();
        delta_rule_cmp(&mut f, CMP_CMPB, 0x1_00, 0x2_00);
        assert!(delta_condition(&f, C_E));
        delta_rule_cmp(&mut f, CMP_TESTW, 0x1_0000, 0x1_0000);
        assert!(delta_condition(&f, C_E));
        assert_eq!(delta_rule_alu(&mut f, A_ADDW, 1, 0xffff), 0);
        assert!(f.zf && f.cf);
        assert_eq!(delta_rule_alu(&mut f, A_SARW, 1, 0x8000), 0xc000);
    }

    #[test]
    fn increments_keep_the_carry() {
        let mut f = Flags { cf: true, ..Flags::default() };
        assert_eq!(delta_rule_alu(&mut f, A_INCL, 0, 7), 8);
        assert!(f.cf);
        assert_eq!(delta_rule_alu(&mut f, A_DECL, 0, 0), -1);
        assert!(f.cf && f.sf);
        assert_eq!(delta_rule_alu(&mut f, A_SBBL, 1, 5), 3);
        assert_eq!(delta_rule_alu(&mut f, A_NEGL, 0, 4), -4);
        assert!(f.cf);
    }
}
