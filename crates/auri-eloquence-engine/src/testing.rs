//! The languages and tables for tests: `AURI_ELOQUENCE_DATA` names their folder, or else it is where
//! `eloquence/build.sh` puts them. A test that needs them passes without them.

use std::path::{Path, PathBuf};

pub fn data() -> Option<PathBuf> {
    let named = std::env::var_os("AURI_ELOQUENCE_DATA").filter(|v| !v.is_empty()).map(PathBuf::from);
    let folder = named.unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/eloquence"));
    folder.join(crate::klatt::tables::FILE).is_file().then_some(folder)
}

pub fn tables_are_loaded() -> bool {
    data().is_some_and(|folder| crate::klatt::tables::load(&folder).is_ok())
}
