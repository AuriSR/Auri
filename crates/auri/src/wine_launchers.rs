//! The Wine prefixes there are, and the Wine each belongs to, as the
//! launchers that made them say: Bottles, Steam (Proton), Lutris and Heroic,
//! installed as packages or as Flatpaks; and Wine's own. Their files are
//! only read: nothing is started, and no prefix is changed.
//!
//! A prefix is touched with its own Wine only (`auri wine setup`): another
//! would make it over as its own. What a Flatpak's launcher wrote is that
//! sandbox's word, wherever the prefix is that it tells of: a Wine it names
//! is run in its sandbox only (`wine_runner.rs`).

use std::path::{Path, PathBuf};

use crate::wine_runner::Runner;

/// A file of a launcher is read no further than this.
const MOST: u64 = 1024 * 1024;
/// Prefixes and games looked at, at most, of one launcher.
const MOST_GAMES: usize = 2000;

/// A prefix found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Found {
    pub path: PathBuf,
    /// The game's or the bottle's name, else the directory's.
    pub name: String,
    /// The launcher's name: `Bottles`, `Steam`, `Lutris`, `Heroic`, `Wine`.
    pub launcher: &'static str,
    /// Its Wine, when the launcher's files say which, and it is there.
    pub runner: Option<Runner>,
}

/// Where the user's files are.
#[derive(Clone, Debug)]
pub(crate) struct Places {
    pub home: PathBuf,
    pub data: PathBuf,
    pub config: PathBuf,
}

impl Places {
    pub(crate) fn of_the_user() -> Option<Places> {
        let set = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
        let home = set("HOME")?;
        let data = set("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
        let config = set("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
        Some(Places { home, data, config })
    }

    /// The directory of a Flatpak's own files.
    fn flatpak(&self, application: &str) -> PathBuf {
        self.home.join(".var/app").join(application)
    }

    /// The Flatpak whose directory `path` is in, however the way there is written (the user's home, or the directory
    /// of the Flatpaks, may be a link to another disk).
    pub(crate) fn flatpak_of(&self, path: &Path) -> Option<String> {
        let all = self.home.join(".var/app");
        let real = || Some(std::fs::canonicalize(path).ok()?.strip_prefix(std::fs::canonicalize(&all).ok()?).ok()?.to_path_buf());
        let below = path.strip_prefix(&all).map(Path::to_path_buf).ok().or_else(real)?;
        let mut below = below.components();
        let application = below.next()?.as_os_str().to_str()?;
        // As Flatpak names applications; nothing else goes to its command line.
        let named = application.contains('.')
            && !application.starts_with(['.', '-'])
            && application.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c));
        (named && below.next().is_some()).then(|| application.to_string())
    }
}

/// A directory made a prefix: Wine's registry and its drive are there.
pub(crate) fn is_prefix(path: &Path) -> bool {
    path.is_absolute() && path.join("system.reg").is_file() && path.join("drive_c").is_dir()
}

/// What is in a file of a launcher's: never waited for, and no more than a launcher writes.
pub(crate) fn read(path: &Path) -> Option<String> {
    read_up_to(path, MOST).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// The first `most` bytes of a file; none of what is no file, such as a pipe, which would be waited for.
pub(crate) fn read_up_to(path: &Path, most: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    // Not waited on, should it be a pipe by now.
    let flags = rustix::fs::OFlags::NONBLOCK.bits() as i32;
    std::fs::OpenOptions::new().read(true).custom_flags(flags).open(path).ok()?.take(most).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// What is in a directory, in the order of its names.
fn listed(dir: &Path) -> Vec<PathBuf> {
    let mut there: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).take(MOST_GAMES).collect();
    there.sort();
    there
}

/// The value of `key` in a YAML file as the launchers write them: at its top (`section` none), or directly in the
/// section of that name; a plain or quoted word or line.
fn yaml(text: &str, section: Option<&str>, key: &str) -> Option<String> {
    let mut inside: Option<&str> = None;
    // How far in the lines are that are directly in the section; what is further in is of a part of it.
    let mut depth = None;
    for line in text.lines() {
        let Some((name, value)) = line.split_once(':') else { continue };
        let indent = name.len() - name.trim_start().len();
        let (name, value) = (name.trim(), value.trim());
        if indent == 0 {
            (inside, depth) = (Some(name), None);
        }
        let here = match section {
            None => indent == 0,
            Some(section) => indent > 0 && inside == Some(section) && *depth.get_or_insert(indent) == indent,
        };
        if here && name == key {
            return Some(scalar(value)).filter(|v| !v.is_empty());
        }
    }
    None
}

/// A word or line of a YAML file as it is meant: in quotes, letters outside of ASCII are written by their numbers
/// (`"M\xFCzik"`).
fn scalar(value: &str) -> String {
    if let Some(bare) = value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
        return bare.replace("''", "'");
    }
    let Some(bare) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) else { return value.to_string() };
    let (mut out, mut rest) = (String::new(), bare.chars());
    while let Some(c) = rest.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let digits = match rest.next() {
            Some('x') => 2,
            Some('u') => 4,
            Some('U') => 8,
            Some('t') => {
                out.push('\t');
                continue;
            }
            // `\"`, `\\` and `\/` are what they show; no other is in a name or a path.
            Some(other) => {
                out.push(other);
                continue;
            }
            None => break,
        };
        let number: String = rest.by_ref().take(digits).collect();
        out.extend(u32::from_str_radix(&number, 16).ok().and_then(char::from_u32));
    }
    out
}

