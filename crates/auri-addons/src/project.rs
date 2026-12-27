//! An add-on while it is written: a Rust project of its author's, with the
//! add-on's manifest and documentation beside the code.
//!
//! ```text
//! Cargo.toml        the project; it depends on the crate in auri-addon/
//! addon.toml        the manifest
//! src/main.rs       the add-on
//! doc/en/readme.md  its documentation, by language
//! data/             whatever else it reads from where it is installed
//! auri-addon/       the crate add-ons are written with, as this Auri has it
//! ```
//!
//! `auri addon new` lays such a project out, and `auri addon pack` builds
//! it and makes the bundle: the manifest, the program built, `doc/` and
//! `data/`.

use crate::bundle::{self, BundleError};
use crate::manifest::{Manifest, MANIFEST_FILE};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The directory of a project the crate add-ons are written with is copied into.
pub const SDK_DIR: &str = "auri-addon";
/// What of a project goes into its bundle as it is, beside the manifest and the program.
const CARRIED: [&str; 2] = ["doc", "data"];

/// Why a project could not be laid out, built or packed.
#[derive(Debug)]
pub enum ProjectError {
    Io(io::Error),
    Bundle(BundleError),
    /// Something of the project is not as it must be: what, in words.
    Invalid(String),
    /// `cargo` could not be run, or did not build the project.
    Build(String),
}

