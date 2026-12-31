//! Auri's add-ons, on the side of the screen reader.
//!
//! An add-on is a program written with the `auri-addon` crate, with a
//! manifest beside it ([`Manifest`]). It is shared and installed as one
//! file, a bundle ([`bundle`]); the add-ons installed live beside the
//! configuration file ([`Store`]); and those that are enabled run as
//! processes of their own, which the [`Host`] starts, listens to and ends.
//! The host is what the state owner knows of add-ons
//! (`auri_control::Addons`), and what Auri's Add-ons window asks.

pub mod bundle;
mod host;
mod host_describe;
mod host_reach;
mod host_serve;
mod manifest;
pub mod process;
pub mod project;
mod settings;
mod store;
mod tasks;
mod trust;

#[cfg(test)]
mod host_reach_tests;
#[cfg(test)]
mod host_tests;

/// The target of the log for what add-ons write into it. It can hold what is
/// on the screen, which nothing Auri logs itself does.
pub const SAID_BY_ADD_ONS: &str = "auri_addon_output";

pub use bundle::BundleError;
pub use host::Host;
pub use host_describe::{AddonCommands, SettingsError};
pub use host_reach::AuriSettings;
pub use manifest::{older, version_numbers, Compatibility, Manifest, ManifestError, Translated, MANIFEST_FILE};
pub use store::{Installed, Store, StoreError};
