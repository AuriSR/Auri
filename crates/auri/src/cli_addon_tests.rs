//! `auri addon`: what it prints of an add-on, and the crate it writes out.

use super::*;

#[test]
fn what_an_add_on_brings_is_printed_without_control_characters() {
    assert_eq!(plain("Clock\u{1b}]0;x\u{7}\u{1b}[2J\n1.0"), "Clock ]0;x  [2J 1.0");
    // The words of an error about a manifest carry what the manifest holds.
    let dir = std::env::temp_dir().join(format!("auri-cli-addon-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(auri_addons::MANIFEST_FILE), "id = \"clock\"\nname = \"Clock\"\nversion = \"1.0\"\n[locale.tr]\n\"\\u001b[2J\" = \"x\"\n").unwrap();
    let refused = Store::inspect(&dir, env!("CARGO_PKG_VERSION")).expect_err("no manifest").to_string();
    assert!(!plain(&refused).chars().any(char::is_control), "{refused:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The lines of `manifest` in the table `[dependencies]`.
fn dependencies(manifest: &str) -> Vec<&str> {
    manifest.lines().skip_while(|l| l.trim() != "[dependencies]").skip(1).take_while(|l| !l.starts_with('[')).filter(|l| l.contains('=')).collect()
}

#[test]
fn the_crate_written_out_for_add_ons_is_the_one_auri_is_built_with() {
    let read = |path: &str| std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    // Every source file of the crate is written out.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../auri-addon/src");
    let mut sources: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(&root).expect("the crate") {
        let entry = entry.expect("an entry");
        let name = entry.file_name().to_string_lossy().into_owned();
        // The parts of a module are in a folder of its name.
        if entry.path().is_dir() {
            for part in std::fs::read_dir(entry.path()).expect("a module's folder") {
                sources.push(format!("src/{name}/{}", part.expect("an entry").file_name().to_string_lossy()));
            }
        } else {
            sources.push(format!("src/{name}"));
        }
    }
    sources.sort();
    let mut written: Vec<&str> = SDK.iter().map(|(name, _)| *name).filter(|name| name.starts_with("src/")).collect();
    written.sort_unstable();
    assert_eq!(written, sources);
    // Its manifest, written by hand for a project outside Auri's workspace, says what the workspace says.
    let (own, workspace, written) = (read("../auri-addon/Cargo.toml"), read("../../Cargo.toml"), SDK[0].1);
    let of_workspace = |key: &str| workspace.lines().find(|l| l.starts_with(&format!("{key} = "))).unwrap_or_else(|| panic!("the workspace has no {key}")).to_string();
    for key in ["version", "edition", "rust-version"] {
        assert!(written.lines().any(|l| l == of_workspace(key)), "{key} differs from the workspace's");
    }
    let wanted: Vec<String> = dependencies(&own).iter().map(|l| of_workspace(l.split('.').next().expect("a name").trim())).collect();
    assert_eq!(dependencies(written), wanted);
}
