//! Translated from `src/eci/bridge/eci_deltarun.c`.

use crate::bridge::{ccode_misc_new, vdltinit};
use crate::delta::layout::{compound, owner, stack, state, vars};
use crate::machine::{Machine, R};
use crate::mem::Ref;

const VARS_BYTES: i32 = 0x11f0;

const VARS_FF0: i32 = 0xff0;
const VARS_1000: i32 = 0x1000;

const NEVER_RAN: u8 = 0xf9;
const FAILED: u8 = 0xff;

/// C: `src/eci/bridge/eci_deltarun.c`, `ccode_new`.
pub fn ccode_new(m: &mut Machine, d: Ref) -> R<()> {
    let v = m.mem.alloc(VARS_BYTES as usize);
    m.mem.set_i32(d + state::VARS, v);
    let v = m.mem.i32(d + state::VARS);
    m.mem.fill(v, 0, VARS_BYTES as usize);
    ccode_misc_new(m, d)
}

/// C: `src/eci/bridge/eci_deltarun.c`, `ccode_delete`.
pub fn ccode_delete(m: &mut Machine, d: Ref) -> R<()> {
    if d == 0 || m.mem.i32(d + state::VARS) == 0 {
        return Ok(());
    }

    let v = m.mem.i32(d + state::VARS);
    m.mem.fill(v, 0, VARS_BYTES as usize);
    m.mem.free(v);
    m.mem.set_i32(d + state::VARS, 0);
    Ok(())
}

fn set_spine_holders(m: &mut Machine, d: Ref) {
    let a = m.mem.i32(d + state::DIRECT_A);
    let l = m.mem.i32(m.mem.i32(d + state::STACK) + stack::SPINE_L);
    m.mem.set_i32(a + 4, l);
    let b = m.mem.i32(d + state::DIRECT_B);
    let r = m.mem.i32(m.mem.i32(d + state::STACK) + stack::SPINE_R);
    m.mem.set_i32(b + 4, r);
}

/// C: `src/eci/bridge/eci_deltarun.c`, `vinitrun`.
pub fn vinitrun(m: &mut Machine, d: Ref) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);

    m.mem.set_i8(v + vars::FENCE_COUNT, 0);

    let mut i = 0;
    while i < m.mem.u8(d + state::NSTMTS) as i32 {
        let nstmts = m.mem.u8(d + state::NSTMTS);
        let p = m.mem.i32(d + state::FENCE_CHARS);
        m.mem.set_u8(p + i, 0);
        let p = m.mem.i32(d + state::FENCE_INDEX);
        m.mem.set_u8(p + i, nstmts);
        let p = m.mem.i32(d + state::FENCE_MARKS);
        m.mem.set_u8(p + i, 0);
        i += 1;
    }
    let nstmts = m.mem.u8(d + state::NSTMTS) as i32;
    let p = m.mem.i32(d + state::FENCE_MARKS);
    m.mem.set_u8(p + nstmts, 0);

    set_spine_holders(m, d);

    m.mem.set_u8(v + VARS_FF0, 0);
    m.mem.set_u8(v + VARS_1000, 0);
    m.mem.set_i32(v + vars::UNKNOWN_11E8, 0);

    let rc = m.mem.u8(v + vars::RETURN_CODE);
    if rc == NEVER_RAN || rc == FAILED {
        if vdltinit(m, d, 1)? == 0 {
            return Ok(0);
        }
        set_spine_holders(m, d);
    }

    let o = m.mem.i32(d + state::OWNER);
    m.mem.set_i32(o + owner::CHANGED, 0);

    i = 0;
    while i < m.mem.i32(d + state::NCOMPOUND) {
        let e = m.mem.i32(d + state::COMPOUND) + compound::SIZE * i;
        let at = m.mem.i32(e + compound::AT);

        let init = m.mem.i32(e + compound::INIT) as i16;
        m.mem.set_i16(at, init);
        let old = m.mem.i16(at + 2);
        m.mem.set_i16(at + 2, old | -1);
        let bytes = m.mem.i32(e + compound::BYTES);
        m.mem.fill(at + 4, 0, bytes as u32 as usize);
        i += 1;
    }

    Ok(1)
}
