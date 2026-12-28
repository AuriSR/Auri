//! What Auri says of NVDA's configuration profiles, in NVDA's words and its
//! Turkish catalog, with Auri where NVDA names itself.

use crate::catalog::get;
use crate::say;
use crate::Language;

/// Something Auri says of the configuration profiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileMessage<'a> {
    /// The command that toggles the triggers disabled them.
    TriggersDisabled,
    TriggersEnabled,
    /// The profile edited (`None`: the normal configuration), as the command that reports it says it.
    Active(Option<&'a str>),
    /// The command of a profile, while an Auri window has the focus.
    Suspended,
    Activated(&'a str),
    Deactivated(&'a str),
    /// The settings window shows the settings of this profile now (`None`: of the normal configuration).
    Editing(Option<&'a str>),
}

/// The words for the normal configuration where a profile's name would be:
/// in the title of the settings window, and when it is edited.
pub fn normal_configuration(language: Language) -> &'static str {
    let fixed = |text| get(language, text);
    fixed("normal configuration")
}

/// The words for `message` in `language`.
pub fn profile_text(language: Language, message: &ProfileMessage<'_>) -> String {
    use ProfileMessage::*;
    let fixed = |text: &'static str| get(language, text).to_string();
    match *message {
        TriggersDisabled => fixed("Configuration profile triggers disabled"),
        TriggersEnabled => fixed("Configuration profile triggers enabled"),
        Active(None) => fixed("normal configuration profile active"),
        Active(Some(name)) => say!(language, "{name} configuration profile active", name),
        Suspended => fixed("Can't change the active profile while an Auri dialog is open"),
        Activated(profile) => say!(language, "{profile} profile activated", profile),
        Deactivated(profile) => say!(language, "{profile} profile deactivated", profile),
        Editing(profile) => {
            let profile = profile.unwrap_or(normal_configuration(language));
            say!(language, "Editing profile {profile}", profile)
        }
    }
}

/// The description of the command that activates or deactivates the
/// profile `profile`, as the window of input gestures lists it under
/// "Configuration profiles".
pub fn profile_command_description(language: Language, profile: &str) -> String {
    say!(language, "Activates or deactivates the {profile} configuration profile", profile)
}

/// A text of the windows of the configuration profiles: NVDA's
/// Configuration Profiles dialog, its New Profile, Rename Profile and
/// Profile Triggers dialogs, and the item of the menu that opens them.
/// NVDA's labels, without the letters its keys of the dialog are marked
/// with, as in Auri's other windows of NVDA's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileUi<'a> {
    MenuItem,
    Title,
    /// A row of the list: the profile (`None`: the normal configuration)
    /// with its states, in NVDA's order.
    Row {
        name: Option<&'a str>,
        editing: bool,
        manual: bool,
        triggered: bool,
    },
    ManualActivate,
    ManualDeactivate,
    New,
    Rename,
    Delete,
    Triggers,
    DisableTriggers,
    ActivateError,
    DeleteTitle,
    DeleteQuestion {
        name: &'a str,
    },
    DeleteError,
    RenameTitle,
    NewName,
    /// Rename with an empty name.
    EmptyName,
    Exists,
    RenameError,
    NewTitle,
    ProfileName,
    UseFor,
    ManualActivation,
    CurrentApplication {
        application: &'a str,
    },
    SayAll,
    WarningTitle,
    /// The trigger chosen for a new profile has a profile already.
    TriggerTaken,
    /// New with an empty name.
    MustChooseName,
    CreateError,
    SaveTriggersError,
    ManualActivationTitle,
    ManualActivationQuestion,
    TriggersTitle,
    TriggersList,
    Profile,
    /// A trigger of another application than the current one.
    ApplicationTrigger {
        application: &'a str,
    },
}

/// The words for `text` in `language`.
pub fn profile_ui(language: Language, text: ProfileUi<'_>) -> String {
    use ProfileUi::*;
    let fixed = |text: &'static str| get(language, text).to_string();
    match text {
        MenuItem => fixed("Configuration profiles..."),
        Title => fixed("Configuration Profiles"),
        Row { name, editing, manual, triggered } => {
            let shown = name.map_or_else(|| fixed("(normal configuration)"), str::to_string);
            // The normal configuration is only ever edited.
            let states: Vec<String> = [
                (editing, fixed("editing")),
                (manual && name.is_some(), fixed("manual")),
                (triggered && name.is_some(), fixed("triggered")),
            ]
            .into_iter()
            .filter_map(|(on, word)| on.then_some(word))
            .collect();
            if states.is_empty() {
                shown
            } else {
                format!("{shown} ({})", states.join(", "))
            }
        }
        ManualActivate => fixed("Manual activate"),
        ManualDeactivate => fixed("Manual deactivate"),
        New => fixed("New"),
        Rename => fixed("Rename"),
        Delete => fixed("Delete"),
        Triggers => fixed("Triggers..."),
        DisableTriggers => fixed("Temporarily disable all triggers"),
        ActivateError => fixed("Error activating profile."),
        DeleteTitle => fixed("Confirm Deletion"),
        DeleteQuestion { name } => say!(language, "The profile {name} will be permanently deleted. This action cannot be undone.", name),
        DeleteError => fixed("Error deleting profile."),
        RenameTitle => fixed("Rename Profile"),
        NewName => fixed("New name:"),
        EmptyName => fixed("A profile cannot have an empty name."),
        Exists => fixed("That profile already exists. Please choose a different name."),
        RenameError => fixed("Error renaming profile."),
        NewTitle => fixed("New Profile"),
        ProfileName => fixed("Profile name:"),
        UseFor => fixed("Use this profile for:"),
        ManualActivation => fixed("Manual activation"),
        CurrentApplication { application } => say!(language, "Current application ({application})", application),
        SayAll => fixed("Say all"),
        WarningTitle => fixed("Warning"),
        TriggerTaken => fixed("This trigger is already associated with another profile. If you continue, it will be removed from that profile and associated with this one.\nAre you sure you want to continue?"),
        MustChooseName => fixed("You must choose a name for this profile."),
        CreateError => fixed("Error creating profile - probably read only file system."),
        SaveTriggersError => fixed("Error saving configuration profile triggers - probably read only file system."),
        ManualActivationTitle => fixed("Manual Activation"),
        ManualActivationQuestion => fixed("To edit this profile, you will need to manually activate it. Once you have finished editing, you will need to manually deactivate it to resume normal usage.\nDo you wish to manually activate it now?"),
        TriggersTitle => fixed("Profile Triggers"),
        TriggersList => fixed("Triggers"),
        Profile => fixed("Profile"),
        ApplicationTrigger { application } => say!(language, "{application} application", application),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};

    #[test]
    fn the_windows_of_the_profiles_have_nvdas_words_in_both_languages() {
        use ProfileUi::*;
        let both = |text: ProfileUi<'_>| (profile_ui(English, text), profile_ui(Turkish, text));
        let pair = |en: &str, tr: &str| (en.to_string(), tr.to_string());
        let row = |name: Option<&'static str>, editing: bool, manual: bool, triggered: bool| Row { name, editing, manual, triggered };
        // NVDA's rows: the states in its order, the normal configuration only ever edited.
        assert_eq!(both(row(None, false, false, false)), pair("(normal configuration)", "(normal konfigürasyon)"));
        assert_eq!(both(row(None, true, true, true)), pair("(normal configuration) (editing)", "(normal konfigürasyon) (düzenleniyor)"));
        assert_eq!(both(row(Some("Notepad"), true, false, true)), pair("Notepad (editing, triggered)", "Notepad (düzenleniyor, tetiklendi)"));
        assert_eq!(both(row(Some("Work"), true, true, false)), pair("Work (editing, manual)", "Work (düzenleniyor, manuel)"));
        assert_eq!(both(row(Some("Notepad"), false, false, true)), pair("Notepad (triggered)", "Notepad (tetiklendi)"));
        assert_eq!(both(row(Some("Plain"), false, false, false)), pair("Plain", "Plain"));
        let all: &[(ProfileUi<'_>, &str, &str)] = &[
            (MenuItem, "Configuration profiles...", "Konfigürasyon profilleri..."),
            (Title, "Configuration Profiles", "Konfigürasyon Profilleri"),
            (ManualActivate, "Manual activate", "Manuel etkinleştir"),
            (ManualDeactivate, "Manual deactivate", "Manuel devre dışı bırak"),
            (New, "New", "Yeni"),
            (Rename, "Rename", "Yeniden Adlandır"),
            (Delete, "Delete", "Sil"),
            (Triggers, "Triggers...", "Tetikleyiciler..."),
            (DisableTriggers, "Temporarily disable all triggers", "Tüm tetikleyicileri geçici olarak devre dışı bırak"),
            (ActivateError, "Error activating profile.", "Konfigürasyon profili etkinleştirme hatası."),
            (DeleteTitle, "Confirm Deletion", "Silmeyi onaylayın"),
            (
                DeleteQuestion { name: "Gedit" },
                "The profile Gedit will be permanently deleted. This action cannot be undone.",
                "Gedit profili kalıcı olarak silinecektir. Bu eylem geri alınamaz.",
            ),
            (DeleteError, "Error deleting profile.", "Profil silme hatası."),
            (RenameTitle, "Rename Profile", "Profili Yeniden Adlandır"),
            (NewName, "New name:", "Yeni ad:"),
            (EmptyName, "A profile cannot have an empty name.", "Bir profilin adı boş olamaz."),
            (Exists, "That profile already exists. Please choose a different name.", "Bu profil zaten var. Farklı bir ad seçin."),
            (RenameError, "Error renaming profile.", "Profil yeniden adlandırma hatası."),
            (NewTitle, "New Profile", "Yeni Profil"),
            (ProfileName, "Profile name:", "Profil adı:"),
            (UseFor, "Use this profile for:", "Bu profili şunun için kullan:"),
            (ManualActivation, "Manual activation", "Manuel etkinleştirme"),
            (CurrentApplication { application: "gedit" }, "Current application (gedit)", "Aktif uygulama (gedit)"),
            (SayAll, "Say all", "Tümünü oku"),
            (WarningTitle, "Warning", "Uyarı"),
            (MustChooseName, "You must choose a name for this profile.", "Bu profil için bir ad seçmelisiniz."),
            (
                CreateError,
                "Error creating profile - probably read only file system.",
                "Profil oluşturma hatası  - muhtemelen salt okunur dosya sistemi.",
            ),
            (
                SaveTriggersError,
                "Error saving configuration profile triggers - probably read only file system.",
                "Konfigürasyon profili tetikleyicisi kaydetme hatası - muhtemelen salt okunur dosya sistemi.",
            ),
            (ManualActivationTitle, "Manual Activation", "Manuel Etkinleştirme"),
            (TriggersTitle, "Profile Triggers", "Profil Tetikleyicileri"),
            (TriggersList, "Triggers", "Tetikleyiciler"),
            (Profile, "Profile", "Profil"),
            (ApplicationTrigger { application: "pluma" }, "pluma application", "pluma uygulaması"),
        ];
        for (text, en, tr) in all {
            assert_eq!(both(*text), pair(en, tr), "{text:?}");
        }
        // The questions keep the line NVDA breaks them at, and its Turkish its space before it.
        assert!(profile_ui(English, TriggerTaken).contains("this one.\nAre you sure"));
        assert!(profile_ui(Turkish, TriggerTaken).contains("kaydedilir. \nDevam etmek"));
        assert!(profile_ui(English, ManualActivationQuestion).ends_with("usage.\nDo you wish to manually activate it now?"));
        assert!(profile_ui(Turkish, ManualActivationQuestion).ends_with("bırakmalısınız. \nŞimdi manuel olarak etkinleştirmek ister misiniz?"));
    }

    #[test]
    fn the_profiles_are_spoken_of_in_nvdas_words_in_both_languages() {
        use ProfileMessage::*;
        let both = |message: ProfileMessage<'_>| (profile_text(English, &message), profile_text(Turkish, &message));
        let pair = |en: &str, tr: &str| (en.to_string(), tr.to_string());
        assert_eq!(both(TriggersDisabled), pair("Configuration profile triggers disabled", "Konfigürasyon Profilleri tetikleyicisi devre dışı"));
        assert_eq!(both(TriggersEnabled), pair("Configuration profile triggers enabled", "Konfigürasyon Profilleri tetikleyicisi etkin"));
        assert_eq!(both(Active(None)), pair("normal configuration profile active", "normal konfigürasyon profili etkin"));
        assert_eq!(both(Active(Some("Gedit"))), pair("Gedit configuration profile active", "Gedit konfigürasyon profili etkin"));
        assert_eq!(
            both(Suspended),
            pair(
                "Can't change the active profile while an Auri dialog is open",
                "Bir Auri iletişim kutusu açıkken etkin konfigürasyon profili değiştirilemez"
            )
        );
        assert_eq!(both(Activated("Say all")), pair("Say all profile activated", "Say all profili etkin"));
        assert_eq!(both(Deactivated("Say all")), pair("Say all profile deactivated", "Say all profili devre dışı"));
        assert_eq!(both(Editing(Some("Gedit"))), pair("Editing profile Gedit", "Gedit profili düzenleniyor"));
        assert_eq!(both(Editing(None)), pair("Editing profile normal configuration", "normal konfigürasyon profili düzenleniyor"));
        assert_eq!(
            (profile_command_description(English, "Gedit"), profile_command_description(Turkish, "Gedit")),
            pair("Activates or deactivates the Gedit configuration profile", "Gedit konfigürasyon profilini Etkinleştirir veya devre dışı bırakır")
        );
        assert_eq!((normal_configuration(English), normal_configuration(Turkish)), ("normal configuration", "normal konfigürasyon"));
    }
}
