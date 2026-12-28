//! The wireless network the computer is on: from NetworkManager, or else
//! iwd, whichever looks after the wireless devices, and without either from
//! the kernel and its program `iw`, which is not run in secure mode.
//!
//! Neither service is started by being asked: a call to a name nobody has
//! would start it, and two of them would fight over the devices. So the bus is
//! told with every question not to start anything.

use crate::resources::{sayable, text};
use crate::resources_cpu::folders;
use auri_i18n::{ResourceReport, WifiConnection, WifiSecurity};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::OnceCell;
use zbus::proxy::{CacheProperties, MethodFlags};
use zbus::{Connection, OwnedObjectPath, OwnedVariant};

pub(crate) const MANAGER: &str = "org.freedesktop.NetworkManager";
pub(crate) const MANAGER_PATH: &str = "/org/freedesktop/NetworkManager";
pub(crate) const DEVICE: &str = "org.freedesktop.NetworkManager.Device";
const WIRELESS: &str = "org.freedesktop.NetworkManager.Device.Wireless";
const ACCESS_POINT: &str = "org.freedesktop.NetworkManager.AccessPoint";
/// NetworkManager's kind of device that is a wireless one.
const KIND_WIRELESS: u32 = 2;
/// Its states of a device.
pub(crate) const UNMANAGED: u32 = 10;
pub(crate) const ACTIVATED: u32 = 100;

pub(crate) const IWD: &str = "net.connman.iwd";
pub(crate) const STATION: &str = "net.connman.iwd.Station";
const NETWORK: &str = "net.connman.iwd.Network";

const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
pub(crate) const OBJECTS: &str = "org.freedesktop.DBus.ObjectManager";
/// How long a service may take to answer one question, and all that a report asks of it.
const ANSWER: Duration = Duration::from_secs(1);
const ANSWERS: Duration = Duration::from_secs(3);
/// How long `iw` may take, and where it is: often in a folder the shell of a user does not look in.
const IW: Duration = Duration::from_secs(2);
const IW_PLACES: &[&str] = &["iw", "/usr/sbin/iw", "/sbin/iw", "/usr/bin/iw"];
/// The most wireless devices that are looked at.
const MOST: usize = 8;

pub(crate) async fn report(bus: Arc<OnceCell<Connection>>, root: &Path, secure: bool) -> ResourceReport {
    let bus = tokio::time::timeout(ANSWER, bus.get_or_try_init(Connection::system)).await.ok().and_then(Result::ok);
    if let Some(bus) = bus {
        for service in [MANAGER, IWD] {
            let asked = async {
                match service {
                    MANAGER => of_network_manager(bus).await,
                    _ => of_iwd(bus).await,
                }
            };
            if let Some(connections) = tokio::time::timeout(ANSWERS, asked).await.ok().flatten() {
                return ResourceReport::Wifi { device: true, connections };
            }
        }
    }
    of_kernel(root, secure).await
}

/// The answer of a service to one question; `None` when it does not run, or takes too long.
async fn ask<B, R>(bus: &Connection, of: &str, path: &str, interface: &str, method: &str, what: &B) -> Option<R>
where
    B: serde::Serialize + zbus::DynamicType,
    R: for<'d> zbus::wire::DynamicDeserialize<'d>,
{
    let answer = async {
        let asked = zbus::proxy::Builder::<zbus::Proxy<'_>>::new(bus).destination(of).path(path).interface(interface);
        let service = asked.cache_properties(CacheProperties::No).build().await.ok()?;
        service.call_with_flags::<_, B, R>(method, MethodFlags::NO_AUTO_START, what).await.ok().flatten()
    };
    tokio::time::timeout(ANSWER, answer).await.ok().flatten()
}

pub(crate) async fn property<T: TryFrom<OwnedVariant>>(bus: &Connection, of: &str, path: &str, interface: &str, name: &str) -> Option<T> {
    T::try_from(ask::<_, OwnedVariant>(bus, of, path, PROPERTIES, "Get", &(interface, name)).await?).ok()
}

/// The wireless devices NetworkManager looks after, with the state of each.
pub(crate) async fn managed_devices(bus: &Connection) -> Vec<(String, u32)> {
    let mut wireless = Vec::new();
    let devices: Vec<OwnedObjectPath> = property(bus, MANAGER, MANAGER_PATH, MANAGER, "Devices").await.unwrap_or_default();
    for device in devices {
        if is_wireless(bus, &device).await == Some(true) {
            let state = property(bus, MANAGER, &device, DEVICE, "State").await.unwrap_or(UNMANAGED);
            wireless.push((device.to_string(), state));
        }
        if wireless.len() == MOST {
            break;
        }
    }
    wireless
}

/// `None` when it is not known.
pub(crate) async fn is_wireless(bus: &Connection, device: &str) -> Option<bool> {
    Some(property::<u32>(bus, MANAGER, device, DEVICE, "DeviceType").await? == KIND_WIRELESS)
}

