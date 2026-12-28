//! Translated from `src/eci/api/eci_env_defaults.c`.

pub const RATE_MIDDLE: i32 = 1;

/// C: `src/eci/api/eci_env_defaults.c`, `g_DefaultEnvironment`.
pub const g_DefaultEnvironment: [i32; 0x12] = [
    0,
    0,
    0,
    1,
    0, //
    RATE_MIDDLE,
    0, //
    0,
    0, //
    0,
    1,
    1,
    0,
    10,
    2200, //
    0,    //
    2200, //
    1,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Defaults {
    /// `g_DefaultEnvironment`.
    pub env: [i32; 0x12],
}

impl Default for Defaults {
    fn default() -> Self {
        Defaults { env: g_DefaultEnvironment }
    }
}
