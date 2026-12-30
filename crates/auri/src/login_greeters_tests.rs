use super::*;
use crate::login_screen_files::tests::put;
use std::path::PathBuf;

const PROGRAM: &str = "/usr/bin/auri";

/// A computer of its own under the temporary directory, with these login screens installed.
fn computer(name: &str, greeters: &[Greeter]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("auri-login-greeters-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("etc")).unwrap();
    for greeter in greeters {
        match greeter {
            Greeter::Gdm => {
                put(&root, "usr/sbin/gdm3", "");
                put(&root, "usr/lib/systemd/user/gnome-session@.target", "[Unit]\n");
            }
            Greeter::LightDm => put(&root, "usr/bin/lightdm-gtk-greeter", ""),
        }
    }
    root
}

#[test]
fn each_login_screen_installed_starts_auri_and_says_so_in_a_line_of_its_own() {
    let root = computer("both", &ALL);
    assert!(!all_start_auri(&root));
    let done = enable(&root, Path::new(PROGRAM)).unwrap();
    assert_eq!(done.lines().count(), 2, "{done}");
    assert!(all_start_auri(&root));
    let status = status(&root);
    let lines: Vec<&str> = status.lines().collect();
    assert!(lines[0].starts_with("GDM's login screen starts Auri ("), "{status}");
    assert!(lines[1].starts_with("LightDM's login screen starts Auri ("), "{status}");
    assert_eq!(lines[2..], ["Auri has its default settings there."]);
    disable(&root).unwrap();
    assert!(!one_starts_auri(&root));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn one_that_is_not_installed_gets_no_file_and_is_not_spoken_of() {
    let root = computer("gdm", &[Greeter::Gdm]);
    enable(&root, Path::new(PROGRAM)).unwrap();
    assert!(!root.join(files::DROP_IN).exists());
    assert!(!status(&root).contains("LightDM"));
    // Another installed later does not start Auri yet, and the setting is not on.
    put(&root, "usr/bin/lightdm-gtk-greeter", "");
    assert!(one_starts_auri(&root) && !all_start_auri(&root));
    assert!(status(&root).contains("LightDM's login screen does not start Auri."));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn where_neither_is_installed_both_are_named_and_nothing_is_written() {
    let root = computer("none", &[]);
    let refused = enable(&root, Path::new(PROGRAM)).unwrap_err();
    assert!(refused.contains("GDM") && refused.contains("LightDM"), "{refused}");
    assert_eq!(status(&root), format!("{refused}."));
    assert_eq!(std::fs::read_dir(root.join("etc")).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_login_screen_that_cannot_does_not_keep_the_other_from_it() {
    let root = computer("overridden", &ALL);
    put(&root, "etc/lightdm/lightdm-gtk-greeter.conf", "[greeter]\nreader=orca\n");
    let wrong = enable(&root, Path::new(PROGRAM)).unwrap_err();
    assert!(wrong.contains("lightdm-gtk-greeter.conf has the login screen start another screen reader"), "{wrong}");
    assert!(matches!(Greeter::Gdm.used(&root), Use::On(_)));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn turned_off_a_login_screen_that_is_no_longer_installed_forgets_auri_too() {
    let root = computer("gone", &ALL);
    enable(&root, Path::new(PROGRAM)).unwrap();
    std::fs::remove_file(root.join("usr/sbin/gdm3")).unwrap();
    disable(&root).unwrap();
    assert!(!root.join(gdm::UNIT).exists() && !root.join(gdm::WANTED).exists());
    let _ = std::fs::remove_dir_all(&root);
}
