//! The words of the Add-ons window, of the question before an add-on is
//! installed, and of the window of an add-on's settings.
//!
//! NVDA's words where NVDA has them (its add-on store's list of installed
//! add-ons, "Add-on Installation", "Remove add-on"), in the Turkish of
//! NVDA's catalog, without the letters its keys are marked with. Orca's
//! for the commands that were left without a key. Auri's own for what
//! neither has: what an add-on asks to be allowed, and why one does not run.

use crate::Language::{self, English, Turkish};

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
    match (state, language) {
        (AddonState::Enabled, English) => "Enabled",
        (AddonState::Enabled, Turkish) => "Etkin",
        (AddonState::Disabled, English) => "Disabled",
        (AddonState::Disabled, Turkish) => "Devre dışı",
        (AddonState::Incompatible, English) => "Incompatible",
        (AddonState::Incompatible, Turkish) => "Uyumsuz",
        (AddonState::Failed, English) => "Not working",
        (AddonState::Failed, Turkish) => "Çalışmıyor",
        (AddonState::NotRunning, English) => "Enabled, not running",
        (AddonState::NotRunning, Turkish) => "Etkin, çalıştırılmıyor",
    }
}

/// What the permission `name` of an add-on allows it, said after "It asks to be allowed to".
pub fn addon_permission(language: Language, name: &str) -> &'static str {
    match (name, language) {
        ("screen", English) => "read what is on the screen: what has the focus, the objects of the window and their text, and which window and application you are in",
        ("screen", Turkish) => "ekrandakileri okumak: odağın nerede olduğu, penceredeki nesneler ve metinleri, hangi pencerede ve uygulamada bulunduğunuz",
        ("speech", English) => "be told everything Auri says, and change how it is said",
        ("speech", Turkish) => "Auri'nin söylediği her şeyi öğrenmek ve nasıl söylendiğini değiştirmek",
        ("clipboard", English) => "read and change the clipboard",
        ("clipboard", Turkish) => "panoyu okumak ve değiştirmek",
        ("commands", English) => "run Auri's commands",
        ("commands", Turkish) => "Auri komutlarını çalıştırmak",
        ("control", English) => "act on what is on the screen: activate objects, move the focus and the caret, write into text",
        ("control", Turkish) => "ekrandakiler üzerinde işlem yapmak: nesneleri etkinleştirmek, odağı ve düzenleme imlecini taşımak, metne yazmak",
        ("keys", English) => "be told what you type, press keys for you, and hold the keyboard",
        ("keys", Turkish) => "yazdıklarınızı öğrenmek, sizin yerinize tuşlara basmak ve klavyeyi tutmak",
        ("settings", English) => "read and change Auri's settings",
        ("settings", Turkish) => "Auri ayarlarını okumak ve değiştirmek",
        (_, English) => "something this Auri does not know",
        (_, Turkish) => "bu Auri'nin bilmediği bir şey",
    }
}

