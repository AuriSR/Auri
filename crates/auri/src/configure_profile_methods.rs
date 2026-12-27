//! What the windows of NVDA's configuration profiles ask: the Configuration
//! Profiles dialog (the list, Manual activate, Delete, the check box that
//! disables the triggers), the New Profile and Rename Profile dialogs, the
//! Profile Triggers dialog, and the settings window, which has Auri say
//! which profile it edits. And the commands of the profiles, which the
//! state owner runs.
//!
//! Each does what NVDA's dialog does, on Auri's side: the files of the
//! profiles and of the triggers are written with the state locked, so that
//! writes come one after the other, and a change of what is active is put in
//! force through the switch every trigger goes through, and the state owner
//! is told it. In safe mode nothing is written: the list can be read, and
//! nothing can be made, renamed, deleted or triggered.

use super::keymap::profile_command;
use super::{params, result, Configure};
use auri_config::{ProfileError, Toggled};
use auri_control::{CoreRequest, ProfileAnswer, ProfileCommand, ProfileNews};
use auri_protocol::{
    method, ErrorKind, Labelled, ProfileActivate, ProfileCreate, ProfileDelete, ProfileInfo, ProfileOutcome, ProfileProblem, ProfileRename,
    ProfileSayEditing, ProfileTriggersDisable, ProfileTriggersSet, ProfilesDescription, RpcError, TriggerInfo,
};
use serde_json::Value as Json;
use std::path::{Path, PathBuf};

/// The most triggers the Profile Triggers dialog may send, as the triggers file holds.
const MAX_TRIGGERS: usize = 2000;
/// The longest spec of a trigger, in characters, as the triggers file holds it.
const MAX_SPEC: usize = 512;

/// The categories of the settings window whose every setting is the whole
/// of Auri's, never a profile's (NVDA's General and Remote Access).
pub(super) fn base_only(categories: &[Labelled]) -> Vec<String> {
    let only = |id: &str| auri_config::specs().iter().filter(|s| auri_i18n::setting_category(s.key) == id).all(|s| auri_config::is_base_only(s.key));
    categories.iter().filter(|c| only(&c.id)).map(|c| c.id.clone()).collect()
}

fn done(name: Option<String>) -> ProfileOutcome {
    ProfileOutcome { name, problem: None }
}

fn refused(problem: ProfileProblem) -> ProfileOutcome {
    ProfileOutcome { name: None, problem: Some(problem) }
}

/// What could not be saved after a profile was renamed or deleted: the
/// profile's file or the shortcuts of its command (`saved`), which is NVDA's
/// error of the rename or the delete, `failed`; else the triggers.
fn not_saved(saved: bool, triggers_saved: bool, failed: ProfileProblem) -> Option<ProfileProblem> {
    match (saved, triggers_saved) {
        (false, _) => Some(failed),
        (true, false) => Some(ProfileProblem::CannotSaveTriggers),
        (true, true) => None,
    }
}

/// A trigger as the triggers file can hold it: NVDA's `app:<name>` or `sayAll`, one line.
fn check_spec(spec: &str) -> Result<(), RpcError> {
    if spec.is_empty() || spec.chars().count() > MAX_SPEC || spec.chars().any(char::is_control) {
        return Err(ErrorKind::InvalidParams.error(format!("{spec:?} is not a trigger")));
    }
    Ok(())
}

/// Do `work`, which waits for the disk, on a thread for blocking work.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T, ProfileError> + Send + 'static) -> Result<T, ProfileError> {
    let gone = || ProfileError::Io(std::io::Error::other("the work was not done"));
    tokio::task::spawn_blocking(work).await.unwrap_or_else(|_| Err(gone()))
}

/// Write which profile each trigger activates beside the configuration file `config`.
async fn save_triggers(config: &Path, triggers: Vec<(String, String)>) -> Result<(), String> {
    let config = config.to_path_buf();
    let written = tokio::task::spawn_blocking(move || auri_config::save_triggers(&config, &triggers).map_err(|e| e.to_string()));
    written.await.unwrap_or_else(|_| Err("the triggers could not be written".into())).inspect_err(|e| {
        tracing::warn!(error = %e, "the triggers of the configuration profiles were not saved");
    })
}

