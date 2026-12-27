//! The add-ons as the Add-ons window and the `auri addon` commands are
//! told of them: what is installed and what it does, what a bundle would
//! install, and the settings of an add-on that runs.

use crate::bundle::BundleError;
use crate::host::{blocking, locked, Entry, Host};
use crate::manifest::{older, version_numbers, Compatibility, Manifest};
use crate::store::{Installed, Store};
use auri_addon::proto::{method, SettingKind, SettingsChanged};
use auri_control::addon_command;
use auri_protocol::{
    AddonChoice, AddonCommandInfo, AddonInfo, AddonInspection, AddonProblem, AddonSetting, AddonSettingKind, AddonSettings, AddonStatus, AddonsDescription,
};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The commands of one add-on that runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddonCommands {
    /// The add-on's identifier and its name, which names the category of its commands.
    pub id: String,
    pub name: String,
    pub commands: Vec<AddonCommandInfo>,
}

/// Why a settings change was not made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsError {
    /// The add-on does not run: its settings are not known.
    NotRunning,
    /// No setting of this name, or not a value it can have.
    Invalid(String),
    /// All the values together are more than is kept for one add-on.
    TooMuch,
    /// The values could not be written.
    NotSaved(String),
}

fn problem_of(compatibility: &Compatibility) -> Option<AddonProblem> {
    match compatibility {
        Compatibility::Compatible => None,
        Compatibility::NeedsNewerAuri { minimum } => Some(AddonProblem::NeedsNewerAuri { minimum: minimum.clone() }),
        Compatibility::NeedsNewerInterface { .. } => Some(AddonProblem::NeedsNewerInterface),
        Compatibility::TooOld { .. } => Some(AddonProblem::TooOld),
        Compatibility::NoProgram { processor } => Some(AddonProblem::NoProgram { processor: processor.clone() }),
    }
}

fn commands_of(id: &str, entry: &Entry) -> Vec<AddonCommandInfo> {
    let declared = &entry.running.registration.commands;
    declared
        .iter()
        .map(|c| AddonCommandInfo {
            id: addon_command(id, &c.id),
            name: c.name.clone(),
            description: c.description.clone(),
            gestures: c.gestures.clone(),
            apps: c.apps.clone(),
        })
        .collect()
}

/// What a manifest says of its add-on, in `language`.
fn info_of(manifest: &Manifest, language: &str) -> AddonInfo {
    AddonInfo {
        id: manifest.id.clone(),
        name: manifest.name_in(language).to_string(),
        description: manifest.description_in(language).to_string(),
        author: manifest.author.clone(),
        version: manifest.version.clone(),
        url: manifest.url.clone(),
        permissions: manifest.permissions.clone(),
        changelog: manifest.changelog_in(language).map(str::to_string),
        ..AddonInfo::default()
    }
}

impl Host {
    fn info(&self, installed: &Installed, language: &str) -> AddonInfo {
        let id = &installed.manifest.id;
        let mut info = info_of(&installed.manifest, language);
        info.has_help = installed.doc(language).is_some();
        let running = locked(&self.0.running);
        let entry = running.get(id);
        (info.status, info.problem) = if !installed.enabled {
            (AddonStatus::Disabled, None)
        } else if let Some(problem) = problem_of(&installed.compatibility) {
            (AddonStatus::Incompatible, Some(problem))
        } else if entry.is_some() {
            (AddonStatus::Enabled, None)
        } else if let Some(problem) = locked(&self.0.problems).get(id) {
            (AddonStatus::Failed, Some(problem.clone()))
        } else {
            (AddonStatus::NotRunning, None)
        };
        if let Some(entry) = entry {
            info.commands = commands_of(id, entry);
            info.has_settings = !entry.running.registration.settings.is_empty();
        }
        info
    }

    /// Every add-on installed, as the Add-ons window lists them.
    pub async fn describe(&self) -> AddonsDescription {
        let (store, auri) = (self.0.store.clone(), self.0.auri.clone());
        let (installed, _) = blocking(move || store.installed(&auri)).await.unwrap_or_default();
        let language = self.0.language();
        AddonsDescription { addons: installed.iter().map(|i| self.info(i, &language)).collect(), all_disabled: self.0.all_disabled }
    }

    /// The add-on `id` as it is now, when it is installed.
    pub async fn describe_one(&self, id: &str) -> Option<AddonInfo> {
        let (store, auri, name) = (self.0.store.clone(), self.0.auri.clone(), id.to_string());
        let installed = blocking(move || store.find(&name, &auri)).await.flatten()?;
        Some(self.info(&installed, &self.0.language()))
    }

