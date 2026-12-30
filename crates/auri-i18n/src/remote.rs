//! What Remote Access says, in NVDA's words (its Turkish catalog where it
//! has them).

use crate::catalog::get;
use crate::say;
use crate::Language;

/// Something Remote Access tells the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemoteMessage {
    /// Joined as the controlling computer.
    Connected,
    ConnectedAsControlled,
    Disconnected,
    ControllingRemote,
    ControllingLocal,
    NoControlledComputers,
    NotConnected,
    NotControlling,
    AlreadyConnected,
    VersionMismatch,
    /// The server refused, with the word it gave (`incorrect_password`).
    Refused(String),
    RemoteNotConnected,
    ClipboardReceived,
    ClipboardSent,
    ClipboardUnavailable,
    NoOneElse,
    Muted,
    Unmuted,
    CopiedLink,
    Retrying,
    /// Control+Alt+Delete is Windows' own; a Linux computer cannot be sent it.
    SasUnavailable,
    /// The keyboard cannot be held for the other computer (Auri's own wording).
    KeyboardNotHeld,
    /// Remote Access is not enabled in the settings.
    Disabled,
    /// A message of the day from the server, as it gave it.
    FromServer(String),
    /// Many wrong keys were given to the server hosted here (Auri's own wording).
    WrongKeys,
}

/// The words for `message` in `language`.
pub fn remote_text(language: Language, message: &RemoteMessage) -> String {
    use RemoteMessage::*;
    let fixed = |text: &'static str| get(language, text).to_string();
    match message {
        Connected => fixed("Connected"),
        ConnectedAsControlled => fixed("Connected as controlled computer"),
        Disconnected => fixed("Disconnected"),
        ControllingRemote => fixed("Controlling remote computer"),
        ControllingLocal => fixed("Controlling local computer"),
        NoControlledComputers => fixed("No controlled computers are connected"),
        NotConnected => fixed("Not connected"),
        NotControlling => fixed("Not the controlling computer"),
        AlreadyConnected => fixed("Already connected"),
        VersionMismatch => fixed("The Remote Access server you have connected to is not compatible with this version of Auri. Please use a different server."),
        // NVDA has no words for a wrong key: its own heading, and what was wrong.
        Refused(why) if why == "incorrect_password" => fixed("Remote Access Error: the key is wrong"),
        Refused(why) if why.is_empty() => fixed("Remote Access Error"),
        Refused(why) => say!(language, "Remote Access Error: {why}", why),
        RemoteNotConnected => fixed("Remote computer not connected"),
        ClipboardReceived => fixed("Clipboard received"),
        ClipboardSent => fixed("Clipboard sent"),
        ClipboardUnavailable => fixed("Unable to send clipboard"),
        NoOneElse => fixed("No one else is connected"),
        Muted => fixed("Muted remote"),
        Unmuted => fixed("Unmuted remote"),
        CopiedLink => fixed("Copied link"),
        Retrying => fixed("Unable to connect to the Remote Access server. Retrying"),
        SasUnavailable => fixed("Unable to trigger control+alt+delete"),
        // Auri's own: NVDA's keyboard hook always holds the keys.
        KeyboardNotHeld => fixed("The keyboard cannot be taken for the remote computer"),
        Disabled => fixed("Action unavailable when Remote Access is disabled"),
        FromServer(text) => text.clone(),
        // Auri's own: NVDA's server lets any number of keys be tried.
        WrongKeys => fixed("Wrong keys are being tried on the Remote Access server hosted here"),
    }
}

