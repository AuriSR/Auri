//! Making, renaming and deleting profiles, mapping triggers to them, and
//! what the Configuration Profiles dialog shows of them.

use super::{Profile, Profiles, Queued};
use crate::profiles::Overlay;
use crate::trigger_file::{is_trigger, MAX_TRIGGERS};

/// Why a profile could not be made, renamed, deleted, read or activated.
#[derive(Debug)]
pub enum ProfileError {
    /// The name is empty.
    EmptyName,
    /// The name cannot be the name of a file: it is too long, or has a
    /// character no file name can have.
    BadName,
    /// A profile of that name is there already.
    Exists,
    /// There is no profile of that name.
    Missing,
    /// The profile's file could not be read or understood. It is left as it is.
    Unreadable(String),
    /// The file system refused.
    Io(std::io::Error),
}

impl std::fmt::Display for ProfileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProfileError::EmptyName => f.write_str("the name is empty"),
            ProfileError::BadName => f.write_str("the name cannot be the name of a file"),
            ProfileError::Exists => f.write_str("a profile of that name is there already"),
            ProfileError::Missing => f.write_str("there is no profile of that name"),
            ProfileError::Unreadable(why) => write!(f, "the file of the profile could not be read ({why})"),
            ProfileError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ProfileError {}

/// One profile, as the Configuration Profiles dialog lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileState {
    pub name: String,
    /// It is the profile on top: the one changes go into.
    pub editing: bool,
    /// It was activated by hand.
    pub manual: bool,
    /// A trigger activated it.
    pub triggered: bool,
}

/// What the Configuration Profiles dialog shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Description {
    /// Every profile, sorted by name without regard to case.
    pub profiles: Vec<ProfileState>,
    /// The edited profile; `None` is the normal configuration.
    pub editing: Option<String>,
    /// Triggers were not disabled.
    pub triggers_enabled: bool,
    /// Triggers are suspended: an Auri window has the focus.
    pub suspended: bool,
    /// The application the focus is in, or was in before Auri's own
    /// window; `None` when it has no name or is not known.
    pub application: Option<String>,
    /// Which profile each trigger activates, in the order of the file.
    pub triggers: Vec<(String, String)>,
}

impl Profiles {
    /// A new, empty profile (NVDA's `createProfile`, after its file was made).
    pub fn create(&mut self, name: &str) -> Result<(), ProfileError> {
        if name.is_empty() {
            return Err(ProfileError::EmptyName);
        }
        if self.profiles.contains_key(name) {
            return Err(ProfileError::Exists);
        }
        self.profiles.insert(name.to_string(), Profile { overlay: Some(Overlay::new()), ..Profile::default() });
        Ok(())
    }

    /// The profile `old` is called `new` from now on (NVDA's
    /// `renameProfile`, after its file was moved): an active one stays
    /// where it is in the stack, and its triggers name it by its new name.
    /// The same name changes nothing.
    pub fn rename(&mut self, old: &str, new: &str) -> Result<(), ProfileError> {
        if !self.profiles.contains_key(old) {
            return Err(ProfileError::Missing);
        }
        if old == new {
            return Ok(());
        }
        if new.is_empty() {
            return Err(ProfileError::EmptyName);
        }
        if self.profiles.contains_key(new) {
            return Err(ProfileError::Exists);
        }
        if let Some(profile) = self.profiles.remove(old) {
            self.profiles.insert(new.to_string(), profile);
        }
        let renamed = |n: &mut String| {
            if n == old {
                *n = new.to_string();
            }
        };
        self.stack.iter_mut().for_each(renamed);
        self.triggers.iter_mut().for_each(|(_, profile)| renamed(profile));
        for occurrence in self.occurrences_mut() {
            occurrence.profile.iter_mut().chain(occurrence.entered.iter_mut()).for_each(renamed);
        }
        Ok(())
    }

