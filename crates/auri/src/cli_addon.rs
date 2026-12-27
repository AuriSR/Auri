//! `auri addon`: the add-ons from the command line. What is installed is
//! changed on the disk, as the Add-ons window changes it through the
//! running Auri, and a running Auri is told to follow.
//!
//! Writing an add-on begins here too: `auri addon new` lays out a Rust
//! project with the crate add-ons are written with, `auri addon dev`
//! builds it and puts it into the running Auri, and `auri addon pack`
//! makes the one file it is shared as.

use crate::cli::{EXIT_FAILURE, EXIT_OK, EXIT_USAGE};
use auri_addons::{project, Compatibility, Installed, Manifest, Store};
use auri_protocol::{method, AddonPath, AddonsKept, Client, ClientError};
use clap::Subcommand;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

/// Print one line. A reader that went away does not end the command, as
/// it ends those that only print: what was begun here (an installation)
/// is finished.
fn say(line: std::fmt::Arguments<'_>) {
    let _ = writeln!(std::io::stdout().lock(), "{line}");
}

macro_rules! out {
    ($($arg:tt)*) => {
        say(format_args!($($arg)*))
    };
}

/// The crate add-ons are written with, as this Auri was built with it.
const SDK: [(&str, &str); 14] = [
    ("Cargo.toml", include_str!("addon_sdk_cargo.toml")),
    ("src/lib.rs", include_str!("../../auri-addon/src/lib.rs")),
    ("src/auri.rs", include_str!("../../auri-addon/src/auri.rs")),
    ("src/builder.rs", include_str!("../../auri-addon/src/builder.rs")),
    ("src/listen.rs", include_str!("../../auri-addon/src/listen.rs")),
    ("src/more.rs", include_str!("../../auri-addon/src/more.rs")),
    ("src/reach.rs", include_str!("../../auri-addon/src/reach.rs")),
    ("src/proto.rs", include_str!("../../auri-addon/src/proto.rs")),
    ("src/proto/asks.rs", include_str!("../../auri-addon/src/proto/asks.rs")),
    ("src/proto/events.rs", include_str!("../../auri-addon/src/proto/events.rs")),
    ("src/proto/tests.rs", include_str!("../../auri-addon/src/proto/tests.rs")),
    ("src/proto/things.rs", include_str!("../../auri-addon/src/proto/things.rs")),
    ("src/runtime.rs", include_str!("../../auri-addon/src/runtime.rs")),
    ("src/tests.rs", include_str!("../../auri-addon/src/tests.rs")),
];

