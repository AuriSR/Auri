//! Translated from `src/eci/bridge/eci_deltamem.c`.

use crate::delta::layout::{stack, state, vars};
use crate::delta::{
    alloc_sync, delta_lang_of, initializeDeltaHeap, initializeDeltaStack, lang_sizes, recordDeltaHeapPos, resetDeltaHeap, vinit_stm, vscaninit,
    CLRONESTM, SETSPINEL, SETSPINER,
};
use crate::machine::{Machine, R};
use crate::mem::Ref;

const NAME_STACK_BYTES: usize = 0x28;

const STACK_BYTES: i32 = 0xfa00;
const HEAP_BYTES: i32 = 0x1000;

/// C: `src/eci/bridge/eci_deltamem.c`, `vmeminit`.
pub fn vmeminit(m: &mut Machine, d: Ref) -> R<i32> {
    let s = m.mem.i32(d + state::STACK);
    let fenced = m.mem.u8(d + state::FENCE_ROOM) as i32;

    m.mem.set_i32(s + stack::SIZE_A8, ((fenced.wrapping_sub(1) & !1) | 1).wrapping_add(1));
    m.mem.set_i32(s + stack::SIZE_AC, 0xc);
    m.mem.set_i32(s + stack::SIZE_B0, 0xc);
    m.mem.set_i32(s + stack::CA_SIZE, 8);
    m.mem.set_i32(s + stack::SIZE_B8, 8);
    m.mem.set_i32(s + stack::BOA_SIZE, 2);

    if initializeDeltaStack(m, d, STACK_BYTES)? == 0 {
        return Ok(0);
    }
    if initializeDeltaHeap(m, d, HEAP_BYTES)? == 0 {
        return Ok(0);
    }

    let top = m.mem.i32(s + stack::TOP);
    let v = m.mem.i32(d + state::VARS);
    m.mem.set_i32(v + vars::BACK, top);

    m.mem.set_i32(s + stack::UNKNOWN_9C, 0);
    m.mem.set_i32(s + stack::UNKNOWN_98, 0);

    let names = m.mem.alloc(NAME_STACK_BYTES);
    m.mem.set_i32(s + stack::NAMES, names);
    if m.mem.i32(s + stack::NAMES) == 0 {
        return Ok(0);
    }
    m.mem.set_i8(s + stack::NAMES_DEPTH, -1);

    let lang = delta_lang_of(m, d)?;
    lang_sizes(m, lang)?;
    Ok(1)
}

/// C: `src/eci/bridge/eci_deltamem.c`, `vnstackCleanup`.
pub fn vnstackCleanup(m: &mut Machine, d: Ref) -> R<()> {
    let s = m.mem.i32(d + state::STACK);

    let names = m.mem.i32(s + stack::NAMES);
    if names != 0 {
        m.mem.free(names);
        m.mem.set_i32(s + stack::NAMES, 0);
    }
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamem.c`, `vdltinit`.
pub fn vdltinit(m: &mut Machine, d: Ref, initStatements: i32) -> R<i32> {
    let s = m.mem.i32(d + state::STACK);
    let v = m.mem.i32(d + state::VARS);

    let nstmts = m.mem.u8(d + state::NSTMTS) as i32;
    m.mem.set_i32(s + stack::SYNC_SIZE, (nstmts * 2 + 6) * 4);

    resetDeltaHeap(m, d)?;
    let l = alloc_sync(m, d)?;
    m.mem.set_i32(s + stack::SPINE_L, l);
    let r = alloc_sync(m, d)?;
    m.mem.set_i32(s + stack::SPINE_R, r);
    if m.mem.i32(s + stack::SPINE_L) == 0 || m.mem.i32(s + stack::SPINE_R) == 0 {
        return Ok(0);
    }

    if recordDeltaHeapPos(m, d)? == 0 {
        return Ok(0);
    }

    let l = m.mem.i32(s + stack::SPINE_L);
    CLRONESTM(m, l)?;
    let r = m.mem.i32(s + stack::SPINE_R);
    CLRONESTM(m, r)?;

    let mut i: i8 = 0;
    while i < m.mem.u8(d + state::NSTMTS) as i8 {
        let left = m.mem.i32(s + stack::SPINE_L);
        let right = m.mem.i32(s + stack::SPINE_R);
        let f = m.mem.i32(v + vars::FENCE_BASE).wrapping_add(i as i32);

        let lf = left.wrapping_add(4i32.wrapping_mul(f));
        let rf = right.wrapping_add(4i32.wrapping_mul(f));
        m.mem.set_i32(lf, m.mem.i32(lf) | 1);
        m.mem.set_i32(rf, m.mem.i32(rf) | 1);
        let spine_r = m.mem.i32(s + stack::SPINE_R);
        m.mem.set_i32(lf, (m.mem.i32(lf) & 3) | spine_r);
        let ro = right + 4 * (3 + i as i32);
        let spine_l = m.mem.i32(s + stack::SPINE_L);
        m.mem.set_i32(ro, (m.mem.i32(ro) & 3) | spine_l);

        if initStatements != 0 && vinit_stm(m, d, i)? == 0 {
            return Ok(0);
        }
        i = i.wrapping_add(1);
    }

    let l = m.mem.i32(s + stack::SPINE_L);
    let r = m.mem.i32(s + stack::SPINE_R);
    SETSPINER(m, d, l, r)?;
    let r = m.mem.i32(s + stack::SPINE_R);
    let l = m.mem.i32(s + stack::SPINE_L);
    SETSPINEL(m, r, l)?;
    vscaninit(m, d)?;
    m.mem.set_i32(v + vars::UNKNOWN_1170, 1);
    Ok(1)
}
