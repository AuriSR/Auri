//! Translated from `src/eci/bridge/eci_deltalife.c`.

use crate::bridge::{
    ccode_delete, ccode_new, delta_lib_delete, delta_lib_new, dlang_delete, dlang_new, eloqc_delete, eloqc_new, init_delete, init_new, logio_delete,
    logio_new,
};
use crate::delta::layout::{compound, state, vars};
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// C: `src/eci/bridge/eci_deltalife.c`, `catchDeltaError`.
pub fn catchDeltaError(m: &mut Machine, d: Ref) -> R<()> {
    let v = m.mem.i32(d + state::VARS);
    m.mem.set_i32(v + vars::ERROR_THROWN, 0);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltalife.c`, `runtime_new`.
pub fn runtime_new(m: &mut Machine, d: Ref) -> R<i32> {
    let mut rc = 0;

    if d == 0 {
        return Ok(rc);
    }

    rc = init_new(m, d)?;
    if rc != 0 {
        return Ok(rc);
    }

    ccode_new(m, d)?;

    rc = delta_lib_new(m, d)?;
    if rc != 0 {
        return Ok(rc);
    }

    rc = dlang_new(m, d)?;
    if rc != 0 {
        return Ok(rc);
    }

    rc = logio_new(m, d)?;
    if rc != 0 {
        return Ok(rc);
    }

    eloqc_new(m, d)
}

/// C: `src/eci/bridge/eci_deltalife.c`, `runtime_delete`.
pub fn runtime_delete(m: &mut Machine, d: Ref) -> R<()> {
    if d == 0 {
        return Ok(());
    }

    init_delete(m, d)?;
    ccode_delete(m, d)?;
    delta_lib_delete(m, d)?;
    dlang_delete(m, d)?;
    logio_delete(m, d)?;
    eloqc_delete(m, d)?;

    m.mem.set_i32(d + state::OWNER, 0);
    m.mem.set_i32(d + state::VARS, 0);
    m.mem.set_i32(d + state::STACK, 0);
    m.mem.set_i32(d + state::DLANG, 0);
    m.mem.set_i32(d + state::LOGIO, 0);
    m.mem.set_i32(d + state::ELOQC, 0);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltalife.c`, `initGlobalVars`.
pub fn initGlobalVars(m: &mut Machine, d: Ref) -> R<()> {
    let mut i = 0;
    while i < m.mem.i32(d + state::NWORD) {
        let p = m.mem.i32(m.mem.i32(d + state::WORD) + 4 * i);
        m.mem.set_i32(p, 0);
        i += 1;
    }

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

    i = 0;
    while i < m.mem.i32(d + state::NLONG) {
        let p = m.mem.i32(m.mem.i32(d + state::LNG) + 4 * i);
        m.mem.set_i32(p, 0);
        i += 1;
    }

    i = 0;
    while i < m.mem.i32(d + state::NSHORT) {
        let p = m.mem.i32(m.mem.i32(d + state::SHRT) + 4 * i);
        m.mem.set_i16(p, 0);
        i += 1;
    }

    i = 0;
    while i < m.mem.i32(d + state::NFIXED) {
        let p = m.mem.i32(m.mem.i32(d + state::FIXED) + 4 * i);
        m.mem.set_i32(p, 0);
        i += 1;
    }
    Ok(())
}
