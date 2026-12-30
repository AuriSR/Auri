//! Questions to the system bus, each with a bound on how long it may take.

use std::future::Future;
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::timeout;
use tracing::debug;
use zbus::{Connection, DBusError, MatchRule, MessageStream, OwnedVariant, Variant};

pub(super) const LOGIN_BUS: &str = "org.freedesktop.login1";
pub(super) const LOGIN_PATH: &str = "/org/freedesktop/login1";
pub(super) const MANAGER: &str = "org.freedesktop.login1.Manager";
pub(super) const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// The time the system has to answer one question. A connection that is
/// asked about is answered for within a small multiple of it.
const ANSWER_TIME: Duration = Duration::from_secs(3);
/// The signals that may wait to be read.
const SIGNALS_WAITING: NonZeroUsize = NonZeroUsize::new(8).unwrap();

/// Why a question to the system got no answer that can be used.
pub(super) enum Unanswered {
    /// The service answered with an error of its own: its name.
    Said(String),
    /// The bus, or the service, could not be reached.
    Broken(String),
}

/// The connection to the system bus, made when it is first needed and
/// again after it broke.
#[derive(Clone, Default)]
pub(super) struct Bus(pub(super) Arc<tokio::sync::Mutex<Option<Connection>>>);

impl Bus {
    async fn get(&self) -> Result<Connection, Unanswered> {
        let connected = async {
            // Whoever else is connecting is waited for within the same time.
            let mut slot = self.0.lock().await;
            if let Some(bus) = &*slot {
                return Ok(bus.clone());
            }
            let bus = Connection::system().await?;
            *slot = Some(bus.clone());
            Ok(bus)
        };
        match timeout(ANSWER_TIME, connected).await {
            Ok(connected) => connected.map_err(|e: zbus::Error| Unanswered::Broken(format!("no system bus: {e}"))),
            Err(_) => Err(Unanswered::Broken("no system bus: no answer".into())),
        }
    }

    /// Asks a service something, and reads its answer as `R`.
    pub(super) async fn ask<B, R>(&self, service: &str, path: &str, interface: &str, method: &str, body: &B) -> Result<R, Unanswered>
    where
        B: zbus::export::serde::Serialize + zbus::wire::DynamicType,
        R: for<'d> zbus::wire::DynamicDeserialize<'d>,
    {
        let bus = self.get().await?;
        let reply = self.within(method, bus.call_method(Some(service), path, Some(interface), method, body)).await?;
        reply.body().deserialize::<R>().map_err(|e| Unanswered::Broken(format!("{method}: {e}")))
    }

    /// The signals that match `rule`, from now on.
    pub(super) async fn signals(&self, rule: MatchRule<'_>) -> Result<MessageStream, Unanswered> {
        let bus = self.get().await?;
        self.within("AddMatch", MessageStream::for_match_rule(rule, &bus, Some(SIGNALS_WAITING))).await
    }

    /// The answer to a question, `what`, if it comes in time.
    async fn within<T>(&self, what: &str, asked: impl Future<Output = zbus::Result<T>>) -> Result<T, Unanswered> {
        match timeout(ANSWER_TIME, asked).await {
            Ok(Ok(answer)) => Ok(answer),
            Ok(Err(zbus::Error::MethodError(name, said, _))) => {
                debug!("{what}: {name}: {}", said.as_deref().unwrap_or(""));
                Err(Unanswered::Said(name.to_string()))
            }
            // The errors the D-Bus specification names.
            Ok(Err(zbus::Error::FDO(e))) => {
                debug!("{what}: {e}");
                Err(Unanswered::Said(e.name().to_string()))
            }
            Ok(Err(e)) => {
                // The connection may be dead: the next question makes a new one.
                *self.0.lock().await = None;
                Err(Unanswered::Broken(format!("{what}: {e}")))
            }
            Err(_) => Err(Unanswered::Broken(format!("{what}: no answer"))),
        }
    }

    pub(super) async fn property(&self, path: &str, interface: &str, name: &str) -> Result<OwnedVariant, Unanswered> {
        self.ask(LOGIN_BUS, path, PROPERTIES, "Get", &(interface, name)).await
    }
}

/// The two parts of a property that is a pair.
pub(super) fn pair<'v>(value: &'v Variant<'v>) -> Option<(&'v Variant<'v>, &'v Variant<'v>)> {
    match value {
        Variant::Structure(pair) => match pair.fields() {
            [first, second] => Some((first, second)),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::bus_of_a_test::PrivateBus;
    use super::*;

    /// What came of `asked`, on a clock that is stopped: it runs on by itself while nothing else happens.
    async fn given_up<T>(asked: impl Future<Output = Result<T, Unanswered>>) -> bool {
        matches!(timeout(ANSWER_TIME * 10, asked).await.expect("it is waited for without a limit"), Err(Unanswered::Broken(_)))
    }

    /// Needs `dbus-daemon`; without it the test says so and passes.
    #[tokio::test]
    async fn a_bus_that_answers_nothing_is_not_waited_for_without_end() {
        let Some(private) = PrivateBus::start() else {
            eprintln!("no dbus-daemon: not tested");
            return;
        };
        let bus = Bus(Arc::new(tokio::sync::Mutex::new(Some(private.connect().await))));
        private.freeze();
        tokio::time::pause();
        let rule = MatchRule::builder().sender(LOGIN_BUS).build().unwrap();
        assert!(given_up(bus.signals(rule)).await);
        assert!(given_up(bus.property(LOGIN_PATH, MANAGER, "PreparingForSleep")).await);
    }

    #[tokio::test(start_paused = true)]
    async fn a_connection_that_is_long_in_the_making_holds_up_nobody_else() {
        let bus = Bus::default();
        // Another task connects, and holds the place of the connection meanwhile.
        let _connecting = bus.0.lock().await;
        assert!(given_up(bus.get()).await);
    }
}
