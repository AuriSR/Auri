//! The desktop kept from going idle while Auri reads on by itself, as the
//! Linux port of NVDA keeps it for say all: an inhibitor of the session
//! manager for being idle (`org.gnome.SessionManager.Inhibit`, flag 8), and
//! where there is none, of the screen saver
//! (`org.freedesktop.ScreenSaver.Inhibit`); given back when the reading
//! stops. Neither service is started for it. A desktop that offers
//! neither is not kept awake (a window manager alone, as i3).

use std::time::Duration;
use zbus::proxy::{CacheProperties, MethodFlags};

/// What is said to the desktop of why it is kept awake.
const REASON: &str = "Reading continuously";
/// How long each service may take to answer.
const ANSWER: Duration = Duration::from_secs(2);
/// GNOME's flag for keeping the session from being taken for idle.
const INHIBIT_IDLE: u32 = 8;

/// An inhibitor that is held, by the service that holds it.
enum Held {
    Session(u32),
    ScreenSaver(u32),
}

/// A service answered too late: what it was asked may have been done all
/// the same, out of reach. The connection is let go, and an inhibitor
/// goes with the connection that asked for it.
struct Late;

/// A function to tell whether Auri reads on by itself; the inhibitor is
/// taken and given back beside the caller, which never waits.
pub fn keeper() -> impl Fn(bool) + Send + Sync + 'static {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<bool>();
    tokio::spawn(async move {
        let mut held: Option<Held> = None;
        let mut bus: Option<zbus::Connection> = None;
        let mut told = false;
        while let Some(mut on) = rx.recv().await {
            // Only the latest counts.
            while let Ok(next) = rx.try_recv() {
                on = next;
            }
            if on == held.is_some() {
                continue;
            }
            if bus.is_none() {
                bus = zbus::Connection::session().await.ok();
            }
            let Some(connection) = bus.as_ref() else { continue };
            let done = if on {
                take(connection).await.map(|taken| {
                    held = taken;
                    if held.is_none() && !told {
                        told = true;
                        tracing::info!("the desktop offers no way to keep it awake while Auri reads on");
                    }
                })
            } else {
                match held.take() {
                    Some(h) => give_back(connection, h).await,
                    None => Ok(()),
                }
            };
            if done.is_err() {
                tracing::debug!("the desktop answered too late; its connection is let go");
                held = None;
                bus = None;
            }
        }
    });
    move |on| {
        let _ = tx.send(on);
    }
}

/// An inhibitor of the session manager, else of the screen saver; none
/// when neither is there. The screen saver is not asked once the session
/// manager has answered late: it may hold one already.
async fn take(bus: &zbus::Connection) -> Result<Option<Held>, Late> {
    if let Some(cookie) = ask::<_, u32>(bus, "org.gnome.SessionManager", "/org/gnome/SessionManager", "Inhibit", &("auri", 0u32, REASON, INHIBIT_IDLE)).await? {
        return Ok(Some(Held::Session(cookie)));
    }
    Ok(ask::<_, u32>(bus, "org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver", "Inhibit", &("auri", REASON)).await?.map(Held::ScreenSaver))
}

async fn give_back(bus: &zbus::Connection, held: Held) -> Result<(), Late> {
    match held {
        Held::Session(cookie) => ask::<_, ()>(bus, "org.gnome.SessionManager", "/org/gnome/SessionManager", "Uninhibit", &(cookie,)).await.map(|_| ()),
        Held::ScreenSaver(cookie) => ask::<_, ()>(bus, "org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver", "UnInhibit", &(cookie,)).await.map(|_| ()),
    }
}

/// One call of the interface of the same name as `service`, which is not
/// started for it; `None` when it is not there or fails, `Late` when it
/// does not answer in time.
async fn ask<B, R>(bus: &zbus::Connection, service: &'static str, path: &'static str, method: &'static str, body: &B) -> Result<Option<R>, Late>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
    R: for<'d> zbus::zvariant::DynamicDeserialize<'d>,
{
    let call = async {
        let proxy = zbus::proxy::Builder::<zbus::Proxy>::new(bus)
            .destination(service)
            .ok()?
            .path(path)
            .ok()?
            .interface(service)
            .ok()?
            .cache_properties(CacheProperties::No)
            .build()
            .await
            .ok()?;
        proxy.call_with_flags::<_, B, R>(method, MethodFlags::NoAutoStart.into(), body).await.ok().flatten()
    };
    tokio::time::timeout(ANSWER, call).await.map_err(|_| Late)
}
