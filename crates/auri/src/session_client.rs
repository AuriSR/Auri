//! Auri as a client of the desktop's session manager, when that is what
//! started it: MATE's and GNOME's serve `org.gnome.SessionManager` on the
//! session bus. A program started from an autostart entry is given a startup
//! ID (`DESKTOP_AUTOSTART_ID`), and in an early phase, as the Initialization
//! phase MATE starts screen readers in, the session manager waits for it to
//! register with that ID before it starts the window manager and the panel,
//! or gives up after 30 seconds. Registered, Auri is asked before the
//! session ends (`QueryEndSession`), told when it ends (`EndSession`) and
//! answers each, which the logout waits for; told to stop, or that the
//! session ends, it exits as it does on SIGTERM.
//!
//! The startup ID is taken out of the environment as Auri starts, as the
//! specification of the variable asks, so that no program Auri starts uses it.

use futures_util::StreamExt;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::Notify;
use zbus::zvariant::OwnedObjectPath;
use zbus::{Connection, MatchRule, MessageStream};

const MANAGER: &str = "org.gnome.SessionManager";
const MANAGER_PATH: &str = "/org/gnome/SessionManager";
const CLIENT: &str = "org.gnome.SessionManager.ClientPrivate";
/// The application Auri registers as, by which the session manager finds the
/// autostart entry it started when the startup ID is not one it gave.
const APP_ID: &str = "auri.desktop";
/// How long the session manager has to answer.
const ANSWER: Duration = Duration::from_secs(10);

static STARTUP_ID: OnceLock<String> = OnceLock::new();

/// Take the session manager's startup ID out of the environment. Called
/// before Auri has a thread of its own.
pub fn take_startup_id() {
    let id = std::env::var("DESKTOP_AUTOSTART_ID").unwrap_or_default();
    std::env::remove_var("DESKTOP_AUTOSTART_ID");
    let _ = STARTUP_ID.set(id);
}

/// Register with the session manager when it started Auri, and answer it
/// from then on; `stop` is notified when Auri is to exit. A failure leaves
/// Auri running unregistered, as a program it started and knows nothing more of.
pub fn register(stop: Arc<Notify>) -> Option<Registered> {
    let id = STARTUP_ID.get().filter(|id| !id.is_empty())?.clone();
    let held = Held::default();
    // Held until the session manager has answered: Auri, ending meanwhile, waits for the answer to unregister.
    let registering = held.clone().try_lock_owned().ok()?;
    let client = held.clone();
    tokio::spawn(async move {
        if let Err(e) = serve(&id, registering, &client, stop).await {
            tracing::warn!(error = %e, "not registered with the session manager");
        }
    });
    Some(Registered(held))
}

/// The registration, once the session manager has taken it; Auri unregisters
/// it as it exits.
pub struct Registered(Held);

impl Registered {
    /// Tell the session manager Auri is gone, unless the session ended; a
    /// registration not answered yet is waited for, as one the session
    /// manager took and was never told of the end of is taken for a crash.
    pub async fn unregister(self) {
        let held = match tokio::time::timeout(ANSWER, self.0.lock()).await {
            Ok(mut held) => held.take(),
            Err(_) => None,
        };
        if let Some((bus, client)) = held {
            let body = (&client,);
            let call = bus.call_method(Some(MANAGER), MANAGER_PATH, Some(MANAGER), "UnregisterClient", &body);
            let _ = tokio::time::timeout(Duration::from_secs(2), call).await;
        }
    }
}

type Held = Arc<tokio::sync::Mutex<Option<(Connection, OwnedObjectPath)>>>;

async fn serve(
    id: &str,
    mut registering: tokio::sync::OwnedMutexGuard<Option<(Connection, OwnedObjectPath)>>,
    held: &Held,
    stop: Arc<Notify>,
) -> zbus::Result<()> {
    let bus = Connection::session().await?;
    let body = (APP_ID, id);
    let call = bus.call_method(Some(MANAGER), MANAGER_PATH, Some(MANAGER), "RegisterClient", &body);
    let reply = tokio::time::timeout(ANSWER, call).await.map_err(|_| zbus::Error::Failure("no answer".into()))??;
    let client: OwnedObjectPath = reply.body().deserialize()?;
    tracing::info!(client = %client.as_str(), "registered with the session manager");
    *registering = Some((bus.clone(), client.clone()));
    drop(registering);
    let rule = MatchRule::builder().msg_type(zbus::message::Type::Signal).sender(MANAGER)?.path(client.clone())?.interface(CLIENT)?.build();
    let mut signals = MessageStream::for_match_rule(rule, &bus, None).await?;
    while let Some(Ok(message)) = signals.next().await {
        let member = message.header().member().map(|m| m.to_string()).unwrap_or_default();
        tracing::debug!(member, "the session manager says");
        match member.as_str() {
            // Auri never keeps a session from ending.
            "QueryEndSession" => respond(&bus, &client).await,
            "EndSession" => {
                respond(&bus, &client).await;
                // The session ends: nothing to unregister.
                held.lock().await.take();
                stop.notify_one();
            }
            "Stop" => {
                held.lock().await.take();
                stop.notify_one();
            }
            _ => {}
        }
    }
    Ok(())
}

async fn respond(bus: &Connection, client: &OwnedObjectPath) {
    let body = (true, "");
    let call = bus.call_method(Some(MANAGER), client.as_str(), Some(CLIENT), "EndSessionResponse", &body);
    if !matches!(tokio::time::timeout(Duration::from_secs(2), call).await, Ok(Ok(_))) {
        tracing::warn!("the session manager did not take Auri's answer");
    }
}
