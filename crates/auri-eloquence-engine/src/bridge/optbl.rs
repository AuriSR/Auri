//! Translated from `src/eci/bridge/eci_optbl.c`.

use crate::delta::layout::{fielddesc, frame, operand, owner, stack, state, stmt, tpos, vars};
use crate::delta::*;
use crate::machine::{Machine, R};
use crate::mem::Ref;

const OWN_WORDS: i32 = 3;
const LINK_MASK: i32 = !3;

const SRC_INT8: i32 = 0xc7;
const SRC_INT16: i32 = 0xc8;
const SRC_INT32: i32 = 0xc9;
const SRC_INT16_ALT: i32 = 0xca;

const KIND_NAMED8: i16 = -1;
const KIND_NAMED_W: i16 = -2;
const KIND_LONG: i16 = -3;
const KIND_INT: i16 = -4;

const SIGN_BIT: u8 = 0x80;
const MAG_BITS: u8 = 0x7f;

/// `NODE(n)[k]`
fn node_word(m: &Machine, n: i32, k: i32) -> i32 {
    m.mem.i32(n.wrapping_add(k.wrapping_mul(4)))
}

/// `EVV_AT(delta_vars *, d->vars)->fence_base`
fn fence_base(m: &Machine, d: Ref) -> i32 {
    let v = m.mem.i32(d + state::VARS);
    m.mem.i32(v + vars::FENCE_BASE)
}

/// `vstmtbl[f].fields[0].flag`
fn first_field_flag(m: &mut Machine, f: i32) -> R<i8> {
    let e = vstmtbl(m)?.wrapping_add(f.wrapping_mul(stmt::SIZE));
    let fields = m.mem.i32(e + stmt::FIELDS);
    Ok(m.mem.i8(fields + fielddesc::FLAG))
}

/// C: `src/eci/bridge/eci_optbl.c`, `ins_tokens`.
pub fn ins_tokens(m: &mut Machine, d: Ref, f: i8, str: Ref, n: u8, arg: i32) -> R<i32> {
    let fi = i32::from(f);
    let lnode = |m: &Machine| m.mem.i32(d + state::LPTA + tpos::NODE);
    let rnode = |m: &Machine| m.mem.i32(d + state::RPTA + tpos::NODE);

    if n == 1 {
        let base = fence_base(m, d);
        if (node_word(m, lnode(m), base.wrapping_add(fi)) & LINK_MASK) != rnode(m) || (node_word(m, rnode(m), OWN_WORDS + fi) & LINK_MASK) != lnode(m)
        {
            let (l, r) = (lnode(m), rnode(m));
            vdel_2pt(m, d, f as u8, l, r)?;
        }
        return Ok(1);
    }

    let mark = m.mem.stack_mark();
    let dst = m.mem.stack_alloc(operand::SIZE as usize);
    let src = m.mem.stack_alloc(operand::SIZE as usize);
    let b8 = m.mem.stack_alloc(4);
    let i16_ = m.mem.stack_alloc(4);
    let i32_ = m.mem.stack_alloc(4);
    m.mem.set_i8(b8, 0);
    m.mem.set_i16(i16_, 0);
    m.mem.set_i32(i32_, 0);

    let dst_kind = STMTYP(m, f)?;
    m.mem.set_i16(dst + operand::KIND, dst_kind);
    let flag = first_field_flag(m, fi)?;
    m.mem.set_i8(dst + operand::FLAG, flag);

    match dst_kind {
        KIND_NAMED8 => m.mem.set_i32(dst + operand::PTR, b8),
        KIND_LONG => m.mem.set_i32(dst + operand::PTR, i32_),
        KIND_NAMED_W | KIND_INT => m.mem.set_i32(dst + operand::PTR, i16_),
        _ => {
            m.mem.stack_release(mark);
            return Ok(0);
        }
    }

    let end = str.wrapping_add(i32::from(n));
    let mut str = str;
    let op = i32::from(m.mem.u8(str));
    str = str.wrapping_add(1);

    let src_kind = match op {
        SRC_INT8 => {
            m.mem.set_i32(src + operand::PTR, b8);
            KIND_NAMED8
        }
        SRC_INT16 => {
            m.mem.set_i32(src + operand::PTR, i16_);
            KIND_NAMED_W
        }
        SRC_INT32 => {
            m.mem.set_i32(src + operand::PTR, i32_);
            KIND_LONG
        }
        SRC_INT16_ALT => {
            m.mem.set_i32(src + operand::PTR, i16_);
            KIND_INT
        }
        _ => {
            m.mem.stack_release(mark);
            return Ok(0);
        }
    };
    m.mem.set_i16(src + operand::KIND, src_kind);
    let flag = m.mem.i8(dst + operand::FLAG);
    m.mem.set_i8(src + operand::FLAG, flag);

    while str < end {
        match src_kind {
            KIND_NAMED8 => {
                let b = m.mem.u8(str) as i8;
                m.mem.set_i8(b8, b);
                str = str.wrapping_add(1);
            }

            KIND_LONG => {
                let s0 = m.mem.u8(str);
                let mut v = ((u32::from(s0 & MAG_BITS) << 24)
                    | (u32::from(m.mem.u8(str + 1)) << 16)
                    | (u32::from(m.mem.u8(str + 2)) << 8)
                    | u32::from(m.mem.u8(str + 3))) as i32;
                if s0 & SIGN_BIT != 0 {
                    v = v.wrapping_neg();
                }
                m.mem.set_i32(i32_, v);
                str = str.wrapping_add(4);
            }

            KIND_NAMED_W | KIND_INT => {
                let s0 = m.mem.u8(str);
                let mut v = ((i32::from(s0 & MAG_BITS) << 8) | i32::from(m.mem.u8(str + 1))) as i16;
                if s0 & SIGN_BIT != 0 {
                    v = v.wrapping_neg();
                }
                m.mem.set_i16(i16_, v);
                str = str.wrapping_add(2);
            }

            _ => {
                m.mem.stack_release(mark);
                return Ok(0);
            }
        }

        if dst_kind != src_kind {
            vassign(m, d, dst, src)?;
        }

        let (l, r) = (lnode(m), rnode(m));
        if vins_tok(m, d, f as u8, l, r, dst)? == 0 {
            m.mem.stack_release(mark);
            return Ok(0);
        }

        if str < end {
            let r = rnode(m);
            let l = node_word(m, r, OWN_WORDS + fi) & LINK_MASK;
            let node = vins_sync(m, d, f as u8, l, r)?;
            m.mem.set_i32(d + state::LPTA + tpos::NODE, node);
            if lnode(m) == 0 {
                m.mem.stack_release(mark);
                return Ok(0);
            }
        }
    }

    let _ = arg;
    m.mem.stack_release(mark);
    Ok(1)
}

