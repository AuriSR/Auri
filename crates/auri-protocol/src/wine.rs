//! What `auri wine list --json` prints, which the window of the Wine prefixes reads.

use serde::{Deserialize, Serialize};

/// The exit status of `auri wine setup` and `unsetup` when programs run in the prefix that must be closed first.
pub const WINE_IN_USE: u8 = 3;
/// Their exit status when the prefix's own Wine was not found, and must be named (`--loader`).
pub const WINE_UNKNOWN: u8 = 4;

/// A Wine prefix there is.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct WinePrefix {
    pub path: String,
    /// The game's or the bottle's name, else its directory's.
    pub name: String,
    /// The program that made it: `Bottles`, `Steam`, `Lutris`, `Heroic` or `Wine`.
    pub launcher: String,
    /// 32 or 64.
    pub bits: u32,
    /// Wine starts Auri's host with it.
    pub set_up: bool,
    /// It may have Auri's client library for programs written for NVDA.
    pub client: bool,
    /// The Wine it is run with; none known, one must be named to set it up.
    pub wine: Option<String>,
}
