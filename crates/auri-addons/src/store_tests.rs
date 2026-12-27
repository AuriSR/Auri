//! The store of the add-ons, with add-ons laid out in a scratch directory.

use super::*;
use crate::bundle::tests::{lay_out, Scratch};
use serde_json::json;

const AURI: &str = "0.1.0";

#[test]
fn an_add_on_is_installed_updated_disabled_and_removed() {
    let scratch = Scratch::new("store");
    let store = Store::new(scratch.0.join("config"));
    assert_eq!(store.installed(AURI), (Vec::new(), Vec::new()));
    // From a bundle.
    let source = lay_out(&scratch.0, "clock", "1.0.0");
    let packed = scratch.0.join("clock.auri-addon");
    bundle::pack(&source, &packed).expect("packed");
    let installed = store.install(&packed, AURI).expect("installed");
    assert_eq!((installed.manifest.version.as_str(), installed.enabled, installed.runs()), ("1.0.0", true, true));
    assert!(installed.program().is_file());
    assert_eq!(installed.doc("tr"), Some(installed.dir.join("doc/en/readme.md")));
    // What the user decides stays over an update, which comes from a directory this time.
    store.set_enabled("clock", false).expect("disabled");
    store.set_settings("clock", [("loud".to_string(), json!(true)), ("gap".to_string(), json!(0.7)), ("list".to_string(), json!([1]))].into()).expect("settings");
    let newer = lay_out(&scratch.0, "clock", "1.1.0");
    fs::write(newer.join("extra.txt"), "x").expect("file");
    let updated = store.install(&newer, AURI).expect("updated");
    assert_eq!((updated.manifest.version.as_str(), updated.enabled, updated.runs()), ("1.1.0", false, false));
    assert!(updated.dir.join("extra.txt").is_file());
    assert_eq!(store.settings("clock"), [("gap".to_string(), json!(0.7)), ("loud".to_string(), json!(true))].into());
    store.set_enabled("clock", true).expect("enabled");
    assert!(store.find("clock", AURI).expect("there").enabled);
    // A second one; they are listed by name.
    store.install(&lay_out(&scratch.0, "alarm", "2.0"), AURI).expect("installed");
    let names: Vec<String> = store.installed(AURI).0.into_iter().map(|i| i.manifest.id).collect();
    assert_eq!(names, ["alarm", "clock"]);
    // Removed, with what was decided about it.
    store.remove("clock").expect("removed");
    assert!(store.find("clock", AURI).is_none() && store.settings("clock").is_empty());
    assert!(matches!(store.remove("clock"), Err(StoreError::NotInstalled(_))));
    assert!(matches!(store.set_enabled("../alarm", false), Err(StoreError::NotInstalled(_))));
    // Nothing of the work is left beside the add-ons.
    let left: Vec<String> = fs::read_dir(store.dir()).expect("dir").flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left, ["alarm"]);
}

#[test]
fn what_cannot_run_here_is_not_installed_and_what_is_no_add_on_is_named() {
    let scratch = Scratch::new("refused");
    let store = Store::new(scratch.0.join("config"));
    let source = lay_out(&scratch.0, "future", "1.0");
    fs::write(source.join("addon.toml"), "id = \"future\"\nname = \"Future\"\nversion = \"1.0\"\nminimum_auri_version = \"9.0\"\n").expect("manifest");
    assert!(matches!(store.install(&source, AURI), Err(StoreError::Incompatible(Compatibility::NeedsNewerAuri { .. }))));
    let no_program = lay_out(&scratch.0, "empty", "1.0");
    fs::remove_file(bundle::program_in(&no_program)).expect("removed");
    assert!(matches!(store.install(&no_program, AURI), Err(StoreError::Incompatible(Compatibility::NoProgram { .. }))));
    assert!(!store.dir().join("future").exists() && !store.dir().join("empty").exists());
    // A directory someone put there under another name than its manifest's, and a stray file.
    store.install(&lay_out(&scratch.0, "good", "1.0"), AURI).expect("installed");
    fs::rename(store.dir().join("good"), store.dir().join("renamed")).expect("renamed");
    fs::write(store.dir().join("note.txt"), "x").expect("file");
    fs::create_dir(store.dir().join(".incoming-1-1")).expect("left behind");
    let (found, problems) = store.installed(AURI);
    assert!(found.is_empty());
    assert_eq!(problems.len(), 1);
    assert!(problems[0].starts_with("renamed: "), "{problems:?}");
    // An update cut short between its two moves: the version that was installed is put back.
    fs::rename(store.dir().join("renamed"), store.dir().join(".old-1-2")).expect("moved aside");
    // A program another test starts at this moment holds what this one had open until it runs: a moment.
    for _ in 0..100 {
        store.clean();
        if !store.dir().join(".incoming-1-1").exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!store.dir().join(".incoming-1-1").exists() && !store.dir().join(".old-1-2").exists());
    assert!(store.find("good", AURI).is_some());
    // While another changes the add-ons, nothing of its work is taken away.
    fs::create_dir(store.dir().join(".incoming-1-3")).expect("in work");
    let other = fs::File::open(store.dir()).expect("the directory");
    other.lock().expect("locked");
    store.clean();
    assert!(store.dir().join(".incoming-1-3").exists());
    drop(other);
    for _ in 0..100 {
        store.clean();
        if !store.dir().join(".incoming-1-3").exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!store.dir().join(".incoming-1-3").exists());
    // A state file that cannot be read costs the decisions, not the add-ons;
    // and what it held is set aside when the next decision is written.
    let state = scratch.0.join("config/addons-state.toml");
    fs::write(&state, "disabled = [").expect("broken");
    assert!(store.find("good", AURI).expect("there").enabled);
    store.set_enabled("good", false).expect("disabled");
    assert_eq!(fs::read_to_string(scratch.0.join("config/addons-state.toml.broken")).expect("set aside"), "disabled = [");
    assert!(!store.find("good", AURI).expect("there").enabled);
    // Nothing is kept for an add-on that is not installed.
    assert!(matches!(store.set_settings("gone", Default::default()), Err(StoreError::NotInstalled(_))));
    assert!(matches!(store.set_settings("../good", Default::default()), Err(StoreError::NotInstalled(_))));
}

#[test]
fn decisions_written_at_the_same_time_are_all_kept() {
    let scratch = Scratch::new("together");
    let store = Store::new(scratch.0.join("config"));
    let ids: Vec<String> = (0..8).map(|n| format!("addon{n}")).collect();
    for id in &ids {
        store.install(&lay_out(&scratch.0, id, "1.0"), AURI).expect("installed");
    }
    std::thread::scope(|scope| {
        for id in &ids {
            let store = store.clone();
            scope.spawn(move || {
                store.set_enabled(id, false).expect("disabled");
                store.set_settings(id, [("n".to_string(), json!(1))].into()).expect("settings");
            });
        }
    });
    for id in &ids {
        assert!(!store.find(id, AURI).expect("there").enabled, "{id}");
        assert_eq!(store.settings(id), [("n".to_string(), json!(1))].into(), "{id}");
    }
    // Nothing of the writing is left beside the file.
    let left: Vec<String> = fs::read_dir(scratch.0.join("config")).expect("dir").flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left.len(), 2, "{left:?}");
}
