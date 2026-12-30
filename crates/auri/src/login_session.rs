//! Auri on a login screen no key reaches it in: GDM's, a session of
//! Wayland. The key helper serves no login screen (docs/developer/security.md),
//! so there Auri has no commands and no keys, and what depends on them is
//! done otherwise: a focus cuts off what is being said, what is typed is
//! told by the login screen itself (`login_screen.rs` in `auri-core`), and
//! every field is hidden, as nothing tells there which one has the password
//! (`hidden_fields.rs` in `auri-atspi`). It says nothing while another
//! session is in front (`login_front`), and gives way to Orca, which GNOME
//! starts there when its own switch is on.

use crate::login_front::{self, Own};
use crate::orca_service::is_orca;
use crate::session::{Desktop, Display, Session};
use crate::session_lock::{ask, DBUS, DBUS_PATH};
use auri_core::HostNews;
use futures_util::StreamExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::Notify;
use zbus::Connection;

/// How long the system bus has to answer before Auri goes on without it.
const SYSTEM_BUS: Duration = Duration::from_secs(2);
/// The settings that say what Auri speaks with.
const SPEAKS_WITH: [&str; 3] = ["speech.synthesizer", "speech.module", "speech.voice"];

/// Whether Auri runs on a login screen: the session is a greeter's.
pub fn on_a_login_screen() -> bool {
    std::env::var_os("XDG_SESSION_CLASS").is_some_and(|class| class == "greeter")
}

/// What is different about Auri here; nothing, but on such a login screen.
#[derive(Default)]
pub struct Login {
    /// No key reaches Auri.
    pub keyless: bool,
    /// Every field is a hidden one: a login screen that shows a password
    /// when it is asked to, and does not say so. LightDM's GTK greeter
    /// never shows one, and says which field it is typed into.
    pub hides_fields: bool,
    /// This session, as logind knows it, and the bus it is on.
    own: Option<Own>,
    system: Option<Connection>,
    /// Told when Auri is to end here.
    pub stop: Arc<Notify>,
    gave_way: Arc<AtomicBool>,
}

impl Login {
    fn of(on_a_login_screen: bool, session: &Session) -> Login {
        let keyless = on_a_login_screen && !matches!(session.display, Display::X11(_));
        let hides_fields = on_a_login_screen && (keyless || session.desktop != Desktop::Other);
        Login { keyless, hides_fields, ..Login::default() }
    }

    /// What this session is. `Err` with the exit code where Auri must not
    /// run: it was started as a login screen's, and somebody signed in to it.
    pub async fn here() -> Result<Login, u8> {
        let mut login = Login::of(on_a_login_screen(), &Session::detect());
        if !login.keyless {
            return Ok(login);
        }
        login.system = tokio::time::timeout(SYSTEM_BUS, Connection::system()).await.ok().and_then(Result::ok);
        if let Some(bus) = &login.system {
            login.own = login_front::look(bus, own_user()).await;
        }
        match &login.own {
            Some(own) if own.of_a_user => {
                eprintln!("auri: this is a session somebody signed in to, not the login screen Auri was started for.");
                // Nothing went wrong: it is not to be started again.
                return Err(crate::run::EXIT_OK);
            }
            Some(own) => tracing::info!(front = own.front, terminal = ?own.terminal, "the session of the login screen"),
            None => tracing::warn!("logind does not say which session is the login screen's: it counts as the one in front"),
        }
        Ok(login)
    }

    /// Another session is in front.
    pub fn away(&self) -> bool {
        self.own.as_ref().is_some_and(|own| !own.front)
    }

    /// The braille display is this session's while its virtual terminal is
    /// in front: a service is not told in its environment which one it is.
    pub fn braille_source(&self) -> auri_braille::Source {
        let mut source = auri_braille::Source::from_env();
        if let Some(terminal) = self.own.as_ref().and_then(|own| own.terminal).filter(|_| source.tty.is_empty()) {
            source.tty = vec![terminal];
        }
        source
    }

    /// Tell `news` from now on whether this session is the one in front, and
    /// end (`stop`) when logind says only now that somebody signed in to it.
    pub fn follow(&mut self, news: UnboundedSender<HostNews>) {
        let own = self.own.clone();
        if let Some(bus) = self.system.take() {
            let stop = self.stop.clone();
            let tell = move |front| {
                let _ = news.send(HostNews::InFront(front));
            };
            tokio::spawn(async move {
                if login_front::follow(bus, own_user(), own, tell).await {
                    tracing::warn!("this is a session somebody signed in to, not the login screen Auri was started for: Auri ends");
                    stop.notify_one();
                }
            });
        }
    }

    /// End (`stop`), silent at once, as soon as Orca runs in this session too.
    pub fn give_way_to_orca(&self, speech: auri_speech::SpeechHandle) {
        if !self.keyless {
            return;
        }
        let (gave_way, stop) = (self.gave_way.clone(), self.stop.clone());
        tokio::spawn(async move {
            let Ok(bus) = Connection::session().await else { return };
            if orca_comes(&bus, is_orca).await {
                tracing::warn!("Orca reads this login screen: Auri ends");
                gave_way.store(true, Ordering::Relaxed);
                speech.cancel_all();
                stop.notify_one();
            }
        });
    }

    /// Whether Auri ended because Orca runs.
    pub fn gave_way(&self) -> bool {
        self.gave_way.load(Ordering::Relaxed)
    }
}

/// Wait until a process that is Orca (`is_orca`) is on `bus`. False when the bus is lost.
async fn orca_comes(bus: &Connection, is_orca: impl Fn(u32) -> bool) -> bool {
    let Ok(proxy) = zbus::fdo::DBusProxy::new(bus).await else { return false };
    let Ok(mut changes) = proxy.receive_name_owner_changed().await else { return false };
    let process =
        |connection: String| async move { ask::<_, u32>(bus, DBUS, DBUS_PATH, DBUS, "GetConnectionUnixProcessID", &(connection,)).await.ok() };
    // One that came between the look as Auri started and now.
    for name in ask::<_, Vec<String>>(bus, DBUS, DBUS_PATH, DBUS, "ListNames", &()).await.unwrap_or_default() {
        if name.starts_with(':') && process(name).await.is_some_and(&is_orca) {
            return true;
        }
    }
    while let Some(change) = changes.next().await {
        let Ok(args) = change.args() else { continue };
        let came = args.new_owner.as_ref().filter(|_| args.name.starts_with(':'));
        let Some(connection) = came.map(|owner| owner.to_string()) else { continue };
        if process(connection).await.is_some_and(&is_orca) {
            return true;
        }
    }
    false
}

/// Where the settings copied for the login screen do not say what Auri
/// speaks with, eSpeak NG in Auri itself speaks: the user of GDM's login
/// screen is a new one each time, for whom Speech Dispatcher has no
/// settings and may not start. What they do name is tried, and eSpeak NG
/// speaks where it cannot (`backend::Live`).
pub fn speak_alone(loaded: &mut auri_config::Loaded) {
    if !loaded.from_file.iter().any(|key| SPEAKS_WITH.contains(key)) {
        loaded.settings.speech_synthesizer = "espeak".into();
    }
}

fn own_user() -> u32 {
    rustix::process::getuid().as_raw()
}

#[cfg(test)]
#[path = "login_session_tests.rs"]
mod tests;
