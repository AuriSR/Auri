//! Whether the session is locked, as NVDA knows that Windows is: the
//! screen savers on the session bus and logind on the system bus are
//! listened to, and while a lock screen is up the provider is told which
//! processes draw it (nothing else is read) and the state owner that it
//! came or went (only NVDA's safe commands run). Nothing here waits for a
//! bus or fails Auri: until a bus answers, and whenever none does, the
//! session counts as unlocked. What decides is in `session_lock_spells`.

use crate::session_lock_spells::{is_unlock_dialog, Saver, Spells, SAVER_DRAWERS, SCREEN_SAVERS};
use auri_atspi::lock::{children_of, program_name, LockScreen};
use auri_core::HostNews;
use futures_util::StreamExt;
use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::{self, UnboundedSender};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use zbus::{Connection, MatchRule, MessageStream};

const LOGIND: &str = "org.freedesktop.login1";
const LOGIND_PATH: &str = "/org/freedesktop/login1";
const LOGIND_MANAGER: &str = "org.freedesktop.login1.Manager";
const LOGIND_SESSION: &str = "org.freedesktop.login1.Session";
const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
/// How long a bus has to answer a call.
const ANSWER: Duration = Duration::from_secs(2);
/// Between looks for an unlock dialog while a saver is active and not known to lock.
const DIALOG_POLL: Duration = Duration::from_millis(500);

