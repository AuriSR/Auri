//! The add-ons that run, kept in step with those installed and enabled.
//!
//! The host starts the program of each add-on that is to run, ends those
//! that are not, and stands between the add-ons and the screen reader: the
//! state owner tells it of commands and events without waiting
//! ([`auri_control::Addons`]), and what the add-ons ask comes to the state
//! owner one at a time ([`AddonAsk`]). Changing what runs (installing,
//! removing, enabling, another language) is done one change at a time.
//!
//! An add-on that could not be started, or that stopped working, is not
//! started again by itself: the user is told once, and enabling it again
//! tries anew.

use crate::manifest::Manifest;
use crate::process::{self, Note, Running};
use crate::store::{Installed, Store, StoreError};
use auri_addon::proto::{self, method, Initialize, SettingsChanged};
use auri_control::AddonAsk;
use auri_protocol::AddonProblem;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::mpsc;

/// What the add-ons may have asked that the state owner has not looked at yet.
const ASKS: usize = 256;
/// What the add-ons did that the host has not looked at yet.
const NOTES: usize = 1024;

/// How long the state owner has to say whether it showed a window.
const SHOWN_WITHIN: std::time::Duration = std::time::Duration::from_secs(3);
/// A rescan tries an add-on that does not work again only this long after it
/// failed, unless it was installed anew: whoever may ask for a rescan cannot
/// have a broken add-on started, and told of, over and over.
const RETRY_PAUSE: std::time::Duration = std::time::Duration::from_secs(10);

/// Which installation of an add-on did not work (see [`Installed::place`]), and when it failed.
pub(crate) type Failure = (Option<(u64, u64)>, std::time::Instant);

/// One add-on that runs.
pub(crate) struct Entry {
    pub(crate) running: Running,
    pub(crate) manifest: Manifest,
    /// The directory it was started from: see [`Installed::place`].
    pub(crate) place: Option<(u64, u64)>,
    /// Its name in the language it was started in.
    pub(crate) name: String,
    /// The settings the user changed, as the add-on knows them.
    pub(crate) values: BTreeMap<String, Value>,
}

/// Which add-ons that did not start, or stopped, are tried again.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Retry<'a> {
    None,
    Only(&'a str),
    All,
}

pub(crate) struct Inner {
    pub(crate) store: Store,
    /// Auri's version.
    pub(crate) auri: String,
    pub(crate) language: Mutex<String>,
    /// No add-on is run: Auri was started without add-ons.
    pub(crate) all_disabled: bool,
    pub(crate) running: Mutex<HashMap<String, Entry>>,
    /// The add-ons that are to run and do not, and why.
    pub(crate) problems: Mutex<HashMap<String, AddonProblem>>,
    /// Of those, which installation it was that did not work (see
    /// [`Installed::place`]), and when it failed.
    pub(crate) failed: Mutex<HashMap<String, Failure>>,
    /// Auri is ending: nothing is started any more.
    stopped: std::sync::atomic::AtomicBool,
    /// The kinds of events some add-on that runs is told of: a bit each, in the order of `proto::event::ALL`.
    listened: AtomicU32,
    pub(crate) asks: mpsc::Sender<AddonAsk>,
    notes: mpsc::Sender<Note>,
    instances: AtomicU64,
    /// The highest number an add-on that ran was started with: see [`Inner::started`].
    newest: AtomicU64,
    /// Told when the commands of the add-ons are others than before.
    changed: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    /// Held while what runs is changed.
    changing: tokio::sync::Mutex<()>,
    /// The settings of add-ons that are to be written: the newest of each.
    unsaved: Mutex<HashMap<String, BTreeMap<String, Value>>>,
    /// Held while settings are written: one at a time.
    saving: Mutex<()>,
    /// What is kept for what add-ons ask beyond speech and the focus.
    pub(crate) more: crate::host_reach::More,
}

pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Do `work`, which waits for the disk, on a thread for such work.
pub(crate) async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tokio::task::spawn_blocking(work).await.ok()
}

