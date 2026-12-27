//! The tests of the window of the Wine prefixes, with a stand-in for the `auri` program that writes down what it is
//! asked and answers as it does.

use super::*;
use std::path::Path;
use std::time::{Duration, Instant};

struct Stand {
    dir: PathBuf,
}

impl Stand {
    fn new(name: &str) -> Stand {
        let dir = std::env::temp_dir().join(format!("auri-ui-wine-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pfx")).unwrap();
        std::fs::write(dir.join("asked"), "").unwrap();
        std::fs::write(dir.join("status"), "0").unwrap();
        let prefix = |name: &str, wine: Option<&str>, set_up: bool, client: bool| WinePrefix {
            path: format!("/p/{name}"),
            name: name.into(),
            launcher: "Bottles".into(),
            bits: 64,
            set_up,
            client,
            wine: wine.map(String::from),
        };
        let listed =
            [prefix("Games", Some("/r/wine"), false, true), prefix("Office", Some("/r/wine"), true, false), prefix("Old", None, false, true)];
        std::fs::write(dir.join("list"), serde_json::to_string(&listed).unwrap()).unwrap();
        let script = "#!/bin/sh\ncd \"${0%/*}\"\nif [ \"$2\" = list ]; then cat list; exit 0; fi\necho \"$*\" >> asked\necho 'auri: no such luck' >&2\nexit \"$(cat status)\"\n";
        std::fs::write(dir.join("auri"), script).unwrap();
        std::fs::set_permissions(dir.join("auri"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        Stand { dir }
    }

    fn asked(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.join("asked")).unwrap().lines().map(String::from).collect()
    }

    fn fails(&self, status: u8) {
        std::fs::write(self.dir.join("status"), status.to_string()).unwrap();
    }
}

impl Drop for Stand {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Run the main loop until the `auri` program has answered.
fn wait(win: &Win) {
    let end = Instant::now() + Duration::from_secs(20);
    let main = glib::MainContext::default();
    while win.busy.get() && Instant::now() < end {
        main.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(!win.busy.get(), "the program did not answer");
}

fn rows(win: &Win) -> Vec<String> {
    (0..).map_while(|i| win.list.row_at_index(i)).map(|r| r.child().and_downcast::<gtk::Label>().unwrap().label().to_string()).collect()
}

/// The text of the message shown, which is then closed.
fn message() -> String {
    let shown = dialogs::pending().expect("a message");
    let all = crate::testing::everything_in(&shown);
    let widgets = || all.iter().filter_map(|(_, w)| w.upgrade());
    let text = widgets().find_map(|w| w.downcast::<gtk::Label>().ok()).unwrap().label().to_string();
    widgets().find_map(|w| w.downcast::<gtk::Button>().ok()).unwrap().emit_clicked();
    text
}

fn choose(win: &Win, at: i32) {
    win.list.select_row(win.list.row_at_index(at).as_ref());
}

fn opened(ctx: &Rc<Ctx>, stand: &Stand) -> Rc<Win> {
    let win = show(ctx, stand.dir.join("auri"));
    wait(&win);
    win
}

#[test]
fn the_prefixes_are_listed_and_set_up_and_auri_is_removed_from_them() {
    crate::testing::with_toolkit(|| {
        let ((ctx, _asked), stand) = (crate::testing::interface(), Stand::new("change"));
        let win = opened(&ctx, &stand);
        assert_eq!(rows(&win), ["Games, Bottles, not set up, /p/Games", "Office, Bottles, set up, /p/Office", "Old, Bottles, not set up, /p/Old"]);
        assert!(win.set_up.is_sensitive() && !win.remove.is_sensitive() && win.client.is_active());
        win.set_up.emit_clicked();
        // One thing at a time.
        assert!(!win.set_up.is_sensitive() && !win.refresh.is_sensitive());
        wait(&win);
        assert_eq!(message(), "Auri is set up in Games.");
        wait(&win);
        choose(&win, 1);
        assert!(win.remove.is_sensitive() && !win.client.is_active());
        win.set_up.emit_clicked();
        wait(&win);
        message();
        wait(&win);
        // On the prefix it was on.
        assert_eq!(win.chosen().map(|p| p.name), Some("Office".into()));
        win.remove.emit_clicked();
        wait(&win);
        assert_eq!(message(), "Auri was removed from Office.");
        wait(&win);
        assert_eq!(stand.asked(), ["wine setup -- /p/Games", "wine setup --no-client -- /p/Office", "wine unsetup -- /p/Office"]);
        let window = win.window.upgrade().unwrap();
        let widgets = crate::testing::everything_in(&window);
        window.destroy();
        drop((window, win));
        assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new());
    });
}

#[test]
fn why_a_prefix_was_not_set_up_is_said_and_one_whose_wine_is_named_is_set_up_with_it() {
    crate::testing::with_toolkit(|| {
        let ((ctx, _asked), stand) = (crate::testing::interface(), Stand::new("fail"));
        let win = opened(&ctx, &stand);
        for (status, said) in [(WINE_IN_USE, "Programs run in Games. Close them first."), (1, "It could not be done: no such luck")] {
            stand.fails(status);
            win.set_up.emit_clicked();
            wait(&win);
            assert_eq!(message(), said);
        }
        // What the user made of the check box is still so when they try again.
        win.client.set_active(false);
        win.set_up.emit_clicked();
        wait(&win);
        message();
        assert!(!win.client.is_active());
        win.set_up.emit_clicked();
        wait(&win);
        message();
        assert_eq!(stand.asked()[2..], ["wine setup --no-client -- /p/Games", "wine setup --no-client -- /p/Games"]);
        stand.fails(0);
        choose(&win, 2);
        let old = win.chosen().unwrap();
        // Without the library, though the check box, of the prefix chosen in the list, says otherwise.
        win.change(Change::SetUp, WinePrefix { client: false, ..old.clone() }, Some("/r/old/wine".into()));
        assert!(win.client.is_active());
        wait(&win);
        message();
        wait(&win);
        assert_eq!(stand.asked().last().unwrap(), "wine setup --no-client --loader /r/old/wine -- /p/Old");
        // Asked for its Wine as Auri is removed, it is removed with that, not set up.
        win.change(Change::Remove, old, Some("/r/old/wine".into()));
        wait(&win);
        assert_eq!(message(), "Auri was removed from Old.");
        wait(&win);
        assert_eq!(stand.asked().last().unwrap(), "wine unsetup --loader /r/old/wine -- /p/Old");
        // A folder that is no prefix is left alone; one that is gets Auri.
        let folder = stand.dir.join("pfx");
        win.add(folder.clone());
        assert!(message().starts_with("There is no Wine prefix in "));
        std::fs::write(folder.join("system.reg"), "").unwrap();
        win.add(folder.clone());
        wait(&win);
        assert_eq!(message(), "Auri is set up in pfx.");
        wait(&win);
        assert_eq!(stand.asked().last().unwrap(), &format!("wine setup -- {}", folder.display()));
        win.window.upgrade().unwrap().destroy();
    });
}

#[test]
fn closed_while_auri_is_set_up_how_it_went_is_said_all_the_same() {
    crate::testing::with_toolkit(|| {
        let ((ctx, _asked), stand) = (crate::testing::interface(), Stand::new("closed"));
        let win = opened(&ctx, &stand);
        stand.fails(1);
        win.set_up.emit_clicked();
        let window = win.window.upgrade().unwrap();
        let widgets = crate::testing::everything_in(&window);
        window.destroy();
        drop(window);
        wait(&win);
        assert_eq!(message(), "It could not be done: no such luck");
        drop(win);
        assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new());
    });
}

#[test]
fn without_the_program_the_window_says_so() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        let win = show(&ctx, Path::new("/nonexistent/auri").to_path_buf());
        wait(&win);
        assert!(message().starts_with("It could not be done: "));
        assert!(rows(&win).is_empty() && win.another.is_sensitive() && !win.set_up.is_sensitive());
        win.window.upgrade().unwrap().destroy();
    });
}
