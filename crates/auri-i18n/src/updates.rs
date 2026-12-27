//! The words of updates: NVDA's, with those of its Turkish catalog where it has them.

use crate::Language::{self, English, Turkish};

/// A text of the windows and menu items of updates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateUi<'a> {
    MenuCheck,
    MenuPending,
    /// The title of what is told of an update.
    Title,
    Checking,
    CheckingTitle,
    /// GitHub could not be reached.
    CheckFailed,
    CheckFailedOf {
        why: &'a str,
    },
    Nothing,
    Available {
        version: &'a str,
    },
    /// Found, and the release has no file for this Auri.
    ByHand {
        version: &'a str,
    },
    /// Found by a check, and downloaded before.
    Downloaded {
        version: &'a str,
    },
    /// Downloaded just now.
    Ready {
        version: &'a str,
    },
    UpdateTo {
        version: &'a str,
    },
    DownloadAgain,
    Download,
    RemindLater,
    UpdateNow,
    Postpone,
    DownloadTitle,
    Connecting,
    Downloading,
    /// The network failed.
    DownloadFailed,
    DownloadFailedOf {
        why: &'a str,
    },
    Warning,
    /// Remote Access controls this computer.
    ControlledRemotely,
    InstallTitle,
    Installing,
    /// The administrator's password was asked for and not given.
    Refused,
    /// The desktop has no program that asks for the password. `program`: Auri's, with its path.
    NobodyAsks {
        program: &'a str,
    },
    NotInstalled {
        why: &'a str,
    },
    /// It is installed, and the new Auri did not start by itself.
    StartAgain {
        version: &'a str,
    },
}

pub fn update_ui(language: Language, text: UpdateUi<'_>) -> String {
    use UpdateUi::*;
    let in_ = |english: &str, turkish: &str| match language {
        English => english.to_string(),
        Turkish => turkish.to_string(),
    };
    match text {
        MenuCheck => in_("Check for update...", "Güncelleme kontrolü..."),
        MenuPending => in_("Install pending update", "Bekleyen güncellemeyi kur"),
        Title => in_("Auri Update", "Auri Güncellemesi"),
        Checking => in_("Checking for update", "Güncel sürüm denetleniyor"),
        CheckingTitle => in_("Checking for Update", "Güncel Sürüm Denetleniyor"),
        CheckFailed => in_(
            "Error checking for update.\nGitHub, where Auri's releases are, could not be reached. Check your internet connection and try again.",
            "Güncelleme kontrolü yapılırken hata oluştu.\nAuri'nin sürümlerinin bulunduğu GitHub'a ulaşılamadı. İnternet bağlantınızı kontrol edip yeniden deneyin.",
        ),
        CheckFailedOf { why } => in_("Error checking for update: {}", "Güncelleme kontrolü yapılırken hata oluştu: {}").replace("{}", why),
        Nothing => in_("No update available.", "Güncelleme mevcut değil."),
        Available { version } => in_("Auri version {} is available.", "Auri {} sürümü mevcut.").replace("{}", version),
        ByHand { version } => in_(
            "Auri version {} is available, but its release has no file for the way your Auri was installed. Download it yourself from this page: https://github.com/whoknowsla/Auri/releases",
            "Auri {} sürümü mevcut ama bu sürümde Auri'nizin kurulduğu yola uygun bir dosya yok. Şu sayfadan kendiniz indirin: https://github.com/whoknowsla/Auri/releases",
        )
        .replace("{}", version),
        Downloaded { version } => {
            in_("Auri version {} has been downloaded and is ready to be applied.", "Auri {} sürümü indirildi ve kurulmaya hazır.").replace("{}", version)
        }
        Ready { version } => in_("Auri version {} is ready to be applied.", "Auri {} sürümü kurulmaya hazır.").replace("{}", version),
        UpdateTo { version } => in_("Update to Auri {}", "Auri'yi {} sürümüne güncelle").replace("{}", version),
        DownloadAgain => in_("Re-download update", "Güncellemeyi yeniden indir"),
        Download => in_("Download update", "Güncellemeyi indir"),
        RemindLater => in_("Remind me later", "Daha sonra hatırlat"),
        UpdateNow => in_("Update now", "Şimdi güncelle"),
        Postpone => in_("Postpone update", "Güncellemeyi ertele"),
        DownloadTitle => in_("Downloading Update", "Güncelleme indiriliyor"),
        Connecting => in_("Connecting", "Bağlanılıyor"),
        Downloading => in_("Downloading", "İndiriliyor"),
        DownloadFailed => in_(
            "Error downloading update.\nCheck your internet connection and try again.",
            "Güncelleme indirilirken hata oluştu.\nİnternet bağlantınızı kontrol edip yeniden deneyin.",
        ),
        DownloadFailedOf { why } => in_("Error downloading update: {}", "Güncelleme indirilirken hata oluştu: {}").replace("{}", why),
        Warning => in_("Warning", "Uyarı"),
        ControlledRemotely => in_(
            "Updating Auri when connected to Remote Access as the controlled computer is not recommended. The currently active connection may not be continued during or after the update. Even if the connection is continued, you may be unable to give the administrator's password from the controlling computer. You should only proceed if you have physical access to the controlled computer.\n\nAre you sure you want to continue?",
            "Auri uzaktan erişime kontrol edilen bilgisayar olarak bağlıyken Auri'yi güncellemek önerilmez. Güncelleme sırasında veya güncellemeden sonra şu anki bağlantı devam ettirilemeyebilir. Bağlantı devam etse bile kontrol eden bilgisayardan yönetici parolasını veremeyebilirsiniz. Yalnızca kontrol edilen bilgisayara fiziksel erişiminiz varsa devam etmelisiniz.\n\nDevam etmek istediğinize emin misiniz?",
        ),
        InstallTitle => in_("Updating Auri", "Auri güncelleniyor"),
        Installing => in_(
            "Please wait while your previous installation of Auri is being updated.",
            "Auri'nin önceki kurulumu güncellenirken lütfen bekleyin.",
        ),
        Refused => in_(
            "The update was not installed, because the administrator's password was not given. It is still there: \"Install pending update\" in Auri's menu installs it.",
            "Yönetici parolası verilmediği için güncelleme kurulmadı. Güncelleme duruyor: Auri menüsündeki \"Bekleyen güncellemeyi kur\" ile kurabilirsiniz.",
        ),
        NobodyAsks { program } => in_(
            "The update was not installed. It needs the administrator's password, and this desktop has no program that asks for it. To install the update, type this command in a terminal: {} update install",
            "Güncelleme kurulmadı. Yönetici parolası gerekiyor ve bu masaüstünde parolayı soran bir program yok. Güncellemeyi kurmak için bir terminalde şu komutu yazın: {} update install",
        )
        .replace("{}", program),
        NotInstalled { why } => in_("The update could not be installed: {}", "Güncelleme kurulamadı: {}").replace("{}", why),
        StartAgain { version } => in_(
            "Auri {} is installed, but could not be started by itself. Exit Auri and start it again to use it.",
            "Auri {} kuruldu ama kendiliğinden başlatılamadı. Kullanmak için Auri'den çıkıp yeniden başlatın.",
        )
        .replace("{}", version),
    }
}