/// The values of `key` in a file of Steam's (`"key"  "value"`).
fn vdf(text: &str, key: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.trim().split('"').skip(1).step_by(2);
            (words.next() == Some(key)).then(|| words.next().unwrap_or_default().replace("\\\\", "\\"))
        })
        .filter(|v| !v.is_empty())
        .collect()
}

/// The `wine` of a runner in a directory of runners: `name` a name there and nothing else, its files not elsewhere.
fn in_runners(runners: &Path, name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.starts_with('.') || name.contains('/') {
        return None;
    }
    let wine = wine_in(&runners.join(name))?;
    let (real, home) = (std::fs::canonicalize(&wine).ok()?, std::fs::canonicalize(runners).ok()?);
    real.starts_with(home).then_some(wine)
}

/// The `wine` of a Wine or a Proton unpacked in `dir`.
pub(crate) fn wine_in(dir: &Path) -> Option<PathBuf> {
    ["bin/wine", "bin/wine64", "files/bin/wine", "dist/bin/wine"].iter().map(|w| dir.join(w)).find(|w| crate::wine_runner::is_program(w))
}

/// The system's Wine, for a launcher that says it uses it.
fn of_the_system() -> Option<Runner> {
    crate::wine_runner::on_path("wine").map(|wine| Runner { wine, flatpak: None })
}

