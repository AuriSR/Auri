//! The add-on methods of Auri's interface, with a stand-in add-on: a shell
//! script that answers Auri's greeting with two commands, one whose key is
//! free and one whose key a command of Auri's has.

use super::*;
use auri_protocol::{AddonChanged, AddonInspection, AddonStatus, AddonsDescription};
use std::os::unix::fs::PermissionsExt;

const STAND_IN: &str = r#"#!/bin/sh
read -r greeting
id=$(printf '%s' "$greeting" | sed 's/^[^,]*,"id":\([0-9]*\).*/\1/')
printf '{"jsonrpc":"2.0","id":%s,"result":{"api":1,"commands":[{"id":"hello","name":"Say hello","gestures":["auri+control+shift+h"]},{"id":"title","name":"Say more","gestures":["auri+t"]}]}}\n' "$id"
cat > /dev/null
"#;

/// The add-on Clock, laid out as a bundle holds it.
fn laid_out(root: &Path) -> PathBuf {
    let dir = root.join("clock-source");
    let program = auri_addons::bundle::program_in(&dir);
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    std::fs::write(dir.join("addon.toml"), "id = \"clock\"\nname = \"Clock\"\nversion = \"1.0\"\n").unwrap();
    std::fs::write(&program, STAND_IN).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    dir
}

/// A configurator whose add-ons are kept beside its configuration file;
/// with `disabled`, as `--disable-addons` starts Auri.
fn with_addons(name: &str, disabled: bool) -> (Fixture, tokio::sync::mpsc::Receiver<auri_control::AddonAsk>) {
    let mut f = fixture_in(dir_for(name, None), None, false);
    let store = crate::addons_run::store_beside(&f.dir.join("config.toml")).expect("a place for the add-ons");
    let (host, asks) = auri_addons::Host::new(store, env!("CARGO_PKG_VERSION"), "en", disabled);
    f.configure.addons = Some(host);
    (f, asks)
}

fn command_on(shown: &KeymapPreviewResult, gesture: &str) -> Option<String> {
    shown.bindings.iter().find(|b| b.gesture == gesture).map(|b| b.command.clone())
}

#[tokio::test(flavor = "multi_thread")]
async fn an_add_on_installed_runs_at_once_and_its_commands_are_auri_s_until_it_is_disabled_or_removed() {
    let (f, _asks) = with_addons("addons-install", false);
    let source = laid_out(&f.dir);
    let none: AddonsDescription = f.call("addons.describe", Json::Null).await;
    assert!(none.addons.is_empty() && !none.all_disabled);
    // Looked into, without running it.
    let found: AddonInspection = f.call("addons.inspect", json!({ "path": source })).await;
    assert_eq!((found.addon.id.as_str(), found.addon.name.as_str(), found.addon.version.as_str()), ("clock", "Clock", "1.0"));
    assert_eq!((found.installed, found.older, found.addon.commands.len()), (None, false, 0));
    // Installed: it runs, with its commands; the key a command of Auri's has stays that command's.
    let done: AddonChanged = f.call("addons.install", json!({ "path": source })).await;
    let addon = done.addon.expect("it is installed");
    assert_eq!(addon.status, AddonStatus::Enabled);
    assert_eq!(addon.commands.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["addon:clock:hello", "addon:clock:title"]);
    assert_eq!(done.unbound, ["Say more"]);
    let shown: KeymapPreviewResult = f.call("keymap.preview", Json::Null).await;
    assert_eq!(command_on(&shown, "auri+control+shift+h").as_deref(), Some("addon:clock:hello"));
    assert_eq!(command_on(&shown, "auri+t").as_deref(), Some("read.window-title"));
    // A version installed is said when the file is looked into again.
    let again: AddonInspection = f.call("addons.inspect", json!({ "path": source })).await;
    assert_eq!((again.installed.as_deref(), again.older), (Some("1.0"), false));
    // The user gives the other command a key, as any command.
    // Here the key of a command of Auri's, which is taken from that one.
    let given: KeymapPreviewResult = f.call("keymap.preview", json!({"edit": {"op": "add", "gesture": "auri+f12", "command": "addon:clock:title", "reassign": true}})).await;
    let kept: KeymapSetResult = f.call("keymap.set", serde_json::to_value(KeymapSet { entries: given.entries.clone() }).unwrap()).await;
    assert!(kept.applied && kept.saved, "{kept:?}");
    assert!(f.keymap().contains("command = \"addon:clock:title\"") && f.keymap().contains("\n[[unbind]]"), "{}", f.keymap());
    let shown: KeymapPreviewResult = f.call("keymap.preview", Json::Null).await;
    assert_eq!(command_on(&shown, "auri+f12").as_deref(), Some("addon:clock:title"));
    // With a key of the user's, nothing of it is without one.
    let on: AddonChanged = f.call("addons.set-enabled", json!({ "id": "clock", "enabled": true })).await;
    assert!(on.unbound.is_empty(), "{:?}", on.unbound);
    // Disabled: stopped, its commands gone and the key it proposed free again.
    let off: AddonChanged = f.call("addons.set-enabled", json!({ "id": "clock", "enabled": false })).await;
    let addon = off.addon.expect("it stays installed");
    assert_eq!((addon.status, addon.commands.len(), off.unbound.len()), (AddonStatus::Disabled, 0, 0));
    let shown: KeymapPreviewResult = f.call("keymap.preview", Json::Null).await;
    assert_eq!(command_on(&shown, "auri+control+shift+h"), None);
    // Enabled again, it runs again.
    let on: AddonChanged = f.call("addons.set-enabled", json!({ "id": "clock", "enabled": true })).await;
    assert_eq!(on.addon.map(|a| a.status), Some(AddonStatus::Enabled));
    // ChangedText: gone from the disk and the list, and the user's key for its command with it.
    let gone: AddonChanged = f.call("addons.remove", json!({ "id": "clock" })).await;
    assert!(gone.addon.is_none() && gone.unbound.is_empty());
    assert!(!f.keymap().contains("addon:clock"), "{}", f.keymap());
    assert!(!f.dir.join("addons/clock").exists());
    // The command the key was taken from has it again.
    let shown: KeymapPreviewResult = f.call("keymap.preview", Json::Null).await;
    assert_eq!(command_on(&shown, "auri+f12").as_deref(), Some("read.time"));
    assert!(!f.keymap().contains("\n[[unbind]]"), "{}", f.keymap());
    let none: AddonsDescription = f.call("addons.describe", Json::Null).await;
    assert!(none.addons.is_empty());
    let refused = f.configure.call("addons.remove", json!({ "id": "clock" })).await.expect_err("there is none to remove");
    assert!(refused.message.contains("clock"), "{}", refused.message);
}