impl std::fmt::Display for ProjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProjectError::Io(e) => write!(f, "{e}"),
            ProjectError::Bundle(e) => write!(f, "{e}"),
            ProjectError::Invalid(why) | ProjectError::Build(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for ProjectError {}

impl From<io::Error> for ProjectError {
    fn from(e: io::Error) -> Self {
        ProjectError::Io(e)
    }
}

impl From<BundleError> for ProjectError {
    fn from(e: BundleError) -> Self {
        ProjectError::Bundle(e)
    }
}

/// Write the crate add-ons are written with into `dir`: its files as
/// (path in the crate, content), in place of those there.
pub fn write_sdk(dir: &Path, files: &[(&str, &str)]) -> io::Result<()> {
    for (path, content) in files {
        let to = dir.join(path);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(to, content)?;
    }
    Ok(())
}

/// The names cargo keeps for the directories it builds into.
const CARGO_OWN: [&str; 4] = ["build", "deps", "examples", "incremental"];

fn quoted(text: &str) -> String {
    toml::Value::String(text.to_string()).to_string()
}

/// Lay out a new project in `dir`, which must not exist or be empty, for
/// an add-on called `name` with the identifier `id`. `sdk` is the crate
/// add-ons are written with (see [`write_sdk`]).
pub fn scaffold(dir: &Path, id: &str, name: &str, sdk: &[(&str, &str)]) -> Result<(), ProjectError> {
    let manifest = Manifest { id: id.to_string(), name: name.trim().to_string(), version: "0.1.0".into(), api: auri_addon::proto::API, doc: Some("readme.md".into()), ..Manifest::default() };
    let manifest = Manifest::parse(&manifest.render()).map_err(|e| ProjectError::Invalid(e.to_string()))?;
    if dir.exists() && fs::read_dir(dir)?.next().is_some() {
        return Err(ProjectError::Invalid(format!("{} is not empty", dir.display())));
    }
    fs::create_dir_all(dir.join("src"))?;
    fs::create_dir_all(dir.join("doc/en"))?;
    // Cargo builds no program under the name of one of its own directories.
    let package = if CARGO_OWN.contains(&id) { format!("addon-{id}") } else { id.to_string() };
    let cargo = format!(
        "[package]\nname = {}\nversion = \"0.1.0\"\nedition = \"2021\"\npublish = false\n\n[dependencies]\n\
         # The crate add-ons are written with, as the Auri that made this project has it.\n\
         # `auri addon sdk .` brings it up to date with a newer Auri.\n\
         auri-addon = {{ path = \"{SDK_DIR}\" }}\n\n[profile.release]\nopt-level = \"s\"\nstrip = true\n\n\
         # The project stands alone, whatever directory it is put in.\n[workspace]\n",
        quoted(&package)
    );
    fs::write(dir.join("Cargo.toml"), cargo)?;
    let about = format!(
        "id = {}\nname = {}\nversion = \"0.1.0\"\n# What the add-on does, for the list of add-ons.\ndescription = \"\"\nauthor = \"\"\n# url = \"https://\"\n\
         # Its documentation: doc/<language>/readme.md\ndoc = \"readme.md\"\n\n\
         # What the add-on needs to be allowed, shown to the user before it is installed:\n\
         #   \"screen\"     to be told what has the focus, of windows and applications, and to read objects and their text\n\
         #   \"speech\"     to be told what Auri says, and to change how it is said\n\
         #   \"clipboard\"  to read and set the clipboard\n\
         #   \"commands\"   to run Auri's own commands\n\
         #   \"control\"    to activate objects, move the focus and the caret, and write into text\n\
         #   \"keys\"       to be told what is typed, to press keys, and to hold the keyboard\n\
         #   \"settings\"   to read and change Auri's settings\n\
         # Speaking, braille, tones, windows that ask something, its own commands and settings need none.\npermissions = []\n\n\
         # Run the program once when the add-on was installed and once before it is removed (on_install, on_uninstall).\n\
         # install_tasks = true\n\n\
         # Its name and description in other languages.\n# [locale.tr]\n# name = \"\"\n# description = \"\"\n",
        quoted(&manifest.id),
        quoted(&manifest.name)
    );
    fs::write(dir.join(MANIFEST_FILE), about)?;
    let code = format!(
        "//! {name}: an add-on for the Auri screen reader.\n\nuse auri_addon::{{Addon, Command}};\n\nfn main() -> std::process::ExitCode {{\n    \
         // The state of the add-on: here, how often its command was run.\n    Addon::new(0u32)\n        \
         .command(\n            Command::new(\"hello\", \"Say hello\").description(\"Says hello, and how often it was asked to.\").gesture(\"auri+control+shift+h\"),\n            \
         |times, auri, _press| {{\n                *times += 1;\n                auri.say(&format!(\"Hello from {{}}, {{}}\", {}, times));\n            }},\n        )\n        .run()\n}}\n",
        format_args!("{:?}", name.trim())
    );
    fs::write(dir.join("src/main.rs"), code)?;
    fs::write(dir.join("doc/en/readme.md"), format!("# {}\n\nWhat this add-on does, and how it is used.\n", name.trim()))?;
    fs::write(dir.join(".gitignore"), "/target\n*.auri-addon\n")?;
    write_sdk(&dir.join(SDK_DIR), sdk)?;
    Ok(())
}

fn cargo(dir: &Path, arguments: &[&str]) -> Command {
    let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.args(arguments).arg("--manifest-path").arg(dir.join("Cargo.toml"));
    command
}

/// The directory cargo builds the project in `dir` into, and the name of the program it builds.
fn program_of(dir: &Path) -> Result<(PathBuf, String), ProjectError> {
    let asked = cargo(dir, &["metadata", "--format-version", "1", "--no-deps"]).output().map_err(|e| ProjectError::Build(format!("cargo could not be run: {e}")))?;
    if !asked.status.success() {
        return Err(ProjectError::Build(format!("cargo does not understand the project: {}", String::from_utf8_lossy(&asked.stderr).trim())));
    }
    let metadata: serde_json::Value = serde_json::from_slice(&asked.stdout).map_err(|e| ProjectError::Build(e.to_string()))?;
    let own = fs::canonicalize(dir.join("Cargo.toml"))?;
    let packages = metadata["packages"].as_array().cloned().unwrap_or_default();
    let package = packages
        .iter()
        .find(|p| p["manifest_path"].as_str().is_some_and(|m| fs::canonicalize(m).is_ok_and(|m| m == own)))
        .ok_or_else(|| ProjectError::Invalid("the project's Cargo.toml names no package".into()))?;
    let programs: Vec<&str> = package["targets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| t["kind"].as_array().is_some_and(|k| k.iter().any(|k| k == "bin")))
        .filter_map(|t| t["name"].as_str())
        .collect();
    let [program] = programs.as_slice() else {
        return Err(ProjectError::Invalid(format!("the project must build one program, and builds {}", programs.len())));
    };
    let target = metadata["target_directory"].as_str().ok_or_else(|| ProjectError::Build("cargo names no directory it builds into".into()))?;
    Ok((PathBuf::from(target), program.to_string()))
}

/// The program `name` among what cargo said it built: each line of
/// `messages` is one thing it built. Cargo names the file itself, which is
/// elsewhere when the user has it build for a named kind of computer.
fn built_now(messages: &[u8], name: &str) -> Option<PathBuf> {
    messages.split(|b| *b == b'\n').filter_map(|line| serde_json::from_slice::<serde_json::Value>(line).ok()).find_map(|message| {
        let program = message["reason"] == "compiler-artifact"
            && message["target"]["name"] == name
            && message["target"]["kind"].as_array().is_some_and(|kinds| kinds.iter().any(|kind| kind == "bin"));
        message["executable"].as_str().filter(|_| program).map(PathBuf::from)
    })
}

/// The program `name` built before in `target`: the one built last, were
/// it built for this computer or for a named kind of one.
fn built_before(target: &Path, name: &str) -> Option<PathBuf> {
    let for_named = fs::read_dir(target).into_iter().flatten().flatten().map(|entry| entry.path().join("release").join(name));
    std::iter::once(target.join("release").join(name))
        .chain(for_named)
        .filter_map(|program| Some((fs::metadata(&program).ok().filter(|m| m.is_file())?.modified().ok()?, program)))
        .max_by_key(|(built, _)| *built)
        .map(|(_, program)| program)
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Build the project in `dir` and lay its add-on out as it is installed,
/// in a directory of its own under what cargo builds into. With `build`
/// false, what was built before is taken.
pub fn stage(dir: &Path, build: bool) -> Result<PathBuf, ProjectError> {
    let manifest = bundle::manifest_in(dir)?;
    let (target, name) = program_of(dir)?;
    let program = if build {
        // What cargo has to say of the code goes to the user as ever; what it built is read here.
        let built = cargo(dir, &["build", "--release", "--message-format=json-render-diagnostics"])
            .stderr(Stdio::inherit())
            .output()
            .map_err(|e| ProjectError::Build(format!("cargo could not be run: {e}")))?;
        if !built.status.success() {
            return Err(ProjectError::Build("cargo did not build the add-on".into()));
        }
        built_now(&built.stdout, &name)
    } else {
        None
    };
    let program = program
        .or_else(|| built_before(&target, &name))
        .filter(|program| program.is_file())
        .ok_or_else(|| ProjectError::Build(format!("the add-on's program is not built: there is no {name} in {}", target.display())))?;
    let staged = target.join("auri-addon-staged").join(&manifest.id);
    if staged.exists() {
        fs::remove_dir_all(&staged)?;
    }
    fs::create_dir_all(&staged)?;
    fs::copy(dir.join(MANIFEST_FILE), staged.join(MANIFEST_FILE))?;
    let to = bundle::program_in(&staged);
    fs::create_dir_all(to.parent().unwrap_or(&staged))?;
    fs::copy(&program, &to)?;
    for carried in CARRIED {
        if dir.join(carried).is_dir() {
            copy_tree(&dir.join(carried), &staged.join(carried))?;
        }
    }
    Ok(staged)
}

/// Build the project in `dir` and make its bundle: `to`, or the bundle's
/// own name in `dir`. Returns where the bundle is, and its manifest.
pub fn pack(dir: &Path, to: Option<&Path>, build: bool) -> Result<(PathBuf, Manifest), ProjectError> {
    let staged = stage(dir, build)?;
    let manifest = bundle::manifest_in(&staged)?;
    let to = to.map_or_else(|| dir.join(bundle::file_name(&manifest)), Path::to_path_buf);
    let manifest = bundle::pack(&staged, &to)?;
    Ok((to, manifest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle::tests::Scratch;

    #[test]
    fn a_new_project_has_a_manifest_that_can_be_used_and_the_crate_beside_it() {
        let scratch = Scratch::new("project");
        let dir = scratch.0.join("my-clock");
        scaffold(&dir, "my-clock", "My \"Clock\"", &[("Cargo.toml", "[package]\n"), ("src/lib.rs", "//! the crate\n")]).expect("laid out");
        let manifest = bundle::manifest_in(&dir).expect("a manifest");
        assert_eq!((manifest.id.as_str(), manifest.name.as_str(), manifest.version.as_str()), ("my-clock", "My \"Clock\"", "0.1.0"));
        assert_eq!(manifest.doc.as_deref(), Some("readme.md"));
        assert!(dir.join("doc/en/readme.md").is_file() && dir.join("auri-addon/src/lib.rs").is_file());
        let cargo: toml::Table = fs::read_to_string(dir.join("Cargo.toml")).expect("there").parse().expect("toml");
        assert_eq!(cargo["package"]["name"].as_str(), Some("my-clock"));
        assert_eq!(cargo["dependencies"]["auri-addon"]["path"].as_str(), Some("auri-addon"));
        let code = fs::read_to_string(dir.join("src/main.rs")).expect("there");
        assert!(code.contains("\"My \\\"Clock\\\"\""), "{code}");
        // Not over something that is there, and not with a name no add-on can have.
        assert!(matches!(scaffold(&dir, "my-clock", "My Clock", &[]), Err(ProjectError::Invalid(_))));
        assert!(matches!(scaffold(&scratch.0.join("other"), "My Clock", "My Clock", &[]), Err(ProjectError::Invalid(_))));
        assert!(!scratch.0.join("other").exists());
        // Its program gives Auri's start what `run` gives.
        assert!(code.contains("fn main() -> std::process::ExitCode {") && code.contains(".run()\n}"), "{code}");
        // An identifier cargo keeps for itself is no name of a program.
        let build = scratch.0.join("build");
        scaffold(&build, "build", "Build", &[]).expect("laid out");
        let cargo: toml::Table = fs::read_to_string(build.join("Cargo.toml")).expect("there").parse().expect("toml");
        assert_eq!(cargo["package"]["name"].as_str(), Some("addon-build"));
        assert_eq!(bundle::manifest_in(&build).expect("a manifest").id, "build");
    }

    #[test]
    fn the_program_is_the_one_cargo_says_it_built_or_the_one_built_last() {
        let messages = concat!(
            r#"{"reason":"compiler-artifact","target":{"name":"auri-addon","kind":["lib"]},"executable":null}"#,
            "\n",
            r#"{"reason":"compiler-artifact","target":{"name":"clock","kind":["bin"]},"executable":"/t/x86_64-unknown-linux-gnu/release/clock"}"#,
            "\nnot json\n",
            r#"{"reason":"build-finished","success":true}"#,
            "\n"
        );
        assert_eq!(built_now(messages.as_bytes(), "clock"), Some(PathBuf::from("/t/x86_64-unknown-linux-gnu/release/clock")));
        assert_eq!(built_now(messages.as_bytes(), "other"), None);
        // Built before: for this computer, or for a named kind of one; the one built last.
        let scratch = Scratch::new("built");
        assert_eq!(built_before(&scratch.0, "clock"), None);
        let plain = scratch.0.join("release/clock");
        let named = scratch.0.join("x86_64-unknown-linux-gnu/release/clock");
        for program in [&plain, &named] {
            fs::create_dir_all(program.parent().expect("a directory")).expect("made");
            fs::write(program, "x").expect("written");
        }
        let earlier = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        fs::File::options().write(true).open(&plain).expect("opened").set_modified(earlier).expect("set");
        assert_eq!(built_before(&scratch.0, "clock"), Some(named.clone()));
        fs::File::options().write(true).open(&named).expect("opened").set_modified(earlier - std::time::Duration::from_secs(60)).expect("set");
        assert_eq!(built_before(&scratch.0, "clock"), Some(plain));
    }
}
