//! An add-on's bundle: the one file an add-on is shared as and installed
//! from, a zip archive like NVDA's `.nvda-addon`, named `*.auri-addon`.
//!
//! ```text
//! addon.toml               the manifest
//! bin/x86_64/addon         the add-on's program, for each processor it is built for
//! doc/en/readme.md         its documentation, by language
//! …                        whatever else the add-on reads from where it is installed
//! ```
//!
//! A bundle comes from somewhere else: nothing in it is trusted. Its files
//! are counted and measured before any is written, none may leave the
//! directory it is unpacked into, and a link is refused. Only the programs
//! in `bin/` are made executable, whatever the archive says.

use crate::manifest::{Manifest, ManifestError, MANIFEST_FILE, MAX_MANIFEST_BYTES};
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

/// How a bundle's file name ends.
pub const EXTENSION: &str = "auri-addon";
/// The name of the add-on's program in `bin/<processor>/`.
pub const PROGRAM: &str = "addon";
/// The files a bundle may hold.
pub const MAX_FILES: usize = 2000;
/// What a bundle may hold unpacked, in bytes.
pub const MAX_UNPACKED: u64 = 256 * 1024 * 1024;

/// Why a bundle cannot be made or used.
#[derive(Debug)]
pub enum BundleError {
    Io(io::Error),
    /// Not a zip archive, or a broken one.
    NotABundle(String),
    /// It holds no manifest.
    NoManifest,
    Manifest(ManifestError),
    /// It holds something a bundle may not: what, and why.
    Refused { name: String, why: &'static str },
    TooLarge,
}

impl std::fmt::Display for BundleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BundleError::Io(e) => write!(f, "{e}"),
            BundleError::NotABundle(why) => write!(f, "this is not an add-on bundle: {why}"),
            BundleError::NoManifest => write!(f, "this is not an add-on bundle: it holds no {MANIFEST_FILE}"),
            BundleError::Manifest(e) => write!(f, "{e}"),
            BundleError::Refused { name, why } => write!(f, "the bundle holds {name:?}, {why}"),
            BundleError::TooLarge => f.write_str("the bundle holds more than an add-on may"),
        }
    }
}

impl std::error::Error for BundleError {}

impl From<io::Error> for BundleError {
    fn from(e: io::Error) -> Self {
        BundleError::Io(e)
    }
}

impl From<ManifestError> for BundleError {
    fn from(e: ManifestError) -> Self {
        BundleError::Manifest(e)
    }
}

fn broken(e: zip::result::ZipError) -> BundleError {
    match e {
        zip::result::ZipError::Io(e) => BundleError::Io(e),
        other => BundleError::NotABundle(other.to_string()),
    }
}

/// Where the program of an add-on installed in `dir` is, for this computer's processor.
pub fn program_in(dir: &Path) -> PathBuf {
    dir.join("bin").join(std::env::consts::ARCH).join(PROGRAM)
}

/// The path of an entry inside the directory an add-on lives in: plain
/// names only, none hidden at the top (Auri's own names begin with a dot).
fn inside(name: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for part in name.components() {
        match part {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            _ => return None,
        }
    }
    let first = out.components().next()?;
    (!first.as_os_str().to_string_lossy().starts_with('.')).then_some(out)
}

/// Read the manifest of the add-on in the directory `dir`.
pub fn manifest_in(dir: &Path) -> Result<Manifest, BundleError> {
    let path = dir.join(MANIFEST_FILE);
    let meta = fs::symlink_metadata(&path).map_err(|e| if e.kind() == io::ErrorKind::NotFound { BundleError::NoManifest } else { BundleError::Io(e) })?;
    if !meta.is_file() || meta.len() > MAX_MANIFEST_BYTES {
        return Err(BundleError::NoManifest);
    }
    Ok(Manifest::parse(&fs::read_to_string(&path)?)?)
}

/// Read the manifest of the bundle at `path`, and whether the bundle brings
/// a program for this computer, without unpacking it.
pub fn inspect(path: &Path) -> Result<(Manifest, bool), BundleError> {
    let mut archive = zip::ZipArchive::new(fs::File::open(path)?).map_err(broken)?;
    if archive.len() > MAX_FILES {
        return Err(BundleError::TooLarge);
    }
    let wanted = Path::new("bin").join(std::env::consts::ARCH).join(PROGRAM);
    let mut manifest = None;
    let mut has_program = false;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(broken)?;
        let Some(name) = entry.enclosed_name() else { continue };
        if name == Path::new(MANIFEST_FILE) && entry.is_file() {
            if entry.size() > MAX_MANIFEST_BYTES {
                return Err(BundleError::NoManifest);
            }
            let mut text = String::new();
            entry.take(MAX_MANIFEST_BYTES).read_to_string(&mut text)?;
            manifest = Some(Manifest::parse(&text)?);
        } else if name == wanted && entry.is_file() {
            has_program = true;
        }
    }
    manifest.map(|m| (m, has_program)).ok_or(BundleError::NoManifest)
}