impl Inner {
    /// These are the settings of the add-on `id` from now on: to be
    /// written by [`Inner::save_settings`]. Call it while the add-ons that
    /// run are held, so that what waits is in the order the values came.
    pub(crate) fn to_save(&self, id: &str, values: BTreeMap<String, Value>) {
        locked(&self.unsaved).insert(id.to_string(), values);
    }

    /// Write the settings of the add-on `id` that wait to be. Whoever
    /// writes takes the newest: a save that comes late never writes older
    /// values over newer ones. Waits for the disk.
    pub(crate) fn save_settings(&self, id: &str) -> Result<(), StoreError> {
        let _saving = locked(&self.saving);
        let Some(values) = locked(&self.unsaved).remove(id) else { return Ok(()) };
        self.store.set_settings(id, values)
    }

    /// The settings of the add-on `id` as they are kept, with those written
    /// first that still wait to be: an add-on that is started anew right
    /// after it changed one has it. Waits for the disk.
    fn kept_settings(&self, id: &str) -> BTreeMap<String, Value> {
        if let Err(e) = self.save_settings(id) {
            tracing::warn!(error = %e, "the settings of an add-on were not saved");
        }
        self.store.settings(id)
    }
}

/// The bit of `Inner::listened` that says an add-on runs; the lower ones are the kinds of events.
const RUNS: u32 = 1 << 31;
/// The bit that says an add-on that runs is asked before something is said.
const FILTERS: u32 = 1 << 30;

impl Inner {
    pub(crate) fn language(&self) -> String {
        locked(&self.language).clone()
    }

    /// Work out again which kinds of events are listened for.
    fn recount(&self) {
        let running = locked(&self.running);
        let mut bits = 0u32;
        for (i, (kind, permission)) in proto::event::ALL.iter().enumerate() {
            if running.values().any(|e| e.manifest.allows(permission) && e.running.registration.events.iter().any(|s| s.kind == *kind)) {
                bits |= 1 << i;
            }
        }
        if !running.is_empty() {
            bits |= RUNS;
        }
        if running.values().any(|e| e.running.registration.speech_filter && e.manifest.allows(proto::permission::SPEECH)) {
            bits |= FILTERS;
        }
        self.release_gone(&running);
        self.listened.store(bits, Ordering::Relaxed);
        // After what is listened for: whoever sees a new add-on by this finds what it listens for.
        self.newest.fetch_max(running.values().map(|e| e.running.instance).max().unwrap_or(0), Ordering::Relaxed);
    }

    /// The newest add-on that ever ran here and was listened to, by the number it was started with.
    pub(crate) fn started(&self) -> u64 {
        self.newest.load(Ordering::Relaxed)
    }

    /// Whether any add-on runs.
    pub(crate) fn runs(&self) -> bool {
        self.listened.load(Ordering::Relaxed) & RUNS != 0
    }

    /// Whether an add-on that runs is asked before something is said.
    pub(crate) fn filters(&self) -> bool {
        self.listened.load(Ordering::Relaxed) & FILTERS != 0
    }

    pub(crate) fn listens(&self, kind: &str) -> bool {
        let bits = self.listened.load(Ordering::Relaxed);
        proto::event::ALL.iter().position(|(k, _)| *k == kind).is_some_and(|i| bits & (1 << i) != 0)
    }

    /// The commands are others than before: whoever binds their keys is told.
    pub(crate) fn tell_changed(&self) {
        self.recount();
        let told = locked(&self.changed).clone();
        if let Some(told) = told {
            told();
        }
    }

    /// The user is told that an add-on does not work, when the state owner listens.
    pub(crate) fn tell_failed(&self, name: &str, started: bool) {
        // What the add-ons ask goes the same way: when that is full, this waits its turn, and is not lost.
        if let Err(mpsc::error::TrySendError::Full(failed)) = self.asks.try_send(AddonAsk::Failed { name: name.to_string(), started }) {
            let asks = self.asks.clone();
            tokio::spawn(async move {
                let _ = asks.send(failed).await;
            });
        }
    }

