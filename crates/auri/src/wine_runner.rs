//! A prefix's own Wine, and its commands run in the prefix (`auri wine
//! setup`): the Wine of the system, of a launcher, of Proton; in the sandbox
//! of the Flatpak it belongs to, whose libraries it is built for.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::wine_records::same_place;

/// A Wine: its `wine`, and the Flatpak it is run in, when it is one of its own files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Runner {
    pub wine: PathBuf,
    pub flatpak: Option<String>,
}

/// A file that can be run.
pub(crate) fn is_program(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// A program as the user's path finds it.
pub(crate) fn on_path(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(name)).find(|p| is_program(p))
}

/// The libraries Proton's Wine (`…/files/bin/wine`) is built with, before the system's.
pub(crate) fn proton_libraries(wine: &Path) -> Option<OsString> {
    let files = wine.parent()?.parent()?;
    if !files.file_name().is_some_and(|n| n == "files" || n == "dist") {
        return None;
    }
    let mut paths = vec![files.join("lib64"), files.join("lib")];
    paths.extend(std::env::var_os("LD_LIBRARY_PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default());
    std::env::join_paths(paths).ok()
}

/// The Wine of the Proton a prefix of Steam's was made by: of the compatibility tool Steam runs the game with
/// (`STEAM_COMPAT_TOOL_PATHS`) when the prefix is that game's (`STEAM_COMPAT_DATA_PATH`), else of the Proton its
/// `config_info` (beside the prefix) names.
pub(crate) fn proton_wine(prefix: &Path) -> Option<PathBuf> {
    let wine_in = |proton: &Path| ["files/bin/wine", "dist/bin/wine"].iter().map(|w| proton.join(w)).find(|w| is_program(w));
    let the_games = std::env::var_os("STEAM_COMPAT_DATA_PATH").is_some_and(|data| same_place(&PathBuf::from(data).join("pfx"), prefix));
    let tools = std::env::var_os("STEAM_COMPAT_TOOL_PATHS").filter(|_| the_games);
    if let Some(found) = tools.and_then(|paths| std::env::split_paths(&paths).find_map(|p| wine_in(&p))) {
        return Some(found);
    }
    let info = crate::wine_launchers::read(&prefix.parent()?.join("config_info"))?;
    protons_named(&info).iter().find_map(|proton| wine_in(proton))
}

/// Where the Proton a prefix's `config_info` names may be: its lines after the first are paths of Proton's own files
/// (`…/Proton 9.0/files/share/fonts/`). The way there may have a directory called so too.
fn protons_named(info: &str) -> Vec<PathBuf> {
    let mut named: Vec<PathBuf> = Vec::new();
    for line in info.lines().skip(1) {
        for part in ["/files/", "/dist/"] {
            let place = line.rfind(part).map(|at| PathBuf::from(&line[..at]));
            named.extend(place.filter(|p| !named.contains(p)));
        }
    }
    named
}

/// Whether the system's Wine is the prefix's own: the default prefix, the one the environment names, one not made yet,
/// or one that Wine brought up to date last. (A prefix keeps when the `wine.inf` of the Wine that did was written, in
/// `.update-timestamp`; `disable` there has none do it.) Where that file of the system's Wine is not found, it is
/// taken to be.
pub(crate) fn systems_own(prefix: &Path, home: &Path) -> bool {
    let named = std::env::var_os("WINEPREFIX").is_some_and(|p| same_place(Path::new(&p), prefix));
    if named || same_place(prefix, &home.join(".wine")) || !prefix.join("system.reg").exists() {
        return true;
    }
    let inf = on_path("wine").and_then(|w| Some(std::fs::canonicalize(w).ok()?.parent()?.parent()?.join("share/wine/wine.inf")));
    inf.is_none_or(|inf| brought_up_to_date_by(prefix, &inf))
}

fn brought_up_to_date_by(prefix: &Path, inf: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(written) = std::fs::metadata(inf).map(|m| m.mtime()) else { return true };
    let kept = crate::wine_launchers::read(&prefix.join(".update-timestamp")).unwrap_or_default();
    kept.trim() == "disable" || kept.trim().parse() == Ok(written)
}

/// Whether programs run in the prefix under a server that `runner` would not reach: in another mount namespace, as in a
/// launcher's sandbox (which is entered anew each time) or Steam's container.
pub(crate) fn runs_elsewhere(prefix: &Path, runner: &Runner) -> bool {
    let here = std::fs::read_link("/proc/self/ns/mnt").ok();
    let Ok(entries) = std::fs::read_dir("/proc") else { return false };
    entries.flatten().filter(|e| e.file_name().to_str().is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))).any(|e| {
        let dir = e.path();
        std::fs::read_to_string(dir.join("comm")).is_ok_and(|c| c.trim() == "wineserver")
            && (runner.flatpak.is_some() || std::fs::read_link(dir.join("ns/mnt")).ok() != here)
            && std::fs::read(dir.join("environ"))
                .ok()
                .and_then(|env| crate::wine_discovery::prefix_of(&crate::wine_discovery::environment(&env)))
                .is_some_and(|its| same_place(&its, prefix))
    })
}