async fn access_point(bus: &Connection, device: &str) -> Option<String> {
    let path: OwnedObjectPath = property(bus, MANAGER, device, WIRELESS, "ActiveAccessPoint").await?;
    Some(path.to_string()).filter(|path| path != "/")
}

/// The name of the network a device of NetworkManager is on.
pub(crate) async fn network_of(bus: &Connection, device: &str) -> Option<String> {
    let point = access_point(bus, device).await?;
    network_name(&property::<Vec<u8>>(bus, MANAGER, &point, ACCESS_POINT, "Ssid").await?)
}

/// A network's name is any bytes, up to 32; none for one that is hidden.
fn network_name(bytes: &[u8]) -> Option<String> {
    sayable(&String::from_utf8_lossy(bytes).replace('\0', " "))
}

/// `None` when NetworkManager looks after no wireless device.
async fn of_network_manager(bus: &Connection) -> Option<Vec<WifiConnection>> {
    let devices = managed_devices(bus).await;
    let managed: Vec<_> = devices.into_iter().filter(|(_, state)| *state > UNMANAGED).collect();
    if managed.is_empty() {
        return None;
    }
    let mut connections = Vec::new();
    for (device, state) in managed {
        if state != ACTIVATED {
            continue;
        }
        let interface = property::<String>(bus, MANAGER, &device, DEVICE, "Interface").await.and_then(|name| sayable(&name)).unwrap_or_default();
        let mut connection = WifiConnection { interface, network: None, strength: None, security: None };
        if let Some(point) = access_point(bus, &device).await {
            connection.network = property::<Vec<u8>>(bus, MANAGER, &point, ACCESS_POINT, "Ssid").await.and_then(|name| network_name(&name));
            connection.strength = property::<u8>(bus, MANAGER, &point, ACCESS_POINT, "Strength").await.map(|percent| percent.min(100));
            let flags = |name: &'static str| property::<u32>(bus, MANAGER, &point, ACCESS_POINT, name);
            if let (Some(flags), Some(wpa), Some(rsn)) = (flags("Flags").await, flags("WpaFlags").await, flags("RsnFlags").await) {
                connection.security = security(flags, wpa, rsn);
            }
        }
        connections.push(connection);
    }
    Some(connections)
}

/// The best way in that an access point offers, from NetworkManager's flags of
/// it; `None` when it offers only what is not known here.
fn security(flags: u32, wpa: u32, rsn: u32) -> Option<WifiSecurity> {
    const PRIVACY: u32 = 0x1;
    const PSK: u32 = 0x100;
    const ENTERPRISE: u32 = 0x200;
    const SAE: u32 = 0x400;
    const OWE: u32 = 0x800;
    /// An open network that names an encrypted one beside it: no protection of its own.
    const OWE_BESIDE: u32 = 0x1000;
    const ENTERPRISE_192: u32 = 0x2000;
    let offered = [
        (rsn & SAE, "WPA3-SAE"),
        (rsn & ENTERPRISE_192, "WPA3-Enterprise"),
        (rsn & OWE, "OWE"),
        (rsn & ENTERPRISE, "WPA2-Enterprise"),
        (rsn & PSK, "WPA2-PSK"),
        (wpa & ENTERPRISE, "WPA-Enterprise"),
        (wpa & PSK, "WPA-PSK"),
    ];
    if let Some((_, name)) = offered.into_iter().find(|(offered, _)| *offered != 0) {
        return Some(WifiSecurity::By(name));
    }
    let nothing_newer = (wpa | rsn) & !OWE_BESIDE == 0;
    nothing_newer.then_some(if flags & PRIVACY != 0 { WifiSecurity::By("WEP") } else { WifiSecurity::Open })
}

/// A strength measured in dBm, in percent: -50 is full, -100 nothing.
fn percent(dbm: f64) -> u8 {
    (2.0 * (dbm + 100.0)).clamp(0.0, 100.0).round() as u8
}

/// The name of the network a station of iwd is on.
pub(crate) async fn iwd_network_of(bus: &Connection, station: &str) -> Option<String> {
    let network: OwnedObjectPath = property(bus, IWD, station, STATION, "ConnectedNetwork").await?;
    sayable(&property::<String>(bus, IWD, &network, NETWORK, "Name").await?)
}

/// The stations of iwd, with the state of each.
pub(crate) async fn stations(bus: &Connection) -> Vec<(String, String)> {
    let objects: zbus::fdo::ManagedObjects = ask(bus, IWD, "/", OBJECTS, "GetManagedObjects", &()).await.unwrap_or_default();
    let mut stations: Vec<(String, String)> = objects
        .into_iter()
        .filter_map(|(path, mut interfaces)| {
            let station = interfaces.iter_mut().find(|(name, _)| name.as_str() == STATION)?.1;
            Some((path.to_string(), String::try_from(station.remove("State")?).ok()?))
        })
        .collect();
    stations.sort();
    stations.truncate(MOST);
    stations
}

