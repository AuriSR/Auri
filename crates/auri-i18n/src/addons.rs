//! The words of the Add-ons window, of the question before an add-on is
//! installed, and of the window of an add-on's settings.
//!
//! NVDA's words where NVDA has them (its add-on store's list of installed
//! add-ons, "Add-on Installation", "Remove add-on"), in the Turkish of
//! NVDA's catalog, without the letters its keys are marked with. Orca's
//! for the commands that were left without a key. Auri's own for what
//! neither has: what an add-on asks to be allowed, and why one does not run.

use crate::catalog::get;
use crate::say;
use crate::Language;

/// What an add-on is doing, as the list says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddonState {
    Enabled,
    Disabled,
    Incompatible,
    /// It could not be started, or stopped working.
    Failed,
    /// Enabled, and no add-on runs.
    NotRunning,
}

/// A text of the windows of the add-ons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddonUi<'a> {
    MenuItem,
    Title,
    /// The name of the list.
    Installed,
    NoAddons,
    /// Auri was started with add-ons disabled.
    AllDisabled,
    /// Auri runs without its configuration, and so without add-ons.
    Unavailable,
    /// A row of the list.
    Row {
        name: &'a str,
        state: AddonState,
        version: &'a str,
    },
    State(AddonState),
    Enable,
    Disable,
    Remove,
    Help,
    Settings,
    InstallFromFile,
    /// The name of the details of the add-on chosen.
    Details,
    Status,
    Version,
    Author,
    /// Before what an add-on says of itself (NVDA's "Description:").
    Description,
    Homepage,
    Changes,
    Commands,
    IncompatibleReason,
    // Why an add-on does not run.
    NeedsNewerAuri {
        minimum: &'a str,
    },
    NeedsNewerInterface,
    TooOld,
    NoProgram {
        processor: &'a str,
    },
    DidNotStart {
        why: &'a str,
    },
    Stopped,
    // What an add-on asks to be allowed.
    NoPermissions,
    AsksFor,
    Permission(&'a str),
    // Installing.
    ChooseFile,
    FileKind,
    InstallTitle,
    InstallQuestion {
        name: &'a str,
        version: &'a str,
    },
    /// An add-on is a program.
    IsAProgram,
    Replaces {
        installed: &'a str,
    },
    ReplacesNewer {
        installed: &'a str,
    },
    CannotInstall,
    InstallFailed {
        why: &'a str,
    },
    /// Commands whose proposed keys other commands have.
    Unbound {
        commands: &'a str,
    },
    RemoveTitle,
    RemoveQuestion {
        name: &'a str,
    },
    RemoveFailed {
        why: &'a str,
    },
    NotChanged {
        why: &'a str,
    },
    NoHelp,
    SettingsTitle {
        name: &'a str,
    },
    SettingsNotSaved {
        why: &'a str,
    },
}

fn state(language: Language, state: AddonState) -> &'static str {
    let fixed = |text| get(language, text);
    match state {
        AddonState::Enabled => fixed("Enabled"),
        AddonState::Disabled => fixed("Disabled"),
        AddonState::Incompatible => fixed("Incompatible"),
        AddonState::Failed => fixed("Not working"),
        AddonState::NotRunning => fixed("Enabled, not running"),
    }
}

/// What the permission `name` of an add-on allows it, said after "It asks to be allowed to".
pub fn addon_permission(language: Language, name: &str) -> &'static str {
    let fixed = |text| get(language, text);
    match name {
        "screen" => fixed("read what is on the screen: what has the focus, the objects of the window and their text, and which window and application you are in"),
        "speech" => fixed("be told everything Auri says, and change how it is said"),
        "clipboard" => fixed("read and change the clipboard"),
        "commands" => fixed("run Auri's commands"),
        "control" => fixed("act on what is on the screen: activate objects, move the focus and the caret, write into text"),
        "keys" => fixed("be told what you type, press keys for you, and hold the keyboard"),
        "settings" => fixed("read and change Auri's settings"),
        _ => fixed("something this Auri does not know"),
    }
}