/// The words for `text` in `language`.
pub fn addon_ui(language: Language, text: AddonUi<'_>) -> String {
    use AddonUi::*;
    let fixed = |en: &str, tr: &str| match language {
        English => en.to_string(),
        Turkish => tr.to_string(),
    };
    match text {
        MenuItem => fixed("Add-ons...", "Eklentiler..."),
        Title => fixed("Add-ons", "Eklentiler"),
        Installed => fixed("Installed add-ons", "Kurulu eklentiler"),
        NoAddons => fixed("No add-ons are installed", "Kurulu eklenti yok"),
        AllDisabled => fixed("Note: Auri was started with add-ons disabled", "Uyarı: Auri eklentiler devre dışı bırakılarak başlatıldı"),
        Unavailable => fixed("Add-ons are not available: Auri started in safe mode", "Eklentiler kullanılamıyor: Auri güvenli kipte başladı"),
        Row { name, state: s, version } => match language {
            English => format!("{name}, {}, version {version}", state(language, s)),
            Turkish => format!("{name}, {}, sürüm {version}", state(language, s)),
        },
        State(s) => state(language, s).to_string(),
        Enable => fixed("Enable", "Etkinleştir"),
        Disable => fixed("Disable", "Devre dışı bırak"),
        Remove => fixed("Remove", "Kaldır"),
        Help => fixed("Help", "Yardım"),
        Settings => fixed("Settings...", "Ayarlar..."),
        InstallFromFile => fixed("Install from external source", "Dış kaynaktan kur"),
        Details => fixed("Details", "Ayrıntılar"),
        Status => fixed("Status:", "Durum:"),
        Version => fixed("Installed version:", "Kurulu versiyon:"),
        Author => fixed("Author:", "Yazar:"),
        Description => fixed("Description:", "Açıklama:"),
        Homepage => fixed("Homepage:", "Ana sayfa:"),
        Changes => fixed("Changes:", "Değişiklikler:"),
        Commands => fixed("Commands:", "Komutlar:"),
        IncompatibleReason => fixed("Incompatible Reason:", "Uyumsuzluk nedeni:"),
        NeedsNewerAuri { minimum } => match language {
            English => format!("This add-on needs Auri {minimum} or later."),
            Turkish => format!("Bu eklenti Auri {minimum} veya üzeri bir sürüm gerektiriyor."),
        },
        NeedsNewerInterface => fixed(
            "This add-on was made for a newer Auri. Update Auri to use it.",
            "Bu eklenti daha yeni bir Auri için yapılmış. Kullanmak için Auri'yi güncelleyin.",
        ),
        TooOld => fixed("An updated version of this add-on is required.", "Eklentinin güncel bir sürümü gerekiyor."),
        NoProgram { processor } => match language {
            English => format!("This add-on brings no program for this computer's processor ({processor})."),
            Turkish => format!("Bu eklentide bu bilgisayarın işlemcisi ({processor}) için program yok."),
        },
        DidNotStart { why } => match language {
            English => format!("The add-on could not be started: {why}"),
            Turkish => format!("Eklenti başlatılamadı: {why}"),
        },
        Stopped => fixed(
            "The add-on stopped working. Enable it to start it again.",
            "Eklenti çalışmayı durdurdu. Yeniden başlatmak için etkinleştirin.",
        ),
        NoPermissions => fixed(
            "It asks for no permission: it can speak, and add commands of its own.",
            "İzin istemiyor: konuşabilir ve kendi komutlarını ekleyebilir.",
        ),
        AsksFor => fixed("It asks to be allowed to:", "Şunlar için izin istiyor:"),
        Permission(name) => addon_permission(language, name).to_string(),
        ChooseFile => fixed("Choose Add-on Package File", "Eklenti Paketi Dosyasını Seçin"),
        FileKind => fixed("Auri add-on package (*.auri-addon)", "Auri eklenti paketi (*.auri-addon)"),
        InstallTitle => fixed("Add-on Installation", "Eklenti kurulumu"),
        InstallQuestion { name, version } => match language {
            English => {
                format!("Are you sure you want to install this add-on?\nOnly install add-ons from trusted sources.\nAdd-on: {name} {version}")
            }
            Turkish => format!(
                "Bu eklentiyi kurmak istediğinize emin misiniz? Yalnızca güvenilir kaynaklardan temin ettiğiniz eklentileri kurmanızı öneririz.\nEklenti: {name} {version}"
            ),
        },
        IsAProgram => fixed(
            "An add-on is a program: it runs with your rights on this computer.",
            "Eklenti bir programdır: bu bilgisayarda sizin yetkilerinizle çalışır.",
        ),
        Replaces { installed } => match language {
            English => format!("Version {installed} is installed and will be replaced."),
            Turkish => format!("Kurulu olan {installed} sürümünün yerini alacak."),
        },
        ReplacesNewer { installed } => match language {
            English => format!("Version {installed} is installed, which is newer than this one. It will be replaced."),
            Turkish => format!("Kurulu olan {installed} sürümü bundan daha yeni. Yerini bu sürüm alacak."),
        },
        CannotInstall => fixed("This add-on cannot be installed.", "Bu eklenti kurulamaz."),
        InstallFailed { why } => match language {
            English => format!("The add-on could not be installed.\n{why}"),
            Turkish => format!("Eklenti kurulamadı.\n{why}"),
        },
        Unbound { commands } => match language {
            English => format!("Some commands were unbound due to conflicts: {commands}"),
            Turkish => format!("Bazı komutlar, çakışmalar nedeniyle bağlanmadı: {commands}"),
        },
        RemoveTitle => fixed("Remove add-on", "Eklentiyi kaldır"),
        RemoveQuestion { name } => match language {
            English => format!("Are you sure you wish to remove the {name} add-on from Auri? This cannot be undone."),
            Turkish => format!("{name} eklentisini Kaldırmak istediğinizden emin misiniz? Bu geri alınamaz."),
        },
        RemoveFailed { why } => match language {
            English => format!("The add-on could not be removed.\n{why}"),
            Turkish => format!("Eklenti kaldırılamadı.\n{why}"),
        },
        NotChanged { why } => match language {
            English => format!("The add-on could not be changed.\n{why}"),
            Turkish => format!("Eklenti değiştirilemedi.\n{why}"),
        },
        NoHelp => fixed("The add-on's documentation could not be shown.", "Eklentinin belgeleri gösterilemedi."),
        SettingsTitle { name } => match language {
            English => format!("{name} settings"),
            Turkish => format!("{name} ayarları"),
        },
        SettingsNotSaved { why } => match language {
            English => format!("The settings could not be saved.\n{why}"),
            Turkish => format!("Ayarlar kaydedilemedi.\n{why}"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
