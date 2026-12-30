use super::*;
use crate::login_screen_files::tests::put;
use std::os::unix::fs::MetadataExt as _;

/// A computer of its own under the temporary directory, with GDM installed.
fn computer(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("auri-login-gdm-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    put(&root, "usr/bin/gdm", "");
    put(&root, TARGETS[0], "[Unit]\n");
    root
}

/// The values a unit gives `key`, in order.
fn values<'a>(unit: &'a str, key: &str) -> Vec<&'a str> {
    unit.lines().filter_map(|l| l.split_once('=')).filter(|(k, _)| *k == key).map(|(_, v)| v).collect()
}

#[test]
fn enabled_gdms_session_wants_auri_in_secure_mode_and_disabled_nothing_is_left() {
    let root = computer("enabled");
    assert_eq!(used(&root), Use::Off);
    enable(&root, Path::new("/opt/My Auri/auri")).unwrap();
    assert_eq!(used(&root), Use::On(root.join(UNIT)));
    let unit = std::fs::read_to_string(root.join(UNIT)).unwrap();
    assert_eq!(values(&unit, "ExecStart"), ["\"/opt/My Auri/auri\" --secure"]);
    assert_eq!(values(&std::fs::read_to_string(root.join(WANTED)).unwrap(), "Wants"), ["auri-login-screen.service"]);
    // The user of the login screen reads them.
    for file in [UNIT, WANTED] {
        let file = root.join(file);
        assert_eq!(std::fs::metadata(&file).unwrap().mode() & 0o777, 0o644);
        assert_eq!(std::fs::metadata(file.parent().unwrap()).unwrap().mode() & 0o777, 0o755);
    }
    disable(&root).unwrap();
    assert_eq!(used(&root), Use::Off);
    assert!(!root.join(UNIT).exists() && !root.join(WANTED).parent().unwrap().exists());
    // Turned off twice is turned off.
    disable(&root).unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_service_ends_with_gdms_session_and_is_never_one_of_a_users_own() {
    let unit = unit_text(Path::new("/usr/bin/auri")).unwrap();
    assert_eq!(values(&unit, "PartOf"), ["gnome-session@gnome-login.target"]);
    assert_eq!(values(&unit, "RefuseManualStart"), ["yes"]);
    assert_eq!(values(&unit, "ConditionEnvironment"), ["!XDG_SESSION_CLASS=user"]);
    // Nothing but the file beside GDM's target starts it: it cannot be enabled for anyone.
    assert!(!unit.contains("[Install]"), "{unit}");
    assert_eq!(values(WANTED_TEXT, "Wants").len(), 1);
    assert!(WANTED.contains("gnome-session@gnome-login.target.d/"));
}

#[test]
fn it_is_started_again_when_it_fails_but_not_beside_another_screen_reader() {
    let unit = unit_text(Path::new("/usr/bin/auri")).unwrap();
    assert_eq!(values(&unit, "Restart"), ["on-failure"]);
    let codes: Vec<u8> = values(&unit, "RestartPreventExitStatus")[0].split(' ').map(|c| c.parse().unwrap()).collect();
    assert!(codes.contains(&crate::run::EXIT_OTHER_SCREEN_READER));
    for failed in [crate::run::EXIT_NO_PLATFORM, crate::run::EXIT_NO_SPEECH, crate::run::EXIT_CONNECTION_LOST] {
        assert!(!codes.contains(&failed), "{failed}");
    }
    // Later and later, and never given up.
    assert!(!values(&unit, "RestartSteps").is_empty() && !values(&unit, "RestartMaxDelaySec").is_empty());
    assert_eq!(values(&unit, "StartLimitIntervalSec"), ["0"]);
}

#[test]
fn a_path_a_unit_would_read_otherwise_is_refused() {
    for path in ["/opt/100%/auri", "/opt/$HOME/auri", "/opt/a\"b/auri", "/opt/a\nExecStart=/bin/sh", "/opt/a\\b/auri", "auri"] {
        assert!(unit_text(Path::new(path)).is_err(), "{path:?}");
    }
}

#[test]
fn a_service_the_administrator_turned_off_is_not_said_to_run() {
    let root = computer("masked");
    enable(&root, Path::new("/usr/bin/auri")).unwrap();
    std::fs::remove_file(root.join(UNIT)).unwrap();
    std::os::unix::fs::symlink("/dev/null", root.join(UNIT)).unwrap();
    assert_eq!(used(&root), Use::Overridden(root.join(UNIT)));
    // Asked for anew, it is there again.
    enable(&root, Path::new("/usr/bin/auri")).unwrap();
    assert_eq!(used(&root), Use::On(root.join(UNIT)));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn gdm_without_a_session_of_systemd_is_none_auri_can_be_started_in() {
    let root = computer("old");
    assert!(installed(&root));
    std::fs::remove_file(root.join(TARGETS[0])).unwrap();
    assert!(!installed(&root));
    let _ = std::fs::remove_dir_all(&root);
}
