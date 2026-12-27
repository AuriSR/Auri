//! Translated from `src/delta/delta_sysmem.c`.

use crate::machine::{Machine, R};
use crate::mem::Ref;

/// C: `src/delta/delta_sysmem.c`, `delta_sys_alloc`.
pub fn delta_sys_alloc(m: &mut Machine, n: u32) -> R<Ref> {
    Ok(m.mem.alloc(n as usize))
}

/// C: `src/delta/delta_sysmem.c`, `delta_sys_free`.
pub fn delta_sys_free(m: &mut Machine, p: Ref) -> R<()> {
    m.mem.free(p);
    Ok(())
}
