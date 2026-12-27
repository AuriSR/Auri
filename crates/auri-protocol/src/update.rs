//! What the `auri update` commands print and end with, which Auri itself and the windows of updates read.

use serde::{Deserialize, Serialize};

/// The exit status of `auri update install` when the administrator's password was asked for and not given.
pub const UPDATE_REFUSED: u8 = 3;
/// Its exit status when the desktop has no program that asks for the password.
pub const UPDATE_NOBODY_ASKS: u8 = 4;

/// What `auri update check --json` and `status --json` print.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct UpdateStatus {
    /// The newest release, when it is newer than this Auri and has something for it.
    pub version: Option<String>,
    /// The update that was downloaded and waits to be installed.
    pub pending: Option<String>,
    /// The user is to be told of `version` now.
    pub tell: bool,
}
