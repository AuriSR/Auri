//! Updates of Auri, as NVDA's `updateCheck`, from the releases on GitHub.
//!
//! The list of checksums every release carries (`SHA256SUMS`) says all there
//! is to know: the newest version, by the names of its files, and what each
//! file must be. Nothing is sent but the request for it.
//!
//! An update is put in place the way this Auri was installed, which the file
//! `lib/auri/installed-as` beside it names: by the installer again, or by the
//! package manager. An Auri without that file (built from the source, or
//! packed by somebody else) is never updated from here, as NVDA does not
//! update a copy run from its source.
//!
//! Everything here may wait for the network or a package manager. It runs in
//! the program of `auri update`, never in the Auri that reads the screen.
#![forbid(unsafe_code)]

mod apply;
mod changes;
mod fetch;
mod installation;
mod release;
mod store;
mod updater;
mod version;

use apply::install;
pub use apply::{as_root, AsRoot, Failure};
pub use fetch::{Error, Server};
pub use installation::{Installation, Kind};
use release::{File, Release};
use store::{State, Store};
pub use updater::{now, Updater};
pub use version::Version;
