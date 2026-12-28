use super::*;
use crate::private_bus::PrivateBus;
use crate::resources_wifi::tests::{iwd, manager};
use std::time::Duration;
use tokio::sync::mpsc;
use zbus::Variant;

struct Watched {
    heard: mpsc::UnboundedReceiver<HostNews>,
    name: String,
}

/// Auri on `bus`, once it listens and has looked at how things stand.
async fn auri(bus: &PrivateBus) -> Watched {
    let auri = bus.connect().await;
    let name = auri.unique_name().unwrap().to_string();
    let (tx, heard) = mpsc::unbounded_channel();
    tokio::spawn(async move { watch_on(&auri, tx).await.unwrap() });
    Watched { heard, name }
}

impl Watched {
    async fn next(&mut self) -> WifiNews {
        match tokio::time::timeout(Duration::from_secs(5), self.heard.recv()).await {
            Ok(Some(HostNews::Wifi(news))) => news,
            other => panic!("nothing was told: {other:?}"),
        }
    }
    /// Sends `ask` until something is told: when Auri listens cannot be seen from outside.
    async fn first(&mut self, mut ask: impl AsyncFnMut()) -> WifiNews {
        for _ in 0..50 {
            ask().await;
            if let Ok(Some(HostNews::Wifi(news))) = tokio::time::timeout(Duration::from_millis(100), self.heard.recv()).await {
                return news;
            }
        }
        panic!("nothing was told");
    }
}

async fn state(from: &Connection, to: Option<&str>, device: &str, new: u32, old: u32) {
    from.emit_signal(to, device, DEVICE, "StateChanged", &(new, old, 0u32)).await.unwrap();
}

async fn changed(from: &Connection, path: &str, interface: &str, name: &str, value: Variant<'_>) {
    let changed = HashMap::from([(name, value)]);
    from.emit_signal(None::<&str>, path, "org.freedesktop.DBus.Properties", "PropertiesChanged", &(interface, changed, Vec::<String>::new()))
        .await
        .unwrap();
}

fn named(network: &str) -> Option<String> {
    Some(network.into())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_networkmanager_tells_everyone_of_a_wireless_device_is_told() {
    let Some(bus) = PrivateBus::start("wifi-watch") else { return };
    let service = manager(&bus, &[100, 30]).await;
    let other = bus.connect().await;
    let mut auri = auri(&bus).await;
    let (home, second) = ("/device/0", "/device/1");
    // It was connected when Auri started, which is no news; that it no longer is, is.
    let told = auri.first(async || state(&service, None, home, 30, 100).await).await;
    assert_eq!(told, WifiNews::Disconnected(named("Home  Sweet")));
    // On its way to a network, and there. A wired device is not told of.
    for (new, old) in [(40, 30), (50, 40), (70, 50)] {
        state(&service, None, home, new, old).await;
    }
    state(&service, None, "/device/wired", 30, 100).await;
    state(&service, None, "/device/wired", 100, 30).await;
    state(&service, None, home, 100, 90).await;
    assert_eq!(auri.next().await, WifiNews::Connected(named("Home  Sweet")));
    // What is sent to Auri alone, and what another program tells everyone, is not NetworkManager's word.
    state(&other, Some(&auri.name), home, 30, 100).await;
    state(&other, None, home, 30, 100).await;
    // A network that could not be joined was not left either.
    state(&service, None, second, 120, 50).await;
    state(&service, None, second, 100, 90).await;
    assert_eq!(auri.next().await, WifiNews::Connected(None), "a hidden network has no name");
    changed(&service, MANAGER_PATH, MANAGER, "WirelessEnabled", Variant::from(true)).await;
    changed(&service, MANAGER_PATH, MANAGER, "WirelessEnabled", Variant::from(false)).await;
    assert_eq!(auri.next().await, WifiNews::Device { enabled: false });
    // A device that was pulled out, and is plugged in again.
    let device = OwnedObjectPath::try_from(second).unwrap();
    service.emit_signal(None::<&str>, MANAGER_PATH, MANAGER, "DeviceRemoved", &device).await.unwrap();
    assert_eq!(auri.next().await, WifiNews::Device { enabled: false });
    for path in ["/device/wired", second] {
        let device = OwnedObjectPath::try_from(path).unwrap();
        service.emit_signal(None::<&str>, MANAGER_PATH, MANAGER, "DeviceAdded", &device).await.unwrap();
    }
    assert_eq!(auri.next().await, WifiNews::Device { enabled: true });
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(auri.heard.try_recv().is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn iwd_tells_it_where_networkmanager_has_no_wireless_device() {
    let Some(bus) = PrivateBus::start("wifi-watch-iwd") else { return };
    let service = iwd(&bus, "connected").await;
    let mut auri = auri(&bus).await;
    let told = auri.first(async || changed(&service, "/station", STATION, "State", Variant::from("disconnected")).await).await;
    assert_eq!(told, WifiNews::Disconnected(named("Café")));
    // From one access point to another of the same network nothing changes for the user.
    for state in ["connecting", "connected", "roaming", "connected", "disconnecting", "disconnected"] {
        changed(&service, "/station", STATION, "State", Variant::from(state)).await;
    }
    assert_eq!(auri.next().await, WifiNews::Connected(named("Café")));
    assert_eq!(auri.next().await, WifiNews::Disconnected(named("Café")));
}