    async fn start(self: &Arc<Self>, installed: Installed) {
        let id = installed.manifest.id.clone();
        let language = self.language();
        let name = installed.manifest.name_in(&language).to_string();
        let values = {
            let (host, id) = (self.clone(), id.clone());
            blocking(move || host.kept_settings(&id)).await.unwrap_or_default()
        };
        // The folder of its own files, which only the user reads; without one the add-on is told of none.
        let data = self.store.data_dir(&id);
        let made = {
            let data = data.clone();
            blocking(move || {
                use std::os::unix::fs::DirBuilderExt;
                std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&data).is_ok()
            })
            .await
            .unwrap_or(false)
        };
        let hello = Initialize {
            data: if made { data.to_string_lossy().into_owned() } else { String::new() },
            api: proto::API,
            auri: self.auri.clone(),
            language,
            id: id.clone(),
            dir: installed.dir.to_string_lossy().into_owned(),
            settings: values.clone(),
        };
        let instance = self.instances.fetch_add(1, Ordering::Relaxed);
        match process::start(&installed.program(), &installed.dir, hello, instance, self.notes.clone()).await {
            Ok(running) => {
                // What was kept for a setting the add-on no longer has, or as a
                // value it can no longer have, is not the add-on's to work by.
                let kept = crate::settings::kept(&running.registration.settings, &values);
                if kept != values {
                    running.tell(method::SETTINGS, serde_json::to_value(SettingsChanged { settings: kept.clone() }).unwrap_or(Value::Null));
                }
                tracing::info!(addon = %id, version = %installed.manifest.version, commands = running.registration.commands.len(), "an add-on runs");
                locked(&self.problems).remove(&id);
                locked(&self.failed).remove(&id);
                // What the add-on does is listened to once it is known here.
                {
                    let mut all = locked(&self.running);
                    running.listen();
                    all.insert(id, Entry { running, manifest: installed.manifest, place: installed.place, name, values: kept });
                }
                // Its keys and what it is told of work from now on, whatever another that starts with it takes.
                self.tell_changed();
            }
            Err(e) => {
                tracing::warn!(addon = %id, error = %e, "an add-on did not start");
                locked(&self.failed).insert(id.clone(), (installed.place, std::time::Instant::now()));
                locked(&self.problems).insert(id, AddonProblem::DidNotStart { why: e.to_string() });
                self.tell_failed(&name, false);
            }
        }
    }

    /// Bring what runs in step with what is installed and enabled. With
    /// `again`, every add-on that runs is ended and started anew.
    async fn reconcile(self: &Arc<Self>, retry: Retry<'_>, again: bool) {
        if self.stopped.load(Ordering::Relaxed) {
            return;
        }
        let store = self.store.clone();
        let auri = self.auri.clone();
        // When what is installed cannot be looked at, what runs is left alone.
        let Some((installed, strangers)) = blocking(move || store.installed(&auri)).await else { return };
        for stranger in strangers {
            tracing::warn!(%stranger, "something among the add-ons is no add-on");
        }
        let wanted: HashMap<String, Installed> =
            installed.into_iter().filter(|i| !self.all_disabled && i.runs()).map(|i| (i.manifest.id.clone(), i)).collect();
        // Those that are not to run any more, or were installed anew (another
        // version, or the same one built again), are ended.
        let ending: Vec<Entry> = {
            let mut running = locked(&self.running);
            let other = |e: &Entry, w: &Installed| w.manifest != e.manifest || w.place != e.place;
            let ids: Vec<String> = running.iter().filter(|(id, e)| again || wanted.get(*id).is_none_or(|w| other(e, w))).map(|(id, _)| id.clone()).collect();
            ids.iter().filter_map(|id| running.remove(id)).collect()
        };
        let ended = !ending.is_empty();
        // Told together, so that they end together.
        let stops: Vec<_> = ending.into_iter().map(|e| tokio::spawn(e.running.stop())).collect();
        for stop in stops {
            let _ = stop.await;
        }
        locked(&self.problems).retain(|id, _| wanted.contains_key(id));
        let mut starting: Vec<Installed> = {
            let running = locked(&self.running);
            let problems = locked(&self.problems);
            let mut failed = locked(&self.failed);
            failed.retain(|id, _| problems.contains_key(id));
            // Of all that do not work, those installed anew since, and those that failed a while ago.
            let worth = |w: &Installed| failed.get(&w.manifest.id).is_none_or(|(place, at)| *place != w.place || at.elapsed() >= RETRY_PAUSE);
            wanted
                .into_values()
                .filter(|w| !running.contains_key(&w.manifest.id))
                .filter(|w| !problems.contains_key(&w.manifest.id) || retry == Retry::Only(&w.manifest.id) || (retry == Retry::All && worth(w)))
                .collect()
        };
        starting.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        // Started together: one that takes its time to answer keeps no other waiting.
        // Each says by itself that it runs.
        futures_util::future::join_all(starting.into_iter().map(|installed| self.start(installed))).await;
        if ended {
            self.tell_changed();
        }
    }
}

