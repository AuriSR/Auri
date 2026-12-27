//! Translated from `src/eci/bridge/*.c`, `src/eci/util/eci_dynabuf.c`, `src/eci/queue/eci_tvqueue.c`,
//! `src/eci/api/eci_register.c`, `src/eci/dict/eci_usrdct.c`, `src/klatt/klatt_run.c`.

use crate::mem::Ref;

pub mod above;
pub mod access;
pub mod arraygen;
pub mod deltacb;
pub mod deltadict;
pub mod deltaglob;
pub mod deltainit;
pub mod deltainit2;
pub mod deltalib;
pub mod deltalife;
pub mod deltamem;
pub mod deltamisc;
pub mod deltaodds;
pub mod deltarun;
pub mod dynabuf;
pub mod elist;
pub mod hash;
pub mod klatt_run;
pub mod layout;
pub mod link;
pub mod logio;
pub mod optbl;
pub mod register;
pub mod stmarray;
pub mod stmgen;
pub mod toeci;
pub mod tvqueue;
pub mod usrdct;

pub use self::above::*;
pub use self::access::*;
pub use self::arraygen::*;
pub use self::deltacb::*;
pub use self::deltadict::*;
pub use self::deltaglob::*;
pub use self::deltainit::*;
pub use self::deltainit2::*;
pub use self::deltalib::*;
pub use self::deltalife::*;
pub use self::deltamem::*;
pub use self::deltamisc::*;
pub use self::deltaodds::*;
pub use self::deltarun::*;
pub use self::dynabuf::*;
pub use self::elist::*;
pub use self::hash::*;
pub use self::klatt_run::*;
pub use self::link::*;
pub use self::logio::*;
pub use self::optbl::*;
pub use self::register::*;
pub use self::stmarray::*;
pub use self::stmgen::*;
pub use self::toeci::*;
pub use self::tvqueue::*;
pub use self::usrdct::*;

#[derive(Debug, Default)]
pub struct Globals {
    pub field_value_buf: Ref,
    pub non_unique_value_cells: Ref,
    pub unique_value_cells: Ref,
    /// `standardVoices`
    pub standard_voices: Ref,
    /// `protectFirstTime`
    pub protect_first_time: Ref,
    /// `initializeStandardVoices`
    pub initialize_standard_voices: Ref,
    pub vtbl_eslist: Ref,
    pub vtbl_indexqueue: Ref,
    pub vtbl_elistqueue: Ref,
    pub vtbl_eslistiter: Ref,
}

pub const STANDARD_VOICES_BYTES: usize = 18 * 0x0a08;
pub const PROTECT_FIRST_TIME_BYTES: usize = 0x0c;
