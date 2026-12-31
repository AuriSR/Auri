//! What the `auri update` commands print and end with, which Auri itself and the windows of updates read.

use serde::{Deserialize, Serialize};

/// The exit status of `auri update install` when the administrator's password was asked for and not given.
pub const UPDATE_REFUSED: u8 = 3;
/// Its exit status when the desktop has no program that asks for the password.
pub const UPDATE_NOBODY_ASKS: u8 = 4;
/// The exit status of `auri update check` and `download` when GitHub could not be reached.
pub const UPDATE_NO_NETWORK: u8 = 5;

/// What `auri update check --json` and `status --json` print.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct UpdateStatus {
    /// The newest release, when it is newer than this Auri.
    pub version: Option<String>,
    /// What is new in it, in plain text, a line for each change; empty when the release does not say it.
    pub changes: String,
    /// That release has no file for the way this Auri was installed: the user has to get it.
    pub by_hand: bool,
    /// The update that was downloaded and waits to be installed.
    pub pending: Option<String>,
    /// The user is to be told of `version` now.
    pub tell: bool,
}