/// Unpack the bundle at `path` into the new directory `into`, which must
/// not exist: all of it, or nothing (what was written is taken away again).
pub fn unpack(path: &Path, into: &Path) -> Result<Manifest, BundleError> {
    let mut archive = zip::ZipArchive::new(fs::File::open(path)?).map_err(broken)?;
    if archive.len() > MAX_FILES {
        return Err(BundleError::TooLarge);
    }
    // Everything is looked at before anything is written.
    let mut total = 0u64;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(broken)?;
        let refused = |why| BundleError::Refused { name: String::from_utf8_lossy(entry.name_raw()).into_owned(), why };
        if entry.is_symlink() {
            return Err(refused("a link"));
        }
        if entry.enclosed_name().as_deref().and_then(inside).is_none() {
            return Err(refused("which would lie outside the add-on"));
        }
        total = total.saturating_add(entry.size());
        if total > MAX_UNPACKED {
            return Err(BundleError::TooLarge);
        }
    }
    fs::create_dir(into)?;
    let written = write_all(&mut archive, into).and_then(|()| manifest_in(into));
    if written.is_err() {
        let _ = fs::remove_dir_all(into);
    }
    written
}

fn write_all(archive: &mut zip::ZipArchive<fs::File>, into: &Path) -> Result<(), BundleError> {
    // What the archive says of sizes is not believed while writing either.
    let mut left = MAX_UNPACKED;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(broken)?;
        let Some(name) = entry.enclosed_name().as_deref().and_then(inside) else { continue };
        let to = into.join(&name);
        if entry.is_dir() {
            fs::create_dir_all(&to)?;
            continue;
        }
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        // Programs are those in `bin/`, and nothing else is one.
        let mode = if name.starts_with("bin") { 0o755 } else { 0o644 };
        let mut file = fs::OpenOptions::new().write(true).create_new(true).mode(mode).open(&to)?;
        let copied = io::copy(&mut (&mut entry).take(left + 1), &mut file)?;
        if copied > left {
            return Err(BundleError::TooLarge);
        }
        left -= copied;
        file.set_permissions(fs::Permissions::from_mode(mode))?;
    }
    Ok(())
}

