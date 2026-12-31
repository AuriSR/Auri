//! The words of updates: NVDA's, with those of its Turkish catalog where it has them.

use crate::catalog::get;
use crate::say;
use crate::Language;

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
    /// The label of the text that says what is new in it. That text is in English, which its translations say.
    Changes,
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
    let in_ = |text: &'static str| get(language, text).to_string();
    match text {
        MenuCheck => in_("Check for update..."),
        MenuPending => in_("Install pending update"),
        Title => in_("Auri Update"),
        Checking => in_("Checking for update"),
        CheckingTitle => in_("Checking for Update"),
        CheckFailed => in_("Error checking for update.\nGitHub, where Auri's releases are, could not be reached. Check your internet connection and try again."),
        CheckFailedOf { why } => say!(language, "Error checking for update: {why}", why),
        Nothing => in_("No update available."),
        Available { version } => say!(language, "Auri version {version} is available.", version),
        ByHand { version } => say!(language, "Auri version {version} is available, but its release has no file for the way your Auri was installed. Download it yourself from this page: https://github.com/whoknowsla/Auri/releases", version),
        Changes => in_("What's new:"),
        Downloaded { version } => {
            say!(language, "Auri version {version} has been downloaded and is ready to be applied.", version)
        }
        Ready { version } => say!(language, "Auri version {version} is ready to be applied.", version),
        UpdateTo { version } => say!(language, "Update to Auri {version}", version),
        DownloadAgain => in_("Re-download update"),
        Download => in_("Download update"),
        RemindLater => in_("Remind me later"),
        UpdateNow => in_("Update now"),
        Postpone => in_("Postpone update"),
        DownloadTitle => in_("Downloading Update"),
        Connecting => in_("Connecting"),
        Downloading => in_("Downloading"),
        DownloadFailed => in_("Error downloading update.\nCheck your internet connection and try again."),
        DownloadFailedOf { why } => say!(language, "Error downloading update: {why}", why),
        Warning => in_("Warning"),
        ControlledRemotely => in_("Updating Auri when connected to Remote Access as the controlled computer is not recommended. The currently active connection may not be continued during or after the update. Even if the connection is continued, you may be unable to give the administrator's password from the controlling computer. You should only proceed if you have physical access to the controlled computer.\n\nAre you sure you want to continue?"),
        InstallTitle => in_("Updating Auri"),
        Installing => in_("Please wait while your previous installation of Auri is being updated."),
        Refused => in_("The update was not installed, because the administrator's password was not given. It is still there: \"Install pending update\" in Auri's menu installs it."),
        NobodyAsks { program } => say!(language, "The update was not installed. It needs the administrator's password, and this desktop has no program that asks for it. To install the update, type this command in a terminal: {program} update install", program),
        NotInstalled { why } => say!(language, "The update could not be installed: {why}", why),
        StartAgain { version } => say!(language, "Auri {version} is installed, but could not be started by itself. Exit Auri and start it again to use it.", version),
    }
}