/// What a bus said.
enum Heard {
    Active(&'static str, bool),
    /// A saver's name, or the name of the one that draws its lock screen, changed hands.
    Owner(String),
    Lock,
    Unlock,
    Hint(bool),
}

/// Listen to the session from now on, telling `lock` and `news` whenever a lock screen comes or goes.
pub fn watch(lock: Arc<LockScreen>, news: UnboundedSender<HostNews>) {
    tokio::spawn(async move {
        if let Err(e) = listen(&lock, &news).await {
            tracing::debug!(error = %e, "the session's lock is not known");
        }
        // No bus answers any more: unlocked.
        if lock.is_up() {
            lock.set(None);
            let _ = news.send(HostNews::Locked(false));
        }
    });
}

async fn listen(lock: &LockScreen, news: &UnboundedSender<HostNews>) -> zbus::Result<()> {
    let session = Connection::session().await?;
    let (tx, mut heard) = mpsc::unbounded_channel();
    // Signals first, then what each saver says now: nothing falls between.
    for (name, _) in SCREEN_SAVERS {
        let rule = MatchRule::builder().msg_type(zbus::message::Type::Signal).sender(name)?.interface(name)?.member("ActiveChanged")?.build();
        let stream = MessageStream::for_match_rule(rule, &session, None).await?;
        forward(stream, tx.clone(), move |m| m.body().deserialize::<bool>().ok().map(|on| Heard::Active(name, on)));
    }
    let owners = zbus::fdo::DBusProxy::new(&session).await?.receive_name_owner_changed().await?;
    let names: HashSet<&str> = SCREEN_SAVERS.iter().map(|s| s.0).chain(SAVER_DRAWERS.iter().map(|d| d.1)).collect();
    let tx_owner = tx.clone();
    tokio::spawn(owners.for_each(move |signal| {
        if let Ok(args) = signal.args() {
            if names.contains(args.name().as_str()) {
                let _ = tx_owner.send(Heard::Owner(args.name().to_string()));
            }
        }
        async {}
    }));
    let logind = logind(tx.clone()).await;
    drop(tx);
    let mut spells = Spells::default();
    for (name, path) in SCREEN_SAVERS {
        if let Some(saver) = look_at(&session, name, path, logind.as_ref()).await {
            spells.came(name, saver);
        }
    }
    let mut told: Option<HashSet<u32>> = None;
    loop {
        let (lockers, waiting) = spells.decide(dialog_runs);
        if lockers != told {
            let (was, is) = (told.is_some(), lockers.is_some());
            tracing::info!(?lockers, "lock screen");
            lock.set(lockers.clone());
            told = lockers;
            if was != is && news.send(HostNews::Locked(is)).is_err() {
                return Ok(());
            }
        }
        let next = tokio::select! {
            h = heard.recv() => h,
            _ = tokio::time::sleep(DIALOG_POLL), if waiting => continue,
        };
        let Some(h) = next else { return Ok(()) };
        let now = Instant::now();
        match h {
            Heard::Active(name, on) => spells.active_changed(name, on, now),
            Heard::Owner(name) => {
                // The saver whose name it is, or whose lock screen its owner draws, is looked at afresh.
                let saver = SAVER_DRAWERS.iter().find(|d| d.1 == name).map_or(name.as_str(), |d| d.0);
                if let Some((name, path)) = SCREEN_SAVERS.iter().find(|s| s.0 == saver) {
                    spells.gone(name);
                    if let Some(saver) = look_at(&session, name, path, logind.as_ref()).await {
                        spells.came(name, saver);
                    }
                }
            }
            Heard::Lock => spells.logind_lock(now),
            Heard::Unlock => spells.logind_unlock(),
            Heard::Hint(on) => spells.hint(on, now),
        }
    }
}

/// Pass on what `stream` brings that `read` makes something of.
fn forward(mut stream: MessageStream, tx: UnboundedSender<Heard>, read: impl Fn(&zbus::Message) -> Option<Heard> + Send + 'static) {
    tokio::spawn(async move {
        while let Some(Ok(m)) = stream.next().await {
            if let Some(h) = read(&m) {
                if tx.send(h).is_err() {
                    return;
                }
            }
        }
    });
}

/// Whether an unlock dialog runs as a child of process `pid`.
fn dialog_runs(pid: u32) -> bool {
    children_of(pid).into_iter().any(|c| is_unlock_dialog(&program_name(c)))
}

/// What saver `name` is, when it is on the bus: its process, whether it is of this session, and whether it is active.
async fn look_at(session: &Connection, name: &'static str, path: &str, logind: Option<&Logind>) -> Option<Saver> {
    let pid = process_of_name(session, name).await?;
    let mut saver = Saver::new(pid, of_this_session(pid, logind).await);
    if let Some((_, drawer)) = SAVER_DRAWERS.iter().find(|d| d.0 == name) {
        saver.drawer = process_of_name(session, drawer).await.unwrap_or(0);
        saver.drawer_ours = saver.drawer > 0 && of_this_session(saver.drawer, logind).await;
    }
    saver.active = ask::<_, bool>(session, name, path, name, "GetActive", &()).await.ok();
    tracing::debug!(name, pid, ours = saver.ours, active = ?saver.active, "screen saver");
    Some(saver)
}

async fn process_of_name(bus: &Connection, name: &str) -> Option<u32> {
    let owner: String = ask(bus, DBUS, DBUS_PATH, DBUS, "GetNameOwner", &(name,)).await.ok()?;
    ask(bus, DBUS, DBUS_PATH, DBUS, "GetConnectionUnixProcessID", &(owner.as_str(),)).await.ok()
}

/// A call, answered within `ANSWER`; the name of the error it was answered with, if one.
async fn ask<B, R>(bus: &Connection, to: &str, path: &str, interface: &str, method: &str, body: &B) -> Result<R, String>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
    R: serde::de::DeserializeOwned + zbus::zvariant::Type,
{
    let call = bus.call_method(Some(to), path, Some(interface), method, body);
    match tokio::time::timeout(ANSWER, call).await {
        Err(_) => Err("no answer".into()),
        Ok(Err(zbus::Error::MethodError(name, _, _))) => Err(name.to_string()),
        Ok(Err(e)) => Err(e.to_string()),
        Ok(Ok(reply)) => reply.body().deserialize::<R>().map_err(|e| e.to_string()),
    }
}

/// logind, and this session in it.
struct Logind {
    bus: Connection,
    session: OwnedObjectPath,
}

/// Who owns logind's name now. The bus holds a signal to the sender a match
/// rule names only when it is broadcast, and zbus does not compare the
/// sender of what it is given with a well-known name: a signal sent straight
/// to Auri may come from any user of the system bus. Only what the present
/// owner of logind's name broadcast is logind's.
#[derive(Clone)]
struct LogindName {
    bus: Connection,
    owner: Arc<Mutex<Option<String>>>,
}

impl LogindName {
    /// The name's owner, followed from now on: whenever the name changes hands it is asked again.
    async fn follow(bus: &Connection) -> zbus::Result<LogindName> {
        let changes = zbus::fdo::DBusProxy::new(bus).await?.receive_name_owner_changed_with_args(&[(0, LOGIND)]).await?;
        let name = LogindName { bus: bus.clone(), owner: Arc::default() };
        name.ask_owner().await;
        let follower = name.clone();
        // What the change itself says is not believed (it too may be sent straight to Auri): the bus is asked.
        tokio::spawn(changes.for_each(move |_| {
            let follower = follower.clone();
            async move {
                follower.ask_owner().await;
            }
        }));
        Ok(name)
    }

