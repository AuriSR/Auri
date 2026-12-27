//! Add-ons while Auri runs: what the Add-ons window and the `auri addon`
//! commands ask through the control socket is answered here, and the keys
//! the add-ons propose for their commands are put in force with the user's.
//!
//! The add-ons themselves are run by `auri_addons::Host`. What is asked
//! here is checked there: an add-on's bundle is never trusted.

use super::{layout_of, params, result, Configure};
use auri_addons::{AddonCommands, SettingsError, StoreError};
use auri_config::Settings;
use auri_input::user::{effective_with, Bindings, Proposed};
use auri_input::Gesture;
use auri_protocol::{
    method, AddonChanged, AddonEnabled, AddonHelp, AddonId, AddonInfo, AddonInstall, AddonPath, AddonSettingsSet, AddonStatus, AddonsKept, ErrorKind,
    RpcError,
};
use serde_json::Value as Json;
use std::path::PathBuf;

/// The most of an add-on's documentation that is read to be shown in a window of
/// Auri's: a character is four bytes at most. A longer text is opened as its file.
const MAX_HELP_BYTES: u64 = 4 * auri_protocol::MAX_MESSAGE as u64 + 1;

/// The category the commands of the add-on `id` are listed under in the window of input gestures.
pub(super) fn addon_category(id: &str) -> String {
    format!("addon:{id}")
}

/// The keys the add-ons propose for their commands, in the order they are
/// given them: by the add-ons' identifiers, then as each add-on declares them.
pub(super) fn proposed_by(addons: &[AddonCommands]) -> Vec<Proposed> {
    let mut ordered: Vec<&AddonCommands> = addons.iter().collect();
    ordered.sort_by(|a, b| a.id.cmp(&b.id));
    ordered
        .iter()
        .flat_map(|addon| addon.commands.iter())
        .flat_map(|command| command.gestures.iter().filter_map(|g| Gesture::parse(g)).map(|g| (g, command.id.clone())))
        .collect()
}

fn unavailable() -> RpcError {
    ErrorKind::Unavailable.error("this Auri runs no add-ons")
}

fn not_done(e: StoreError) -> RpcError {
    let kind = match &e {
        StoreError::NotInstalled(_) | StoreError::Bundle(_) | StoreError::Incompatible(_) | StoreError::Another => ErrorKind::InvalidParams,
        StoreError::Io(_) => ErrorKind::Internal,
    };
    kind.error(e.to_string())
}

/// How many bundles opened from outside wait to be asked about.
const MAX_PENDING: usize = 8;

/// The file a request names: a whole path, of a file or directory that is there.
async fn named(path: &str) -> Result<PathBuf, RpcError> {
    let path = PathBuf::from(path);
    // Looked for off the tasks that answer requests: a disk that does not answer holds none of them up.
    let there = path.is_absolute() && {
        let path = path.clone();
        tokio::task::spawn_blocking(move || path.exists()).await.unwrap_or(false)
    };
    if !there {
        return Err(ErrorKind::InvalidParams.error("the path of the add-on must be a whole path of a file that is there"));
    }
    Ok(path)
}

