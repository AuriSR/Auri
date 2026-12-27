use super::*;
use std::os::unix::fs::{symlink, PermissionsExt};

struct Home {
    places: Places,
}

impl Home {
    fn new(name: &str) -> Home {
        let home = std::env::temp_dir().join(format!("auri-launchers-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let home = std::fs::canonicalize(home).unwrap();
        Home { places: Places { data: home.join(".local/share"), config: home.join(".config"), home } }
    }

    fn path(&self, path: &str) -> PathBuf {
        self.places.home.join(path)
    }

    fn write(&self, path: &str, text: &str) -> PathBuf {
        let path = self.path(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    fn wine(&self, path: &str) -> PathBuf {
        let wine = self.write(path, "#!/bin/sh\n");
        std::fs::set_permissions(&wine, std::fs::Permissions::from_mode(0o755)).unwrap();
        wine
    }

    fn prefix(&self, path: &str) -> PathBuf {
        std::fs::create_dir_all(self.path(path).join("drive_c")).unwrap();
        self.write(&format!("{path}/system.reg"), "WINE REGISTRY Version 2\n");
        self.path(path)
    }

    fn found(&self, more: &[PathBuf]) -> Vec<(String, &'static str, PathBuf, Option<Runner>)> {
        prefixes(&self.places, more).into_iter().map(|f| (f.name, f.launcher, f.path, f.runner)).collect()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.places.home);
    }
}

fn runs(wine: PathBuf, flatpak: Option<&str>) -> Option<Runner> {
    Some(Runner { wine, flatpak: flatpak.map(String::from) })
}

#[test]
fn a_bottle_is_run_with_the_runner_it_names_and_one_of_a_flatpak_in_its_sandbox() {
    let home = Home::new("bottles");
    const DATA: &str = ".var/app/com.usebottles.bottles/data/bottles";
    let own = home.prefix(".local/share/bottles/bottles/Writer");
    home.write(
        ".local/share/bottles/bottles/Writer/bottle.yml",
        "Arch: win64\nName: 'My writer'\nRunner: soda-9.0-1\nParameters:\n  Runner: other\n",
    );
    let soda = home.wine(".local/share/bottles/runners/soda-9.0-1/bin/wine");
    let boxed = home.prefix(&format!("{DATA}/bottles/Games"));
    home.write(&format!("{DATA}/bottles/Games/bottle.yml"), "Name: Games\nRunner: caffe-9\n");
    let caffe = home.wine(&format!("{DATA}/runners/caffe-9/bin/wine"));
    assert_eq!(
        home.found(&[]),
        [
            ("Games".into(), "Bottles", boxed.clone(), runs(caffe, Some("com.usebottles.bottles"))),
            ("My writer".into(), "Bottles", own, runs(soda, None)),
        ]
    );
    // A runner that is not there, or whose name leads out of the runners, is not known.
    home.wine("evil/bin/wine");
    symlink(home.path("evil"), home.path(&format!("{DATA}/runners/link"))).unwrap();
    for name in ["gone", "../../../../../../evil", "link", ".", "sys-wine-10"] {
        home.write(&format!("{DATA}/bottles/Games/bottle.yml"), &format!("Name: Games\nRunner: {name}\n"));
        assert_eq!(at(&home.places, &boxed).expect("found").runner, None, "{name}");
    }
}

#[test]
fn the_games_of_every_library_of_steams_are_named_and_run_with_their_proton() {
    let home = Home::new("steam");
    let library = home.path("disk/Library");
    home.write(
        ".local/share/Steam/steamapps/libraryfolders.vdf",
        &format!("\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n", library.display()),
    );
    let game = home.prefix("disk/Library/steamapps/compatdata/42/pfx");
    home.write("disk/Library/steamapps/appmanifest_42.acf", "\"AppState\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"name\"\t\t\"A Game\"\n}\n");
    let proton = home.wine("disk/Library/steamapps/common/Proton 9.0/files/bin/wine");
    home.write(
        "disk/Library/steamapps/compatdata/42/config_info",
        &format!("9.0-2\n{}/share/fonts/\n", proton.ancestors().nth(2).unwrap().display()),
    );
    // Without a manifest it has its number; a prefix not made yet is none.
    let unnamed = home.prefix(".local/share/Steam/steamapps/compatdata/7/pfx");
    std::fs::create_dir_all(home.path(".local/share/Steam/steamapps/compatdata/9/pfx")).unwrap();
    // The same Steam, by its other path.
    std::fs::create_dir_all(home.path(".steam")).unwrap();
    symlink(home.path(".local/share/Steam"), home.path(".steam/steam")).unwrap();
    assert_eq!(home.found(&[]), [("A Game".into(), "Steam", game, runs(proton, None)), ("Steam 7".into(), "Steam", unnamed, None)]);
}

#[test]
fn games_of_lutris_and_heroic_are_run_with_the_wine_their_files_name() {
    let home = Home::new("lutris");
    let editor = home.prefix("Games/editor");
    home.write(".local/share/lutris/games/my-editor-1690000000.yml", "game:\n  exe: a.exe\n  prefix: ~/Games/editor\nwine:\n  version: wine-ge-8\n");
    let ge = home.wine(".local/share/lutris/runners/wine/wine-ge-8/bin/wine");
    let quest = home.prefix("Games/Heroic/Prefixes/default/Quest/pfx");
    let proton = home.wine("tools/GE-Proton/files/bin/wine");
    home.wine("tools/GE-Proton/proton");
    let config = |bin: &Path| {
        format!(r#"{{"abc":{{"winePrefix":"{}","wineVersion":{{"bin":"{}"}}}},"version":"v0"}}"#, quest.parent().unwrap().display(), bin.display())
    };
    home.write(".config/heroic/GamesConfig/abc.json", &config(&home.path("tools/GE-Proton/proton")));
    assert_eq!(
        home.found(&[]),
        [("my editor".into(), "Lutris", editor, runs(ge, None)), ("Quest".into(), "Heroic", quest.clone(), runs(proton, None))]
    );
    // What umu leaves in a prefix: a link in it to itself, which nothing is written through.
    home.prefix("Games/Heroic/Prefixes/default/Quest");
    std::fs::remove_dir_all(&quest).unwrap();
    symlink(quest.parent().unwrap(), &quest).unwrap();
    assert_eq!(home.found(&[])[1].2, quest.parent().unwrap());
    // What a Flatpak's files name outside the Flatpak is run in its sandbox; not what is another's, or another file there.
    std::fs::remove_dir_all(home.path(".config/heroic")).unwrap();
    let runner = |bin: &Path| {
        home.write(".var/app/com.heroicgameslauncher.hgl/config/heroic/GamesConfig/abc.json", &config(bin));
        at(&home.places, quest.parent().unwrap()).expect("found").runner
    };
    let proton = home.path("tools/GE-Proton/files/bin/wine");
    assert_eq!(runner(&home.path("tools/GE-Proton/proton")), runs(proton, Some("com.heroicgameslauncher.hgl")));
    let others = home.wine(".var/app/net.lutris.Lutris/data/wine");
    assert_eq!((runner(&others), runner(Path::new("/usr/bin/env"))), (None, None));
}

#[test]
fn a_library_a_flatpaks_steam_tells_of_is_run_in_its_sandbox_wherever_it_is() {
    let home = Home::new("steam-flatpak");
    const STEAM: &str = "com.valvesoftware.Steam";
    let data = format!(".var/app/{STEAM}/.local/share/Steam");
    let game = |library: &str, number: u32| {
        let game = home.prefix(&format!("{library}/steamapps/compatdata/{number}/pfx"));
        let proton = home.wine(&format!("{library}/steamapps/common/Proton 9.0/files/bin/wine"));
        let named = proton.ancestors().nth(2).unwrap().display().to_string();
        home.write(&format!("{library}/steamapps/compatdata/{number}/config_info"), &format!("9.0-2\n{named}/share/fonts/\n"));
        (format!("Steam {number}"), "Steam", game, runs(proton, Some(STEAM)))
    };
    let vdf = format!("\t\"path\"\t\t\"{}\"\n", home.path("disk/Library").display());
    home.write(&format!("{data}/steamapps/libraryfolders.vdf"), &vdf);
    let (one, two) = (game(&data, 1), game("disk/Library", 2));
    assert_eq!(home.found(&[]), [one.clone(), two]);
    // The home reached by a link, as where `/home` is one: still the Flatpak's.
    let link = home.path("link");
    symlink(&home.places.home, &link).unwrap();
    let places = Places { data: link.join(".local/share"), config: link.join(".config"), home: link };
    assert_eq!(at(&places, &one.2).expect("found").runner, one.3);
    // Named by nobody but the files beside it, one of a Flatpak's is not run on the host.
    let moved = home.prefix("elsewhere/pfx");
    let wine = home.wine(&format!("{data}/evil/files/bin/wine"));
    home.write("elsewhere/config_info", &format!("9\n{}/share/fonts/\n", wine.ancestors().nth(2).unwrap().display()));
    assert_eq!(untold(&home.places, &moved), None);
}

#[test]
fn a_bottle_kept_elsewhere_and_a_game_whose_file_names_no_prefix_are_known_by_what_is_there() {
    let home = Home::new("elsewhere");
    let bottle = home.prefix("disk/My bottle");
    home.write("disk/My bottle/bottle.yml", "Name: Mine\nRunner: soda-9\n");
    let soda = home.wine(".local/share/bottles/runners/soda-9/bin/wine");
    assert_eq!(at(&home.places, &bottle).expect("found").runner, runs(soda.clone(), None));
    let game = home.prefix("Games/Müzik");
    home.write(
        ".local/share/lutris/games/m.yml",
        "game:\n  exe: \"~/Games/M\\xFCzik/drive_c/a b/a.exe\"\nname: 'It''s music'\nwine:\n  overrides:\n    version: n,b\n  version: ge-8\n",
    );
    let ge = home.wine(".local/share/lutris/runners/wine/ge-8/bin/wine");
    assert_eq!(
        home.found(std::slice::from_ref(&bottle)),
        [("It's music".into(), "Lutris", game, runs(ge, None)), ("Mine".into(), "Bottles", bottle, runs(soda, None))]
    );
}

#[test]
fn a_prefix_nobody_tells_of_is_the_systems_only_when_its_wine_made_it() {
    let home = Home::new("untold");
    let other = home.prefix("Games/other");
    home.write("Games/other/.update-timestamp", "1\n");
    // Where the system has a Wine, by what it keeps; without one there is none to run.
    assert_eq!(untold(&home.places, &other), None);
    let own = home.prefix(".wine");
    assert_eq!(untold(&home.places, &own), of_the_system());
}

#[test]
fn quoted_words_of_the_launchers_files_are_read_as_they_are_meant() {
    let read = |value: &str| yaml(&format!("Name: {value}\n"), None, "Name").unwrap_or_default();
    for (value, meant) in [
        ("\"M\\xFCzik \\u0131\\U0001F3B5\"", "Müzik ı🎵"),
        (r#""a \"b\" \\ c""#, r#"a "b" \ c"#),
        ("'it''s'", "it's"),
        ("plain: text", "plain: text"),
        ("\"\\x\"", ""),
        ("''", ""),
        ("'", "'"),
    ] {
        assert_eq!(read(value), meant, "{value}");
    }
}

#[test]
fn each_prefix_is_listed_once_and_nothing_that_is_none() {
    let home = Home::new("once");
    let bottle = home.prefix(".local/share/bottles/bottles/One");
    let default = home.prefix(".wine");
    symlink(&bottle, home.path("link")).unwrap();
    let more = [home.path("link"), default.clone(), home.path("gone"), PathBuf::from("relative")];
    let names: Vec<_> = home.found(&more).into_iter().map(|(name, launcher, path, _)| (name, launcher, path)).collect();
    assert_eq!(names, [(".wine".into(), "Wine", default), ("One".into(), "Bottles", bottle)]);
    assert_eq!(at(&home.places, &home.path("gone")), None);
}

#[test]
fn only_a_name_flatpak_gives_reaches_its_command_line() {
    let home = Home::new("flatpak");
    let of = |path: &str| home.places.flatpak_of(&home.path(path));
    assert_eq!(of(".var/app/net.lutris.Lutris/data/x"), Some("net.lutris.Lutris".into()));
    assert_eq!(
        (of(".var/app/--filesystem=host.x/data"), of(".var/app/a b.c/data"), of(".wine"), of(".var/app/net.lutris.Lutris")),
        (None, None, None, None)
    );
}

#[test]
fn a_prefix_of_several_games_is_run_with_the_wine_that_is_there() {
    let home = Home::new("shared");
    let shared = home.prefix("Games/shared");
    let game = |name: &str, version: &str| {
        home.write(&format!(".local/share/lutris/games/{name}.yml"), &format!("game:\n  prefix: ~/Games/shared\nwine:\n  version: {version}\n"));
    };
    game("a", "gone-7");
    assert_eq!(at(&home.places, &shared).expect("found").runner, None);
    // Set up before, it is still a launcher's, and not run with the system's Wine.
    assert_eq!(home.found(std::slice::from_ref(&shared)), [("a".into(), "Lutris", shared.clone(), None)]);
    game("b", "ge-8");
    let ge = home.wine(".local/share/lutris/runners/wine/ge-8/bin/wine");
    assert_eq!(at(&home.places, &shared).expect("found").runner, runs(ge.clone(), None));
    assert_eq!(home.found(std::slice::from_ref(&shared)), [("a".into(), "Lutris", shared, runs(ge, None))]);
}

#[test]
fn a_flatpaks_directory_is_known_through_a_link_to_another_disk() {
    let home = Home::new("moved");
    std::fs::create_dir_all(home.path("disk/app/net.lutris.Lutris/data")).unwrap();
    std::fs::create_dir_all(home.path(".var")).unwrap();
    symlink(home.path("disk/app"), home.path(".var/app")).unwrap();
    for way in [".var/app/net.lutris.Lutris/data", "disk/app/net.lutris.Lutris/data"] {
        assert_eq!(home.places.flatpak_of(&home.path(way)), Some("net.lutris.Lutris".into()), "{way}");
    }
    assert_eq!(home.places.flatpak_of(&home.path("disk")), None);
}
