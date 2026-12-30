//! Questions to the system bus, each with a bound on how long it may take.

use std::sync::Arc;
use std::time::Duration;
use tracing::debug;
use zbus::{Connection, DBusError, OwnedVariant, Variant};

pub(super) const LOGIN_BUS: &str = "org.freedesktop.login1";
pub(super) const LOGIN_PATH: &str = "/org/freedesktop/login1";
pub(super) const MANAGER: &str = "org.freedesktop.login1.Manager";
pub(super) const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

/// The time the system has to answer one question. A connection that is
/// asked about is answered for within a small multiple of it.
const ANSWER_TIME: Duration = Duration::from_secs(3);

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
    pub(super) async fn get(&self) -> Result<Connection, Unanswered> {
        let mut slot = self.0.lock().await;
        if let Some(bus) = &*slot {
            return Ok(bus.clone());
        }
        let bus = Connection::system().await.map_err(|e| Unanswered::Broken(format!("no system bus: {e}")))?;
        *slot = Some(bus.clone());
        Ok(bus)
    }

    /// Asks a service something, and reads its answer as `R`.
    pub(super) async fn ask<B, R>(&self, service: &str, path: &str, interface: &str, method: &str, body: &B) -> Result<R, Unanswered>
    where
        B: zbus::export::serde::Serialize + zbus::wire::DynamicType,
        R: for<'d> zbus::wire::DynamicDeserialize<'d>,
    {
        let bus = self.get().await?;
        let call = bus.call_method(Some(service), path, Some(interface), method, body);
        match tokio::time::timeout(ANSWER_TIME, call).await {
            Ok(Ok(reply)) => reply.body().deserialize::<R>().map_err(|e| Unanswered::Broken(format!("{method}: {e}"))),
            Ok(Err(zbus::Error::MethodError(name, said, _))) => {
                debug!("{method}: {name}: {}", said.as_deref().unwrap_or(""));
                Err(Unanswered::Said(name.to_string()))
            }
            // The errors the D-Bus specification names.
            Ok(Err(zbus::Error::FDO(e))) => {
                debug!("{method}: {e}");
                Err(Unanswered::Said(e.name().to_string()))
            }
            Ok(Err(e)) => {
                // The connection may be dead: the next question makes a new one.
                *self.0.lock().await = None;
                Err(Unanswered::Broken(format!("{method}: {e}")))
            }
            Err(_) => Err(Unanswered::Broken(format!("{method}: no answer"))),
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
