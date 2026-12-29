//! The list of the tray icons, kept by Auri where nothing else keeps one.
//!
//! Programs with an icon look for the name `org.kde.StatusNotifierWatcher` on
//! the session bus. Many of them follow it, and register when it appears; some
//! only look as they start. Auri takes the name only when the user asks for
//! the icons and there is no tray of either kind, and leaves it to a panel
//! that comes later: any may take it, and one that only waits for it is given
//! it the next time the user asks.

use futures_util::StreamExt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::Notify;
use zbus::fdo::{DBusProxy, RequestNameFlags, RequestNameReply};
use zbus::message::Header;
use zbus::names::BusName;
use zbus::object_server::SignalEmitter;
use zbus::{interface, Connection, ObjectPath};

pub(super) const NAME: &str = "org.kde.StatusNotifierWatcher";
pub(super) const PATH: &str = "/StatusNotifierWatcher";
/// So long after the last program registered, no more are waited for; and so long at most.
pub(super) const QUIET: Duration = Duration::from_millis(400);
const MOST_WAIT: Duration = Duration::from_secs(2);
/// The most icons that are kept.
const MOST: usize = super::MOST;
/// The longest path of an icon, in bytes. A name on the bus is never longer than 255.
const LONGEST_PATH: usize = 255;

/// The icons: the program's name on the bus, and its object.
#[derive(Clone, Default)]
struct Items {
    kept: Arc<Mutex<Vec<String>>>,
    came: Arc<Notify>,
}

impl Items {
    fn with<T>(&self, act: impl FnOnce(&mut Vec<String>) -> T) -> T {
        act(&mut self.kept.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Take the icons of a program that is gone out of the list.
    fn gone(&self, program: &str) -> Vec<String> {
        self.with(|kept| {
            let (gone, stay) = std::mem::take(kept).into_iter().partition(|item| super::parts(item).0 == program);
            *kept = stay;
            gone
        })
    }
}

/// Whether a program has this name on the bus now.
async fn has_owner(bus: &Connection, name: &str) -> bool {
    let asked = async { DBusProxy::new(bus).await.ok()?.name_has_owner(BusName::try_from(name).ok()?).await.ok() };
    tokio::time::timeout(super::ANSWER, asked).await.ok().flatten().unwrap_or(false)
}

struct Service(Items);

#[interface(name = "org.kde.StatusNotifierWatcher")]
impl Service {
    /// `service` is the name on the bus under which the icon is, or the path of an icon of the program that calls. The
    /// name may be that of another connection to the bus than the one the program calls from.
    async fn register_status_notifier_item(
        &self,
        service: String,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] bus: &Connection,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<()> {
        let Some(program) = header.sender() else { return Ok(()) };
        let item = if service.starts_with('/') {
            if service.len() > LONGEST_PATH || ObjectPath::try_from(service.as_str()).is_err() {
                return Err(zbus::fdo::Error::InvalidArgs("not the path of an icon".into()));
            }
            format!("{program}{service}")
        } else if has_owner(bus, &service).await {
            format!("{service}{}", super::ITEM_PATH)
        } else {
            format!("{program}{}", super::ITEM_PATH)
        };
        let new = self.0.with(|kept| {
            let new = kept.len() < MOST && !kept.contains(&item);
            if new {
                kept.push(item.clone());
            }
            new
        });
        if new {
            self.0.came.notify_one();
            Self::status_notifier_item_registered(&emitter, &item).await?;
        }
        Ok(())
    }

    async fn register_status_notifier_host(&self, _service: String, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) -> zbus::fdo::Result<()> {
        Ok(Self::status_notifier_host_registered(&emitter).await?)
    }

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.0.with(|kept| kept.clone())
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(emitter: &SignalEmitter<'_>, service: &str) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn status_notifier_item_unregistered(emitter: &SignalEmitter<'_>, service: &str) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn status_notifier_host_registered(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

pub(super) struct Watcher {
    items: Items,
    follows: tokio::task::JoinHandle<()>,
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.follows.abort();
    }
}

impl Watcher {
    /// Take the name; `None` when another has it.
    pub(super) async fn start(bus: &Connection) -> Option<Watcher> {
        let items = Items::default();
        let dbus = DBusProxy::new(bus).await.ok()?;
        let mut owners = dbus.receive_name_owner_changed().await.ok()?;
        bus.object_server().at(PATH, Service(items.clone())).await.ok()?;
        let emitter = SignalEmitter::new(bus, PATH).ok()?.to_owned();
        let gone = items.clone();
        let follows = tokio::spawn(async move {
            while let Some(signal) = owners.next().await {
                let Ok(args) = signal.args() else { continue };
                if args.new_owner.is_some() {
                    continue;
                }
                for item in gone.gone(args.name.as_str()) {
                    let _ = Service::status_notifier_item_unregistered(&emitter, &item).await;
                }
            }
        });
        let kept = Watcher { items, follows };
        let flags = RequestNameFlags::ALLOW_REPLACEMENT | RequestNameFlags::DO_NOT_QUEUE;
        match dbus.request_name(NAME.try_into().ok()?, flags).await {
            Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner) => {
                // Some programs show an icon only once there is somebody to show it.
                let _ = Service::status_notifier_host_registered(&SignalEmitter::new(bus, PATH).ok()?).await;
                Some(kept)
            }
            _ => {
                kept.stop(bus).await;
                None
            }
        }
    }

    /// Whether Auri still has the name, and no other program waits for it.
    pub(super) async fn still_wanted(&self, bus: &Connection) -> bool {
        let asked = async {
            let dbus = DBusProxy::new(bus).await.ok()?;
            let owner = dbus.get_name_owner(NAME.try_into().ok()?).await.ok()?;
            let ours = bus.unique_name().is_some_and(|us| us.as_str() == owner.as_str());
            Some(ours && dbus.list_queued_owners(NAME.try_into().ok()?).await.is_ok_and(|all| all.len() <= 1))
        };
        tokio::time::timeout(super::ANSWER, asked).await.ok().flatten().unwrap_or(false)
    }

    /// Leave the list to another.
    pub(super) async fn stop(self, bus: &Connection) {
        if let (Ok(dbus), Ok(name)) = (DBusProxy::new(bus).await, NAME.try_into()) {
            let _ = dbus.release_name(name).await;
        }
        let _ = bus.object_server().remove::<Service, _>(PATH).await;
    }

    pub(super) fn items(&self) -> Vec<String> {
        self.items.with(|kept| kept.clone())
    }

    /// Wait until the programs that were waiting for a tray have registered.
    pub(super) async fn settled(&self) {
        let all = async { while tokio::time::timeout(QUIET, self.items.came.notified()).await.is_ok() {} };
        let _ = tokio::time::timeout(MOST_WAIT, all).await;
    }
}