/// What a sandbox runs: Wine's command, Proton's with the libraries it is built with ([`proton_libraries`]), then a
/// wait for the prefix to be saved, as all that runs in the sandbox ends with it.
const IN_SANDBOX: &str = r#"d="${0%/bin/*}"
case "${d##*/}" in files|dist) export LD_LIBRARY_PATH="$d/lib64:$d/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}";; esac
"$0" "$@" && "${0%/*}/wineserver" -w"#;

/// The command that runs Wine with `arguments` in `prefix`.
pub(crate) fn command(runner: &Runner, prefix: &Path, arguments: &[&str]) -> Command {
    let mut command = match &runner.flatpak {
        Some(application) => {
            let mut command = Command::new("flatpak");
            let mut set = OsString::from("--env=WINEPREFIX=");
            set.push(prefix);
            command.args(["run", "--command=sh"]).arg(set).args(["--env=WINEDEBUG=-all", application, "-c", IN_SANDBOX]).arg(&runner.wine);
            command
        }
        None => {
            let mut command = Command::new(&runner.wine);
            command.env("WINEPREFIX", prefix).env("WINEDEBUG", "-all");
            if let Some(libraries) = proton_libraries(&runner.wine) {
                command.env("LD_LIBRARY_PATH", libraries);
            }
            command
        }
    };
    command.args(arguments).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command
}