    async fn ask_owner(&self) -> Option<String> {
        let owner: Option<String> = ask(&self.bus, DBUS, DBUS_PATH, DBUS, "GetNameOwner", &(LOGIND,)).await.ok();
        owner.clone_into(&mut self.owner.lock().unwrap_or_else(PoisonError::into_inner));
        owner
    }

    /// Whether logind sent `m`: broadcast, as logind sends its signals, by the present owner of its name.
    async fn sent(&self, m: &zbus::Message) -> bool {
        let header = m.header();
        let Some(sender) = header.sender().filter(|_| header.destination().is_none()) else { return false };
        let known = self.owner.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if known.as_deref() == Some(sender.as_str()) {
            return true;
        }
        // logind may have started again before the change of its name was heard.
        self.ask_owner().await.as_deref() == Some(sender.as_str())
    }
}

/// Like `forward`, for logind's signals: what anyone but logind sent is dropped.
fn forward_logind(mut stream: MessageStream, tx: UnboundedSender<Heard>, name: LogindName, read: impl Fn(&zbus::Message) -> Option<Heard> + Send + 'static) {
    tokio::spawn(async move {
        while let Some(Ok(m)) = stream.next().await {
            if !name.sent(&m).await {
                tracing::debug!(sender = ?m.header().sender(), "a signal in logind's name that logind did not broadcast: ignored");
                continue;
            }
            if let Some(h) = read(&m) {
                if tx.send(h).is_err() {
                    return;
                }
            }
        }
    });
}

/// Listen to logind for this session's Lock and Unlock and its LockedHint; `None` when it does not answer.
async fn logind(tx: UnboundedSender<Heard>) -> Option<Logind> {
    let bus = Connection::system().await.ok()?;
    let session = match std::env::var("XDG_SESSION_ID") {
        Ok(id) if !id.is_empty() => ask(&bus, LOGIND, LOGIND_PATH, LOGIND_MANAGER, "GetSession", &(id.as_str(),)).await.ok()?,
        _ => session_of(&bus, std::process::id()).await?,
    };
    let told = tx.clone();
    hear_logind(&bus, &session, tx).await?;
    // Started while the session is locked (after a crash, say): the hint already set is the evidence
    // for a saver already active, as GNOME's and KDE's run no dialog of their own to find.
    let hint: Result<OwnedValue, String> = ask(&bus, LOGIND, session.as_str(), PROPERTIES, "Get", &(LOGIND_SESSION, "LockedHint")).await;
    if hint.ok().and_then(|v| bool::try_from(&v).ok()) == Some(true) {
        let _ = told.send(Heard::Hint(true));
    }
    tracing::debug!(session = %session.as_str(), "logind's session");
    Some(Logind { bus, session })
}

/// Pass on logind's Lock, Unlock and LockedHint of `session` from now on.
async fn hear_logind(bus: &Connection, session: &OwnedObjectPath, tx: UnboundedSender<Heard>) -> Option<()> {
    let rule = |member: &'static str, interface: &'static str| -> zbus::Result<MatchRule<'static>> {
        Ok(MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .sender(LOGIND)?
            .path(session.clone())?
            .interface(interface)?
            .member(member)?
            .build())
    };
    let name = LogindName::follow(bus).await.ok()?;
    for (member, unlock) in [("Lock", false), ("Unlock", true)] {
        let stream = MessageStream::for_match_rule(rule(member, LOGIND_SESSION).ok()?, bus, None).await.ok()?;
        forward_logind(stream, tx.clone(), name.clone(), move |_| Some(if unlock { Heard::Unlock } else { Heard::Lock }));
    }
    let stream = MessageStream::for_match_rule(rule("PropertiesChanged", PROPERTIES).ok()?, bus, None).await.ok()?;
    forward_logind(stream, tx, name, |m| {
        let (_, changed, _) = m.body().deserialize::<(String, std::collections::HashMap<String, OwnedValue>, Vec<String>)>().ok()?;
        let hint = bool::try_from(changed.get("LockedHint")?).ok()?;
        Some(Heard::Hint(hint))
    });
    Some(())
}