/// The add-ons of one Auri.
#[derive(Clone)]
pub struct Host(pub(crate) Arc<Inner>);

impl Host {
    /// A host for the add-ons in `store`, of the Auri of version `auri`
    /// that speaks `language`; with `all_disabled`, none is run. With it
    /// comes what the add-ons ask of the state owner. Nothing runs before
    /// [`Host::start`]. Must be called within the tokio runtime.
    pub fn new(store: Store, auri: &str, language: &str, all_disabled: bool) -> (Host, mpsc::Receiver<AddonAsk>) {
        let (asks, asked) = mpsc::channel(ASKS);
        let (notes, noted) = mpsc::channel(NOTES);
        let inner = Arc::new(Inner {
            store,
            auri: auri.to_string(),
            language: Mutex::new(language.to_string()),
            all_disabled,
            running: Mutex::new(HashMap::new()),
            problems: Mutex::new(HashMap::new()),
            failed: Mutex::new(HashMap::new()),
            stopped: std::sync::atomic::AtomicBool::new(false),
            listened: AtomicU32::new(0),
            asks,
            notes,
            instances: AtomicU64::new(1),
            newest: AtomicU64::new(0),
            changed: Mutex::new(None),
            changing: tokio::sync::Mutex::new(()),
            unsaved: Mutex::new(HashMap::new()),
            saving: Mutex::new(()),
            more: Default::default(),
        });
        tokio::spawn(crate::host_serve::serve(Arc::downgrade(&inner), noted));
        (Host(inner), asked)
    }

    /// Have `told` called whenever the commands of the add-ons are others than before.
    pub fn on_change(&self, told: impl Fn() + Send + Sync + 'static) {
        *locked(&self.0.changed) = Some(Arc::new(told));
    }

    /// Whether no add-on is run at all.
    pub fn all_disabled(&self) -> bool {
        self.0.all_disabled
    }

    /// Where the add-ons are kept.
    pub fn store(&self) -> &Store {
        &self.0.store
    }

    /// Show `text` in a window of Auri's titled `title` (an add-on's
    /// documentation): whether the window was shown.
    pub async fn show(&self, title: &str, text: &str) -> bool {
        let (reply, shown) = tokio::sync::oneshot::channel();
        if self.0.asks.try_send(AddonAsk::Message { title: title.to_string(), text: text.to_string(), reply }).is_err() {
            return false;
        }
        matches!(tokio::time::timeout(SHOWN_WITHIN, shown).await, Ok(Ok(true)))
    }

    /// Start every add-on that is installed and enabled.
    pub async fn start(&self) {
        let _changing = self.0.changing.lock().await;
        let store = self.0.store.clone();
        blocking(move || store.clean()).await;
        self.0.reconcile(Retry::All, false).await;
    }

    /// End every add-on, and wait until they are gone. None is started after this.
    pub async fn stop(&self) {
        let _changing = self.0.changing.lock().await;
        self.0.stopped.store(true, Ordering::Relaxed);
        let ending: Vec<Entry> = locked(&self.0.running).drain().map(|(_, e)| e).collect();
        // Told together, so that they end together.
        let stops: Vec<_> = ending.into_iter().map(|e| tokio::spawn(e.running.stop())).collect();
        for stop in stops {
            let _ = stop.await;
        }
        // What they changed last is on the disk before Auri ends.
        let host = self.0.clone();
        let _ = blocking(move || {
            let waiting: Vec<String> = locked(&host.unsaved).keys().cloned().collect();
            waiting.iter().for_each(|id| drop(host.kept_settings(id)));
        })
        .await;
        self.0.recount();
    }

