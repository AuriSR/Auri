//! NVDA's configuration profiles, held in memory.
//!
//! A profile is a file like the configuration file that holds only some
//! settings. The settings in force come from a stack: the normal
//! configuration at the bottom, then the profiles their triggers activated
//! (an application has the focus, a say all is reading) in the order they
//! were entered, then at most one profile activated by hand. A setting is
//! taken from the highest profile that holds it, else from the normal
//! configuration, whose own value falls back to the default; a list is one
//! value and is never merged. A change goes into the profile on top: the
//! one that is edited.
//!
//! All of it is NVDA's (`config/__init__.py`): the order of the stack, the
//! flags of a profile, what is queued while Auri's own windows have the
//! focus, what a change writes and where. Nothing here reads or writes a
//! file: every operation says whether the settings in force changed, and
//! [`Profiles::edit`] says what is to be written to which file, for the
//! caller to write.

use crate::schema::{is_base_only, lookup, Value};
use crate::settings::Settings;
use std::collections::BTreeMap;

#[path = "profile_manage.rs"]
mod manage;
#[path = "profile_triggers.rs"]
mod triggers;

pub use manage::{Description, ProfileError, ProfileState};

/// The settings a profile holds, by key: only those it holds.
pub type Overlay = BTreeMap<&'static str, Value>;

/// The trigger of say all, as NVDA names it.
pub const SAY_ALL: &str = "sayAll";

/// Auri's own interface, as AT-SPI names its application. While it has
/// the focus, triggers are suspended.
pub const INTERFACE: &str = "auri-ui";

/// The trigger of the application `name`, as NVDA names it: `app:<name>`.
pub fn application_trigger(name: &str) -> String {
    format!("app:{name}")
}

/// What [`Profiles::edit`] did, and what the caller is to write.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Edit {
    /// Changes for the normal configuration's file, as [`crate::save`] takes them.
    pub normal: Vec<(&'static str, Value)>,
    /// The profile that was written into and all it holds now, as
    /// [`crate::save_profile`] takes it.
    pub profile: Option<(String, Overlay)>,
    /// The settings that were written into that profile, in the order they
    /// were given, each once: what [`crate::save_profile_keys`] is to write
    /// over its file, so that what the file holds otherwise stays.
    pub profile_keys: Vec<&'static str>,
    /// The settings in force changed.
    pub changed: bool,
}

/// What the command that activates or deactivates one profile did (NVDA's
/// per-profile script).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggled {
    /// An Auri window has the focus: nothing was changed.
    Refused,
    /// The profile was activated by hand.
    Activated,
    /// The profile was the edited one, and the profile activated by hand
    /// (when there was one) was deactivated. NVDA says so also when the
    /// profile was on top only because it was triggered, and nothing changed.
    Deactivated,
}

#[derive(Clone, Debug, Default)]
struct Profile {
    /// What the file holds; `None` when it could not be read: such a
    /// profile is listed and can never be active.
    overlay: Option<Overlay>,
    manual: bool,
    triggered: bool,
}

/// One time a trigger was entered (NVDA makes a trigger object each time).
#[derive(Clone, Debug)]
struct Occurrence {
    id: u64,
    spec: String,
    /// The profile the trigger was mapped to when it was entered (NVDA's
    /// `profileName`); `None`: none, and its exit does nothing.
    profile: Option<String>,
    /// The profile it put on the stack (NVDA's `_profile`).
    entered: Option<String>,
}

/// An enter or exit that waits while triggers are suspended.
#[derive(Clone, Debug)]
enum Queued {
    /// The occurrence of this id, still among the live ones.
    Enter(u64),
    Exit(Occurrence),
}

/// The normal configuration, the profiles, the stack and the triggers.
#[derive(Clone, Debug)]
pub struct Profiles {
    normal: Settings,
    /// The settings in force, laid together from the stack.
    effective: Settings,
    profiles: BTreeMap<String, Profile>,
    /// The profiles above the normal configuration, lowest first.
    stack: Vec<String>,
    /// Which profile each trigger activates, in the order of the file.
    triggers: Vec<(String, String)>,
    triggers_enabled: bool,
    suspended: bool,
    queue: Vec<Queued>,
    /// Triggers entered and not exited, oldest first.
    live: Vec<Occurrence>,
    next_id: u64,
    /// The application the focus is in.
    application: Option<String>,
    /// The last application the focus was in that is not Auri's own.
    outside: Option<String>,
    generation: u64,
    problems: Vec<String>,
}

