//! Translated from `src/delta/delta_low.c`.

use crate::machine::{Machine, R};
use crate::mem::Ref;

/// C: `src/delta/delta_low.c`, `delta_low_at`.
pub fn delta_low_at(_m: &mut Machine, p: Ref) -> R<Ref> {
    Ok(p)
}

/// C: `src/delta/delta_low.c`, `delta_low_copy`.
pub fn delta_low_copy(_m: &mut Machine, what: Ref, _bytes: u32) -> R<Ref> {
    Ok(what)
}

/// C: `src/delta/delta_low.c`, `delta_syms_bind`.
pub fn delta_syms_bind(_m: &mut Machine) -> R<()> {
    Ok(())
}