    /// What is installed or enabled changed on the disk: bring what runs
    /// in step. Of those that do not work, the ones installed anew since
    /// are tried again, and the ones that failed a while ago.
    pub async fn rescan(&self) {
        let _changing = self.0.changing.lock().await;
        self.0.reconcile(Retry::All, false).await;
    }

    /// Auri speaks `language` now: the add-ons are started anew, to name
    /// their commands and settings in it.
    pub async fn set_language(&self, language: &str) {
        let _changing = self.0.changing.lock().await;
        if std::mem::replace(&mut *locked(&self.0.language), language.to_string()) != language {
            self.0.reconcile(Retry::None, true).await;
        }
    }

    /// Install the add-on of the bundle `source` (or of a directory laid
    /// out as one), in place of the version installed, and start it when it
    /// is enabled.
    pub async fn install(&self, source: &Path) -> Result<Installed, StoreError> {
        self.install_asked(source, None).await
    }

    /// [`Host::install`], of the add-on the user was asked about: when the
    /// file holds another identifier or version than `asked` by now,
    /// nothing is installed.
    pub async fn install_asked(&self, source: &Path, asked: Option<(&str, &str)>) -> Result<Installed, StoreError> {
        let _changing = self.0.changing.lock().await;
        let gone = || StoreError::Io(std::io::Error::other("the work was not done"));
        let (auri, from) = (self.0.auri.clone(), source.to_path_buf());
        let (manifest, compatibility) = blocking(move || Store::inspect(&from, &auri)).await.ok_or_else(gone)??;
        // One that cannot run here is not installed: the version that runs is left to.
        if !compatibility.is_compatible() {
            return Err(StoreError::Incompatible(compatibility));
        }
        if asked.is_some_and(|(id, version)| manifest.id != id || manifest.version != version) {
            return Err(StoreError::Another);
        }
        let id = manifest.id;
        // The version that runs holds its files: it is ended first. When
        // the new one cannot be installed after all, it is started again below.
        let was = locked(&self.0.running).remove(&id);
        let ended = was.is_some();
        if let Some(entry) = was {
            entry.running.stop().await;
        }
        let (store, auri, from) = (self.0.store.clone(), self.0.auri.clone(), source.to_path_buf());
        let installed = blocking(move || store.install(&from, &auri)).await.unwrap_or_else(|| Err(gone()));
        self.0.reconcile(Retry::Only(&id), false).await;
        if ended && !locked(&self.0.running).contains_key(&id) {
            self.0.tell_changed();
        }
        installed
    }

    /// Remove the add-on `id`: it is ended first.
    pub async fn remove(&self, id: &str) -> Result<(), StoreError> {
        let _changing = self.0.changing.lock().await;
        let was = locked(&self.0.running).remove(id);
        let ended = was.is_some();
        if let Some(entry) = was {
            entry.running.stop().await;
        }
        // What it still had to save goes with it.
        locked(&self.0.unsaved).remove(id);
        let (store, name) = (self.0.store.clone(), id.to_string());
        let removed = blocking(move || store.remove(&name)).await.unwrap_or_else(|| Err(StoreError::Io(std::io::Error::other("the work was not done"))));
        // When it could not be removed after all, it runs again.
        self.0.reconcile(Retry::None, false).await;
        if ended && !locked(&self.0.running).contains_key(id) {
            self.0.tell_changed();
        }
        removed
    }

    /// Disable the add-on `id` (it is ended), or enable it (it is started).
    pub async fn set_enabled(&self, id: &str, enabled: bool) -> Result<(), StoreError> {
        let _changing = self.0.changing.lock().await;
        let (store, name) = (self.0.store.clone(), id.to_string());
        blocking(move || store.set_enabled(&name, enabled)).await.unwrap_or_else(|| Err(StoreError::NotInstalled(id.to_string())))?;
        self.0.reconcile(Retry::Only(id), false).await;
        Ok(())
    }
}
