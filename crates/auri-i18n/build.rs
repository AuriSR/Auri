//! Puts the translations of `po/` into the program: the English texts of
//! `po/auri.pot`, sorted, and for each language its texts in the same order.
//! A text that is not finished or has a fault is left out, and is said in
//! English. The tests of `auri` name the faults.
#![forbid(unsafe_code)]

#[path = "src/po.rs"]
#[allow(dead_code)]
mod po;
#[path = "src/plural.rs"]
#[allow(dead_code)]
mod plural;

use std::collections::HashMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// A language that says nothing of numbers has one form for one and one for the others.
const PLURALS: &str = "nplurals=2; plural=(n != 1);";

fn main() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../po");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo says where"));
    println!("cargo:rerun-if-changed={}", folder.display());
    let read = |path: &Path| {
        println!("cargo:rerun-if-changed={}", path.display());
        let source = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        po::parse(&source).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    let mut keys: Vec<String> = read(&folder.join("auri.pot")).entries.iter().map(po::Entry::key).collect();
    keys.sort_unstable();
    keys.dedup();
    let mut files: Vec<PathBuf> = std::fs::read_dir(&folder)
        .expect("the translations")
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "po"))
        .collect();
    files.sort();
    let mut built = String::new();
    for file in &files {
        let code = file.file_stem().and_then(|s| s.to_str()).expect("a language's code");
        let catalog = read(file);
        let plurals = catalog.field("Plural-Forms").unwrap_or(PLURALS);
        let forms = plural::Plurals::parse(plurals).unwrap_or_else(|| panic!("{}: Plural-Forms cannot be read", file.display())).forms;
        let texts: HashMap<String, String> = catalog
            .entries
            .iter()
            .filter(|e| e.translated() && e.fault(forms).is_none())
            .map(|e| (e.key(), e.translations.join("\u{1}")))
            .collect();
        let text: String = keys.iter().flat_map(|key| [texts.get(key).map_or("", String::as_str), "\0"]).collect();
        std::fs::write(out.join(format!("{code}.texts")), text).expect("the texts are written");
        writeln!(built, "    ({code:?}, {plurals:?}, include_str!(concat!(env!(\"OUT_DIR\"), \"/{code}.texts\"))),").expect("a string");
    }
    std::fs::write(out.join("keys.texts"), keys.iter().flat_map(|key| [key.as_str(), "\0"]).collect::<String>()).expect("the keys are written");
    let source = format!("const KEYS: &str = include_str!(concat!(env!(\"OUT_DIR\"), \"/keys.texts\"));\nconst BUILT: &[Built] = &[\n{built}];\n");
    std::fs::write(out.join("catalogs.rs"), source).expect("the catalogs are written");
}