    /// What installing the bundle `source` (or a directory laid out as an add-on) would bring.
    pub async fn inspect(&self, source: &Path) -> Result<AddonInspection, BundleError> {
        let (store, auri, from) = (self.0.store.clone(), self.0.auri.clone(), source.to_path_buf());
        let looked = blocking(move || {
            let (manifest, compatibility) = Store::inspect(&from, &auri)?;
            let installed = store.find(&manifest.id, &auri).map(|i| i.manifest.version);
            Ok::<_, BundleError>((manifest, compatibility, installed))
        });
        let (manifest, compatibility, installed) = looked.await.unwrap_or_else(|| Err(BundleError::Io(std::io::Error::other("the work was not done"))))?;
        let mut addon = info_of(&manifest, &self.0.language());
        addon.problem = problem_of(&compatibility);
        addon.status = if addon.problem.is_some() { AddonStatus::Incompatible } else { AddonStatus::Enabled };
        let is_older = installed.as_deref().is_some_and(|have| match (version_numbers(&manifest.version), version_numbers(have)) {
            (Some(new), Some(have)) => older(&new, &have),
            _ => false,
        });
        Ok(AddonInspection { path: source.to_string_lossy().into_owned(), addon, installed, older: is_older })
    }

    /// The commands of every add-on that runs, by the add-ons' names.
    pub fn commands(&self) -> Vec<AddonCommands> {
        let running = locked(&self.0.running);
        let mut all: Vec<AddonCommands> = running
            .iter()
            .filter(|(_, e)| !e.running.registration.commands.is_empty())
            .map(|(id, e)| AddonCommands { id: id.clone(), name: e.name.clone(), commands: commands_of(id, e) })
            .collect();
        all.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.id.cmp(&b.id)));
        all
    }

    /// The settings of the add-on `id` with their values; `None` when it does not run.
    pub fn settings(&self, id: &str) -> Option<AddonSettings> {
        let running = locked(&self.0.running);
        let entry = running.get(id)?;
        let declared = &entry.running.registration.settings;
        let now = crate::settings::current(declared, &entry.values);
        let settings = declared
            .iter()
            .map(|s| {
                let places = if let SettingKind::Decimal { places, .. } = &s.kind { (*places).min(6) } else { 0 };
                let (kind, choices, min, max) = match &s.kind {
                    SettingKind::Toggle => (AddonSettingKind::Toggle, Vec::new(), 0, 0),
                    SettingKind::Decimal { min, max, .. } => (AddonSettingKind::Decimal, Vec::new(), *min, *max),
                    SettingKind::Choice { choices } => {
                        (AddonSettingKind::Choice, choices.iter().map(|c| AddonChoice { value: c.value.clone(), label: c.label.clone() }).collect(), 0, 0)
                    }
                    SettingKind::Number { min, max } => (AddonSettingKind::Number, Vec::new(), *min, *max),
                    SettingKind::Text => (AddonSettingKind::Text, Vec::new(), 0, 0),
                };
                AddonSetting {
                    key: s.key.clone(),
                    label: s.label.clone(),
                    description: s.description.clone(),
                    kind,
                    choices,
                    min,
                    max,
                    places,
                    value: now.get(&s.key).cloned().unwrap_or_else(|| s.default.clone()),
                    default: s.default.clone(),
                }
            })
            .collect();
        Some(AddonSettings { id: id.to_string(), name: entry.name.clone(), settings })
    }

    /// Change the settings named in `values` of the add-on `id`: all of
    /// them, or none. The add-on is told, and they are kept.
    pub async fn set_settings(&self, id: &str, values: BTreeMap<String, Value>) -> Result<(), SettingsError> {
        {
            let mut running = locked(&self.0.running);
            let entry = running.get_mut(id).ok_or(SettingsError::NotRunning)?;
            let declared = &entry.running.registration.settings;
            let mut merged = entry.values.clone();
            for (key, value) in values {
                let Some(setting) = declared.iter().find(|s| s.key == key) else { return Err(SettingsError::Invalid(key)) };
                if !crate::settings::fits(setting, &value) {
                    return Err(SettingsError::Invalid(key));
                }
                merged.insert(key, value);
            }
            let kept = crate::settings::kept(declared, &merged);
            if kept == entry.values {
                return Ok(());
            }
            if !crate::host_serve::settings_fit(&kept) {
                return Err(SettingsError::TooMuch);
            }
            entry.values = kept.clone();
            entry.running.tell(method::SETTINGS, serde_json::to_value(SettingsChanged { settings: kept.clone() }).unwrap_or(Value::Null));
            self.0.to_save(id, kept);
        }
        let (host, name) = (self.0.clone(), id.to_string());
        match blocking(move || host.save_settings(&name)).await {
            Some(Ok(())) => Ok(()),
            Some(Err(e)) => Err(SettingsError::NotSaved(e.to_string())),
            None => Err(SettingsError::NotSaved("the work was not done".into())),
        }
    }

    /// The identifiers add-ons are installed under, runnable here or not;
    /// `None` when the disk could not be asked.
    pub async fn installed_ids(&self) -> Option<std::collections::BTreeSet<String>> {
        let store = self.0.store.clone();
        blocking(move || store.ids()).await.flatten()
    }

    /// The documentation of the add-on `id` in Auri's language, when it brings one.
    pub async fn help(&self, id: &str) -> Option<PathBuf> {
        let (store, auri, name, language) = (self.0.store.clone(), self.0.auri.clone(), id.to_string(), self.0.language());
        blocking(move || store.find(&name, &auri).and_then(|i| i.doc(&language))).await.flatten()
    }
}
