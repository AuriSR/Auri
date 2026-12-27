//! Translated from `src/eci/bridge/eci_deltalib.c`.

use crate::delta::layout::{owner, stack, state, vars};
use crate::delta::{delta_low_copy, vdel_1pt, vproj_l, vproj_r, NONSEQ};
use crate::machine::{Machine, R};
use crate::mem::Ref;

const STACK_BYTES: i32 = 0x664;

const STACK_E0: i32 = 0x0e0;
const STACK_604: i32 = 0x604;

const FENCED: i32 = 1;
const LINK_MASK: i32 = !3;

const OWN_WORDS: i32 = 3;

/// `FIELD(n, f)`
fn field(m: &Machine, n: i32, f: i32) -> i32 {
    m.mem.i32(n.wrapping_add(4i32.wrapping_mul(f)))
}

/// C: `src/eci/bridge/eci_deltalib.c`, `delta_lib_new`.
pub fn delta_lib_new(m: &mut Machine, d: Ref) -> R<i32> {
    let p = m.mem.alloc(STACK_BYTES as usize);
    m.mem.set_i32(d + state::STACK, p);
    if m.mem.i32(d + state::STACK) == 0 {
        return Ok(-2);
    }

    let s = m.mem.i32(d + state::STACK);
    m.mem.fill(s, 0, STACK_BYTES as usize);

    let text = m.lit(b"---");
    let undefined = delta_low_copy(m, text, 4)?;
    m.mem.set_i32(s + stack::UNDEFINED_TEXT, undefined);
    m.mem.set_i32(s + STACK_E0, 1);
    m.mem.set_i32(s + stack::LEFT_STAMP, -1);
    m.mem.set_i32(s + stack::LEFT_NEXT, -1);
    m.mem.set_i32(s + STACK_604, 0);

    Ok(0)
}

/// C: `src/eci/bridge/eci_deltalib.c`, `delta_lib_delete`.
pub fn delta_lib_delete(m: &mut Machine, d: Ref) -> R<()> {
    if d == 0 || m.mem.i32(d + state::STACK) == 0 {
        return Ok(());
    }

    let s = m.mem.i32(d + state::STACK);
    m.mem.fill(s, 0, STACK_BYTES as usize);
    m.mem.free(s);
    m.mem.set_i32(d + state::STACK, 0);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltalib.c`, `vdelinit`.
pub fn vdelinit(m: &mut Machine, d: Ref) -> R<i32> {
    let n = m.mem.u8(d + state::NSTMTS) as usize;
    let marks = m.mem.alloc(n);
    let v = m.mem.i32(d + state::VARS);
    m.mem.set_i32(v + vars::NSQ_MARKS, marks);
    let n = m.mem.u8(d + state::NSTMTS) as usize;
    let fields = m.mem.alloc(n + 1);
    let s = m.mem.i32(d + state::STACK);
    m.mem.set_i32(s + stack::NSQ_FIELDS, fields);

    let v = m.mem.i32(d + state::VARS);
    let s = m.mem.i32(d + state::STACK);
    if m.mem.i32(v + vars::NSQ_MARKS) == 0 || m.mem.i32(s + stack::NSQ_FIELDS) == 0 {
        return Ok(0);
    }

    let mut i = 0;
    while i < m.mem.u8(d + state::NSTMTS) as i32 {
        let p = m.mem.i32(m.mem.i32(d + state::VARS) + vars::NSQ_MARKS);
        m.mem.set_i8(p + i, 0);
        i += 1;
    }

    let p = m.mem.i32(m.mem.i32(d + state::STACK) + stack::NSQ_FIELDS);
    m.mem.set_i8(p, -1);
    Ok(1)
}

/// C: `src/eci/bridge/eci_deltalib.c`, `vdelCleanup`.
pub fn vdelCleanup(m: &mut Machine, d: Ref) -> R<()> {
    let s = m.mem.i32(d + state::STACK);
    let p = m.mem.i32(s + stack::NSQ_FIELDS);
    if p != 0 {
        m.mem.free(p);
        let s = m.mem.i32(d + state::STACK);
        m.mem.set_i32(s + stack::NSQ_FIELDS, 0);
    }

    let v = m.mem.i32(d + state::VARS);
    let p = m.mem.i32(v + vars::NSQ_MARKS);
    if p != 0 {
        m.mem.free(p);
        let v = m.mem.i32(d + state::VARS);
        m.mem.set_i32(v + vars::NSQ_MARKS, 0);
    }
    Ok(())
}

/// C: `src/eci/bridge/eci_deltalib.c`, `vmerge`.
pub fn vmerge(m: &mut Machine, d: Ref, left: i32, right: i32) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);
    let keep: i32;
    let drop: i32;
    let mut joined = 0;

    if left == right {
        return Ok(1);
    }

    let o = m.mem.i32(d + state::OWNER);
    m.mem.set_i32(o + owner::CHANGED, 1);

    let s = m.mem.i32(d + state::STACK);
    if right == m.mem.i32(s + stack::SPINE_L) || right == m.mem.i32(s + stack::SPINE_R) || (m.mem.i32(v + vars::RELINK) != 0 && NONSEQ(m, left)? != 0)
    {
        keep = left;
        drop = right;
    } else {
        keep = right;
        drop = left;
    }

    let mut f: i8 = 0;
    while f < m.mem.u8(d + state::NSTMTS) as i8 {
        let fb = m.mem.i32(v + vars::FENCE_BASE);
        if field(m, drop, fb.wrapping_add(f as i32)) & FENCED == 0 {
            f = f.wrapping_add(1);
            continue;
        }
        let fb = m.mem.i32(v + vars::FENCE_BASE);
        if field(m, keep, fb.wrapping_add(f as i32)) & FENCED == 0 {
            f = f.wrapping_add(1);
            continue;
        }
        joined = ((field(m, keep, OWN_WORDS + f as i32) & LINK_MASK) == drop) as i32;
        break;
    }

    f = 0;
    while f < m.mem.u8(d + state::NSTMTS) as i8 {
        let fb = m.mem.i32(v + vars::FENCE_BASE);
        if field(m, keep, fb.wrapping_add(f as i32)) & FENCED == 0 {
            f = f.wrapping_add(1);
            continue;
        }

        let fb = m.mem.i32(v + vars::FENCE_BASE);
        if field(m, drop, fb.wrapping_add(f as i32)) & FENCED == 0 && joined != 0 {
            if vproj_l(m, d, drop, keep, f as u8)? == 0 {
                return Ok(0);
            }
            if vproj_r(m, d, drop, keep, f as u8)? == 0 {
                return Ok(0);
            }
        }

        if vdel_1pt(m, d, f as u8, keep, drop)? == 0 {
            return Ok(0);
        }
        f = f.wrapping_add(1);
    }

    Ok(1)
}