/// logind's session of process `pid`: for a process of this user that it
/// puts in none (a service of the user's), the user's display session.
async fn session_of(bus: &Connection, pid: u32) -> Option<OwnedObjectPath> {
    match ask(bus, LOGIND, LOGIND_PATH, LOGIND_MANAGER, "GetSessionByPID", &(pid,)).await {
        Ok(path) => Some(path),
        Err(e) if e == "org.freedesktop.login1.NoSessionForPID" && user_of(pid) == user_of(std::process::id()) => {
            let uid = user_of(pid)?;
            let user: OwnedObjectPath = ask(bus, LOGIND, LOGIND_PATH, LOGIND_MANAGER, "GetUser", &(uid,)).await.ok()?;
            let display: OwnedValue = ask(bus, LOGIND, user.as_str(), PROPERTIES, "Get", &("org.freedesktop.login1.User", "Display")).await.ok()?;
            let (_, path) = <(String, OwnedObjectPath)>::try_from(display).ok()?;
            (path.as_str() != "/").then_some(path)
        }
        Err(_) => None,
    }
}

fn user_of(pid: u32) -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(format!("/proc/{pid}")).ok().map(|m| m.uid())
}

/// The variables of process `pid` that say which session it is in; `None` when its environment cannot be read.
fn session_variables(pid: u32) -> Option<[Option<String>; 2]> {
    let raw = std::fs::read(format!("/proc/{pid}/environ")).ok()?;
    let mut found = [None, None];
    for entry in raw.split(|b| *b == 0) {
        let entry = String::from_utf8_lossy(entry);
        for (i, name) in ["XDG_SESSION_ID=", "DISPLAY="].iter().enumerate() {
            if let Some(value) = entry.strip_prefix(name) {
                found[i] = Some(value.to_string());
            }
        }
    }
    Some(found)
}

/// Whether process `pid` is of the session Auri runs in: by the session or
/// display its environment and Auri's both name; where that cannot be read,
/// by its control group; and where neither tells, by logind (GNOME's saver,
/// a service of the user's, names neither).
async fn of_this_session(pid: u32, logind: Option<&Logind>) -> bool {
    let mine = [std::env::var("XDG_SESSION_ID").ok(), std::env::var("DISPLAY").ok()];
    let logind_says = || async {
        match logind {
            Some(l) => session_of(&l.bus, pid).await.is_some_and(|s| s == l.session),
            None => false,
        }
    };
    let Some(theirs) = session_variables(pid) else {
        let cgroup = |p: u32| std::fs::read_to_string(format!("/proc/{p}/cgroup")).ok();
        return (cgroup(pid).is_some() && cgroup(pid) == cgroup(std::process::id())) || logind_says().await;
    };
    for (m, t) in mine.iter().zip(theirs.iter()) {
        if let (Some(m), Some(t)) = (m.as_deref().filter(|v| !v.is_empty()), t.as_deref().filter(|v| !v.is_empty())) {
            return m == t;
        }
    }
    // Nothing both environments name says which session it is: logind does.
    logind_says().await
}

#[cfg(test)]
#[path = "session_lock_bus_tests.rs"]
mod bus_tests;
