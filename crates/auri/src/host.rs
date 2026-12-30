//! What the state owner asks of this computer, as NVDA asks Windows: the
//! state of its power, from UPower (NVDA+Shift+B), and the text on its
//! clipboard (NVDA+C). And NVDA's report of the charger being plugged in
//! or pulled out: UPower tells when the computer goes on its battery or
//! off it, and the state owner is told the new state of the power. What the
//! Resource Monitor reports is in `resources`.

use auri_core::{Battery, Cells, CellsAsk, Host, HostNews, PowerStatus, TerminalAsk, TerminalFront};
use futures_util::future::BoxFuture;
use futures_util::StreamExt;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, OnceCell};
use zbus::proxy::CacheProperties;

const UPOWER: &str = "org.freedesktop.UPower";
const UPOWER_PATH: &str = "/org/freedesktop/UPower";
/// UPower's one device that stands for all the batteries of the computer.
const DISPLAY_DEVICE: &str = "/org/freedesktop/UPower/devices/DisplayDevice";
const DEVICE: &str = "org.freedesktop.UPower.Device";
/// UPower's kind of device that is a battery of the computer.
const BATTERY: u32 = 2;
/// How long UPower may take to answer.
const ANSWER: Duration = Duration::from_secs(2);

/// This computer.
#[derive(Clone)]
pub(crate) struct Computer {
    /// The system bus, once it was reached.
    bus: Arc<OnceCell<zbus::Connection>>,
    /// Its game controllers, watched when the settings ask for it.
    controllers: Arc<crate::controller::Controllers>,
    /// The X display of the screen, in an X session: where windows are is asked of it.
    x_display: Option<String>,
    /// The terminals asked for, and the colours of the screen they are on.
    terminals: Arc<Mutex<crate::terminal_front::Terminals>>,
    cells: Option<Arc<crate::terminal_cells::ScreenCells>>,
    /// What the Resource Monitor reports.
    resources: Arc<crate::resources::Resources>,
}

impl Computer {
    /// `display` is the session's; `secure` is NVDA's secure mode.
    pub(crate) fn new(
        controllers: Arc<crate::controller::Controllers>,
        x_display: Option<String>,
        display: &crate::session::Display,
        secure: bool,
    ) -> Computer {
        let cells = x_display.as_deref().map(|display| Arc::new(crate::terminal_cells::ScreenCells::new(display)));
        let bus: Arc<OnceCell<zbus::Connection>> = Arc::default();
        let resources = Arc::new(crate::resources::Resources::new(bus.clone(), display, secure));
        Computer { bus, controllers, x_display, terminals: Arc::default(), cells, resources }
    }
}

impl Host for Computer {
    fn power(&self) -> BoxFuture<'static, Option<PowerStatus>> {
        let bus = self.bus.clone();
        Box::pin(async move {
            let bus = bus.get_or_try_init(zbus::Connection::system).await.ok()?;
            power(bus).await
        })
    }

    fn clipboard_text(&self) -> BoxFuture<'static, Result<Option<String>, auri_core::ClipboardUnread>> {
        Box::pin(crate::clipboard_read::text())
    }

    fn resources(&self, ask: auri_core::ResourceAsk) -> BoxFuture<'static, Option<auri_i18n::ResourceReport>> {
        Box::pin(self.resources.clone().report(ask))
    }

    fn watch_controllers(&self, settings: auri_control::ControllerSettings) {
        self.controllers.set(settings);
    }

    fn active_window_area(&self) -> BoxFuture<'static, Option<auri_ax::Rect>> {
        let display = self.x_display.clone();
        Box::pin(async move {
            let display = display?;
            tokio::task::spawn_blocking(move || crate::x11_pointer::active_window_area_on(&display)).await.ok().flatten()
        })
    }

    fn terminal_front(&self, ask: TerminalAsk) -> BoxFuture<'static, Option<TerminalFront>> {
        let terminals = self.terminals.clone();
        let find = move || terminals.lock().unwrap_or_else(std::sync::PoisonError::into_inner).front(&ask);
        Box::pin(async move { tokio::task::spawn_blocking(find).await.ok().flatten() })
    }

    fn terminal_cells(&self, ask: CellsAsk) -> BoxFuture<'static, Option<Cells>> {
        let cells = self.cells.clone();
        Box::pin(async move {
            let cells = cells?;
            tokio::task::spawn_blocking(move || cells.read(&ask)).await.ok().flatten()
        })
    }
}

async fn proxy<'a>(bus: &zbus::Connection, path: &'static str, interface: &'static str) -> Option<zbus::Proxy<'a>> {
    zbus::proxy::Builder::<zbus::Proxy>::new(bus)
        .destination(UPOWER)
        .path(path)
        .interface(interface)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .ok()
}

/// The state of the power as UPower knows it; `None` when it cannot be
/// asked (NVDA's "Unknown power status").
async fn power(bus: &zbus::Connection) -> Option<PowerStatus> {
    let asked = async {
        let daemon = proxy(bus, UPOWER_PATH, UPOWER).await?;
        let on_battery: bool = daemon.get_property("OnBattery").await.ok()?;
        let device = proxy(bus, DISPLAY_DEVICE, DEVICE).await?;
        let present: bool = device.get_property("IsPresent").await.ok()?;
        let kind: u32 = device.get_property("Type").await.ok()?;
        let battery = if present && kind == BATTERY {
            let percent: f64 = device.get_property("Percentage").await.ok()?;
            // How long it lasts is known only while it runs the computer: 0 is not known.
            let seconds: i64 = device.get_property("TimeToEmpty").await.unwrap_or(0);
            Some(Battery {
                percent: percent.round().clamp(0.0, 100.0) as u8,
                seconds_left: u64::try_from(seconds).ok().filter(|s| on_battery && *s > 0),
            })
        } else {
            None
        };
        Some(PowerStatus { plugged_in: !on_battery, battery })
    };
    tokio::time::timeout(ANSWER, asked).await.ok().flatten()
}

/// Tell the state owner the state of the power at start, and again each
/// time the computer goes on its battery or off it. Without UPower nothing
/// is told.
pub(crate) async fn watch_power(news: mpsc::UnboundedSender<HostNews>) {
    let Ok(bus) = zbus::Connection::system().await else { return };
    let daemon = zbus::proxy::Builder::<zbus::Proxy>::new(&bus)
        .destination(UPOWER)
        .path(UPOWER_PATH)
        .interface(UPOWER)
        .cache_properties(CacheProperties::Lazily)
        .build();
    let Ok(daemon) = daemon.await else { return };
    let mut changes = daemon.receive_property_changed::<bool>("OnBattery").await;
    if let Some(status) = power(&bus).await {
        if news.send(HostNews::Power(status)).is_err() {
            return;
        }
    }
    while changes.next().await.is_some() {
        let Some(status) = power(&bus).await else { continue };
        if news.send(HostNews::Power(status)).is_err() {
            return;
        }
    }
}