/// `None` when iwd looks after no wireless device.
async fn of_iwd(bus: &Connection) -> Option<Vec<WifiConnection>> {
    let stations = stations(bus).await;
    if stations.is_empty() {
        return None;
    }
    let mut connections = Vec::new();
    for (station, state) in stations {
        if !on_a_network(&state) {
            continue;
        }
        let network: Option<OwnedObjectPath> = property(bus, IWD, &station, STATION, "ConnectedNetwork").await;
        let kind = match &network {
            Some(network) => property::<String>(bus, IWD, network, NETWORK, "Type").await,
            None => None,
        };
        connections.push(WifiConnection {
            interface: property::<String>(bus, IWD, &station, "net.connman.iwd.Device", "Name").await.and_then(|n| sayable(&n)).unwrap_or_default(),
            network: iwd_network_of(bus, &station).await,
            strength: iwd_strength(bus, &station).await,
            security: kind.and_then(|kind| match kind.as_str() {
                "open" => Some(WifiSecurity::Open),
                "wep" => Some(WifiSecurity::By("WEP")),
                "psk" => Some(WifiSecurity::By("WPA/WPA2-PSK")),
                "8021x" => Some(WifiSecurity::By("WPA-Enterprise")),
                _ => None,
            }),
        });
    }
    Some(connections)
}

/// iwd's states of a station that is on a network; it stays on it while it moves between access points.
pub(crate) fn on_a_network(state: &str) -> bool {
    matches!(state, "connected" | "roaming")
}

async fn iwd_strength(bus: &Connection, station: &str) -> Option<u8> {
    let mut told: std::collections::HashMap<String, OwnedVariant> =
        ask(bus, IWD, station, "net.connman.iwd.StationDiagnostic", "GetDiagnostics", &()).await?;
    Some(percent(f64::from(i16::try_from(told.remove("RSSI")?).ok()?)))
}

/// What the kernel knows where neither service looks after the devices.
async fn of_kernel(root: &Path, secure: bool) -> ResourceReport {
    let mut devices = folders(&root.join("sys/class/net"));
    devices.retain(|device| device.join("wireless").exists() || device.join("phy80211").exists());
    devices.truncate(MOST);
    let qualities = text(&root.join("proc/net/wireless")).unwrap_or_default();
    let mut connections = Vec::new();
    for device in &devices {
        let Some(interface) = device.file_name().and_then(|name| name.to_str()) else { continue };
        let (network, strength) = if secure { (None, None) } else { link(&iw(interface).await) };
        if network.is_none() && text(&device.join("operstate")).as_deref() != Some("up") {
            continue;
        }
        let strength = strength.or_else(|| quality(&qualities, interface));
        connections.push(WifiConnection { interface: sayable(interface).unwrap_or_default(), network, strength, security: None });
    }
    ResourceReport::Wifi { device: !devices.is_empty(), connections }
}

async fn iw(interface: &str) -> String {
    crate::resources::told_by(IW_PLACES, &["dev", interface, "link"], IW).await
}

/// The network and its strength in percent, as `iw dev ... link` writes them.
fn link(told: &str) -> (Option<String>, Option<u8>) {
    let value = |name: &str| told.lines().find_map(|line| line.trim().strip_prefix(name)).map(str::trim);
    let network = value("SSID:").and_then(|name| network_name(&unescaped(name)));
    let strength = value("signal:").and_then(|signal| signal.split(' ').next()?.parse().ok()).map(percent);
    (network, strength)
}

/// `iw` writes the bytes that are no printable ASCII as `\x` and two hexadecimal digits.
fn unescaped(name: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(name.len());
    let mut rest = name.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        let code = rest.strip_prefix(b"\\x").and_then(|digits| digits.get(..2)).and_then(|digits| std::str::from_utf8(digits).ok());
        match code.and_then(|digits| u8::from_str_radix(digits, 16).ok()) {
            Some(code) => {
                bytes.push(code);
                rest = &rest[4..];
            }
            None => {
                bytes.push(first);
                rest = after;
            }
        }
    }
    bytes
}

/// The quality of a device's link in percent, from `/proc/net/wireless`: most drivers count to 70.
fn quality(told: &str, interface: &str) -> Option<u8> {
    let line = told.lines().find_map(|line| line.trim().strip_prefix(interface)?.strip_prefix(':'))?;
    let quality: f64 = line.split_whitespace().nth(1)?.trim_end_matches('.').parse().ok()?;
    let most = if quality > 70.0 { 100.0 } else { 70.0 };
    (quality > 0.0).then(|| (quality / most * 100.0).clamp(0.0, 100.0).round() as u8)
}

#[cfg(test)]
#[path = "resources_wifi_tests.rs"]
pub(crate) mod tests;