/// Where Bottles keeps its files, and the Flatpak that does.
fn bottles_roots(places: &Places) -> [(PathBuf, Option<&'static str>); 2] {
    const FLATPAK: &str = "com.usebottles.bottles";
    [(places.flatpak(FLATPAK).join("data/bottles"), Some(FLATPAK)), (places.data.join("bottles"), None)]
}

/// Bottles' bottles.
fn bottles(places: &Places) -> Vec<Found> {
    let roots = bottles_roots(places);
    roots.iter().flat_map(|(root, flatpak)| listed(&root.join("bottles")).into_iter().map(|path| bottle(root, *flatpak, path))).collect()
}

/// The bottle at `path` of the Bottles that keeps its files in `root`.
fn bottle(root: &Path, flatpak: Option<&str>, path: PathBuf) -> Found {
    let settings = read(&path.join("bottle.yml")).unwrap_or_default();
    let runner = match yaml(&settings, None, "Runner") {
        // Bottles' own names for the Wine of the system it runs on: inside its sandbox that is not known here.
        Some(name) if name.starts_with("sys-") => of_the_system().filter(|_| flatpak.is_none()),
        Some(name) => in_runners(&root.join("runners"), &name).map(|wine| Runner { wine, flatpak: flatpak.map(String::from) }),
        None => None,
    };
    let name = yaml(&settings, None, "Name").unwrap_or_else(|| name_of(&path));
    Found { path, name, launcher: "Bottles", runner }
}

/// The bottle at `path`, kept elsewhere than Bottles keeps them by itself: its own file says that it is one.
fn bottle_elsewhere(places: &Places, path: &Path) -> Option<Found> {
    if !path.join("bottle.yml").is_file() {
        return None;
    }
    let roots = bottles_roots(places);
    best(roots.iter().filter(|(root, _)| root.is_dir()).map(|(root, flatpak)| bottle(root, *flatpak, path.to_path_buf())))
}

/// Of what is found of one prefix, what says its Wine: of several games in it one may name a Wine that is gone, and
/// another the one there is.
fn best(all: impl Iterator<Item = Found>) -> Option<Found> {
    let mut all = all.peekable();
    let first = all.peek().cloned()?;
    Some(all.find(|f| f.runner.is_some()).unwrap_or(first))
}

/// The games Steam runs with Proton.
fn steam(places: &Places) -> Vec<Found> {
    const FLATPAK: &str = "com.valvesoftware.Steam";
    // Each library with the Flatpak whose word it is.
    let mut libraries: Vec<(PathBuf, Option<String>)> = Vec::new();
    let roots = [
        (places.data.join("Steam"), None),
        (places.home.join(".steam/steam"), None),
        (places.flatpak(FLATPAK).join(".local/share/Steam"), Some(FLATPAK)),
    ];
    for (root, flatpak) in roots {
        let says = flatpak.map(String::from).or_else(|| places.flatpak_of(&root));
        let folders = read(&root.join("steamapps/libraryfolders.vdf")).map(|t| vdf(&t, "path")).unwrap_or_default();
        for library in std::iter::once(root).chain(folders.into_iter().map(PathBuf::from)).filter(|l| l.is_absolute()) {
            if let Ok(real) = std::fs::canonicalize(&library) {
                if !libraries.iter().any(|(there, _)| *there == real) {
                    let says = says.clone().or_else(|| places.flatpak_of(&real));
                    libraries.push((real, says));
                }
            }
        }
    }
    let mut found = Vec::new();
    for (apps, says) in libraries.iter().map(|(l, says)| (l.join("steamapps"), says)) {
        for game in listed(&apps.join("compatdata")) {
            let number = name_of(&game);
            if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let manifest = read(&apps.join(format!("appmanifest_{number}.acf"))).unwrap_or_default();
            let name = vdf(&manifest, "name").into_iter().next().unwrap_or_else(|| format!("Steam {number}"));
            let path = game.join("pfx");
            let runner = crate::wine_runner::proton_wine(&path).and_then(|wine| placed(places, says.as_deref(), wine));
            found.push(Found { path, name, launcher: "Steam", runner });
        }
    }
    found
}

/// Lutris' games.
fn lutris(places: &Places) -> Vec<Found> {
    const FLATPAK: &str = "net.lutris.Lutris";
    let own = places.flatpak(FLATPAK);
    let mut found = Vec::new();
    for (data, config, says) in [(places.data.clone(), places.config.clone(), None), (own.join("data"), own.join("config"), Some(FLATPAK))] {
        for file in listed(&data.join("lutris/games")).into_iter().chain(listed(&config.join("lutris/games"))) {
            let Some(game) = read(&file).filter(|_| file.extension().is_some_and(|e| e == "yml")) else { continue };
            let at = |key: &str| yaml(&game, Some("game"), key).map(|path| at_home(places, &path));
            // A game whose file names no prefix is run in the one its program is in.
            let Some(path) = at("prefix").or_else(|| at("exe")?.ancestors().find(|a| is_prefix(a)).map(Path::to_path_buf)) else { continue };
            let version = yaml(&game, Some("wine"), "version").or_else(|| {
                // The runner's own setting, of every game that has none.
                ["lutris/runners/wine.yml"]
                    .iter()
                    .find_map(|f| yaml(&read(&config.join(f)).or_else(|| read(&data.join(f)))?, Some("wine"), "version"))
            });
            let runner = version.and_then(|version| match version.as_str() {
                "system" => of_the_system().filter(|_| says.is_none()),
                name => in_runners(&data.join("lutris/runners/wine"), name).and_then(|wine| placed(places, says, wine)),
            });
            // `wine-prefix-1690000000.yml`: the game's name with when it was added.
            let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let named =
                stem.rsplit_once('-').filter(|(_, n)| n.len() >= 9 && n.bytes().all(|b| b.is_ascii_digit())).map(|(n, _)| n.replace('-', " "));
            let name = yaml(&game, None, "name").or(named).unwrap_or(stem);
            found.push(Found { path, name, launcher: "Lutris", runner });
        }
    }
    found
}

/// Heroic's games.
fn heroic(places: &Places) -> Vec<Found> {
    const FLATPAK: &str = "com.heroicgameslauncher.hgl";
    let mut found = Vec::new();
    for (config, says) in [(places.config.clone(), None), (places.flatpak(FLATPAK).join("config"), Some(FLATPAK))] {
        for file in listed(&config.join("heroic/GamesConfig")) {
            let Some(Ok(serde_json::Value::Object(games))) = read(&file).map(|t| serde_json::from_str(&t)) else { continue };
            for game in games.values() {
                let Some(prefix) = game["winePrefix"].as_str().filter(|p| !p.is_empty()) else { continue };
                let given = at_home(places, prefix);
                // Under Proton the prefix is inside the directory named (or a link there leads back to it).
                let inside = given.join("pfx");
                let path = if !is_prefix(&given) && is_prefix(&inside) { inside } else { given.clone() };
                let runner = game["wineVersion"]["bin"].as_str().map(PathBuf::from).filter(|b| b.is_absolute()).and_then(|bin| {
                    let wine = if bin.file_name().is_some_and(|n| n == "proton") { wine_in(bin.parent()?)? } else { bin };
                    placed(places, says, wine)
                });
                found.push(Found { name: name_of(&given), path, launcher: "Heroic", runner });
            }
        }
    }
    for path in listed(&places.home.join("Games/Heroic/Prefixes")).into_iter().flat_map(|p| [p.join("default"), p.join("pfx"), p]) {
        found.push(Found { name: name_of(&path), path, launcher: "Heroic", runner: None });
    }
    found
}

/// The Wine a launcher's file (or its prefix) names. What the files of a Flatpak (`says`) name is run in its sandbox,
/// as the launcher runs it, wherever it is; not another Flatpak's, nor one in the directories that are others in a
/// sandbox. One that no Flatpak names is not one of a Flatpak's.
pub(crate) fn placed(places: &Places, says: Option<&str>, wine: PathBuf) -> Option<Runner> {
    const OTHERS_INSIDE: [&str; 6] = ["/usr", "/bin", "/lib", "/lib64", "/etc", "/app"];
    let real = std::fs::canonicalize(&wine).ok()?;
    if !crate::wine_runner::is_program(&real) {
        return None;
    }
    let is = places.flatpak_of(&real);
    let there = match (says, &is) {
        (None, _) => is.is_none(),
        (Some(says), Some(is)) => says == is,
        (Some(_), None) => !OTHERS_INSIDE.iter().any(|d| real.starts_with(d) || wine.starts_with(d)),
    };
    there.then(|| Runner { wine, flatpak: says.map(String::from) })
}

fn at_home(places: &Places, path: &str) -> PathBuf {
    path.strip_prefix("~/").map_or_else(|| PathBuf::from(path), |rest| places.home.join(rest))
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The Wine of a prefix no launcher tells of: the Proton beside it, or the system's, when the prefix is its own.
/// None for one in a Flatpak's directory: which Wine is its own is not known.
pub(crate) fn untold(places: &Places, path: &Path) -> Option<Runner> {
    if places.flatpak_of(path).is_some() {
        return None;
    }
    match crate::wine_runner::proton_wine(path) {
        Some(wine) => placed(places, None, wine),
        None => crate::wine_runner::systems_own(path, &places.home).then(of_the_system).flatten(),
    }
}

/// The prefixes there are, each once, by name: the launchers' first, then `more` (those set up before, the one the
/// environment names) and `~/.wine`.
pub(crate) fn prefixes(places: &Places, more: &[PathBuf]) -> Vec<Found> {
    let mut all = bottles(places);
    all.extend(steam(places));
    all.extend(lutris(places));
    all.extend(heroic(places));
    let mut each: Vec<(PathBuf, Vec<Found>)> = Vec::new();
    for found in all {
        let Some(real) = std::fs::canonicalize(&found.path).ok().filter(|_| is_prefix(&found.path)) else { continue };
        match each.iter_mut().find(|(there, _)| *there == real) {
            Some((_, of_it)) => of_it.push(found),
            None => each.push((real, vec![found])),
        }
    }
    for path in more.iter().cloned().chain([places.home.join(".wine")]) {
        let Some(real) = std::fs::canonicalize(&path).ok().filter(|_| is_prefix(&path)) else { continue };
        if !each.iter().any(|(there, _)| *there == real) {
            let of_wine = || Found { name: name_of(&path), runner: untold(places, &path), path: path.clone(), launcher: "Wine" };
            each.push((real, vec![bottle_elsewhere(places, &path).unwrap_or_else(of_wine)]));
        }
    }
    let mut all: Vec<Found> = each
        .into_iter()
        .filter_map(|(_, of_it)| {
            // By the name of the first of its games.
            let name = of_it.first()?.name.clone();
            best(of_it.into_iter()).map(|found| Found { name, ..found })
        })
        .collect();
    all.sort_by_key(|f| (f.name.to_lowercase(), f.path.clone()));
    all
}

/// The launcher's prefix at `path`: what is known of its Wine, by any of the games in it.
pub(crate) fn at(places: &Places, path: &Path) -> Option<Found> {
    let real = std::fs::canonicalize(path).ok()?;
    let launchers = [bottles, steam, lutris, heroic];
    let here = launchers.iter().flat_map(|all| all(places)).filter(|f| std::fs::canonicalize(&f.path).is_ok_and(|p| p == real));
    best(here).or_else(|| bottle_elsewhere(places, path))
}

#[cfg(test)]
#[path = "wine_launchers_tests.rs"]
mod tests;