/// A text of the windows of Remote Access: NVDA's Connect dialog and its
/// question about a certificate. A mnemonic is written with `_`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoteUi<'a> {
    MenuItem,
    ConnectTitle,
    Mode,
    ModeFollower,
    ModeLeader,
    Server,
    UseExisting,
    HostLocally,
    Host,
    Port,
    Key,
    GenerateKey,
    SecurityWarningTitle,
    SecurityWarning { fingerprint: &'a str },
    ErrorTitle,
    CannotConnect { host: &'a str },
    /// The items of the submenu, as NVDA's.
    Connect,
    Disconnect,
    MuteRemote,
    SendClipboard,
    CopyLink,
    SendCtrlAltDel,
    Settings,
    ConfirmDisconnectTitle,
    ConfirmDisconnectText,
    DeleteFingerprints,
    DeleteFingerprintsTitle,
    DeleteFingerprintsQuestion,
    /// The automatic connection asks for a host and a key.
    AutoconnectNeedsHost,
    AutoconnectNeedsKey,
}

/// The words for `text` in `language`.
pub fn remote_ui(language: Language, text: RemoteUi<'_>) -> String {
    use RemoteUi::*;
    let fixed = |text: &'static str| get(language, text).to_string();
    match text {
        MenuItem => fixed("R_emote Access"),
        Connect => fixed("Connect..."),
        Disconnect => fixed("Disconnect"),
        MuteRemote => fixed("Mute remote"),
        SendClipboard => fixed("_Send clipboard"),
        CopyLink => fixed("Copy _link"),
        SendCtrlAltDel => fixed("S_end control+alt+delete"),
        Settings => fixed("_Settings..."),
        ConfirmDisconnectTitle => fixed("Confirm Disconnection"),
        ConfirmDisconnectText => fixed("Are you sure you want to disconnect from the Remote Access session?"),
        DeleteFingerprints => fixed("Delete all trusted fingerprints"),
        DeleteFingerprintsTitle => fixed("Delete All Trusted Fingerprints"),
        DeleteFingerprintsQuestion => fixed("This will cause Auri to forget all previously trusted Remote Access servers. When connecting to a previously trusted unrecognised server, you will again be asked whether to trust its certificate.\n\nAre you sure you want to continue?"),
        AutoconnectNeedsHost => fixed("Both host and key must be set in the Remote Access section in order to automatically connect using an existing server after Auri starts."),
        AutoconnectNeedsKey => fixed("Both port and key must be set in the Remote Access category in order to automatically connect using a locally hosted server after Auri starts."),
        ConnectTitle => fixed("Connect to Another Computer"),
        Mode => fixed("_Mode:"),
        ModeFollower => fixed("Allow this computer to be controlled"),
        ModeLeader => fixed("Control another computer"),
        Server => fixed("_Server:"),
        UseExisting => fixed("Use existing"),
        HostLocally => fixed("Host locally"),
        Host => fixed("_Host:"),
        Port => fixed("_Port:"),
        Key => fixed("_Key:"),
        GenerateKey => fixed("_Generate Key"),
        SecurityWarningTitle => fixed("Security Warning"),
        SecurityWarning { fingerprint } => say!(language, "The certificate of this server could not be verified. Using the wrong fingerprint may allow a third party to access the Remote Access session.\n\nBefore continuing, please make sure that the following server certificate fingerprint is correct.\nServer SHA256 fingerprint: {fingerprint}\n\nContinue connecting anyway?", fingerprint),
        ErrorTitle => fixed("Remote Access Error"),
        CannotConnect { host } => say!(language, "Unable to connect to {host}. Check that you have internet access, and that there are no mistakes in the host field.", host),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language::{English, Turkish};

    #[test]
    fn remote_access_speaks_nvdas_words() {
        assert_eq!(remote_text(Turkish, &RemoteMessage::ControllingRemote), "Uzak bilgisayarı yönet");
        assert_eq!(remote_text(English, &RemoteMessage::Refused("incorrect_password".into())), "Remote Access Error: the key is wrong");
        assert_eq!(remote_text(Turkish, &RemoteMessage::Connected), "Bağlandı");
        assert_eq!(remote_text(English, &RemoteMessage::WrongKeys), "Wrong keys are being tried on the Remote Access server hosted here");
    }
}