#[tokio::test(flavor = "multi_thread")]
async fn started_with_add_ons_disabled_auri_installs_and_lists_them_and_runs_none() {
    let (f, _asks) = with_addons("addons-disabled", true);
    let source = laid_out(&f.dir);
    let done: AddonChanged = f.call("addons.install", json!({ "path": source })).await;
    let addon = done.addon.expect("it is installed");
    assert_eq!((addon.status, addon.commands.len()), (AddonStatus::NotRunning, 0));
    let listed: AddonsDescription = f.call("addons.describe", Json::Null).await;
    assert!(listed.all_disabled && listed.addons.len() == 1);
    let shown: KeymapPreviewResult = f.call("keymap.preview", Json::Null).await;
    assert_eq!(command_on(&shown, "auri+control+shift+h"), None);
    // The one that causes trouble can be disabled for the next start.
    let off: AddonChanged = f.call("addons.set-enabled", json!({ "id": "clock", "enabled": false })).await;
    assert_eq!(off.addon.map(|a| a.status), Some(AddonStatus::Disabled));
}

#[tokio::test(flavor = "multi_thread")]
async fn without_add_ons_and_in_secure_mode_nothing_is_installed() {
    // Safe mode: no add-ons at all.
    let f = fixture("addons-none", None);
    let refused = f.configure.call("addons.describe", Json::Null).await.expect_err("there are none");
    assert_eq!(refused.message, "this Auri runs no add-ons");
    // Secure mode refuses what installs or changes one, whatever it was started with.
    let (mut f, _asks) = with_addons("addons-secure", false);
    f.configure.secure = true;
    let source = laid_out(&f.dir);
    for (method, params) in [
        ("addons.install", json!({ "path": source })),
        ("addons.open", json!({ "path": source })),
        ("addons.set-enabled", json!({ "id": "clock", "enabled": true })),
        ("addons.remove", json!({ "id": "clock" })),
        ("addons.settings-set", json!({ "id": "clock", "values": {} })),
    ] {
        let refused = f.configure.call(method, params).await.expect_err(method);
        assert_eq!(refused.message, crate::login_screen::SECURE, "{method}");
    }
    assert!(!f.dir.join("addons/clock").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bundle_opened_from_outside_waits_for_the_window_that_asks_and_only_a_whole_path_names_one() {
    let (f, _asks) = with_addons("addons-open", false);
    let source = laid_out(&f.dir);
    // Nothing waits yet.
    assert!(f.configure.call("addons.inspect", json!({})).await.is_err());
    // This Auri has no interface to ask with: said, and the bundle waits all the same.
    let refused = f.configure.call("addons.open", json!({ "path": source })).await.expect_err("no window");
    assert_eq!(refused.message, "the window that asks cannot be shown");
    let found: AddonInspection = f.call("addons.inspect", json!({})).await;
    assert_eq!(found.addon.id, "clock");
    assert_eq!(Path::new(&found.path), source);
    // Asked about once: it waits no longer. And nothing was installed by being opened.
    assert!(f.configure.call("addons.inspect", json!({})).await.is_err());
    assert!(!f.dir.join("addons/clock").exists());
    // Two opened together are asked about one after the other; more than a person opens at once are refused.
    let other = f.dir.join("other.auri-addon");
    std::fs::write(&other, "no bundle").unwrap();
    for path in [&source, &other] {
        let _ = f.configure.call("addons.open", json!({ "path": path })).await;
    }
    let first: AddonInspection = f.call("addons.inspect", json!({})).await;
    assert_eq!(Path::new(&first.path), source);
    assert!(f.configure.call("addons.inspect", json!({})).await.is_err(), "the second is no bundle, and is asked about no more either");
    assert!(f.configure.call("addons.inspect", json!({})).await.is_err());
    let refusals: Vec<String> = {
        let mut said = Vec::new();
        for _ in 0..9 {
            said.push(f.configure.call("addons.open", json!({ "path": source })).await.expect_err("no window").message);
        }
        said
    };
    assert_eq!(refusals[7], "the window that asks cannot be shown");
    assert_eq!(refusals[8], "too many add-ons wait to be asked about");
    // What is installed is the file that was asked about, by its name.
    assert!(f.configure.call("addons.install", json!({})).await.is_err());
    for path in ["clock-source", "", "/no/such/file.auri-addon"] {
        assert!(f.configure.call("addons.inspect", json!({ "path": path })).await.is_err(), "{path:?}");
        assert!(f.configure.call("addons.install", json!({ "path": path })).await.is_err(), "{path:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_add_on_removed_on_the_disk_takes_its_shortcuts_with_it_and_only_what_was_asked_about_is_installed() {
    let (f, mut asks) = with_addons("addons-rescan", false);
    let source = laid_out(&f.dir);
    // Another add-on, or another version, than the one the user said yes to is not installed.
    for (id, version) in [("clock", "2.0"), ("watch", "1.0")] {
        let refused = f.configure.call("addons.install", json!({ "path": source, "id": id, "version": version })).await.expect_err("another");
        assert!(refused.message.contains("another add-on"), "{}", refused.message);
    }
    assert!(!f.dir.join("addons/clock").exists());
    let _: AddonChanged = f.call("addons.install", json!({ "path": source, "id": "clock", "version": "1.0" })).await;
    let given: KeymapPreviewResult = f.call("keymap.preview", json!({"edit": {"op": "add", "gesture": "auri+f12", "command": "addon:clock:title", "reassign": true}})).await;
    let _: KeymapSetResult = f.call("keymap.set", serde_json::to_value(KeymapSet { entries: given.entries.clone() }).unwrap()).await;
    assert!(f.keymap().contains("addon:clock:title"), "{}", f.keymap());
    // Word of a change on the disk that changed nothing: the shortcut stays, and whoever
    // told learns where this Auri keeps its add-ons.
    let kept: auri_protocol::AddonsKept = f.call("addons.rescan", json!({})).await;
    assert_eq!(Path::new(&kept.dir), f.dir.join("addons"));
    assert!(f.keymap().contains("addon:clock:title"), "{}", f.keymap());
    // ChangedText as `auri addon remove` removes it, and Auri told: its shortcut goes, the key is its old command's.
    f.configure.addons.as_ref().unwrap().store().remove("clock").expect("removed");
    let _: auri_protocol::AddonsKept = f.call("addons.rescan", json!({})).await;
    assert!(!f.keymap().contains("addon:clock") && !f.keymap().contains("\n[[unbind]]"), "{}", f.keymap());
    let shown: KeymapPreviewResult = f.call("keymap.preview", Json::Null).await;
    assert_eq!(command_on(&shown, "auri+f12").as_deref(), Some("read.time"));
    assert_eq!(command_on(&shown, "auri+control+shift+h"), None);
    // Its documentation: a short text goes to a window of Auri's, and is shown when the state owner says so.
    std::fs::write(source.join("addon.toml"), "id = \"clock\"\nname = \"Clock\"\nversion = \"1.0\"\ndoc = \"readme.md\"\n").unwrap();
    std::fs::create_dir_all(source.join("doc/en")).unwrap();
    std::fs::write(source.join("doc/en/readme.md"), "How the clock is used.").unwrap();
    let _: AddonChanged = f.call("addons.install", json!({ "path": source })).await;
    let answered = tokio::spawn(async move {
        loop {
            match asks.recv().await {
                Some(auri_control::AddonAsk::Message { title, text, reply }) => {
                    let _ = reply.send(true);
                    return (title, text);
                }
                Some(_) => continue,
                None => panic!("the host is gone"),
            }
        }
    });
    let help: auri_protocol::AddonHelp = f.call("addons.help", json!({ "id": "clock" })).await;
    assert!(help.shown);
    assert_eq!(answered.await.unwrap(), ("Clock".to_string(), "How the clock is used.".to_string()));
    // With nobody to show it, it is not shown; and an add-on without documentation has none.
    let help: auri_protocol::AddonHelp = f.call("addons.help", json!({ "id": "clock" })).await;
    assert!(!help.shown);
    let help: auri_protocol::AddonHelp = f.call("addons.help", json!({ "id": "nothing" })).await;
    assert!(!help.shown);
}