impl Profiles {
    /// No profile and no trigger yet, the normal configuration `normal` in
    /// force, triggers enabled: as NVDA starts.
    pub fn new(normal: Settings) -> Self {
        Profiles {
            effective: normal.clone(),
            normal,
            profiles: BTreeMap::new(),
            stack: Vec::new(),
            triggers: Vec::new(),
            triggers_enabled: true,
            suspended: false,
            queue: Vec::new(),
            live: Vec::new(),
            next_id: 0,
            application: None,
            outside: None,
            generation: 0,
            problems: Vec::new(),
        }
    }

    /// The normal configuration, as its file has it.
    pub fn normal(&self) -> &Settings {
        &self.normal
    }

    /// The settings in force: the stack laid together.
    pub fn effective(&self) -> &Settings {
        &self.effective
    }

    /// A number that grows each time the settings in force change.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The profile changes go into: the one on top. `None` is the normal configuration.
    pub fn editing(&self) -> Option<&str> {
        self.stack.last().map(String::as_str)
    }

    /// The profiles above the normal configuration, lowest first; one may be there twice.
    pub fn stack(&self) -> &[String] {
        &self.stack
    }

    /// Every profile, sorted by name without regard to case.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.profiles.keys().cloned().collect();
        sort_names(&mut names);
        names
    }

    /// Whether a profile of this name is known (also one that could not be read).
    pub fn contains(&self, name: &str) -> bool {
        self.profiles.contains_key(name)
    }

    /// What the profile `name` holds; `None` when there is none or it could not be read.
    pub fn overlay(&self, name: &str) -> Option<&Overlay> {
        self.profiles.get(name)?.overlay.as_ref()
    }

    /// The profile `name` as its file was read: `None` when it could not be.
    /// One of that name is replaced, and stays active when it was; one that
    /// could not be read leaves the stack. Settings that apply to the whole
    /// of Auri are left out. Returns whether the settings in force changed.
    pub fn insert(&mut self, name: &str, overlay: Option<Overlay>) -> bool {
        let overlay = overlay.map(|mut o| {
            o.retain(|key, _| !is_base_only(key));
            o
        });
        let readable = overlay.is_some();
        let profile = self.profiles.entry(name.to_string()).or_default();
        profile.overlay = overlay;
        if !readable {
            profile.manual = false;
            profile.triggered = false;
            self.stack.retain(|n| n != name);
        }
        self.settle()
    }

    /// Activate the profile `name` by hand, or (`None`) only deactivate the
    /// one activated by hand (NVDA's `manualActivateProfile`). At most one
    /// profile is activated by hand, and it is always on top: another one
    /// that was leaves the stack first. Returns whether the settings in
    /// force changed; nothing changes when the profile is not there or
    /// could not be read.
    pub fn activate(&mut self, name: Option<&str>) -> Result<bool, ProfileError> {
        if let Some(name) = name {
            match self.profiles.get(name) {
                None => return Err(ProfileError::Missing),
                Some(profile) if profile.overlay.is_none() => return Err(ProfileError::Unreadable("it was not understood when it was read".into())),
                Some(_) => {}
            }
        }
        if self.top_is_manual() {
            if let Some(top) = self.stack.pop() {
                if let Some(profile) = self.profiles.get_mut(&top) {
                    profile.manual = false;
                }
            }
        }
        if let Some(name) = name {
            if let Some(profile) = self.profiles.get_mut(name) {
                profile.manual = true;
            }
            self.stack.push(name.to_string());
        }
        Ok(self.settle())
    }

    /// The command that activates or deactivates the profile `name`, as
    /// NVDA's does: refused while an Auri window has the focus; when the
    /// profile is the edited one, the profile activated by hand is
    /// deactivated; else this one is activated by hand. Also returns
    /// whether the settings in force changed.
    pub fn toggle(&mut self, name: &str) -> Result<(Toggled, bool), ProfileError> {
        if self.suspended {
            return Ok((Toggled::Refused, false));
        }
        if self.editing() == Some(name) {
            return Ok((Toggled::Deactivated, self.activate(None)?));
        }
        Ok((Toggled::Activated, self.activate(Some(name))?))
    }

    /// Make the changes, which must have been checked ([`crate::check`]),
    /// as NVDA writes settings: a setting that applies to the whole of Auri
    /// goes to the normal configuration; a change to the value already in
    /// force is no change and is written nowhere, so that a profile keeps
    /// only what was changed in it; anything else goes into the edited
    /// profile (also a value equal to the default, which may undo a profile
    /// below), or into the normal configuration when no profile is
    /// active. A key the schema does not have changes nothing.
    pub fn edit(&mut self, changes: &[(&str, Value)]) -> Edit {
        self.edit_whole(changes, &[])
    }

    /// [`Profiles::edit`], for changes of which those of the settings
    /// `whole` belong together: a profile gets each of them, also one that
    /// is in force already, so that it does not follow a profile below.
    pub fn edit_whole(&mut self, changes: &[(&str, Value)], whole: &[&str]) -> Edit {
        let mut edit = Edit::default();
        let top = self.stack.last().cloned();
        let mut written: Vec<&'static str> = Vec::new();
        for (key, value) in changes {
            let Some(spec) = lookup(key) else { continue };
            let key = spec.key;
            let base_only = is_base_only(key);
            let together = top.is_some() && whole.contains(&key);
            if !base_only && !together && self.current(key) == *value {
                continue;
            }
            match top.as_deref().filter(|_| !base_only) {
                Some(name) => {
                    // A profile on the stack was read: it has what it holds.
                    if let Some(overlay) = self.profiles.get_mut(name).and_then(|p| p.overlay.as_mut()) {
                        overlay.insert(key, value.clone());
                        if !written.contains(&key) {
                            written.push(key);
                        }
                    }
                }
                None => {
                    self.normal = self.normal.with(&[(key, value.clone())]);
                    edit.normal.push((key, value.clone()));
                }
            }
        }
        if let Some(name) = top.filter(|_| !written.is_empty()) {
            edit.profile = self.overlay(&name).map(|overlay| (name.clone(), overlay.clone()));
            edit.profile_keys = written;
        }
        edit.changed = self.settle();
        edit
    }

    /// The normal configuration is `normal` now, and every profile is
    /// deactivated, as NVDA's reset leaves them: the stack holds the normal
    /// configuration only, the triggers stay as they are, and triggered
    /// profiles come back when their triggers are entered again. Returns
    /// whether the settings in force changed.
    pub fn reset(&mut self, normal: Settings) -> bool {
        self.normal = normal;
        self.stack.clear();
        for profile in self.profiles.values_mut() {
            profile.manual = false;
            profile.triggered = false;
        }
        // NVDA loads its profiles anew: a trigger entered before finds its profile in the stack no more.
        for occurrence in self.occurrences_mut() {
            occurrence.entered = None;
        }
        self.settle()
    }

    /// What went wrong since this was last asked, in words for the log: a
    /// trigger that names a profile that is not there or could not be read.
    pub fn take_problems(&mut self) -> Vec<String> {
        std::mem::take(&mut self.problems)
    }

    /// The value of `key` the stack gives: the highest profile that holds
    /// it, else the normal configuration.
    fn current(&self, key: &str) -> Value {
        self.stack
            .iter()
            .rev()
            .find_map(|name| self.profiles.get(name)?.overlay.as_ref()?.get(key).cloned())
            .unwrap_or_else(|| self.normal.value(key))
    }

    /// The settings the stack gives, laid from the bottom up: what is higher wins.
    fn layered(&self) -> Settings {
        let over: Vec<(&'static str, Value)> = self
            .stack
            .iter()
            .filter_map(|name| self.profiles.get(name)?.overlay.as_ref())
            .flat_map(|overlay| overlay.iter())
            .filter(|(key, _)| !is_base_only(key))
            .map(|(key, value)| (*key, value.clone()))
            .collect();
        if over.is_empty() {
            self.normal.clone()
        } else {
            self.normal.with(&over)
        }
    }

    /// Lay the stack together again. Returns whether the settings in force changed.
    fn settle(&mut self) -> bool {
        let now = self.layered();
        if now == self.effective {
            return false;
        }
        self.effective = now;
        self.generation += 1;
        true
    }

    /// Whether the profile on top was activated by hand.
    fn top_is_manual(&self) -> bool {
        self.stack.last().and_then(|top| self.profiles.get(top)).is_some_and(|p| p.manual)
    }

    /// Every occurrence of a trigger that is still to be exited.
    fn occurrences_mut(&mut self) -> impl Iterator<Item = &mut Occurrence> {
        let queued = self.queue.iter_mut().filter_map(|q| match q {
            Queued::Exit(o) => Some(o),
            Queued::Enter(_) => None,
        });
        self.live.iter_mut().chain(queued)
    }
}

/// Sort profile names as the dialog lists them: without regard to case,
/// and names that differ only in case in a fixed order.
pub(crate) fn sort_names(names: &mut [String]) {
    names.sort_by(|a, b| a.chars().flat_map(char::to_lowercase).cmp(b.chars().flat_map(char::to_lowercase)).then_with(|| a.cmp(b)));
}
