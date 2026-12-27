//! What Remote Access says, in NVDA's words (its Turkish catalog where it
//! has them).

use crate::Language::{self, English, Turkish};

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
    let fixed = |en: &str, tr: &str| match language {
        English => en.to_string(),
        Turkish => tr.to_string(),
    };
    match message {
        Connected => fixed("Connected", "Bağlandı"),
        ConnectedAsControlled => fixed("Connected as controlled computer", "Kontrol edilen bilgisayar olarak bağlanıldı"),
        Disconnected => fixed("Disconnected", "Bağlantı kesildi"),
        ControllingRemote => fixed("Controlling remote computer", "Uzak bilgisayarı yönet"),
        ControllingLocal => fixed("Controlling local computer", "Yerel bilgisayarı yönet"),
        NoControlledComputers => fixed("No controlled computers are connected", "Kontrol edilen bilgisayar bağlı değil"),
        NotConnected => fixed("Not connected", "Bağlı değil"),
        NotControlling => fixed("Not the controlling computer", "Kontrol eden bilgisayar değil"),
        AlreadyConnected => fixed("Already connected", "Zaten bağlı"),
        VersionMismatch => fixed(
            "The Remote Access server you have connected to is not compatible with this version of NVDA. Please use a different server.",
            "Bağlandığınız uzaktan erişim sunucusu NVDA'nın bu sürümüyle uyumlu değil. Lütfen başka sunucu kullanın.",
        ),
        // NVDA has no words for a wrong key: its own heading, and what was wrong.
        Refused(why) if why == "incorrect_password" => fixed("Remote Access Error: the key is wrong", "Uzaktan Bağlantı Hatası: anahtar yanlış"),
        Refused(why) if why.is_empty() => fixed("Remote Access Error", "Uzaktan Bağlantı Hatası"),
        Refused(why) => match language {
            English => format!("Remote Access Error: {why}"),
            Turkish => format!("Uzaktan Bağlantı Hatası: {why}"),
        },
        RemoteNotConnected => fixed("Remote NVDA not connected", "Uzaktaki NVDA bağlı değil"),
        ClipboardReceived => fixed("Clipboard received", "Pano alındı"),
        ClipboardSent => fixed("Clipboard sent", "Pano gönderildi"),
        ClipboardUnavailable => fixed("Unable to send clipboard", "Pano gönderilemedi"),
        NoOneElse => fixed("No one else is connected", "Başka kimse bağlı değil"),
        Muted => fixed("Muted remote", "Uzaktaki bilgisayarın sesi kapatıldı"),
        Unmuted => fixed("Unmuted remote", "Uzaktan bağlantının sesi açıldı"),
        CopiedLink => fixed("Copied link", "Kopyalanan bağlantı"),
        Retrying => fixed("Unable to connect to the Remote Access server. Retrying", "Uzaktan Erişim sunucusuna bağlanılamıyor. Yeniden deneniyor"),
        SasUnavailable => fixed("Unable to trigger control+alt+delete", "Kontrol+alt+delete tetiklenemedi"),
        // Auri's own: NVDA's keyboard hook always holds the keys.
        KeyboardNotHeld => fixed("The keyboard cannot be taken for the remote computer", "Klavye uzak bilgisayar için alınamıyor"),
        Disabled => fixed("Action unavailable when Remote Access is disabled", "Uzaktan erişim devre dışıyken eylem kullanılamaz"),
        FromServer(text) => text.clone(),
        // Auri's own: NVDA's server lets any number of keys be tried.
        WrongKeys => fixed(
            "Wrong keys are being tried on the Remote Access server hosted here",
            "Burada barındırılan uzaktan erişim sunucusunda yanlış anahtarlar deneniyor",
        ),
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
    let fixed = |en: &str, tr: &str| match language {
        English => en.to_string(),
        Turkish => tr.to_string(),
    };
    match text {
        MenuItem => fixed("R_emote Access", "_Uzaktan erişim"),
        Connect => fixed("Connect...", "Bağlan..."),
        Disconnect => fixed("Disconnect", "Bağlantıyı kes"),
        MuteRemote => fixed("Mute remote", "Uzaktakini sustur"),
        SendClipboard => fixed("_Send clipboard", "_Panoyu gönder"),
        CopyLink => fixed("Copy _link", "Bağ_lantıyı kopyala"),
        SendCtrlAltDel => fixed("S_end control+alt+delete", "_Kontrol+alt+delete gönder"),
        Settings => fixed("_Settings...", "_Ayarlar..."),
        ConfirmDisconnectTitle => fixed("Confirm Disconnection", "Bağlantıyı kesmeyi onayla"),
        ConfirmDisconnectText => fixed(
            "Are you sure you want to disconnect from the Remote Access session?",
            "Uzaktan erişim oturumunun bağlantısını kesmek istediğinizden emin misiniz?",
        ),
        DeleteFingerprints => fixed("Delete all trusted fingerprints", "Tüm güvenilir parmak izlerini sil"),
        DeleteFingerprintsTitle => fixed("Delete All Trusted Fingerprints", "Tüm güvenilen parmak izlerini sil"),
        DeleteFingerprintsQuestion => fixed(
            "This will cause Auri to forget all previously trusted Remote Access servers. When connecting to a previously trusted unrecognised server, you will again be asked whether to trust its certificate.\n\nAre you sure you want to continue?",
            "Bu eylem Auri'nin geçmiş zamanda güvenilen uzaktan erişim sunucularını unutmasına neden olacak. Önceden güvenilen, tanınmayan bir sunucuya bağlanmaya çalıştığınızda sertifikasına güvenilip güvenilmeyeceği tekrar sorulacak.\n\nDevam etmek istediğinizden emin misiniz?",
        ),
        AutoconnectNeedsHost => fixed(
            "Both host and key must be set in the Remote Access section in order to automatically connect using an existing server after Auri starts.",
            "Auri başladıktan sonra, varolan bir sunucuya otomatik olarak bağlanılabilmesi için uzaktan erişim kategorisinde ana bilgisayar ve anahtar ayarlanmış olmalıdır.",
        ),
        AutoconnectNeedsKey => fixed(
            "Both port and key must be set in the Remote Access category in order to automatically connect using a locally hosted server after Auri starts.",
            "Auri başladıktan sonra, yerel olarak oluşturulan bir sunucuya otomatik olarak bağlanılabilmesi için uzaktan erişim kategorisinde bağlantı noktası ve anahtar ayarlanmış olmalıdır.",
        ),
        ConnectTitle => fixed("Connect to Another Computer", "Başka bir bilgisayara bağlan"),
        Mode => fixed("_Mode:", "_Mod:"),
        ModeFollower => fixed("Allow this computer to be controlled", "Bu bilgisayarın kontrol edilmesine izin ver"),
        ModeLeader => fixed("Control another computer", "Başka bilgisayarı kontrol et"),
        Server => fixed("_Server:", "_Sunucu:"),
        UseExisting => fixed("Use existing", "Mevcut olanı kullan"),
        HostLocally => fixed("Host locally", "Yerel olarak barındır"),
        Host => fixed("_Host:", "_Ana bilgisayar:"),
        Port => fixed("_Port:", "_Bağlantı noktası:"),
        Key => fixed("_Key:", "_Anahtar:"),
        GenerateKey => fixed("_Generate Key", "_Anahtar Oluştur"),
        SecurityWarningTitle => fixed("Security Warning", "Güvenlik uyarısı"),
        SecurityWarning { fingerprint } => match language {
            English => format!("The certificate of this server could not be verified. Using the wrong fingerprint may allow a third party to access the Remote Access session.\n\nBefore continuing, please make sure that the following server certificate fingerprint is correct.\nServer SHA256 fingerprint: {fingerprint}\n\nContinue connecting anyway?"),
            Turkish => format!("Sunucunun sertifikası doğrulanamadı. Yanlış parmak izini kullanmak üçüncü tarafın bu sunucuya erişmesine neden olabilir.\n\nDevam etmeden önce aşağıdaki sunucu parmak izinin doğru olduğundan emin olun.\nServer SHA256 parmak izi: {fingerprint}\n\nYine de bağlanmaya devam edilsin mi?"),
        },
        ErrorTitle => fixed("Remote Access Error", "Uzaktan Bağlantı Hatası"),
        CannotConnect { host } => match language {
            English => format!("Unable to connect to {host}. Check that you have internet access, and that there are no mistakes in the host field."),
            Turkish => format!("{host} ile bağlanılamıyor. İnternet erişiminizin olup olmadığını denetleyin ve ana bilgisayar alanında hata var mı kontrol edin."),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_access_speaks_nvdas_words() {
        assert_eq!(remote_text(Turkish, &RemoteMessage::ControllingRemote), "Uzak bilgisayarı yönet");
        assert_eq!(remote_text(English, &RemoteMessage::Refused("incorrect_password".into())), "Remote Access Error: the key is wrong");
        assert_eq!(remote_text(Turkish, &RemoteMessage::Connected), "Bağlandı");
        assert_eq!(remote_text(English, &RemoteMessage::WrongKeys), "Wrong keys are being tried on the Remote Access server hosted here");
    }
}
