//! Scripts Auri hands to KWin, which knows what no program is told: they run
//! inside it and answer over the session bus.
//!
//! One that is asked a question is there for that question ([`ask`]). One
//! that stays ([`Resident`]) has a name of its own, by which the next Auri
//! takes away what an Auri that was killed left behind. KWin 5 and KWin 6
//! have a script at different paths, and both are tried.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use tokio::sync::mpsc;
use zbus::Connection;

pub(crate) const KWIN: &str = "org.kde.KWin";
/// What a script calls: the method `Told` of this, with one text.
pub(crate) const INTERFACE: &str = "org.auri.Windows";
const ANSWERS_AT: &str = "/org/auri/Windows";

/// The number of the next script: its place to answer to is its own, as another may be waited for.
static NEXT: AtomicU32 = AtomicU32::new(1);

/// How much of what a script says may wait to be heard. What comes on top of that is lost.
const MOST: usize = 64;

/// Where a script answers.
struct Answers(mpsc::Sender<String>);

#[zbus::interface(name = "org.auri.Windows")]
impl Answers {
    fn told(&self, what: String) {
        let _ = self.0.try_send(what);
    }
}

/// A file that goes with this.
struct ForNow(PathBuf);

impl Drop for ForNow {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The folder of this user alone that scripts are handed over in.
pub(crate) fn folder() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").filter(|dir| !dir.is_empty()).map(PathBuf::from)
}

/// Where the script with this number is: in KWin 6, and in KWin 5.
fn paths(id: i32) -> [String; 2] {
    [format!("/Scripting/Script{id}"), format!("/{id}")]
}

async fn scripting(bus: &Connection) -> Option<zbus::Proxy<'static>> {
    zbus::Proxy::new(bus, KWIN, "/Scripting", "org.kde.kwin.Scripting").await.ok()
}

async fn unload(bus: &Connection, name: &str) {
    if let Some(scripting) = scripting(bus).await {
        let _ = scripting.call_method("unloadScript", &(name,)).await;
    }
}

/// Have KWin run the script `text` under `name`. `None` when it does not run.
async fn run(bus: &Connection, file: &ForNow, name: &str, text: String) -> Option<()> {
    tokio::fs::write(&file.0, text).await.ok()?;
    let id: i32 = scripting(bus).await?.call("loadScript", &(file.0.to_str()?, name)).await.ok()?;
    for script in paths(id) {
        if bus.call_method(Some(KWIN), script.as_str(), Some("org.kde.kwin.Script"), "run", &()).await.is_ok() {
            return Some(());
        }
    }
    None
}

/// What a script says that is there for this one question, waited for as long as
/// `patience`. `script` writes it, for the name and the path it answers to.
pub(crate) async fn ask(bus: &Connection, folder: &Path, what: &str, patience: Duration, script: impl Fn(&str, &str) -> String) -> Option<String> {
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!("auri-{what}-{}-{number}", std::process::id());
    let file = ForNow(folder.join(format!("{name}.js")));
    let (answer, mut told) = mpsc::channel(MOST);
    let at = format!("{ANSWERS_AT}/{number}");
    bus.object_server().at(at.as_str(), Answers(answer)).await.ok()?;
    let ask = async {
        let runs = run(bus, &file, &name, script(bus.unique_name()?.as_str(), &at)).await;
        let said = if runs.is_some() { tokio::time::timeout(patience, told.recv()).await.ok().flatten() } else { None };
        unload(bus, &name).await;
        said
    };
    let said = ask.await;
    let _ = bus.object_server().remove::<Answers, _>(at.as_str()).await;
    said
}

/// Why a script does not stay in KWin.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum No {
    /// It said that it cannot do its work in this KWin.
    Cannot,
    /// KWin did not take it: it is not there, or not yet.
    NotNow,
}

/// A script that stays in KWin and says something again and again.
pub(crate) struct Resident {
    pub told: mpsc::Receiver<String>,
}

impl Resident {
    /// The script `script` writes, under `name`, once it said its first
    /// word within `patience`. One of the same name goes first.
    pub async fn start(
        bus: &Connection,
        folder: &Path,
        name: &str,
        patience: Duration,
        script: impl Fn(&str, &str) -> String,
    ) -> Result<Resident, No> {
        unload(bus, name).await;
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let file = ForNow(folder.join(format!("{name}-{}-{number}.js", std::process::id())));
        let (answer, mut told) = mpsc::channel(MOST);
        let at = format!("{ANSWERS_AT}/{number}");
        bus.object_server().at(at.as_str(), Answers(answer)).await.map_err(|_| No::NotNow)?;
        let ready = async {
            run(bus, &file, name, script(bus.unique_name()?.as_str(), &at)).await?;
            tokio::time::timeout(patience, told.recv()).await.ok().flatten()
        };
        let no = match ready.await.as_deref() {
            Some(READY) => return Ok(Resident { told }),
            Some(_) => No::Cannot,
            None => No::NotNow,
        };
        unload(bus, name).await;
        let _ = bus.object_server().remove::<Answers, _>(at.as_str()).await;
        Err(no)
    }
}

