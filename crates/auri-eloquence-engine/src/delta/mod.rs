//! Translated from `src/delta/*.c`.

use crate::machine::{Machine, R};
use crate::mem::Ref;

pub mod d01_stack_values;
pub mod d02_generate_context;
pub mod d03_spine_scan;
pub mod d04_positions;
pub mod d05_delete_insert;
pub mod d06_rules_variables;
pub mod d07_calc_duration;
pub mod fixed;
pub mod heap;
pub mod lang_c;
pub mod langref;
pub mod layout;
pub mod libc;
pub mod low;
pub mod sysmem;
pub mod tables;
pub mod trace;

pub use self::d01_stack_values::*;
pub use self::d02_generate_context::*;
pub use self::d03_spine_scan::*;
pub use self::d04_positions::*;
pub use self::d05_delete_insert::*;
pub use self::d06_rules_variables::*;
pub use self::d07_calc_duration::*;
pub use self::fixed::*;
pub use self::heap::*;
pub use self::lang_c::*;
pub use self::langref::*;
pub use self::libc::*;
pub use self::low::*;
pub use self::sysmem::*;
pub use self::trace::*;

#[derive(Debug, Default)]
pub struct Globals {
    pub spine_changed: i32,
    /// `bound`
    pub lang_bound: bool,
    pub ini_all: Ref,
    pub ini_all_size: i32,
    pub bridge: crate::bridge::Globals,
}

/// ```c
/// EVV_WALK(n);                 /* int32_t n = EVV_WALK_MAX; */
/// while (...) { EVV_WALKED(d, n); ... }
/// ```
pub fn EVV_WALKED(m: &mut Machine, d: Ref, n: &mut i32) -> R<()> {
    *n = n.wrapping_sub(1);
    if *n < 0 {
        forceErrorBacktrack(m, d)?;
    }
    Ok(())
}