/// The words for `text` in `language`.
pub fn addon_ui(language: Language, text: AddonUi<'_>) -> String {
    use AddonUi::*;
    let fixed = |text: &'static str| get(language, text).to_string();
    match text {
        MenuItem => fixed("Add-ons..."),
        Title => fixed("Add-ons"),
        Installed => fixed("Installed add-ons"),
        NoAddons => fixed("No add-ons are installed"),
        AllDisabled => fixed("Note: Auri was started with add-ons disabled"),
        Unavailable => fixed("Add-ons are not available: Auri started in safe mode"),
        Row { name, state: s, version } => say!(language, "{name}, {state}, version {version}", name, state = state(language, s), version),
        State(s) => state(language, s).to_string(),
        Enable => fixed("Enable"),
        Disable => fixed("Disable"),
        Remove => fixed("Remove"),
        Help => fixed("Help"),
        Settings => fixed("Settings..."),
        InstallFromFile => fixed("Install from external source"),
        Details => fixed("Details"),
        Status => fixed("Status:"),
        Version => fixed("Installed version:"),
        Author => fixed("Author:"),
        Description => fixed("Description:"),
        Homepage => fixed("Homepage:"),
        Changes => fixed("Changes:"),
        Commands => fixed("Commands:"),
        IncompatibleReason => fixed("Incompatible Reason:"),
        NeedsNewerAuri { minimum } => say!(language, "This add-on needs Auri {minimum} or later.", minimum),
        NeedsNewerInterface => fixed("This add-on was made for a newer Auri. Update Auri to use it."),
        TooOld => fixed("An updated version of this add-on is required."),
        NoProgram { processor } => say!(language, "This add-on brings no program for this computer's processor ({processor}).", processor),
        DidNotStart { why } => say!(language, "The add-on could not be started: {why}", why),
        Stopped => fixed("The add-on stopped working. Enable it to start it again."),
        NoPermissions => fixed("It asks for no permission: it can speak, and add commands of its own."),
        AsksFor => fixed("It asks to be allowed to:"),
        Permission(name) => addon_permission(language, name).to_string(),
        ChooseFile => fixed("Choose Add-on Package File"),
        FileKind => fixed("Auri add-on package (*.auri-addon)"),
        InstallTitle => fixed("Add-on Installation"),
        InstallQuestion { name, version } => say!(language, "Are you sure you want to install this add-on?\nOnly install add-ons from trusted sources.\nAdd-on: {name} {version}", name, version),
        IsAProgram => fixed("An add-on is a program: it runs with your rights on this computer."),
        Replaces { installed } => say!(language, "Version {installed} is installed and will be replaced.", installed),
        ReplacesNewer { installed } => say!(language, "Version {installed} is installed, which is newer than this one. It will be replaced.", installed),
        CannotInstall => fixed("This add-on cannot be installed."),
        InstallFailed { why } => say!(language, "The add-on could not be installed.\n{why}", why),
        Unbound { commands } => say!(language, "Some commands were unbound due to conflicts: {commands}", commands),
        RemoveTitle => fixed("Remove add-on"),
        RemoveQuestion { name } => say!(language, "Are you sure you wish to remove the {name} add-on from Auri? This cannot be undone.", name),
        RemoveFailed { why } => say!(language, "The add-on could not be removed.\n{why}", why),
        NotChanged { why } => say!(language, "The add-on could not be changed.\n{why}", why),
        NoHelp => fixed("The add-on's documentation could not be shown."),
        SettingsTitle { name } => say!(language, "{name} settings", name),
        SettingsNotSaved { why } => say!(language, "The settings could not be saved.\n{why}", why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};

    #[test]
    fn the_words_of_the_add_ons_are_nvda_s_in_both_languages() {
        assert_eq!(addon_ui(English, AddonUi::InstallFromFile), "Install from external source");
        assert_eq!(addon_ui(Turkish, AddonUi::InstallFromFile), "Dış kaynaktan kur");
        assert_eq!(addon_ui(Turkish, AddonUi::InstallTitle), "Eklenti kurulumu");
        assert_eq!(addon_ui(Turkish, AddonUi::RemoveQuestion { name: "Saat" }), "Saat eklentisini Kaldırmak istediğinizden emin misiniz? Bu geri alınamaz.");
        let row = |language| addon_ui(language, AddonUi::Row { name: "Clock", state: AddonState::Disabled, version: "1.2" });
        assert_eq!((row(English), row(Turkish)), ("Clock, Disabled, version 1.2".into(), "Clock, Devre dışı, sürüm 1.2".into()));
        // Every state and every permission has words of its own in each language.
        for language in [English, Turkish] {
            let states = [AddonState::Enabled, AddonState::Disabled, AddonState::Incompatible, AddonState::Failed, AddonState::NotRunning];
            let mut words: Vec<&str> = states.iter().map(|s| state(language, *s)).collect();
            words.extend(["screen", "speech", "clipboard", "commands", "control", "keys", "settings", "other"].iter().map(|p| addon_permission(language, p)));
            let all = words.len();
            words.sort_unstable();
            words.dedup();
            assert_eq!(words.len(), all, "{language:?}");
        }
    }
}