    /// The profile `name` is gone (NVDA's `deleteProfile`, after its file
    /// was removed): every copy of it leaves the stack, its triggers are
    /// forgotten, and so are the suspended enters and exits that point to
    /// it. Returns whether the settings in force changed.
    pub fn delete(&mut self, name: &str) -> Result<bool, ProfileError> {
        if !self.profiles.contains_key(name) {
            return Err(ProfileError::Missing);
        }
        self.triggers.retain(|(_, profile)| profile != name);
        let pointing: Vec<u64> = self.live.iter().filter(|o| o.profile.as_deref() == Some(name)).map(|o| o.id).collect();
        self.queue.retain(|q| match q {
            Queued::Enter(id) => !pointing.contains(id),
            Queued::Exit(o) => o.entered.as_deref() != Some(name),
        });
        Ok(self.forget(name))
    }

    /// The file of the profile `name` is not in the profiles folder any
    /// more (it was taken away by hand): the profile is no more listed, and
    /// every copy of it leaves the stack. Unlike [`Profiles::delete`], the
    /// triggers that name it stay, as the triggers file has them: a profile
    /// of that name that comes back is triggered again. Returns whether the
    /// settings in force changed; a profile that is not known changes nothing.
    pub fn forget(&mut self, name: &str) -> bool {
        if self.profiles.remove(name).is_none() {
            return false;
        }
        self.stack.retain(|n| n != name);
        // Its exit finds it no more in the stack (NVDA: "Profile not active when exiting trigger").
        for occurrence in self.occurrences_mut() {
            if occurrence.entered.as_deref() == Some(name) {
                occurrence.entered = None;
            }
        }
        self.settle()
    }

    /// Which profile each trigger activates, in the order of the file.
    pub fn triggers(&self) -> &[(String, String)] {
        &self.triggers
    }

    /// The trigger `spec` activates the profile `profile` from now on, or
    /// (`None`) no profile. A trigger that had one keeps its place in the
    /// order; a new one comes last. What is active stays active. A mapping
    /// the triggers file could not give back ([`crate::is_trigger`]: a
    /// trigger too long or with a control character, a profile name no file
    /// can have), or a new trigger past the most the file is read with, is
    /// refused and changes nothing: returns false.
    pub fn set_trigger(&mut self, spec: &str, profile: Option<&str>) -> bool {
        let Some(profile) = profile else {
            self.triggers.retain(|(s, _)| s != spec);
            return true;
        };
        if !is_trigger(spec, profile) {
            return false;
        }
        let full = self.triggers.len() >= MAX_TRIGGERS;
        match self.triggers.iter_mut().find(|(s, _)| s == spec) {
            Some((_, p)) => *p = profile.to_string(),
            None if full => return false,
            None => self.triggers.push((spec.to_string(), profile.to_string())),
        }
        true
    }

    /// [`Profiles::set_trigger`] for each row, in order: the Profile
    /// Triggers dialog's Close. Returns false when a row was refused.
    pub fn set_triggers<S: AsRef<str>, P: AsRef<str>>(&mut self, rows: impl IntoIterator<Item = (S, Option<P>)>) -> bool {
        let mut all = true;
        for (spec, profile) in rows {
            all &= self.set_trigger(spec.as_ref(), profile.as_ref().map(AsRef::as_ref));
        }
        all
    }

    /// What the Configuration Profiles dialog shows.
    pub fn describe(&self) -> Description {
        let editing = self.editing().map(str::to_string);
        let profiles = self
            .names()
            .into_iter()
            .map(|name| {
                let profile = &self.profiles[&name];
                ProfileState { editing: editing.as_deref() == Some(name.as_str()), manual: profile.manual, triggered: profile.triggered, name }
            })
            .collect();
        Description {
            profiles,
            editing,
            triggers_enabled: self.triggers_enabled,
            suspended: self.suspended,
            application: self.outside.clone(),
            triggers: self.triggers.clone(),
        }
    }
}