impl Configure {
    /// Answer a method of the profiles.
    pub(super) async fn profiles_call(&self, name: &str, value: Json) -> Result<Json, RpcError> {
        match name {
            method::PROFILES_DESCRIBE => result(self.profiles_describe().await),
            method::PROFILES_ACTIVATE => result(self.profile_activate(params(value)?).await),
            method::PROFILES_CREATE => result(self.profile_create(params(value)?).await?),
            method::PROFILES_RENAME => result(self.profile_rename(params(value)?).await),
            method::PROFILES_DELETE => result(self.profile_delete(params(value)?).await),
            method::PROFILES_SET_TRIGGERS => result(self.profile_set_triggers(params(value)?).await?),
            method::PROFILES_DISABLE_TRIGGERS => result(self.profile_disable_triggers(params(value)?).await),
            method::PROFILES_SAY_EDITING => result(self.profile_say_editing(params(value)?)),
            _ => Err(ErrorKind::MethodNotFound.error(format!("no method {name:?}"))),
        }
    }

    /// Where the files of the profiles are, with the state locked; `None` in safe mode.
    async fn files(&self) -> (tokio::sync::MutexGuard<'_, super::State>, Option<PathBuf>) {
        let state = self.state.lock().await;
        let config = state.config_path.clone();
        (state, config)
    }

    async fn profiles_describe(&self) -> ProfilesDescription {
        let writable = self.state.lock().await.config_path.is_some();
        // NVDA lists the profiles folder each time its dialog is made.
        self.list_again().await;
        let d = self.profiles.lock().engine.describe();
        ProfilesDescription {
            profiles: d
                .profiles
                .into_iter()
                .map(|p| ProfileInfo { name: p.name, editing: p.editing, manual: p.manual, triggered: p.triggered })
                .collect(),
            normal_editing: d.editing.is_none(),
            editing: d.editing,
            triggers_disabled: !d.triggers_enabled,
            application: d.application,
            triggers: d.triggers.into_iter().map(|(spec, profile)| TriggerInfo { spec, profile: Some(profile) }).collect(),
            writable,
        }
    }

