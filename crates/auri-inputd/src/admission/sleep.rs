//! The sleep of the machine: the keyboards are given back before it.

use super::bus::{Bus, Unanswered, LOGIN_BUS, LOGIN_PATH, MANAGER};
use super::{Notice, SleepHold};
use futures_util::StreamExt;
use std::num::NonZeroUsize;
use std::time::Duration;
use tokio::sync::mpsc;
use tracing::debug;
use zbus::message::Type;
use zbus::{MatchRule, MessageStream, OwnedFd, Variant};

const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
/// How long after the login manager could not be heard it is tried again.
const TRY_AGAIN: Duration = Duration::from_secs(2);

/// Tells the server when the machine is about to sleep and when it has
/// woken, for ever. While the machine is awake a lock is held that makes
/// the login manager wait with the sleep until the server has let go.
pub(super) async fn watch_sleep(bus: Bus, tell: mpsc::Sender<Notice>) {
    loop {
        if let Err(why) = watch_sleep_once(&bus, &tell).await {
            debug!("the login manager is not heard about sleep: {why}");
        }
        if tell.is_closed() {
            return;
        }
        tokio::time::sleep(TRY_AGAIN).await;
    }
}

async fn watch_sleep_once(bus: &Bus, tell: &mpsc::Sender<Notice>) -> Result<(), String> {
    let broken = |e: Unanswered| match e {
        Unanswered::Said(why) | Unanswered::Broken(why) => why,
    };
    let system = bus.get().await.map_err(broken)?;
    let rule = MatchRule::builder().msg_type(Type::Signal).sender(LOGIN_BUS).interface(MANAGER).member("PrepareForSleep");
    let rule = rule.build().map_err(|e| e.to_string())?;
    let signals = MessageStream::for_match_rule(rule, &system, NonZeroUsize::new(8)).await.map_err(|e| e.to_string())?;
    // What was missed while nobody listened: the state as it is now.
    let coming = matches!(&*bus.property(LOGIN_PATH, MANAGER, "PreparingForSleep").await.map_err(broken)?, Variant::Bool(true));
    let lock = if coming { None } else { delay_sleep(bus).await };
    let _ = tell.send(Notice::Sleep { coming, hold: SleepHold::none() }).await;
    hear_sleep(bus, signals, lock, tell).await
}

/// Tells the server of each PrepareForSleep the login manager sends on
/// `signals`, giving it `lock` with the sleep and taking a new one after it.
async fn hear_sleep(bus: &Bus, mut signals: MessageStream, mut lock: Option<OwnedFd>, tell: &mpsc::Sender<Notice>) -> Result<(), String> {
    let mut manager = None;
    while let Some(signal) = signals.next().await {
        let signal = signal.map_err(|e| e.to_string())?;
        if !sent_by_login_manager(bus, &signal, &mut manager).await {
            debug!("a PrepareForSleep the login manager did not broadcast is ignored");
            continue;
        }
        let coming: bool = signal.body().deserialize().map_err(|e| e.to_string())?;
        let hold = match lock.take() {
            Some(lock) if coming => SleepHold::of(lock),
            _ => SleepHold::none(),
        };
        if tell.send(Notice::Sleep { coming, hold }).await.is_err() {
            return Ok(());
        }
        if !coming {
            lock = delay_sleep(bus).await;
        }
    }
    Err("the system bus closed".into())
}

/// Whether the login manager sent `signal`: broadcast, as it sends its
/// signals, by the present owner of its name (`manager`, asked again when
/// another sent it, for the login manager may have been started again). The
/// bus holds a signal to the sender the match rule names only when it is
/// broadcast, and zbus does not compare a sender with a well-known name: a
/// signal sent straight to the helper may come from any user of the bus.
async fn sent_by_login_manager(bus: &Bus, signal: &zbus::Message, manager: &mut Option<String>) -> bool {
    let header = signal.header();
    let Some(sender) = header.sender().filter(|_| header.destination().is_none()) else { return false };
    if manager.as_deref() == Some(sender.as_str()) {
        return true;
    }
    *manager = bus.ask::<_, String>(DBUS, DBUS_PATH, DBUS, "GetNameOwner", &(LOGIN_BUS,)).await.ok();
    manager.as_deref() == Some(sender.as_str())
}

/// A lock that delays the sleep of the machine until it is dropped.
pub(super) async fn delay_sleep(bus: &Bus) -> Option<OwnedFd> {
    let reason = ("sleep", "auri-inputd", "The keyboards are given back before the machine sleeps", "delay");
    match bus.ask::<_, OwnedFd>(LOGIN_BUS, LOGIN_PATH, MANAGER, "Inhibit", &reason).await {
        Ok(lock) => Some(lock),
        Err(Unanswered::Said(why) | Unanswered::Broken(why)) => {
            // Without it the keyboards are still given back on the signal,
            // only not for certain before the machine is asleep.
            debug!("the sleep of the machine cannot be delayed: {why}");
            None
        }
    }
}

#[cfg(test)]
#[path = "sleep_tests.rs"]
mod tests;
