use super::*;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("auri-sign-in-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn mate() -> Vec<String> {
    vec!["MATE".into()]
}

#[test]
fn an_entry_written_starts_auri_or_nothing() {
    let d = dir("written");
    let entry = d.join("autostart").join(ENTRY);
    write_entry_at(&entry, Path::new("/opt/My Auri/auri"), true).unwrap();
    assert_eq!(
        std::fs::read_to_string(&entry).unwrap(),
        "[Desktop Entry]\nType=Application\nName=Auri\nExec=\"/opt/My Auri/auri\"\nX-MATE-Autostart-Phase=Initialization\n"
    );
    assert!(starts(std::slice::from_ref(&entry), &mate()));
    write_entry_at(&entry, Path::new("auri"), false).unwrap();
    assert!(!starts(std::slice::from_ref(&entry), &mate()));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn whether_an_entry_starts_is_decided_as_the_autostart_specification_says() {
    let d = dir("decided");
    let (user, system) = (d.join("user.desktop"), d.join("system.desktop"));
    let both = [user.clone(), system.clone()];
    // None at all; one of the system's only.
    assert!(!starts(&both, &mate()));
    std::fs::write(&system, "[Desktop Entry]\nType=Application\nExec=auri\n").unwrap();
    assert!(starts(&both, &mate()));
    // The user's hides the system's, also to start nothing.
    std::fs::write(&user, "[Desktop Entry]\nExec=auri\nHidden=true\n").unwrap();
    assert!(!starts(&both, &mate()));
    let starts_with = |text: &str, desktops: &[String]| {
        std::fs::write(&user, text).unwrap();
        starts(&both, desktops)
    };
    assert!(!starts_with("[Desktop Entry]\nExec=auri\nOnlyShowIn=GNOME;\n", &mate()));
    assert!(starts_with("[Desktop Entry]\nExec=auri\nOnlyShowIn=GNOME;MATE;\n", &mate()));
    assert!(!starts_with("[Desktop Entry]\nExec=auri\nNotShowIn=MATE;\n", &mate()));
    assert!(!starts_with("[Desktop Entry]\nExec=auri\nTryExec=auri-not-installed-anywhere\n", &mate()));
    // Each desktop honours its own key only.
    assert!(!starts_with("[Desktop Entry]\nExec=auri\nX-MATE-Autostart-enabled=false\n", &mate()));
    assert!(starts_with("[Desktop Entry]\nExec=auri\nX-GNOME-Autostart-enabled=false\n", &mate()));
    // Keys of another group are not the entry's.
    assert!(starts_with("[Desktop Entry]\nExec=auri\n[Desktop Action quit]\nHidden=true\n", &mate()));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_argument_of_exec_is_quoted_and_escaped_twice() {
    assert_eq!(exec_argument("/usr/bin/auri"), "/usr/bin/auri");
    assert_eq!(exec_argument("/home/a b/auri"), "\"/home/a b/auri\"");
    assert_eq!(exec_argument("/home/$x/100%"), "\"/home/\\\\$x/100%%\"");
}

#[test]
fn the_setting_is_taken_out_of_what_the_configuration_is_given() {
    let mut problems = Vec::new();
    let mut values = BTreeMap::from([(KEY.to_string(), Json::Bool(true)), ("speech.rate".to_string(), Json::from(10))]);
    assert_eq!(take(&mut values, &mut problems), Some(true));
    assert_eq!(values.keys().collect::<Vec<_>>(), ["speech.rate"]);
    assert_eq!(take(&mut values, &mut problems), None);
    values.insert(KEY.into(), Json::from("yes"));
    assert_eq!(take(&mut values, &mut problems), None);
    assert_eq!(problems.len(), 1);
}