#[derive(Subcommand)]
pub enum AddonAction {
    /// List the add-ons installed.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Say what an add-on is: one installed, by its identifier, or the file of one.
    Info { addon: String },
    /// Install an add-on from its file (`*.auri-addon`), in place of the version installed.
    Install {
        file: PathBuf,
        /// Do not ask before installing.
        #[arg(long, short)]
        yes: bool,
    },
    /// Remove an add-on, with its settings.
    Remove { id: String },
    /// Enable an add-on that was disabled.
    Enable { id: String },
    /// Disable an add-on: it stays installed and is not run.
    Disable { id: String },
    /// Start writing an add-on: lay out a Rust project in a new directory.
    New {
        dir: PathBuf,
        /// The add-on's identifier: lower-case letters, digits and hyphens. The directory's name when not given.
        #[arg(long)]
        id: Option<String>,
        /// What the add-on is called. Its identifier when not given.
        #[arg(long)]
        name: Option<String>,
    },
    /// Build the add-on of a project and install it, for trying it out: a running Auri starts it at once.
    Dev {
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Build the add-on of a project and make the file it is shared as.
    Pack {
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Where the file is written; in the project, under the add-on's own name, when not given.
        #[arg(long, short, value_name = "FILE")]
        out: Option<PathBuf>,
        /// Take what was built before instead of building.
        #[arg(long)]
        no_build: bool,
    },
    /// Bring the crate add-ons are written with, in a project, up to date with this Auri.
    Sdk {
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Ask the running Auri to show the window that installs this add-on (what opening its file does).
    #[command(hide = true)]
    Open { file: PathBuf },
}

/// Text that came from an add-on, safe to print.
fn plain(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

fn store() -> Result<Store, u8> {
    auri_config::config_path().as_deref().and_then(crate::addons_run::store_beside).ok_or_else(|| {
        eprintln!("auri: cannot find where the add-ons are kept: neither XDG_CONFIG_HOME nor HOME is set.");
        EXIT_FAILURE
    })
}

/// What a running Auri did when told that what is installed changed.
enum Told {
    Follows,
    NotRunning,
    /// It keeps its add-ons in another place than the one changed.
    Elsewhere(String),
    /// It runs and did not follow: why.
    DidNot(String),
}

/// Tell a running Auri that what is installed in `store` changed.
fn rescan(store: &Store) -> Told {
    let Some(socket) = auri_protocol::socket_path() else { return Told::NotRunning };
    let mut client = match Client::connect(&socket, "auri", &[]) {
        Ok(client) => client,
        Err(ClientError::NotRunning(_)) => return Told::NotRunning,
        Err(e) => return Told::DidNot(e.to_string()),
    };
    match client.call_within::<AddonsKept>(method::ADDONS_RESCAN, serde_json::json!({}), std::time::Duration::from_secs(30)) {
        Ok(kept) if Path::new(&kept.dir) == store.dir() => Told::Follows,
        Ok(kept) => Told::Elsewhere(kept.dir),
        Err(e) => Told::DidNot(e.to_string()),
    }
}

fn told(store: &Store, done: &str) -> u8 {
    match rescan(store) {
        Told::Follows => out!("{done} The running Auri follows."),
        Told::NotRunning => out!("{done} Auri is not running: it takes effect when Auri starts."),
        Told::Elsewhere(dir) => out!("{done} The running Auri keeps its add-ons elsewhere ({}), and does not see this one.", plain(&dir)),
        Told::DidNot(why) => out!("{done} The running Auri did not follow ({}): it takes effect when Auri starts again.", plain(&why)),
    }
    EXIT_OK
}

fn why_not(compatibility: &Compatibility) -> String {
    match compatibility {
        Compatibility::Compatible => String::new(),
        Compatibility::NeedsNewerAuri { minimum } => format!("it needs Auri {minimum} or later, and this is Auri {}", env!("CARGO_PKG_VERSION")),
        Compatibility::NeedsNewerInterface { .. } => "it was made for a newer Auri than this one".into(),
        Compatibility::TooOld { .. } => "it was made for an older Auri, and this one can no longer run it".into(),
        Compatibility::NoProgram { processor } => format!("it brings no program for this computer's processor ({processor})"),
    }
}

fn permission_words(name: &str) -> &'static str {
    auri_i18n::addon_permission(auri_i18n::Language::English, name)
}

fn describe(manifest: &Manifest, compatibility: &Compatibility, enabled: Option<bool>) {
    out!("{} {} ({})", plain(&manifest.name), plain(&manifest.version), manifest.id);
    if !manifest.author.is_empty() {
        out!("By {}", plain(&manifest.author));
    }
    if !manifest.description.is_empty() {
        out!("{}", plain(&manifest.description));
    }
    if let Some(url) = &manifest.url {
        out!("{}", plain(url));
    }
    match (compatibility.is_compatible(), enabled) {
        (false, _) => out!("Incompatible: {}.", why_not(compatibility)),
        (true, Some(true)) => out!("Enabled."),
        (true, Some(false)) => out!("Disabled."),
        (true, None) => {}
    }
    if manifest.permissions.is_empty() {
        out!("It asks for no permission: it can speak, and add commands of its own.");
    } else {
        out!("It asks to be allowed to:");
        for wanted in &manifest.permissions {
            out!("  {}", permission_words(wanted));
        }
    }
}

fn list(json: bool) -> u8 {
    let store = match store() {
        Ok(s) => s,
        Err(code) => return code,
    };
    let (installed, strangers) = store.installed(env!("CARGO_PKG_VERSION"));
    let status = |i: &Installed| match (i.compatibility.is_compatible(), i.enabled) {
        (false, _) => "incompatible",
        (true, true) => "enabled",
        (true, false) => "disabled",
    };
    if json {
        let all: Vec<_> = installed
            .iter()
            .map(|i| serde_json::json!({ "id": i.manifest.id, "name": i.manifest.name, "version": i.manifest.version, "author": i.manifest.author, "status": status(i) }))
            .collect();
        out!("{}", serde_json::json!({ "addons": all }));
        return EXIT_OK;
    }
    if installed.is_empty() {
        out!("No add-ons are installed.");
    }
    for i in &installed {
        out!("{}  {} {}  {}", i.manifest.id, plain(&i.manifest.name), plain(&i.manifest.version), status(i));
    }
    for stranger in strangers {
        eprintln!("auri: among the add-ons, {} is no add-on.", plain(&stranger));
    }
    EXIT_OK
}

fn info(addon: &str) -> u8 {
    let auri = env!("CARGO_PKG_VERSION");
    let path = Path::new(addon);
    // A name is an add-on that is installed before it is a file of that name here.
    let names_file = addon.contains('/') || path.extension().is_some_and(|e| e == auri_addons::bundle::EXTENSION);
    let kept = store();
    let installed = if names_file { None } else { kept.as_ref().ok().and_then(|s| s.find(addon, auri)) };
    if let Some(installed) = installed {
        describe(&installed.manifest, &installed.compatibility, Some(installed.enabled));
        return EXIT_OK;
    }
    if path.exists() {
        return match Store::inspect(path, auri) {
            Ok((manifest, compatibility)) => {
                describe(&manifest, &compatibility, None);
                EXIT_OK
            }
            Err(e) => {
                eprintln!("auri: {}.", plain(&e.to_string()));
                EXIT_USAGE
            }
        };
    }
    match kept {
        Ok(_) => {
            eprintln!("auri: no add-on {addon:?} is installed, and there is no such file. List the add-ons with: auri addon list");
            EXIT_USAGE
        }
        Err(code) => code,
    }
}

/// Ask on the terminal; without one, the answer is no.
fn confirmed(question: &str) -> bool {
    if !std::io::stdin().is_terminal() {
        eprintln!("auri: not asked from a terminal: say --yes to install without being asked.");
        return false;
    }
    print!("{question} [y/N] ");
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    let _ = std::io::stdin().lock().read_line(&mut answer);
    matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

fn install(file: &Path, yes: bool) -> u8 {
    let auri = env!("CARGO_PKG_VERSION");
    let (manifest, compatibility) = match Store::inspect(file, auri) {
        Ok(found) => found,
        Err(e) => {
            eprintln!("auri: {}.", plain(&e.to_string()));
            return EXIT_USAGE;
        }
    };
    describe(&manifest, &compatibility, None);
    if !compatibility.is_compatible() {
        eprintln!("auri: the add-on is not installed.");
        return EXIT_FAILURE;
    }
    let store = match store() {
        Ok(s) => s,
        Err(code) => return code,
    };
    if let Some(have) = store.find(&manifest.id, auri) {
        out!("Version {} is installed and will be replaced.", plain(&have.manifest.version));
    }
    out!("An add-on is a program: it runs with your rights on this computer. Only install add-ons from sources you trust.");
    if !yes && !confirmed("Install this add-on?") {
        out!("Not installed.");
        return EXIT_FAILURE;
    }
    match store.install(file, auri) {
        Ok(installed) => told(&store, &format!("Installed {} {}.", plain(&installed.manifest.name), plain(&installed.manifest.version))),
        Err(e) => {
            eprintln!("auri: {}.", plain(&e.to_string()));
            EXIT_FAILURE
        }
    }
}

fn change(id: &str, done: &str, work: impl FnOnce(&Store) -> Result<(), auri_addons::StoreError>) -> u8 {
    let store = match store() {
        Ok(s) => s,
        Err(code) => return code,
    };
    match work(&store) {
        Ok(()) => told(&store, &format!("{done} {id}.")),
        Err(e @ auri_addons::StoreError::NotInstalled(_)) => {
            eprintln!("auri: {}. List the add-ons with: auri addon list", plain(&e.to_string()));
            EXIT_USAGE
        }
        Err(e) => {
            eprintln!("auri: {}.", plain(&e.to_string()));
            EXIT_FAILURE
        }
    }
}

fn failed(e: project::ProjectError) -> u8 {
    eprintln!("auri: {}.", plain(&e.to_string()));
    match e {
        project::ProjectError::Invalid(_) => EXIT_USAGE,
        _ => EXIT_FAILURE,
    }
}

fn new(dir: &Path, id: Option<String>, name: Option<String>) -> u8 {
    let from_dir = dir.file_name().map(|n| n.to_string_lossy().to_lowercase().replace(['_', ' '], "-")).unwrap_or_default();
    let id = id.unwrap_or(from_dir);
    let name = name.unwrap_or_else(|| id.clone());
    match project::scaffold(dir, &id, &name, &SDK) {
        Ok(()) => {
            out!("A new add-on is laid out in {}.", dir.display());
            out!("Its code is src/main.rs, its manifest addon.toml. Try it in the running Auri with:");
            out!("  auri addon dev {}", dir.display());
            out!("Make the file it is shared as with:");
            out!("  auri addon pack {}", dir.display());
            EXIT_OK
        }
        Err(e) => failed(e),
    }
}

fn dev(dir: &Path) -> u8 {
    let staged = match project::stage(dir, true) {
        Ok(staged) => staged,
        Err(e) => return failed(e),
    };
    let store = match store() {
        Ok(s) => s,
        Err(code) => return code,
    };
    match store.install(&staged, env!("CARGO_PKG_VERSION")) {
        Ok(installed) => told(&store, &format!("Installed {} {}.", plain(&installed.manifest.name), plain(&installed.manifest.version))),
        Err(e) => {
            eprintln!("auri: {}.", plain(&e.to_string()));
            EXIT_FAILURE
        }
    }
}

fn open(file: &Path) -> u8 {
    let Ok(file) = std::fs::canonicalize(file) else {
        eprintln!("auri: {} is not there.", file.display());
        return EXIT_USAGE;
    };
    let not_running = || ClientError::NotRunning(std::io::Error::from(std::io::ErrorKind::NotFound));
    let asked = AddonPath { path: Some(file.to_string_lossy().into_owned()) };
    let opened = auri_protocol::socket_path()
        .ok_or_else(not_running)
        .and_then(|socket| Client::connect(&socket, "auri", &[]))
        .and_then(|mut client| client.call::<serde_json::Value>(method::ADDONS_OPEN, asked));
    match opened {
        Ok(_) => EXIT_OK,
        Err(e) => {
            // The same words and exit codes as every command that asks the running Auri.
            let code = crate::cli::failed(e);
            eprintln!("auri: the add-on can be installed with: auri addon install {}", file.display());
            code
        }
    }
}

pub fn command(action: AddonAction) -> u8 {
    match action {
        AddonAction::List { json } => list(json),
        AddonAction::Info { addon } => info(&addon),
        AddonAction::Install { file, yes } => install(&file, yes),
        AddonAction::Remove { id } => change(&id, "ChangedText", |store| store.remove(&id)),
        AddonAction::Enable { id } => change(&id, "Enabled", |store| store.set_enabled(&id, true)),
        AddonAction::Disable { id } => change(&id, "Disabled", |store| store.set_enabled(&id, false)),
        AddonAction::New { dir, id, name } => new(&dir, id, name),
        AddonAction::Dev { dir } => dev(&dir),
        AddonAction::Pack { dir, out, no_build } => match project::pack(&dir, out.as_deref(), !no_build) {
            Ok((to, manifest)) => {
                out!("{} {} is packed: {}", plain(&manifest.name), plain(&manifest.version), to.display());
                EXIT_OK
            }
            Err(e) => failed(e),
        },
        AddonAction::Sdk { dir } => {
            if !dir.join("Cargo.toml").is_file() || !dir.join(auri_addons::MANIFEST_FILE).is_file() {
                eprintln!("auri: {} is no project of an add-on: it has no Cargo.toml, or no {}.", dir.display(), auri_addons::MANIFEST_FILE);
                return EXIT_USAGE;
            }
            match project::write_sdk(&dir.join(project::SDK_DIR), &SDK) {
                Ok(()) => {
                    out!("The crate add-ons are written with is that of Auri {} now, in {}.", env!("CARGO_PKG_VERSION"), dir.join(project::SDK_DIR).display());
                    EXIT_OK
                }
                Err(e) => {
                    eprintln!("auri: {}.", plain(&e.to_string()));
                    EXIT_FAILURE
                }
            }
        }
        AddonAction::Open { file } => open(&file),
    }
}

#[cfg(test)]
#[path = "cli_addon_tests.rs"]
mod tests;