/// Open `file` (or the address of a page) with the program the desktop has
/// for it. True when that was started. Called on the runtime.
pub(crate) fn open_outside(file: impl AsRef<std::ffi::OsStr>) -> bool {
    use std::process::Stdio;
    let opened = tokio::process::Command::new("xdg-open").arg(file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    match opened {
        Ok(mut child) => {
            // Waited for, so that none is left behind as a process that ended and was never looked at.
            tokio::spawn(async move {
                let _ = child.wait().await;
            });
            true
        }
        Err(_) => false,
    }
}

/// Auri's settings, for the add-ons allowed to read and change them. It
/// does not keep what configures Auri alive.
pub(crate) struct ForAddons(pub(crate) std::sync::Weak<Configure>);

impl auri_addons::AuriSettings for ForAddons {
    fn get(&self, key: &str) -> Option<Json> {
        let configure = self.0.upgrade()?;
        auri_config::specs().iter().any(|spec| spec.key == key).then(|| super::to_json(&configure.settings().value(key)))
    }

    fn set(&self, key: String, value: Json) -> std::pin::Pin<Box<dyn std::future::Future<Output = bool> + Send>> {
        let configure = self.0.upgrade();
        Box::pin(async move {
            let Some(configure) = configure else { return false };
            // As the settings window changes it: checked, put in force, and written.
            let mut values = serde_json::Map::new();
            values.insert(key, value);
            let asked = serde_json::json!({ "values": values });
            match auri_control::Configurator::call(&*configure, method::CONFIG_SET, asked).await {
                Ok(answer) => answer.get("applied").and_then(Json::as_bool).unwrap_or(false),
                Err(_) => false,
            }
        })
    }
}

impl Configure {
    /// The commands of the add-ons that run.
    pub(super) fn addon_commands(&self) -> Vec<AddonCommands> {
        self.addons.as_ref().map(auri_addons::Host::commands).unwrap_or_default()
    }

    /// The keys of the commands, from the settings, what the add-ons
    /// propose and the user's shortcuts.
    pub(crate) fn keys(&self, s: &Settings, user: &[auri_input::user::UserBinding]) -> Bindings {
        effective_with(layout_of(s), &proposed_by(&self.addon_commands()), user).trapping(s.browse_trap_keys)
    }

    /// The commands of the add-ons are others than before: the keys in force follow.
    pub(crate) async fn addons_changed(&self) {
        let state = self.state.lock().await;
        let bindings = self.keys(&self.settings(), &state.user);
        if let Some(keyboard) = &self.keyboard {
            keyboard.set_bindings(&bindings);
        }
        self.display_keys.set(bindings.display);
    }

    /// The add-ons name their commands in Auri's language: when it is
    /// another now, they are started anew, without the settings window waiting for it.
    pub(super) fn addons_follow_language(&self) {
        let Some(host) = self.addons.clone() else { return };
        let language = super::language(&self.settings()).code().to_string();
        tokio::spawn(async move { host.set_language(&language).await });
    }

    /// The commands of the add-on `addon` that have none of the keys it
    /// proposes for them, though the user took none away: other commands have them.
    async fn unbound(&self, addon: &AddonInfo) -> Vec<String> {
        let state = self.state.lock().await;
        let keys = self.keys(&self.settings(), &state.user);
        let taken_away = |id: &str| state.user.iter().any(|u| u.unbind && u.command == id);
        addon
            .commands
            .iter()
            .filter(|c| !c.gestures.is_empty() && !taken_away(&c.id) && !keys.chords.bindings().any(|(_, bound)| bound == c.id))
            .map(|c| c.name.clone())
            .collect()
    }

    async fn changed(&self, host: &auri_addons::Host, id: &str) -> AddonChanged {
        // The keys follow before the answer: the window may list them next.
        self.addons_changed().await;
        let addon = host.describe_one(id).await;
        let unbound = match addon.as_ref().filter(|a| a.status == AddonStatus::Enabled) {
            Some(addon) => self.unbound(addon).await,
            None => Vec::new(),
        };
        AddonChanged { addon, unbound }
    }

    /// The bundle a request names, or the next of those Auri was asked to
    /// show (each is asked about once: several may be opened together).
    async fn bundle(&self, asked: AddonPath) -> Result<PathBuf, RpcError> {
        match asked.path {
            Some(path) => named(&path).await,
            None => {
                let next = self.addon_pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).pop_front();
                next.ok_or_else(|| ErrorKind::InvalidParams.error("no add-on waits to be installed"))
            }
        }
    }

    /// Show the documentation of the add-on `id`: a page in the browser, a
    /// text in a window of Auri's. A text longer than that window holds is
    /// opened with the desktop's program for it, whole, and not cut short.
    async fn addon_help(&self, host: &auri_addons::Host, id: &str) -> AddonHelp {
        let Some(path) = host.help(id).await else { return AddonHelp { shown: false } };
        let page = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"));
        if page {
            return AddonHelp { shown: open_outside(&path) };
        }
        let file = path.clone();
        let read = tokio::task::spawn_blocking(move || {
            use std::io::Read;
            let mut bytes = Vec::new();
            std::fs::File::open(&file).and_then(|f| f.take(MAX_HELP_BYTES).read_to_end(&mut bytes)).map(|_| bytes)
        });
        let Ok(Ok(bytes)) = read.await else { return AddonHelp { shown: false } };
        let text = String::from_utf8_lossy(&bytes);
        if bytes.len() as u64 >= MAX_HELP_BYTES || text.chars().count() > auri_protocol::MAX_MESSAGE {
            return AddonHelp { shown: open_outside(&path) };
        }
        let name = host.describe_one(id).await.map_or_else(|| id.to_string(), |a| a.name);
        AddonHelp { shown: host.show(&name, &text).await }
    }

    /// Answer a method of the add-ons.
    pub(super) async fn addons_call(&self, name: &str, value: Json) -> Result<Json, RpcError> {
        let Some(host) = self.addons.as_ref() else {
            // A package opened in the file manager while this Auri runs no
            // add-ons: the window of the add-ons says so, instead of silence.
            if name == method::ADDONS_OPEN {
                if let Some(interface) = &self.interface {
                    interface.open("addons");
                }
            }
            return Err(unavailable());
        };
        match name {
            method::ADDONS_DESCRIBE => result(host.describe().await),
            method::ADDONS_INSPECT => {
                let path = self.bundle(params(value)?).await?;
                result(host.inspect(&path).await.map_err(|e| ErrorKind::InvalidParams.error(e.to_string()))?)
            }
            method::ADDONS_INSTALL => {
                // Only the file that was looked into and asked about: it is named,
                // and with it the add-on the user said yes to.
                let asked: AddonInstall = params(value)?;
                let path = named(&asked.path).await?;
                let installed = host.install_asked(&path, asked.id.as_deref().zip(asked.version.as_deref())).await.map_err(not_done)?;
                tracing::info!(addon = %installed.manifest.id, version = %installed.manifest.version, "an add-on was installed");
                result(self.changed(host, &installed.manifest.id).await)
            }
            method::ADDONS_REMOVE => {
                let AddonId { id } = params(value)?;
                host.remove(&id).await.map_err(not_done)?;
                tracing::info!(addon = %id, "an add-on was removed");
                self.forget_shortcuts_of(&id).await;
                result(self.changed(host, &id).await)
            }
            method::ADDONS_SET_ENABLED => {
                let AddonEnabled { id, enabled } = params(value)?;
                host.set_enabled(&id, enabled).await.map_err(not_done)?;
                result(self.changed(host, &id).await)
            }
            method::ADDONS_SETTINGS_DESCRIBE => {
                let AddonId { id } = params(value)?;
                result(host.settings(&id).ok_or_else(|| ErrorKind::Unavailable.error("the add-on does not run"))?)
            }
            method::ADDONS_SETTINGS_SET => {
                let AddonSettingsSet { id, values } = params(value)?;
                host.set_settings(&id, values).await.map_err(|e| match e {
                    SettingsError::NotRunning => ErrorKind::Unavailable.error("the add-on does not run"),
                    SettingsError::Invalid(key) => ErrorKind::InvalidParams.error(format!("{key:?} is no setting of the add-on, or cannot have this value")),
                    SettingsError::TooMuch => ErrorKind::InvalidParams.error("the settings hold more text than Auri keeps for one add-on"),
                    SettingsError::NotSaved(why) => ErrorKind::Internal.error(why),
                })?;
                Ok(Json::Null)
            }
            method::ADDONS_HELP => {
                let AddonId { id } = params(value)?;
                result(self.addon_help(host, &id).await)
            }
            // The window an add-on asked for fetches what it is to ask, and brings the answer.
            method::ADDONS_DIALOG => result(host.dialog().ok_or_else(|| ErrorKind::Unavailable.error("no add-on asks anything"))?),
            method::ADDONS_DIALOG_ANSWER => {
                host.dialog_answered(params(value)?);
                Ok(Json::Null)
            }
            method::ADDONS_RESCAN => {
                host.rescan().await;
                // One removed on the disk takes its shortcuts with it, as one removed in the window does.
                self.forget_shortcuts_of_gone(host).await;
                self.addons_changed().await;
                // Whoever changed the disk learns whether it was this Auri's add-ons that changed.
                result(AddonsKept { dir: host.store().dir().to_string_lossy().into_owned() })
            }
            method::ADDONS_OPEN => {
                let asked: AddonPath = params(value)?;
                let path = named(asked.path.as_deref().unwrap_or_default()).await?;
                {
                    let mut pending = self.addon_pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    // Any program of the user's may ask: no more wait than a person would open at once.
                    if pending.len() >= MAX_PENDING {
                        return Err(ErrorKind::Unavailable.error("too many add-ons wait to be asked about"));
                    }
                    pending.push_back(path);
                }
                match &self.interface {
                    Some(interface) if interface.open("addon-install") => Ok(Json::Null),
                    _ => Err(ErrorKind::Unavailable.error("the window that asks cannot be shown")),
                }
            }
            _ => Err(ErrorKind::MethodNotFound.error(format!("no method {name:?}"))),
        }
    }

    /// The shortcuts of add-ons that are not installed any more are
    /// forgotten: of those removed on the disk (`auri addon remove`), with
    /// Auri running or not.
    pub(crate) async fn forget_shortcuts_of_gone(&self, host: &auri_addons::Host) {
        let named: std::collections::BTreeSet<String> = {
            let state = self.state.lock().await;
            state.user.iter().filter_map(|u| auri_control::addon_command_parts(&u.command)).map(|(addon, _)| addon.to_string()).collect()
        };
        if named.is_empty() {
            return;
        }
        let Some(installed) = host.installed_ids().await else { return };
        for gone in named.iter().filter(|id| !installed.contains(*id)) {
            tracing::info!(addon = %gone, "the shortcuts of an add-on that is not installed any more are forgotten");
            self.forget_shortcuts_of(gone).await;
        }
    }

    /// The add-on `id` is gone: the shortcuts the user gave its commands go
    /// with it, and the commands those shortcuts were taken from have them
    /// again (as NVDA's commands do once an add-on's script is gone).
    async fn forget_shortcuts_of(&self, id: &str) {
        let mut state = self.state.lock().await;
        let of_it = |command: &str| auri_control::addon_command_parts(command).is_some_and(|(addon, _)| addon == id);
        if !state.user.iter().any(|u| of_it(&u.command)) {
            return;
        }
        let given: Vec<_> = state.user.iter().filter(|u| !u.unbind && of_it(&u.command)).map(|u| (u.gesture, u.layout)).collect();
        // Taken from another command to make room for the add-on's.
        let made_room = |u: &auri_input::user::UserBinding| u.unbind && given.contains(&(u.gesture, u.layout));
        let kept = state.user.iter().filter(|u| !of_it(&u.command) && !made_room(u)).cloned().collect();
        if let Err(e) = self.keep_shortcuts(&mut state, kept, false).await {
            tracing::warn!(error = %e, "the shortcuts of a removed add-on stay in the shortcuts file");
        }
    }
}
