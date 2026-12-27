use super::*;

/// A computer of its own under the temporary directory, with the greeter installed.
fn computer(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("auri-login-screen-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("usr/bin")).unwrap();
    std::fs::write(d.join("usr/bin/lightdm-gtk-greeter"), "").unwrap();
    std::fs::create_dir_all(d.join("etc/lightdm")).unwrap();
    d
}

fn put(root: &Path, file: &str, text: &str) {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn enabled_the_greeter_starts_auri_in_secure_mode_keeping_its_other_states() {
    let root = computer("enabled");
    // The distribution's keys, and the administrator's file that sets nothing.
    put(&root, "usr/share/lightdm/lightdm-gtk-greeter.conf.d/01_distribution.conf", "[greeter]\nreader=orca\na11y-states=contrast;~font;reader\n");
    put(&root, "etc/lightdm/lightdm-gtk-greeter.conf", "[greeter]\n#reader=\n");
    assert_eq!(used(&root), Use::Off);
    enable(&root, Path::new("/opt/My Auri/auri")).unwrap();
    let ours = root.join(DROP_IN);
    let text = std::fs::read_to_string(&ours).unwrap();
    assert!(text.ends_with("[greeter]\nreader='/opt/My Auri/auri' --secure\na11y-states=contrast;~font;+reader\n"), "{text}");
    assert_eq!(std::fs::metadata(&ours).unwrap().mode() & 0o777, 0o644);
    assert_eq!(std::fs::metadata(ours.parent().unwrap()).unwrap().mode() & 0o777, 0o755);
    assert_eq!(used(&root), Use::On(ours.clone()));
    // Enabled again, its own file is not what the states are taken from.
    enable(&root, Path::new("/usr/bin/auri")).unwrap();
    assert!(std::fs::read_to_string(&ours).unwrap().ends_with("reader=/usr/bin/auri --secure\na11y-states=contrast;~font;+reader\n"));
    disable(&root).unwrap();
    assert!(!ours.exists());
    assert_eq!(used(&root), Use::Off);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_administrators_own_file_read_last_can_override_auri() {
    let root = computer("overridden");
    put(&root, "etc/lightdm/lightdm-gtk-greeter.conf", "[greeter]\nreader=orca\n");
    let refused = enable(&root, Path::new("/usr/bin/auri")).unwrap_err();
    assert!(refused.contains("etc/lightdm/lightdm-gtk-greeter.conf has the login screen start another screen reader"), "{refused}");
    assert_eq!(used(&root), Use::Overridden(root.join("etc/lightdm/lightdm-gtk-greeter.conf")));
    // A key taken away by a later file is taken away.
    put(&root, "etc/lightdm/lightdm-gtk-greeter.conf", "[greeter]\n-reader=\n");
    assert_eq!(used(&root), Use::Overridden(root.join(DROP_IN)));
    put(&root, "etc/lightdm/lightdm-gtk-greeter.conf", "[greeter]\nbackground=#000000\n");
    assert_eq!(used(&root), Use::On(root.join(DROP_IN)));
    // The administrator's file naming Auri too: disabling cannot stop it.
    put(&root, "etc/lightdm/lightdm-gtk-greeter.conf", "[greeter]\nreader=\"/usr/bin/auri\" --secure\na11y-states=+reader\n");
    assert!(disable(&root).unwrap_err().contains("still has the login screen start Auri"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn without_the_greeter_nothing_is_written() {
    let root = computer("no-greeter");
    std::fs::remove_file(root.join("usr/bin/lightdm-gtk-greeter")).unwrap();
    assert!(!greeter_installed(&root));
    assert_eq!(enable(&root, Path::new("/usr/bin/auri")).unwrap_err(), NOT_SUPPORTED);
    assert!(!root.join(DROP_IN).exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn command_lines_and_values_are_read_as_the_greeter_reads_them() {
    assert_eq!(words(r#"'/opt/My Auri/auri' --secure "a b" c\ d"#), ["/opt/My Auri/auri", "--secure", "a b", "c d"]);
    assert_eq!(words("  orca   --replace "), ["orca", "--replace"]);
    assert!(runs_auri("/usr/local/bin/auri --secure") && runs_auri("auri") && !runs_auri("orca") && !runs_auri("/usr/bin/auri-ui"));
    assert_eq!(unescape(r"\s/opt/a\\b"), r" /opt/a\b");
    assert_eq!(quoted("/opt/it's"), r"'/opt/it'\''s'");
}

#[test]
fn only_a_program_only_the_administrator_can_change_is_fit_for_the_login_screen() {
    // A shell of the system is the administrator's, in directories that are.
    let shell = fit_for_the_login_screen(Path::new("/bin/sh")).unwrap();
    assert!(shell.is_absolute());
    // One the user built is not: anyone who can change it would hear every password.
    let root = computer("unfit");
    let program = root.join("auri");
    std::fs::write(&program, "").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let refused = fit_for_the_login_screen(&program).unwrap_err();
    assert!(refused.contains("can be changed by someone other than the administrator"), "{refused}");
    // Nor one in a directory the greeter's user cannot enter.
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(fit_for_the_login_screen(&program).unwrap_err().contains("cannot be entered by the login screen"));
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(fit_for_the_login_screen(&program).unwrap_err().contains("cannot be run by the login screen"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_settings_copied_leave_remote_access_and_its_key_out() {
    let root = computer("settings");
    // A file of its own name, with the shortcuts beside it as Auri keeps them.
    let user = root.join("home/config");
    put(&user, "custom.toml", "[speech]\nrate = 40\n\n[remote]\nautoconnect = true\nkey = \"secret\"\n");
    put(&user, "keymap.toml", "[[bind]]\ngesture = \"auri+f12\"\ncommand = \"read.time\"\n");
    copy_settings(&root, &user.join("custom.toml")).unwrap();
    let copied = root.join(SETTINGS_DIR);
    let config = std::fs::read_to_string(copied.join("config.toml")).unwrap();
    assert!(config.contains("rate = 40") && !config.contains("remote") && !config.contains("secret"), "{config}");
    assert_eq!(std::fs::read_to_string(copied.join("keymap.toml")).unwrap(), std::fs::read_to_string(user.join("keymap.toml")).unwrap());
    assert_eq!(std::fs::metadata(copied.join("config.toml")).unwrap().mode() & 0o777, 0o644);
    assert_eq!(std::fs::metadata(&copied).unwrap().mode() & 0o777, 0o755);
    // A user without shortcuts: the login screen has none either.
    std::fs::remove_file(user.join("keymap.toml")).unwrap();
    copy_settings(&root, &user.join("custom.toml")).unwrap();
    assert!(!copied.join("keymap.toml").exists());
    // What is not a configuration is not copied, and the copy before stays.
    put(&user, "custom.toml", "not = [toml");
    assert!(copy_settings(&root, &user.join("custom.toml")).unwrap_err().contains("could not be understood"));
    assert!(copied.join("config.toml").is_file());
    // A link is not followed: it may lead where only the administrator may read.
    put(&user, "elsewhere.toml", "[speech]\nrate = 90\n");
    std::os::unix::fs::symlink(user.join("elsewhere.toml"), user.join("linked.toml")).unwrap();
    assert!(copy_settings(&root, &user.join("linked.toml")).unwrap_err().contains("is a link"));
    let _ = std::fs::remove_dir_all(&root);
}