/// C: `src/eci/bridge/eci_optbl.c`, `ins_rdtoks`.
pub fn ins_rdtoks(m: &mut Machine, d: Ref, f: u8, l: i32, r: i32, arg: i32) -> R<i32> {
    let s = m.mem.i32(d + state::STACK);
    let fence = fence_base(m, d);
    let fi = i32::from(f);
    let mut r = r;
    let mut rec = m.mem.i32(s + stack::TOP);
    let mut laid = false;

    let mark = m.mem.stack_mark();
    let v = m.mem.stack_alloc(operand::SIZE as usize);

    if m.mem.i8(rec + frame::KIND) != 5 {
        let kind = STMTYP(m, f as i8)?;
        m.mem.set_i16(v + operand::KIND, kind);
        let flag = first_field_flag(m, fi)?;
        m.mem.set_i8(v + operand::FLAG, flag);

        while m.mem.i8(rec + frame::KIND) != 5 {
            if laid {
                let next = node_word(m, l, fence.wrapping_add(fi)) & LINK_MASK;
                r = vins_sync(m, d, f, l, next)?;
                if r == 0 {
                    m.mem.stack_release(mark);
                    return Ok(0);
                }
            } else {
                laid = true;
            }

            if m.mem.i8(rec + frame::KIND) != 2 {
                m.mem.stack_release(mark);
                return Ok(0);
            }

            let size_ac = m.mem.i32(s + stack::SIZE_AC);
            m.mem.set_i32(v + operand::PTR, rec.wrapping_add(size_ac));
            if vins_tok(m, d, f, l, r, v)? == 0 {
                m.mem.stack_release(mark);
                return Ok(0);
            }

            popDeltaStackTop(m, d)?;
            rec = m.mem.i32(s + stack::TOP);
        }
    } else if (node_word(m, l, fence.wrapping_add(fi)) & LINK_MASK) != r || (node_word(m, r, OWN_WORDS + fi) & LINK_MASK) != l {
        vdel_2pt(m, d, f, l, r)?;
    }

    let value = m.mem.i32(rec + frame::VALUE);
    setDeltaStackVBot(m, d, value)?;
    if m.mem.i8(rec + frame::KIND) != 5 {
        m.mem.stack_release(mark);
        return Ok(0);
    }

    popDeltaStackTop(m, d)?;
    let o = m.mem.i32(d + state::OWNER);
    m.mem.set_i32(o + owner::CHANGED, 1);

    let _ = arg;
    m.mem.stack_release(mark);
    Ok(1)
}
