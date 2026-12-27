//! The add-ons of a running Auri: where they are kept, and how they are
//! started and joined to the keys.
//!
//! Add-ons live beside the configuration file. An Auri that runs without
//! its files (safe mode, and NVDA's secure mode on the login screen) has
//! none; one started with `--disable-addons` has them and runs none, so
//! that an add-on that keeps Auri from working can be removed.

use crate::configure::Configure;
use auri_addons::{Host, Store};
use auri_config::Settings;
use auri_control::AddonAsk;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::mpsc::Receiver;

/// The directory the add-ons of the configuration file `config` are kept
/// in, by its whole path: an add-on's program is started in its own directory.
pub fn store_beside(config: &Path) -> Option<Store> {
    let config = std::path::absolute(config).ok()?;
    Some(Store::new(config.parent()?))
}

/// The add-ons kept beside the configuration file `config` (`None`: this
/// Auri runs without its files), with what they ask of the state owner.
/// With `disabled`, none is run. Nothing runs before [`start`].
pub fn open(config: Option<&Path>, settings: &Settings, disabled: bool) -> Option<(Host, Receiver<AddonAsk>)> {
    let store = store_beside(config?)?;
    // Its directories are made now, as the user's alone, when they are not there: a configuration
    // file named in a directory others write to (`--config /tmp/auri.toml`) brings no add-ons, as
    // anybody could put one there. The store is asked again every time its add-ons are looked at.
    if !store.own() {
        tracing::warn!(dir = %store.dir().display(), "the add-ons are kept where others than the user can write: none is run, and none can be installed");
        return None;
    }
    // Kept by where it really is, which nobody else can change.
    let store = Store::new(std::fs::canonicalize(store.dir().parent()?).ok()?);
    let language = crate::settings::language(settings).code();
    Some(Host::new(store, env!("CARGO_PKG_VERSION"), language, disabled))
}

/// Start the add-ons, without waiting for them, and have the keys follow
/// their commands from now on.
pub fn start(host: Option<Host>, configure: &Arc<Configure>) {
    let Some(host) = host else { return };
    // The add-ons do not keep what configures Auri alive.
    let configure = Arc::downgrade(configure);
    let weak = configure.clone();
    host.with_settings(Arc::new(crate::configure::ForAddons(configure.clone())));
    host.on_change(move || {
        if let Some(configure) = weak.upgrade() {
            tokio::spawn(async move { configure.addons_changed().await });
        }
    });
    tokio::spawn(async move {
        // An add-on removed while Auri did not run (`auri addon remove`) takes its shortcuts with it.
        if let Some(configure) = configure.upgrade() {
            configure.forget_shortcuts_of_gone(&host).await;
        }
        host.start().await
    });
}