/// Every file under `dir`, relative to it, in a stable order. Links are
/// left out: a bundle holds none.
fn files_under(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(relative) = pending.pop() {
        for entry in fs::read_dir(dir.join(&relative))? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = relative.join(entry.file_name());
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Make the bundle `to` of the add-on laid out in the directory `dir` (its
/// manifest, `bin/`, `doc/` and the rest). The manifest is checked first,
/// and nothing is made that could not be installed. A bundle that was at
/// `to` stays until the new one is whole.
pub fn pack(dir: &Path, to: &Path) -> Result<Manifest, BundleError> {
    let manifest = manifest_in(dir)?;
    let files: Vec<PathBuf> = files_under(dir)?.into_iter().filter(|f| inside(f).is_some()).collect();
    if files.len() > MAX_FILES {
        return Err(BundleError::TooLarge);
    }
    let mut total = 0u64;
    for relative in &files {
        total = total.saturating_add(fs::metadata(dir.join(relative))?.len());
        if total > MAX_UNPACKED {
            return Err(BundleError::TooLarge);
        }
    }
    let mut beside = to.as_os_str().to_owned();
    beside.push(format!(".new-{}", std::process::id()));
    let beside = PathBuf::from(beside);
    let written = write_bundle(dir, files, &beside).and_then(|()| Ok(fs::rename(&beside, to)?));
    if written.is_err() {
        let _ = fs::remove_file(&beside);
    }
    written.map(|()| manifest)
}

fn write_bundle(dir: &Path, files: Vec<PathBuf>, to: &Path) -> Result<(), BundleError> {
    let mut zip = zip::ZipWriter::new(fs::File::create(to)?);
    for relative in files {
        let Some(name) = relative.to_str().map(|n| n.replace(std::path::MAIN_SEPARATOR, "/")) else {
            return Err(BundleError::Refused { name: relative.to_string_lossy().into_owned(), why: "whose name is not text" });
        };
        let mode = if relative.starts_with("bin") { 0o755 } else { 0o644 };
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).unix_permissions(mode);
        zip.start_file(name, options).map_err(broken)?;
        io::copy(&mut fs::File::open(dir.join(&relative))?, &mut zip)?;
    }
    zip.finish().map_err(broken)?.flush()?;
    Ok(())
}

/// The name a bundle of this add-on is given: `clock-1.2.0.auri-addon`.
pub fn file_name(manifest: &Manifest) -> String {
    format!("{}-{}.{EXTENSION}", manifest.id, manifest.version)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A new directory for a test, gone when the test's value is dropped.
    pub(crate) struct Scratch(pub PathBuf);

    impl Scratch {
        pub(crate) fn new(name: &str) -> Scratch {
            static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("auri-addons-{name}-{}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("a scratch directory");
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Lay out an add-on called `id`, version `version`, in a new directory under `root`.
    pub(crate) fn lay_out(root: &Path, id: &str, version: &str) -> PathBuf {
        let dir = root.join(format!("src-{id}-{version}"));
        fs::create_dir_all(program_in(&dir).parent().expect("bin")).expect("bin");
        fs::create_dir_all(dir.join("doc/en")).expect("doc");
        fs::write(dir.join(MANIFEST_FILE), format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"{version}\"\ndoc = \"readme.md\"\n")).expect("manifest");
        fs::write(program_in(&dir), "#!/bin/sh\nexit 0\n").expect("program");
        fs::write(dir.join("doc/en/readme.md"), "# Read me\n").expect("doc");
        dir
    }

    #[test]
    fn an_add_on_is_packed_inspected_and_unpacked_with_only_its_programs_executable() {
        let scratch = Scratch::new("pack");
        let source = lay_out(&scratch.0, "clock", "1.2.0");
        // What a bundle never holds: a link, and Auri's own hidden names.
        std::os::unix::fs::symlink("/etc/passwd", source.join("link")).expect("link");
        fs::write(source.join(".hidden"), "x").expect("hidden");
        let bundle = scratch.0.join(file_name(&manifest_in(&source).expect("manifest")));
        assert_eq!(bundle.file_name().and_then(|n| n.to_str()), Some("clock-1.2.0.auri-addon"));
        assert_eq!(pack(&source, &bundle).expect("packed").id, "clock");
        let (manifest, has_program) = inspect(&bundle).expect("inspected");
        assert_eq!((manifest.version.as_str(), has_program), ("1.2.0", true));
        let into = scratch.0.join("out");
        assert_eq!(unpack(&bundle, &into).expect("unpacked").id, "clock");
        let mode = |p: PathBuf| fs::metadata(p).expect("there").permissions().mode() & 0o777;
        assert_eq!(mode(program_in(&into)), 0o755);
        assert_eq!(mode(into.join("doc/en/readme.md")), 0o644);
        assert!(!into.join("link").exists() && !into.join(".hidden").exists());
        // Where something is already, nothing is unpacked.
        assert!(matches!(unpack(&bundle, &into), Err(BundleError::Io(_))));
        // A project that cannot be packed leaves the bundle made before as it was.
        let before = fs::read(&bundle).expect("the bundle");
        fs::write(source.join(MANIFEST_FILE), "id = ").expect("broken");
        assert!(pack(&source, &bundle).is_err());
        assert_eq!(fs::read(&bundle).expect("the bundle"), before);
        let beside: Vec<String> = fs::read_dir(&scratch.0).expect("dir").flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.contains(".new-")).collect();
        assert!(beside.is_empty(), "{beside:?}");
    }

    /// A zip archive of these entries: (name, content, unix mode).
    pub(crate) fn zip_of(to: &Path, entries: &[(&str, &[u8], u32)]) {
        let mut zip = zip::ZipWriter::new(fs::File::create(to).expect("file"));
        for (name, content, mode) in entries {
            let options = zip::write::SimpleFileOptions::default().unix_permissions(*mode);
            if mode & 0o170000 == 0o120000 {
                zip.add_symlink(*name, String::from_utf8_lossy(content), options).expect("link");
            } else {
                zip.start_file(*name, options).expect("entry");
                zip.write_all(content).expect("content");
            }
        }
        zip.finish().expect("finished");
    }

    #[test]
    fn what_a_bundle_may_not_hold_is_refused_and_nothing_is_left_behind() {
        let scratch = Scratch::new("refuse");
        let manifest: &[u8] = b"id = \"x\"\nname = \"X\"\nversion = \"1\"\n";
        type Entries<'a> = Vec<(&'a str, &'a [u8], u32)>;
        let cases: [(&str, Entries<'_>); 4] = [
            ("outside", vec![(MANIFEST_FILE, manifest, 0o644), ("../evil", b"x", 0o644)]),
            ("link", vec![(MANIFEST_FILE, manifest, 0o644), ("bin/link", b"/bin/sh", 0o120777)]),
            ("no-manifest", vec![("bin/x86_64/addon", b"x", 0o755)]),
            ("bad-manifest", vec![(MANIFEST_FILE, b"id = \"../x\"\nname = \"X\"\nversion = \"1\"\n", 0o644)]),
        ];
        for (name, entries) in cases {
            let bundle = scratch.0.join(format!("{name}.auri-addon"));
            zip_of(&bundle, &entries);
            let into = scratch.0.join(format!("out-{name}"));
            let refused = unpack(&bundle, &into).expect_err(name);
            match name {
                "outside" | "link" => assert!(matches!(refused, BundleError::Refused { .. }), "{name}: {refused}"),
                "no-manifest" => assert!(matches!(refused, BundleError::NoManifest), "{name}: {refused}"),
                _ => assert!(matches!(refused, BundleError::Manifest(_)), "{name}: {refused}"),
            }
            assert!(!into.exists(), "{name} left something behind");
            assert!(!scratch.0.join("evil").exists());
        }
        // A name that begins at the root is taken as one inside the add-on.
        let rooted = scratch.0.join("rooted.auri-addon");
        zip_of(&rooted, &[(MANIFEST_FILE, manifest, 0o644), ("/auri-test-evil/x", b"x", 0o644)]);
        let into = scratch.0.join("out-rooted");
        unpack(&rooted, &into).expect("unpacked");
        assert!(into.join("auri-test-evil/x").is_file() && !Path::new("/auri-test-evil").exists());
        // Two entries of one name, and a file where a directory is: one install, never two readings of it.
        for (name, entries) in [
            ("twice", vec![(MANIFEST_FILE, manifest, 0o644), ("./addon.toml", b"id = \"y\"\nname = \"Y\"\nversion = \"2\"\n" as &[u8], 0o644)]),
            ("file-and-directory", vec![(MANIFEST_FILE, manifest, 0o644), ("data", b"x", 0o644), ("data/more", b"x", 0o644)]),
        ] {
            let bundle = scratch.0.join(format!("{name}.auri-addon"));
            zip_of(&bundle, &entries);
            let into = scratch.0.join(format!("out-{name}"));
            assert!(unpack(&bundle, &into).is_err(), "{name}");
            assert!(!into.exists(), "{name} left something behind");
        }
        // More files than an add-on may hold.
        let many = scratch.0.join("many.auri-addon");
        let names: Vec<String> = (0..=MAX_FILES).map(|n| format!("data/{n}")).collect();
        let mut entries: Entries<'_> = vec![(MANIFEST_FILE, manifest, 0o644)];
        entries.extend(names.iter().map(|name| (name.as_str(), b"" as &[u8], 0o644)));
        zip_of(&many, &entries);
        assert!(matches!(inspect(&many), Err(BundleError::TooLarge)));
        let into = scratch.0.join("out-many");
        assert!(matches!(unpack(&many, &into), Err(BundleError::TooLarge)));
        assert!(!into.exists());
        // A file that is no archive at all.
        let not = scratch.0.join("not.auri-addon");
        fs::write(&not, "hello").expect("file");
        assert!(matches!(inspect(&not), Err(BundleError::NotABundle(_))));
        // An executable outside `bin/` comes out as a plain file.
        let sneaky = scratch.0.join("sneaky.auri-addon");
        zip_of(&sneaky, &[(MANIFEST_FILE, manifest, 0o644), ("run.sh", b"#!/bin/sh\n", 0o4755)]);
        let into = scratch.0.join("out-sneaky");
        unpack(&sneaky, &into).expect("unpacked");
        assert_eq!(fs::metadata(into.join("run.sh")).expect("there").permissions().mode() & 0o7777, 0o644);
    }
}