    /// The profiles as the profiles folder has them now: a file put there
    /// while Auri runs is read (one that cannot be read is listed, and can
    /// never be active), one taken away is forgotten, and leaves the
    /// profiles active. A folder that cannot be read changes nothing.
    async fn list_again(&self) {
        let (_state, Some(config)) = self.files().await else { return };
        let at = config.clone();
        let listed = match tokio::task::spawn_blocking(move || auri_config::list_profiles(&at)).await {
            Ok(Ok(listed)) => listed,
            Ok(Err(e)) => return tracing::warn!(error = %e, "the profiles folder could not be read"),
            Err(_) => return,
        };
        let known = self.profiles.lock().engine.names();
        let gone: Vec<String> = known.iter().filter(|name| !listed.contains(name)).cloned().collect();
        let came: Vec<String> = listed.into_iter().filter(|name| !known.contains(name)).collect();
        if gone.is_empty() && came.is_empty() {
            return;
        }
        // Reading waits for the disk: not on a thread that serves others, and not with the profiles locked.
        let read = tokio::task::spawn_blocking(move || {
            came.into_iter()
                .map(|name| match auri_config::load_profile(&config, &name) {
                    Ok(loaded) => {
                        for problem in &loaded.problems {
                            tracing::warn!(profile = name, "configuration profile: {}", problem.message);
                        }
                        (name, Some(loaded.overlay))
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, profile = name, "a configuration profile could not be read");
                        (name, None)
                    }
                })
                .collect::<Vec<_>>()
        });
        let came = read.await.unwrap_or_default();
        self.switch_now(|engine| {
            let mut changed = false;
            for (name, overlay) in came {
                changed |= engine.insert(&name, overlay);
            }
            for name in &gone {
                changed |= engine.forget(name);
            }
            changed
        })
        .await;
    }

    /// Change which profiles are active and have the state owner work by
    /// what is in force then, as a trigger does.
    async fn switch_now(&self, act: impl FnOnce(&mut auri_config::Profiles) -> bool + Send) {
        if !self.switch(act).await {
            tracing::warn!("Auri did not take the settings of the configuration profiles in time");
        }
    }

    /// NVDA's Manual activate (a profile) and Manual deactivate (`None`).
    /// Done in safe mode too, as NVDA does it in secure mode.
    async fn profile_activate(&self, asked: ProfileActivate) -> ProfileOutcome {
        let mut failed = None;
        self.switch_now(|engine| {
            engine.activate(asked.name.as_deref()).unwrap_or_else(|e| {
                failed = Some(e);
                false
            })
        })
        .await;
        match failed {
            None => done(None),
            Some(e) => {
                tracing::warn!(error = %e, profile = asked.name.as_deref().unwrap_or_default(), "the configuration profile was not activated");
                refused(ProfileProblem::CannotActivate)
            }
        }
    }

    /// NVDA's New Profile dialog's OK: an empty profile of the name typed,
    /// which no file name can hold being replaced, and the trigger chosen.
    /// A trigger that had a profile has the new one instead. Triggers are
    /// enabled again when it is an application's.
    async fn profile_create(&self, asked: ProfileCreate) -> Result<ProfileOutcome, RpcError> {
        if let Some(spec) = &asked.trigger {
            check_spec(spec)?;
        }
        let (_state, Some(config)) = self.files().await else { return Ok(refused(ProfileProblem::CannotCreate)) };
        let name = match auri_config::profile_name(&asked.name) {
            Ok(name) => name,
            Err(ProfileError::EmptyName) => return Ok(refused(ProfileProblem::EmptyName)),
            Err(_) => return Ok(refused(ProfileProblem::CannotCreate)),
        };
        if self.profiles.lock().engine.contains(&name) {
            return Ok(refused(ProfileProblem::Exists));
        }
        let (at, made) = (config.clone(), name.clone());
        match blocking(move || auri_config::create_profile(&at, &made)).await {
            Ok(()) => {}
            Err(ProfileError::Exists) => return Ok(refused(ProfileProblem::Exists)),
            Err(e) => {
                tracing::warn!(error = %e, "the configuration profile was not made");
                return Ok(refused(ProfileProblem::CannotCreate));
            }
        }
        let triggers = {
            let mut layers = self.profiles.lock();
            if layers.engine.create(&name).is_err() {
                return Ok(refused(ProfileProblem::Exists));
            }
            let Some(spec) = &asked.trigger else { return Ok(done(Some(name))) };
            layers.engine.set_trigger(spec, Some(&name));
            if spec.starts_with("app:") {
                layers.engine.enable_triggers();
            }
            layers.engine.triggers().to_vec()
        };
        let problem = save_triggers(&config, triggers).await.err().map(|_| ProfileProblem::CannotSaveTriggers);
        Ok(ProfileOutcome { name: Some(name), problem })
    }

    /// NVDA's Rename: the file is moved, and the profile keeps its place
    /// among those active, its triggers and the shortcuts of its command,
    /// under the name typed (what no file name can hold replaced). It is
    /// written under that name afterwards, as NVDA does not.
    async fn profile_rename(&self, asked: ProfileRename) -> ProfileOutcome {
        let (mut state, Some(config)) = self.files().await else { return refused(ProfileProblem::CannotRename) };
        let new = match auri_config::profile_name(&asked.new_name) {
            Ok(name) => name,
            Err(ProfileError::EmptyName) => return refused(ProfileProblem::EmptyName),
            Err(_) => return refused(ProfileProblem::CannotRename),
        };
        let old = asked.name;
        if new == old {
            return done(Some(new));
        }
        {
            let layers = self.profiles.lock();
            if !layers.engine.contains(&old) {
                return refused(ProfileProblem::CannotRename);
            }
            if layers.engine.contains(&new) {
                return refused(ProfileProblem::Exists);
            }
        }
        let (at, from, to) = (config.clone(), old.clone(), new.clone());
        match blocking(move || auri_config::rename_profile(&at, &from, &to)).await {
            Ok(()) => {}
            Err(ProfileError::Exists) => return refused(ProfileProblem::Exists),
            Err(e) => {
                tracing::warn!(error = %e, "the configuration profile was not renamed");
                return refused(ProfileProblem::CannotRename);
            }
        }
        let (triggers, overlay) = {
            let mut layers = self.profiles.lock();
            let had = layers.engine.triggers().iter().any(|(_, profile)| *profile == old);
            if let Err(e) = layers.engine.rename(&old, &new) {
                tracing::warn!(error = %e, "the configuration profile was renamed on disk only");
            }
            (had.then(|| layers.engine.triggers().to_vec()), layers.engine.overlay(&new).cloned())
        };
        // What a command changed in it before, and was to be written under the old name, is in the file.
        let mut saved = true;
        if let Some(overlay) = overlay {
            let (at, name) = (config.clone(), new.clone());
            let written = tokio::task::spawn_blocking(move || auri_config::save_profile(&at, &name, &overlay).map_err(|e| e.to_string()));
            if let Err(e) = written.await.unwrap_or_else(|_| Err("the profile could not be written".into())) {
                tracing::warn!(error = %e, "the renamed configuration profile was not written");
                saved = false;
            }
        }
        let (from, to) = (profile_command(&old), profile_command(&new));
        let moved = state.user.iter().cloned().map(|mut binding| {
            if binding.command == from {
                binding.command = to.clone();
            }
            binding
        });
        let moved: Vec<_> = moved.collect();
        // The shortcuts are in force all the same; that they are not in the file is said.
        if moved != state.user && self.keep_shortcuts(&mut state, moved, false).await.is_err() {
            saved = false;
        }
        let triggers_saved = match triggers {
            Some(triggers) => save_triggers(&config, triggers).await.is_ok(),
            None => true,
        };
        ProfileOutcome { name: Some(new), problem: not_saved(saved, triggers_saved, ProfileProblem::CannotRename) }
    }

    /// NVDA's Delete, once the user said OK: the file, its triggers and the
    /// shortcuts of its command go, and so does every copy of it among the
    /// profiles active. The answer names the profile once it is deleted,
    /// also when its triggers or its shortcuts could not be saved after.
    async fn profile_delete(&self, asked: ProfileDelete) -> ProfileOutcome {
        let (mut state, Some(config)) = self.files().await else { return refused(ProfileProblem::CannotDelete) };
        // Only a profile the dialog was shown; its file may be gone already, and the profile goes all the same.
        if !self.profiles.lock().engine.contains(&asked.name) {
            return refused(ProfileProblem::CannotDelete);
        }
        let (at, name) = (config.clone(), asked.name.clone());
        if let Err(e) = blocking(move || auri_config::delete_profile(&at, &name)).await {
            tracing::warn!(error = %e, "the configuration profile was not deleted");
            return refused(ProfileProblem::CannotDelete);
        }
        let mut triggers = None;
        self.switch_now(|engine| {
            let had = engine.triggers().iter().any(|(_, profile)| *profile == asked.name);
            let changed = engine.delete(&asked.name).unwrap_or(false);
            triggers = had.then(|| engine.triggers().to_vec());
            changed
        })
        .await;
        let command = profile_command(&asked.name);
        let mut saved = true;
        if state.user.iter().any(|binding| binding.command == command) {
            let kept = state.user.iter().filter(|binding| binding.command != command).cloned().collect();
            saved = self.keep_shortcuts(&mut state, kept, false).await.is_ok();
        }
        let triggers_saved = match triggers {
            Some(triggers) => save_triggers(&config, triggers).await.is_ok(),
            None => true,
        };
        ProfileOutcome { name: Some(asked.name), problem: not_saved(saved, triggers_saved, ProfileProblem::CannotDelete) }
    }

    /// The Profile Triggers dialog's Close: each row maps its trigger to its
    /// profile, or (none) to no profile. Only a profile there can be named.
    async fn profile_set_triggers(&self, asked: ProfileTriggersSet) -> Result<ProfileOutcome, RpcError> {
        if asked.triggers.len() > MAX_TRIGGERS {
            return Err(ErrorKind::InvalidParams.error("too many triggers"));
        }
        for row in &asked.triggers {
            check_spec(&row.spec)?;
        }
        let (_state, Some(config)) = self.files().await else { return Ok(refused(ProfileProblem::CannotSaveTriggers)) };
        let triggers = {
            let mut layers = self.profiles.lock();
            if let Some(row) = asked.triggers.iter().find(|row| row.profile.as_ref().is_some_and(|p| !layers.engine.contains(p))) {
                return Err(ErrorKind::InvalidParams.error(format!("there is no profile {:?}", row.profile.as_deref().unwrap_or_default())));
            }
            layers.engine.set_triggers(asked.triggers.iter().map(|row| (row.spec.as_str(), row.profile.as_deref())));
            layers.engine.triggers().to_vec()
        };
        Ok(ProfileOutcome { name: None, problem: save_triggers(&config, triggers).await.err().map(|_| ProfileProblem::CannotSaveTriggers) })
    }

    /// The Configuration Profiles dialog's check box, as it is when the
    /// dialog closes: checked, every triggered profile leaves; unchecked,
    /// triggers work again from the next switch on.
    async fn profile_disable_triggers(&self, asked: ProfileTriggersDisable) -> ProfileOutcome {
        self.switch_now(|engine| {
            if asked.disabled {
                return engine.disable_triggers();
            }
            engine.enable_triggers();
            false
        })
        .await;
        done(None)
    }

    /// The settings window shows another profile's settings: Auri says so
    /// (NVDA's "Editing profile"), without waiting for it to be said.
    fn profile_say_editing(&self, asked: ProfileSayEditing) -> ProfileOutcome {
        if !self.core.try_send(CoreRequest::SayProfile(ProfileNews::Editing(asked.profile))) {
            tracing::debug!("the state owner had no room to say which profile is edited");
        }
        done(None)
    }

    /// A command of the profiles, from the state owner's thread: in memory,
    /// at once, and without waiting for the state owner, which asks.
    pub(super) fn run_profile_command(&self, command: ProfileCommand) -> ProfileAnswer {
        let taken = |switched: Option<(auri_control::CoreSettings, u64)>| switched.map(|(settings, _)| settings);
        match command {
            ProfileCommand::Report => {
                let edited = self.profiles.lock().engine.editing().map(str::to_string);
                ProfileAnswer { news: ProfileNews::Active(edited), settings: None }
            }
            ProfileCommand::ToggleTriggers => {
                let mut enabled = false;
                let settings = taken(self.switched(|engine| {
                    let (on, changed) = engine.toggle_triggers();
                    enabled = on;
                    changed
                }));
                ProfileAnswer { news: if enabled { ProfileNews::TriggersEnabled } else { ProfileNews::TriggersDisabled }, settings }
            }
            ProfileCommand::Toggle(name) => {
                let mut toggled = None;
                let settings = taken(self.switched(|engine| match engine.toggle(&name) {
                    Ok((what, changed)) => {
                        toggled = Some(what);
                        changed
                    }
                    Err(e) => {
                        tracing::debug!(error = %e, profile = name, "the command of a configuration profile did nothing");
                        false
                    }
                }));
                let news = match toggled {
                    Some(Toggled::Refused) => ProfileNews::Suspended,
                    Some(Toggled::Activated) => ProfileNews::Activated(name),
                    Some(Toggled::Deactivated) => ProfileNews::Deactivated(name),
                    None => ProfileNews::Missing,
                };
                ProfileAnswer { news, settings }
            }
        }
    }
}

#[cfg(test)]
#[path = "configure_profile_methods_tests.rs"]
mod tests;
