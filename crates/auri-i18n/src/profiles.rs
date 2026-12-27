//! What Auri says of NVDA's configuration profiles, in NVDA's words and its
//! Turkish catalog, with Auri where NVDA names itself.

use crate::Language::{self, English, Turkish};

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
    match language {
        English => "normal configuration",
        Turkish => "normal konfigürasyon",
    }
}

/// The words for `message` in `language`.
pub fn profile_text(language: Language, message: &ProfileMessage<'_>) -> String {
    use ProfileMessage::*;
    let fixed = |en: &str, tr: &str| match language {
        English => en.to_string(),
        Turkish => tr.to_string(),
    };
    match *message {
        TriggersDisabled => fixed("Configuration profile triggers disabled", "Konfigürasyon Profilleri tetikleyicisi devre dışı"),
        TriggersEnabled => fixed("Configuration profile triggers enabled", "Konfigürasyon Profilleri tetikleyicisi etkin"),
        Active(None) => fixed("normal configuration profile active", "normal konfigürasyon profili etkin"),
        Active(Some(name)) => match language {
            English => format!("{name} configuration profile active"),
            Turkish => format!("{name} konfigürasyon profili etkin"),
        },
        Suspended => fixed(
            "Can't change the active profile while an Auri dialog is open",
            "Bir Auri iletişim kutusu açıkken etkin konfigürasyon profili değiştirilemez",
        ),
        Activated(profile) => match language {
            English => format!("{profile} profile activated"),
            Turkish => format!("{profile} profili etkin"),
        },
        Deactivated(profile) => match language {
            English => format!("{profile} profile deactivated"),
            Turkish => format!("{profile} profili devre dışı"),
        },
        Editing(profile) => {
            let profile = profile.unwrap_or(normal_configuration(language));
            match language {
                English => format!("Editing profile {profile}"),
                Turkish => format!("{profile} profili düzenleniyor"),
            }
        }
    }
}

/// The description of the command that activates or deactivates the
/// profile `profile`, as the window of input gestures lists it under
/// "Configuration profiles".
pub fn profile_command_description(language: Language, profile: &str) -> String {
    match language {
        English => format!("Activates or deactivates the {profile} configuration profile"),
        Turkish => format!("{profile} konfigürasyon profilini Etkinleştirir veya devre dışı bırakır"),
    }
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
    let fixed = |en: &str, tr: &str| match language {
        English => en.to_string(),
        Turkish => tr.to_string(),
    };
    match text {
        MenuItem => fixed("Configuration profiles...", "Konfigürasyon profilleri..."),
        Title => fixed("Configuration Profiles", "Konfigürasyon Profilleri"),
        Row { name, editing, manual, triggered } => {
            let shown = name.map_or_else(|| fixed("(normal configuration)", "(normal konfigürasyon)"), str::to_string);
            // The normal configuration is only ever edited.
            let states: Vec<String> = [
                (editing, fixed("editing", "düzenleniyor")),
                (manual && name.is_some(), fixed("manual", "manuel")),
                (triggered && name.is_some(), fixed("triggered", "tetiklendi")),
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
        ManualActivate => fixed("Manual activate", "Manuel etkinleştir"),
        ManualDeactivate => fixed("Manual deactivate", "Manuel devre dışı bırak"),
        New => fixed("New", "Yeni"),
        Rename => fixed("Rename", "Yeniden Adlandır"),
        Delete => fixed("Delete", "Sil"),
        Triggers => fixed("Triggers...", "Tetikleyiciler..."),
        DisableTriggers => fixed("Temporarily disable all triggers", "Tüm tetikleyicileri geçici olarak devre dışı bırak"),
        ActivateError => fixed("Error activating profile.", "Konfigürasyon profili etkinleştirme hatası."),
        DeleteTitle => fixed("Confirm Deletion", "Silmeyi onaylayın"),
        DeleteQuestion { name } => match language {
            English => format!("The profile {name} will be permanently deleted. This action cannot be undone."),
            Turkish => format!("{name} profili kalıcı olarak silinecektir. Bu eylem geri alınamaz."),
        },
        DeleteError => fixed("Error deleting profile.", "Profil silme hatası."),
        RenameTitle => fixed("Rename Profile", "Profili Yeniden Adlandır"),
        NewName => fixed("New name:", "Yeni ad:"),
        EmptyName => fixed("A profile cannot have an empty name.", "Bir profilin adı boş olamaz."),
        Exists => fixed("That profile already exists. Please choose a different name.", "Bu profil zaten var. Farklı bir ad seçin."),
        RenameError => fixed("Error renaming profile.", "Profil yeniden adlandırma hatası."),
        NewTitle => fixed("New Profile", "Yeni Profil"),
        ProfileName => fixed("Profile name:", "Profil adı:"),
        UseFor => fixed("Use this profile for:", "Bu profili şunun için kullan:"),
        ManualActivation => fixed("Manual activation", "Manuel etkinleştirme"),
        CurrentApplication { application } => match language {
            English => format!("Current application ({application})"),
            Turkish => format!("Aktif uygulama ({application})"),
        },
        SayAll => fixed("Say all", "Tümünü oku"),
        WarningTitle => fixed("Warning", "Uyarı"),
        TriggerTaken => fixed(
            "This trigger is already associated with another profile. If you continue, it will be removed from that profile and associated with this one.\nAre you sure you want to continue?",
            "Bu tetikleyici başka bir profil ile ilişkili. Devam ederseniz, eskisi silinir ve yeni ilişki kaydedilir. \nDevam etmek istediğinizden emin misiniz?",
        ),
        MustChooseName => fixed("You must choose a name for this profile.", "Bu profil için bir ad seçmelisiniz."),
        CreateError => fixed("Error creating profile - probably read only file system.", "Profil oluşturma hatası  - muhtemelen salt okunur dosya sistemi."),
        SaveTriggersError => fixed(
            "Error saving configuration profile triggers - probably read only file system.",
            "Konfigürasyon profili tetikleyicisi kaydetme hatası - muhtemelen salt okunur dosya sistemi.",
        ),
        ManualActivationTitle => fixed("Manual Activation", "Manuel Etkinleştirme"),
        ManualActivationQuestion => fixed(
            "To edit this profile, you will need to manually activate it. Once you have finished editing, you will need to manually deactivate it to resume normal usage.\nDo you wish to manually activate it now?",
            "Bu profili düzenlemek için, manuel olarak etkinleştirmeniz gerekir. Düzenlemeyi bitirdikten sonra, normal kullanıma devam etmek için manuel olarak devre dışı bırakmalısınız. \nŞimdi manuel olarak etkinleştirmek ister misiniz?",
        ),
        TriggersTitle => fixed("Profile Triggers", "Profil Tetikleyicileri"),
        TriggersList => fixed("Triggers", "Tetikleyiciler"),
        Profile => fixed("Profile", "Profil"),
        ApplicationTrigger { application } => match language {
            English => format!("{application} application"),
            Turkish => format!("{application} uygulaması"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
