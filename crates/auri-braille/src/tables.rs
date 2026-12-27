//! The braille tables of liblouis there are to choose from: those that say
//! what they are called, as the files made to be chosen do and the parts
//! they are made of do not.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// What a table says of itself is at its beginning.
const HEAD: u64 = 8 * 1024;
/// Tables listed at most; liblouis has about two hundred.
const MAX_TABLES: usize = 1000;
/// Tables that say nothing of themselves, as NVDA calls them.
const NAMED_HERE: [(&str, &str); 2] = [("tr-g1.ctb", "Turkish grade 1"), ("tr-g2.ctb", "Turkish grade 2")];

/// The tables text can be shown in or, `typed`, braille typed is read with: the file of each and
/// what it is called, by name.
pub fn listed(typed: bool) -> Vec<(String, String)> {
    listed_in(&crate::translate::search_path(), typed)
}

fn listed_in(folders: &[PathBuf], typed: bool) -> Vec<(String, String)> {
    // A file of the first folder is the one liblouis reads.
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    for folder in folders {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(file) = entry.file_name().into_string() else { continue };
            let table = matches!(Path::new(&file).extension().and_then(|e| e.to_str()), Some("ctb" | "utb" | "tbl"));
            if !table || found.contains_key(&file) || found.len() >= MAX_TABLES {
                continue;
            }
            let named = NAMED_HERE.iter().find(|(of, _)| *of == file).map(|(_, name)| name.to_string());
            if let Some(name) = named.or_else(|| name_of(&entry.path(), typed)) {
                found.insert(file, name);
            }
        }
    }
    let mut tables: Vec<(String, String)> = found.into_iter().collect();
    tables.sort_by_cached_key(|(_, name)| name.to_lowercase());
    // Two called the same are told apart by their files.
    let same: Vec<bool> = tables.iter().map(|(_, name)| tables.iter().filter(|(_, other)| other == name).count() > 1).collect();
    for ((file, name), _) in tables.iter_mut().zip(same).filter(|(_, same)| *same) {
        *name = format!("{name} ({file})");
    }
    tables
}

/// What the table at `path` is called. `None` for one that does not say, or that only goes the other way.
fn name_of(path: &Path, typed: bool) -> Option<String> {
    // Never a pipe or a device, which would not end.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut head = Vec::new();
    std::fs::File::open(path).ok()?.take(HEAD).read_to_end(&mut head).ok()?;
    let head = String::from_utf8_lossy(&head);
    // `#-display-name: English contracted braille`, `#+direction:forward`
    let says = |key: &str| {
        head.lines().filter_map(|l| l.strip_prefix("#-").or_else(|| l.strip_prefix("#+"))).find_map(|l| {
            let (name, value) = l.split_once(':')?;
            (name.trim() == key).then(|| value.trim().to_string()).filter(|v| !v.is_empty())
        })
    };
    let other_way = if typed { "forward" } else { "backward" };
    (says("direction").as_deref() != Some(other_way)).then(|| says("display-name")).flatten().map(|name| name.chars().take(120).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_that_say_what_they_are_called_are_listed_by_name() {
        let base = std::env::temp_dir().join(format!("auri-tables-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (own, installed) = (base.join("own"), base.join("installed"));
        for (folder, file, text) in [
            (&own, "en.ctb", "#-display-name: English, mine\n"),
            (&installed, "en.ctb", "#-display-name: English\n"),
            (&installed, "tr-g1.ctb", "# nothing said\n"),
            (&installed, "de.tbl", "# a table\n#-index-name: German\n#-display-name:  German braille \n#+direction:both\n"),
            (&installed, "x1.utb", "#-display-name: Same\n"),
            (&installed, "x2.utb", "#-display-name: Same\n"),
            (&installed, "back.ctb", "#-display-name: Only read\n#+direction:backward\n"),
            (&installed, "chars.cti", "#-display-name: A part\n"),
            (&installed, "part.ctb", "include chars.cti\n"),
        ] {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join(file), text).unwrap();
        }
        let folders = [own, installed, base.join("none")];
        assert!(listed_in(&folders, true).iter().any(|(file, _)| file == "back.ctb"));
        let listed = listed_in(&folders, false);
        let listed: Vec<(&str, &str)> = listed.iter().map(|(file, name)| (file.as_str(), name.as_str())).collect();
        assert_eq!(
            listed,
            [
                ("en.ctb", "English, mine"),
                ("de.tbl", "German braille"),
                ("x1.utb", "Same (x1.utb)"),
                ("x2.utb", "Same (x2.utb)"),
                ("tr-g1.ctb", "Turkish grade 1"),
            ]
        );
        std::fs::remove_dir_all(&base).unwrap();
    }
}
