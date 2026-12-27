//! Puts the symbols of every language, and the words that stand for its
//! letters, into the crate, compressed: a file `symbols.dic`, `cldr.dic` or
//! `characterDescriptions.dic` in `data/locale/<locale>`, NVDA's structure,
//! is all that a language needs.

use flate2::{write::DeflateEncoder, Compression};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

const LOCALES: &str = "data/locale";

/// The file `name` of `locale`, compressed beside what is generated: how
/// the generated table names it.
fn packed(locale: &str, name: &str, out: &Path) -> String {
    let source = Path::new(LOCALES).join(locale).join(name);
    let Ok(text) = std::fs::read(&source) else { return "None".into() };
    // Not of a file that is not there: cargo would build again every time. One that is added changes the directory.
    println!("cargo:rerun-if-changed={}", source.display());
    // NVDA's files are written in UTF-8, but for one, which is in Latin 1.
    let text = String::from_utf8(text).unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect());
    let mut packer = DeflateEncoder::new(Vec::new(), Compression::best());
    let packed = packer.write_all(text.as_bytes()).and_then(|()| packer.finish()).expect("compressing in memory");
    let file = format!("{locale}.{name}");
    std::fs::write(out.join(&file), packed).expect("the build directory can be written");
    format!("Some(include_bytes!({file:?}))")
}

fn main() {
    println!("cargo:rerun-if-changed={LOCALES}");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo gives it"));
    let mut locales: Vec<String> = std::fs::read_dir(LOCALES)
        .expect("the symbols are part of the source")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();
    locales.sort();
    let mut table = format!("/// Every language, by name in order.\nstatic LOCALES: [Locale; {}] = [\n", locales.len());
    for locale in &locales {
        let [symbols, cldr, descriptions] = ["symbols.dic", "cldr.dic", "characterDescriptions.dic"].map(|name| packed(locale, name, &out));
        writeln!(table, "    Locale {{ name: {locale:?}, symbols: {symbols}, cldr: {cldr}, descriptions: {descriptions}, words: OnceLock::new() }},")
            .expect("writing to a string");
    }
    table.push_str("];\n");
    std::fs::write(out.join("locales.rs"), table).expect("the build directory can be written");
}
