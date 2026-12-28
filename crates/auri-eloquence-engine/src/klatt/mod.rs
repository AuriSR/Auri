//! Translated from `src/klatt/*.c`, `src/klatt/klatt_run.c`.

#![forbid(unsafe_code)]
#![allow(
    non_snake_case,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::cast_lossless,
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::needless_range_loop,
    clippy::manual_range_contains
)]

pub mod fx;
pub mod rates;
pub mod state;
pub mod synth;
pub mod tables;

pub use state::{
    errorKlattIgnore, klattSetVolumeMultiplier, klatt_delete, klatt_new, verifyKlattHandle, KlattClose, KlattConstParms, KlattLength, KlattMax,
    KlattOpen, KlattSetConstParms, KlattSetOutputSamplesOption, KlattSetRateTables, KlattState,
};
pub use synth::{KlattSynth, FRAME_WORDS};
