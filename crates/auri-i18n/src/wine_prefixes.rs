//! The words of the window of the Wine prefixes (Tools in Auri's menu).

use crate::Language::{self, English, Turkish};

/// A text of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WineUi<'a> {
    MenuItem,
    Title,
    /// What a prefix that is set up gives, said above the list.
    About,
    /// The name of the list.
    Prefixes,
    Nothing,
    /// A row of the list.
    Row {
        name: &'a str,
        launcher: &'a str,
        set_up: bool,
        path: &'a str,
    },
    /// The check box: Auri's client library is put in the prefix.
    Client,
    SetUp,
    Remove,
    /// Another prefix than those listed, chosen by its folder.
    Another,
    Refresh,
    ChooseWine {
        name: &'a str,
    },
    NoPrefix {
        path: &'a str,
    },
    Working,
    Done {
        name: &'a str,
    },
    Removed {
        name: &'a str,
    },
    InUse {
        name: &'a str,
    },
    NotDone {
        why: &'a str,
    },
}

pub fn wine_ui(language: Language, text: WineUi<'_>) -> String {
    use WineUi::*;
    let in_ = |english: &str, turkish: &str| match language {
        English => english.to_string(),
        Turkish => turkish.to_string(),
    };
    match text {
        MenuItem => in_("Wine prefixes...", "Wine önekleri..."),
        Title => in_("Wine prefixes", "Wine önekleri"),
        About => in_(
            "Auri reads the programs of the system's Wine by itself. A prefix of a launcher's own Wine is read once Auri is set up in it.",
            "Auri, sistemdeki Wine'ın programlarını kendiliğinden okur. Kendi Wine'ını kullanan bir başlatıcının öneki, Auri ona kurulduktan sonra okunur.",
        ),
        Prefixes => in_("Prefixes", "Önekler"),
        Nothing => in_("No Wine prefix was found.", "Wine öneki bulunamadı."),
        Row { name, launcher, set_up, path } => {
            let state = if set_up { in_("set up", "kurulu") } else { in_("not set up", "kurulu değil") };
            format!("{name}, {launcher}, {state}, {path}")
        }
        Client => in_(
            "_Put in the library for programs that speak through NVDA but do not bring it",
            "NVDA ile konuşan ama _kitaplığını getirmeyen programlar için kitaplığı ekle",
        ),
        SetUp => in_("_Set up", "K_ur"),
        Remove => in_("_Remove", "Kal_dır"),
        Another => in_("_Another prefix...", "_Başka bir önek..."),
        Refresh => in_("Re_fresh", "_Yenile"),
        ChooseWine { name } => in_("The wine program of {}", "{} için wine programı").replace("{}", name),
        NoPrefix { path } => in_("There is no Wine prefix in {}.", "{} içinde Wine öneki yok.").replace("{}", path),
        Working => in_("Please wait", "Lütfen bekleyin"),
        Done { name } => in_("Auri is set up in {}.", "Auri şuna kuruldu: {}.").replace("{}", name),
        Removed { name } => in_("Auri was removed from {}.", "Auri şuradan kaldırıldı: {}.").replace("{}", name),
        InUse { name } => in_("Programs run in {}. Close them first.", "{} içinde programlar çalışıyor. Önce onları kapatın.").replace("{}", name),
        NotDone { why } => in_("It could not be done: {}", "Yapılamadı: {}").replace("{}", why),
    }
}
