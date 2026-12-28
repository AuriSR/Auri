//! Translated from `src/eci/api/eci_dllobj.c`, `src/eci/api/eci_engerr.c`.

#![allow(unused_variables)]
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// C: `src/eci/api/eci_dllobj.c`, `initDllLink`.
pub fn initDllLink(m: &mut Machine) -> R<()> {
    Ok(())
}

/// C: `src/eci/api/eci_engerr.c`, `setEngsynError`.
pub fn setEngsynError(m: &mut Machine, d: Ref, err: i32) -> R<()> {
    let e = m.mem.i32(d + crate::delta::layout::state::ELOQC);
    m.mem.set_i32(e + crate::bridge::layout::eloqc::ERROR_CODE, err);
    Ok(())
}

/// C: `src/eci/util/eci_timer.c`, `deleteSleepCycle`.
pub fn deleteSleepCycle(m: &mut Machine, handle: i32) -> R<i32> {
    Ok(-1)
}

/// C: `src/eci/api/eci_convert.c`, `errorIgnore`.
pub fn errorIgnore(m: &mut Machine) -> R<i32> {
    Ok(0)
}

/// C: `src/port/port_files.c`, `dupstr`.
pub fn dupstr(m: &mut Machine, s: Ref) -> R<Ref> {
    if s == 0 {
        return Ok(0);
    }
    let n = m.mem.strlen(s) + 1;
    let p = m.mem.alloc(n);
    if p != 0 {
        m.mem.copy(p, s, n);
    }
    Ok(p)
}

/// `long clock(void)`
pub fn clock(m: &mut Machine) -> R<i32> {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let start = START.get_or_init(std::time::Instant::now);
    Ok(start.elapsed().as_millis() as i32)
}