/// The first word of a script that stays, when it can do its work in this KWin.
pub(crate) const READY: &str = "ready";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::private_bus::PrivateBus;
    use std::sync::{Arc, Mutex};

    /// KWin with its scripts: where they are by their number, those that are loaded, how long it
    /// takes to run one, and what each says.
    struct Scripting {
        at: fn(i32) -> String,
        loaded: Arc<Mutex<Vec<String>>>,
        slow: Duration,
        says: Vec<String>,
    }

    #[zbus::interface(name = "org.kde.kwin.Scripting")]
    impl Scripting {
        #[zbus(name = "loadScript")]
        async fn load(&self, file: String, name: String, #[zbus(object_server)] server: &zbus::ObjectServer) -> i32 {
            self.loaded.lock().unwrap().push(name);
            let script = Script { text: std::fs::read_to_string(file).unwrap(), slow: self.slow, says: self.says.clone() };
            server.at((self.at)(3), script).await.unwrap();
            3
        }
        #[zbus(name = "unloadScript")]
        async fn unload(&self, name: String, #[zbus(object_server)] server: &zbus::ObjectServer) -> bool {
            self.loaded.lock().unwrap().retain(|loaded| *loaded != name);
            let _ = server.remove::<Script, _>((self.at)(3)).await;
            true
        }
    }

    struct Script {
        text: String,
        slow: Duration,
        says: Vec<String>,
    }

    #[zbus::interface(name = "org.kde.kwin.Script")]
    impl Script {
        #[zbus(name = "run")]
        async fn run(&self, #[zbus(connection)] bus: &Connection) {
            tokio::time::sleep(self.slow).await;
            let called = self.text.split_once("callDBus(\"").unwrap().1;
            let [to, _, at, _, interface, _, method, ..] = called.split('"').collect::<Vec<_>>()[..] else { panic!("{called}") };
            for said in &self.says {
                bus.call_method(Some(to), at, Some(interface), method, &(said,)).await.unwrap();
            }
        }
    }

    /// KWin on a bus of the test's own, Auri's connection to it, and a folder for scripts.
    struct Fixture {
        _daemon: PrivateBus,
        _desktop: Connection,
        auri: Connection,
        loaded: Arc<Mutex<Vec<String>>>,
        folder: PathBuf,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    async fn kwin(name: &str, at: fn(i32) -> String, slow: Duration, says: &[&str]) -> Option<Fixture> {
        let daemon = PrivateBus::start(name)?;
        let folder = std::env::temp_dir().join(format!("auri-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (desktop, loaded) = (daemon.connect().await, Arc::new(Mutex::new(Vec::new())));
        let scripting = Scripting { at, loaded: loaded.clone(), slow, says: says.iter().map(|s| s.to_string()).collect() };
        desktop.object_server().at("/Scripting", scripting).await.unwrap();
        desktop.request_name(KWIN).await.unwrap();
        let auri = daemon.connect().await;
        Some(Fixture { _daemon: daemon, _desktop: desktop, auri, loaded, folder })
    }

    fn script(to: &str, at: &str) -> String {
        format!(r#"callDBus("{to}", "{at}", "{INTERFACE}", "Told", "");"#)
    }

    impl Fixture {
        fn files(&self) -> usize {
            std::fs::read_dir(&self.folder).unwrap().count()
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn kwin_5_and_6_are_asked_through_a_script_that_does_not_stay_there() {
        let patience = Duration::from_millis(350);
        for (name, at) in [("kwin-5", (|id| format!("/{id}")) as fn(i32) -> String), ("kwin-6", |id| format!("/Scripting/Script{id}"))] {
            for slow in [Duration::ZERO, 2 * patience] {
                let Some(f) = kwin(name, at, slow, &["here"]).await else { return };
                let said = ask(&f.auri, &f.folder, "front", patience, script).await;
                assert_eq!((said.as_deref(), f.loaded.lock().unwrap().len(), f.files()), (Some("here"), 0, 0));
            }
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn where_kwin_is_not_there_yet_a_script_may_run_later() {
        let Some(daemon) = PrivateBus::start("kwin-absent") else { return };
        let (bus, folder) = (daemon.connect().await, std::env::temp_dir());
        let started = Resident::start(&bus, &folder, "auri-test", Duration::from_secs(5), script).await;
        assert!(started.is_err_and(|no| no == No::NotNow));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_script_that_stays_goes_on_telling_and_the_one_before_it_is_taken_away() {
        let at: fn(i32) -> String = |id| format!("/Scripting/Script{id}");
        let Some(f) = kwin("kwin-stays", at, Duration::ZERO, &[READY, "one", "two"]).await else { return };
        let mut stays = None;
        for _ in 0..2 {
            stays = Resident::start(&f.auri, &f.folder, "auri-test", Duration::from_secs(5), script).await.ok();
            assert_eq!(*f.loaded.lock().unwrap(), ["auri-test"]);
        }
        let mut stays = stays.unwrap();
        assert_eq!((stays.told.recv().await.as_deref(), stays.told.recv().await.as_deref()), (Some("one"), Some("two")));
        assert_eq!(f.files(), 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_script_that_cannot_do_its_work_does_not_stay() {
        let at: fn(i32) -> String = |id| format!("/{id}");
        let Some(f) = kwin("kwin-old", at, Duration::ZERO, &["undefined"]).await else { return };
        assert!(Resident::start(&f.auri, &f.folder, "auri-test", Duration::from_secs(5), script).await.is_err_and(|no| no == No::Cannot));
        assert!(f.loaded.lock().unwrap().is_empty());
    }
}