/// Whether Wine did what it was told in the prefix.
pub(crate) fn run(runner: &Runner, prefix: &Path, arguments: &[&str]) -> bool {
    command(runner, prefix, arguments).status().is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(command: &Command) -> Vec<String> {
        std::iter::once(command.get_program()).chain(command.get_args()).map(|w| w.to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn a_wine_of_a_flatpak_is_run_in_its_sandbox() {
        let wine = PathBuf::from("/h/.var/app/com.usebottles.bottles/data/bottles/runners/soda/bin/wine");
        let runner = Runner { wine: wine.clone(), flatpak: Some("com.usebottles.bottles".into()) };
        let c = command(&runner, Path::new("/h/.var/app/com.usebottles.bottles/data/bottles/bottles/My Bottle"), &["reg", "add"]);
        assert_eq!(
            words(&c),
            [
                "flatpak",
                "run",
                "--command=sh",
                "--env=WINEPREFIX=/h/.var/app/com.usebottles.bottles/data/bottles/bottles/My Bottle",
                "--env=WINEDEBUG=-all",
                "com.usebottles.bottles",
                "-c",
                IN_SANDBOX,
                wine.to_str().unwrap(),
                "reg",
                "add",
            ]
        );
        let runner = Runner { wine: "/opt/wine/bin/wine".into(), flatpak: None };
        let c = command(&runner, Path::new("/pfx"), &["wineboot"]);
        assert_eq!(words(&c), ["/opt/wine/bin/wine", "wineboot"]);
        assert!(c.get_envs().any(|(k, v)| k == "WINEPREFIX" && v == Some("/pfx".as_ref())) && c.get_envs().all(|(k, _)| k != "LD_LIBRARY_PATH"));
        let runner = Runner { wine: "/s/Proton 9.0/files/bin/wine".into(), flatpak: None };
        let c = command(&runner, Path::new("/pfx"), &["wineboot"]);
        assert!(c.get_envs().any(|(k, v)| k == "LD_LIBRARY_PATH"
            && v.is_some_and(|v| v.to_string_lossy().starts_with("/s/Proton 9.0/files/lib64:/s/Proton 9.0/files/lib"))));
    }

    #[test]
    fn in_a_sandbox_protons_wine_has_its_libraries_and_the_prefix_is_waited_for() {
        let root = std::env::temp_dir().join(format!("auri-in-sandbox-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let said = |wine: &str| {
            let bin = root.join(wine);
            std::fs::create_dir_all(&bin).unwrap();
            for name in ["wine", "wineserver"] {
                std::fs::write(bin.join(name), "#!/bin/sh\necho \"${0##*/} $* [$LD_LIBRARY_PATH]\"\n[ \"$1\" != fail ]\n").unwrap();
                std::fs::set_permissions(bin.join(name), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
            }
            let run = |argument: &str| {
                let mut c = Command::new("sh");
                c.args(["-c", IN_SANDBOX]).arg(bin.join("wine")).args([argument, "a b"]).env("LD_LIBRARY_PATH", "/its");
                String::from_utf8(c.output().unwrap().stdout).unwrap().replace(root.to_str().unwrap(), "")
            };
            (run("reg"), run("fail"))
        };
        assert_eq!(said("soda/bin"), ("wine reg a b [/its]\nwineserver -w [/its]\n".into(), "wine fail a b [/its]\n".into()));
        let libraries = "[/GE Proton/files/lib64:/GE Proton/files/lib:/its]";
        assert_eq!(said("GE Proton/files/bin").0, format!("wine reg a b {libraries}\nwineserver -w {libraries}\n"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_prefix_another_wine_brought_up_to_date_is_not_the_systems() {
        let root = std::env::temp_dir().join(format!("auri-systems-own-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let (inf, kept) = (root.join("wine.inf"), root.join(".update-timestamp"));
        std::fs::write(&inf, "").unwrap();
        let written = std::os::unix::fs::MetadataExt::mtime(&std::fs::metadata(&inf).unwrap());
        // None kept, the system's own, another's, one no Wine is to bring up to date.
        for (says, its) in
            [(None, false), (Some(format!("{written}\n")), true), (Some("1700000000\n".into()), false), (Some("disable\n".into()), true)]
        {
            says.iter().for_each(|s: &String| std::fs::write(&kept, s).unwrap());
            assert_eq!(brought_up_to_date_by(&root, &inf), its, "{says:?}");
        }
        assert!(brought_up_to_date_by(&root, &root.join("gone")), "not told from another's");
        // One not made yet is made by the system's.
        assert!(systems_own(&root, &root.join("home")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_proton_prefix_is_set_up_with_protons_wine() {
        let info = "9.0-2\n/games/common/Proton 9.0 (Beta)/files/share/fonts/\n/games/common/Proton 9.0 (Beta)/files/share/default_pfx/\n";
        assert_eq!(protons_named(info), [PathBuf::from("/games/common/Proton 9.0 (Beta)")]);
        assert_eq!(protons_named("5.0-10\n/games/common/Proton 5.0/dist/share/fonts/\n"), [PathBuf::from("/games/common/Proton 5.0")]);
        assert!(protons_named("9.0-2\n").is_empty());
        // A prefix beside a config_info that names a Proton whose Wine is there, below directories called as Proton's are.
        let top = std::env::temp_dir().join(format!("auri-proton-{}", std::process::id()));
        let root = top.join("dist/files/games");
        let proton = root.join("Proton 9.0");
        std::fs::create_dir_all(proton.join("files/bin")).unwrap();
        std::fs::create_dir_all(root.join("compatdata/42/pfx")).unwrap();
        std::fs::write(proton.join("files/bin/wine"), "").unwrap();
        std::fs::set_permissions(proton.join("files/bin/wine"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        std::fs::write(root.join("compatdata/42/config_info"), format!("9.0-2\n{}/files/share/fonts/\n", proton.display())).unwrap();
        let found = proton_wine(&root.join("compatdata/42/pfx"));
        let libraries = found.as_deref().and_then(proton_libraries);
        let _ = std::fs::remove_dir_all(&top);
        assert_eq!(found, Some(proton.join("files/bin/wine")));
        let libraries: Vec<PathBuf> = std::env::split_paths(&libraries.unwrap()).collect();
        assert_eq!(libraries[..2], [proton.join("files/lib64"), proton.join("files/lib")]);
    }

    #[test]
    fn steams_tool_is_taken_only_for_the_games_own_prefix() {
        let root = std::env::temp_dir().join(format!("auri-same-place-{}", std::process::id()));
        std::fs::create_dir_all(root.join("compatdata/42/pfx")).unwrap();
        std::fs::create_dir_all(root.join(".wine")).unwrap();
        let pfx = root.join("compatdata/42/pfx");
        assert!(same_place(&pfx, &root.join("compatdata/42/../42/pfx")));
        assert!(!same_place(&pfx, &root.join(".wine")));
        let _ = std::fs::remove_dir_all(&root);
    }
}
