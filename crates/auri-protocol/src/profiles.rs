//! NVDA's configuration profiles, as Auri's Configuration Profiles dialog,
//! its New Profile, Rename Profile and Profile Triggers dialogs, and the
//! title of the settings window ask for and change them. Every method needs
//! the `configure` tier, which only Auri's own interface is granted.
//!
//! A profile is known by its name, which is also the name of its file. The
//! normal configuration is no profile: it is `None` wherever a profile may
//! be named.

use serde::{Deserialize, Serialize};

/// One profile, as the Configuration Profiles dialog lists it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileInfo {
    pub name: String,
    /// It is the profile on top: the one the settings window changes.
    #[serde(default)]
    pub editing: bool,
    /// It was activated by hand.
    #[serde(default)]
    pub manual: bool,
    /// A trigger activated it.
    #[serde(default)]
    pub triggered: bool,
}

/// Which profile a trigger activates. `spec` is NVDA's: `app:<application
/// name>` for an application, `sayAll` for say all.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct TriggerInfo {
    pub spec: String,
    /// `None`: the normal configuration, which is no mapping at all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}

/// Result of `profiles.describe`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfilesDescription {
    /// Every profile, sorted by name without regard to case. The normal
    /// configuration is not among them.
    #[serde(default)]
    pub profiles: Vec<ProfileInfo>,
    /// The profile edited; `None`: the normal configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editing: Option<String>,
    /// The normal configuration is the one edited (no profile is active).
    #[serde(default)]
    pub normal_editing: bool,
    /// Every trigger is disabled until Auri starts again, or until they are enabled.
    #[serde(default)]
    pub triggers_disabled: bool,
    /// The application the focus was in before Auri's own window, for
    /// "Current application (%s)"; `None` when it is not known. Its name
    /// comes from the application: untrusted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application: Option<String>,
    /// Which profile each trigger activates, in the order of the file.
    #[serde(default)]
    pub triggers: Vec<TriggerInfo>,
    /// False when nothing can be written (Auri runs without its files):
    /// there is no New, Rename, Delete or Triggers then.
    #[serde(default)]
    pub writable: bool,
}

/// `profiles.activate` parameters: activate this profile by hand, or
/// (`None`) deactivate the one activated by hand.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileActivate {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// `profiles.create` parameters: the name as the user typed it, and the
/// trigger chosen for it (`None`: manual activation).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileCreate {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<String>,
}

/// `profiles.rename` parameters: the profile, and its new name as the user typed it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileRename {
    pub name: String,
    pub new_name: String,
}

/// `profiles.delete` parameters.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileDelete {
    pub name: String,
}

/// `profiles.set-triggers` parameters: the rows of the Profile Triggers
/// dialog. A profile maps the trigger to it; none takes the mapping away.
/// Triggers not named here stay as they are.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileTriggersSet {
    #[serde(default)]
    pub triggers: Vec<TriggerInfo>,
}

/// `profiles.disable-triggers` parameters: the dialog's "Temporarily
/// disable all triggers" as it is when the dialog closes.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileTriggersDisable {
    pub disabled: bool,
}

/// `profiles.say-editing` parameters: the settings window shows the
/// settings of this profile now (`None`: of the normal configuration), and
/// Auri says so.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileSayEditing {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}

/// Why a change of the profiles was not made. The window words it as NVDA does.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ProfileProblem {
    /// "A profile cannot have an empty name." / "You must choose a name for this profile."
    EmptyName,
    /// "That profile already exists. Please choose a different name."
    Exists,
    /// "Error creating profile - probably read only file system."
    CannotCreate,
    /// "Error renaming profile."
    CannotRename,
    /// "Error deleting profile."
    CannotDelete,
    /// "Error activating profile."
    CannotActivate,
    /// "Error saving configuration profile triggers - probably read only file system."
    CannotSaveTriggers,
    /// A problem a newer Auri knows and this reader does not.
    #[serde(other)]
    Other,
}

/// Result of every method of the profiles but `profiles.describe`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileOutcome {
    /// The profile's name as it was made or renamed (what the user typed,
    /// with what no file name can have replaced: NVDA's `filterFileName`),
    /// or the profile deleted: set once that was done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What went wrong; absent when everything was done. With a name, the
    /// profile was made, renamed or deleted all the same, and what came
    /// after could not be saved: its trigger, its file under its new name,
    /// the shortcuts of its command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<ProfileProblem>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_messages_of_the_profiles_read_what_an_older_or_a_newer_side_sends() {
        let d: ProfilesDescription = serde_json::from_value(json!({"profiles": [{"name": "Gedit"}], "later": 1})).unwrap();
        assert_eq!(d.profiles, [ProfileInfo { name: "Gedit".into(), ..Default::default() }]);
        assert!(!d.writable && !d.triggers_disabled && d.editing.is_none() && d.triggers.is_empty());
        let made: ProfileCreate = serde_json::from_value(json!({"name": "Say all"})).unwrap();
        assert_eq!(made.trigger, None);
        let off: ProfileActivate = serde_json::from_value(json!({})).unwrap();
        assert_eq!(off.name, None);
        let rows: ProfileTriggersSet = serde_json::from_value(json!({"triggers": [{"spec": "sayAll"}]})).unwrap();
        assert_eq!(rows.triggers, [TriggerInfo { spec: "sayAll".into(), profile: None }]);
        // Problems are kebab-case words; one this side does not know is still read.
        let o = ProfileOutcome { name: Some("Notes".into()), problem: Some(ProfileProblem::CannotSaveTriggers) };
        assert_eq!(serde_json::to_value(&o).unwrap(), json!({"name": "Notes", "problem": "cannot-save-triggers"}));
        assert_eq!(serde_json::to_value(ProfileOutcome::default()).unwrap(), json!({}));
        let later: ProfileOutcome = serde_json::from_value(json!({"problem": "out-of-space"})).unwrap();
        assert_eq!(later.problem, Some(ProfileProblem::Other));
        let words =
            [(ProfileProblem::EmptyName, "empty-name"), (ProfileProblem::Exists, "exists"), (ProfileProblem::CannotActivate, "cannot-activate")];
        for (problem, word) in words {
            assert_eq!(serde_json::to_value(problem).unwrap(), json!(word));
        }
    }
}
