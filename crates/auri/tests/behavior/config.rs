//! The `auri config` subcommands, run as a user would run them. None of them
//! needs a running Auri, a display, or a speech server.
use std::path::PathBuf;
use std::process::{Command, Output};

struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("auri-config-cli-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }
    fn file(&self, content: &str) -> PathBuf {
        let path = self.0.join("config.toml");
        std::fs::write(&path, content).unwrap();
        path
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Run `auri config …` with a home of its own, so nothing of the user's is read.
fn auri(dir: &Dir, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_auri"))
        .args(args)
        .env_clear()
        .env("HOME", &dir.0)
        .env("XDG_CONFIG_HOME", dir.0.join("xdg-config"))
        .env("XDG_STATE_HOME", dir.0.join("xdg-state"))
        .output()
        .expect("auri runs")
}

fn text(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn path_names_the_file_in_the_configuration_directory() {
    let dir = Dir::new("path");
    let out = auri(&dir, &["config", "path"]);
    assert!(out.status.success());
    assert_eq!(text(&out).trim(), dir.0.join("xdg-config").join("auri").join("config.toml").display().to_string());
}

#[test]
fn default_prints_a_file_that_check_accepts() {
    let dir = Dir::new("default");
    let out = auri(&dir, &["config", "default"]);
    assert!(out.status.success());
    let path = dir.file(&text(&out));
    let check = auri(&dir, &["config", "check", "--config", path.to_str().unwrap()]);
    assert!(check.status.success(), "{}", text(&check));
    assert!(text(&check).contains("No problems"), "{}", text(&check));
}

#[test]
fn check_says_what_is_wrong_and_exits_with_one() {
    let dir = Dir::new("check");
    let path = dir.file("[keyboard]\nlayout = \"sideways\"\nsticky = true\n");
    let out = auri(&dir, &["config", "check", "--config", path.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    let said = text(&out);
    assert!(said.contains("keyboard.layout") && said.contains("sideways") && said.contains("keyboard.sticky"), "{said}");
    assert!(said.contains("2 problems"), "{said}");
}

#[test]
fn check_never_moves_a_broken_file() {
    let dir = Dir::new("check-broken");
    let path = dir.file("[keyboard\n");
    let out = auri(&dir, &["config", "check", "--config", path.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out).contains("could not be understood"), "{}", text(&out));
    // Looking at a file is not starting Auri: it stays where it is.
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "[keyboard\n");
    assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[test]
fn show_lists_every_setting_with_where_its_value_comes_from() {
    let dir = Dir::new("show");
    let path = dir.file("[keyboard]\nlayout = \"laptop\"\n");
    let out = auri(&dir, &["config", "show", "--config", path.to_str().unwrap()]);
    assert!(out.status.success());
    let said = text(&out);
    assert!(said.contains("keyboard.layout = \"laptop\" (from the file)"), "{said}");
    assert!(said.contains("keyboard.echo = \"characters\" (default)"), "{said}");
    assert!(said.contains("speech.module is not set (default)"), "{said}");
    assert_eq!(said.lines().filter(|l| l.contains(" (default)") || l.contains(" (from the file)")).count(), auri_config::specs().len());
}

#[test]
fn without_a_file_show_and_check_report_the_defaults() {
    let dir = Dir::new("none");
    let check = auri(&dir, &["config", "check"]);
    assert!(check.status.success(), "{}", text(&check));
    assert!(text(&check).contains("There is no configuration file"), "{}", text(&check));
    let show = auri(&dir, &["config", "show"]);
    assert!(show.status.success());
    assert!(!text(&show).contains("(from the file)"));
}
