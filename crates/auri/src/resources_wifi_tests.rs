use super::*;
use crate::private_bus::PrivateBus;
use crate::resources::tests::Files;
use std::collections::HashMap;
use zbus::Variant;

/// NetworkManager, as far as it is asked here.
pub(crate) struct Manager {
    pub(crate) devices: Vec<OwnedObjectPath>,
    pub(crate) enabled: bool,
}

#[zbus::interface(name = "org.freedesktop.NetworkManager")]
impl Manager {
    #[zbus(property)]
    fn devices(&self) -> Vec<OwnedObjectPath> {
        self.devices.clone()
    }
    #[zbus(property(emits_changed_signal = "false"))]
    fn wireless_enabled(&self) -> bool {
        self.enabled
    }
}

pub(crate) struct Device {
    pub(crate) kind: u32,
    pub(crate) state: u32,
    pub(crate) name: &'static str,
}

#[zbus::interface(name = "org.freedesktop.NetworkManager.Device")]
impl Device {
    #[zbus(property)]
    fn device_type(&self) -> u32 {
        self.kind
    }
    #[zbus(property)]
    fn state(&self) -> u32 {
        self.state
    }
    #[zbus(property)]
    fn interface(&self) -> String {
        self.name.into()
    }
}

pub(crate) struct Wireless(pub(crate) &'static str);

#[zbus::interface(name = "org.freedesktop.NetworkManager.Device.Wireless")]
impl Wireless {
    #[zbus(property)]
    fn active_access_point(&self) -> OwnedObjectPath {
        self.0.try_into().unwrap()
    }
}

pub(crate) struct Point(pub(crate) &'static str);

#[zbus::interface(name = "org.freedesktop.NetworkManager.AccessPoint")]
impl Point {
    #[zbus(property)]
    fn ssid(&self) -> Vec<u8> {
        self.0.into()
    }
    #[zbus(property)]
    fn strength(&self) -> u8 {
        80
    }
    #[zbus(property)]
    fn flags(&self) -> u32 {
        1
    }
    #[zbus(property)]
    fn wpa_flags(&self) -> u32 {
        0
    }
    #[zbus(property)]
    fn rsn_flags(&self) -> u32 {
        0x188
    }
}

/// A stand-in NetworkManager with a wired device, and wireless ones in these states, all but the first on `/point/hidden`.
pub(crate) async fn manager(bus: &PrivateBus, states: &[u32]) -> Connection {
    let service = bus.connect().await;
    let objects = service.object_server();
    let mut devices = vec![OwnedObjectPath::try_from("/device/wired").unwrap()];
    objects.at("/device/wired", Device { kind: 1, state: 100, name: "eth0" }).await.unwrap();
    for (n, state) in states.iter().enumerate() {
        let path = OwnedObjectPath::try_from(format!("/device/{n}")).unwrap();
        objects.at(&path, Device { kind: 2, state: *state, name: ["wlan0", "wlan1", "wlan2"][n] }).await.unwrap();
        objects.at(&path, Wireless(if n == 0 { "/point/home" } else { "/point/hidden" })).await.unwrap();
        devices.push(path);
    }
    objects.at("/point/home", Point("Home\u{7} Sweet")).await.unwrap();
    objects.at("/point/hidden", Point("")).await.unwrap();
    objects.at(MANAGER_PATH, Manager { devices, enabled: true }).await.unwrap();
    service.request_name(MANAGER).await.unwrap();
    service
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn networkmanager_is_asked_for_each_wireless_device_it_looks_after() {
    let Some(bus) = PrivateBus::start("wifi-manager") else { return };
    let auri = bus.connect().await;
    assert_eq!(of_network_manager(&auri).await, None, "it does not run");
    let _service = manager(&bus, &[100, 100, 30]).await;
    let on = |interface: &str, network: Option<&str>| WifiConnection {
        interface: interface.into(),
        network: network.map(Into::into),
        strength: Some(80),
        security: Some(WifiSecurity::By("WPA2-PSK")),
    };
    assert_eq!(of_network_manager(&auri).await, Some(vec![on("wlan0", Some("Home  Sweet")), on("wlan1", None)]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn networkmanager_that_leaves_the_devices_alone_is_not_the_one_to_ask() {
    let Some(bus) = PrivateBus::start("wifi-unmanaged") else { return };
    let auri = bus.connect().await;
    let _service = manager(&bus, &[10]).await;
    assert_eq!(of_network_manager(&auri).await, None);
}

pub(crate) struct Station(pub(crate) &'static str);

#[zbus::interface(name = "net.connman.iwd.Station")]
impl Station {
    #[zbus(property)]
    fn state(&self) -> String {
        self.0.into()
    }
    #[zbus(property)]
    fn connected_network(&self) -> OwnedObjectPath {
        "/network".try_into().unwrap()
    }
}

struct IwdDevice;

#[zbus::interface(name = "net.connman.iwd.Device")]
impl IwdDevice {
    #[zbus(property)]
    fn name(&self) -> String {
        "wlan0".into()
    }
}

struct Diagnostic;

#[zbus::interface(name = "net.connman.iwd.StationDiagnostic")]
impl Diagnostic {
    fn get_diagnostics(&self) -> HashMap<String, Variant<'static>> {
        HashMap::from([("RSSI".to_string(), Variant::from(-60i16))])
    }
}

struct Network;

#[zbus::interface(name = "net.connman.iwd.Network")]
impl Network {
    #[zbus(property)]
    fn name(&self) -> String {
        "Café".into()
    }
    #[zbus(property, name = "Type")]
    fn kind(&self) -> String {
        "psk".into()
    }
}

struct Objects(&'static str);

#[zbus::interface(name = "org.freedesktop.DBus.ObjectManager")]
impl Objects {
    fn get_managed_objects(&self) -> HashMap<OwnedObjectPath, HashMap<String, HashMap<String, Variant<'static>>>> {
        let of = |interface: &str, properties| HashMap::from([(interface.to_string(), properties)]);
        HashMap::from([
            ("/network".try_into().unwrap(), of(NETWORK, HashMap::new())),
            ("/station".try_into().unwrap(), of(STATION, HashMap::from([("State".to_string(), Variant::from(self.0))]))),
        ])
    }
}

pub(crate) async fn iwd(bus: &PrivateBus, state: &'static str) -> Connection {
    let service = bus.connect().await;
    let objects = service.object_server();
    objects.at("/", Objects(state)).await.unwrap();
    objects.at("/station", Station(state)).await.unwrap();
    objects.at("/station", IwdDevice).await.unwrap();
    objects.at("/station", Diagnostic).await.unwrap();
    objects.at("/network", Network).await.unwrap();
    service.request_name(IWD).await.unwrap();
    service
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn iwd_is_asked_for_its_stations() {
    let Some(bus) = PrivateBus::start("wifi-iwd") else { return };
    let auri = bus.connect().await;
    assert_eq!(of_iwd(&auri).await, None, "it does not run");
    let service = iwd(&bus, "connected").await;
    let connection = WifiConnection {
        interface: "wlan0".into(),
        network: Some("Café".into()),
        strength: Some(80),
        security: Some(WifiSecurity::By("WPA/WPA2-PSK")),
    };
    assert_eq!(of_iwd(&auri).await, Some(vec![connection]));
    service.object_server().remove::<Objects, _>("/").await.unwrap();
    service.object_server().at("/", Objects("disconnected")).await.unwrap();
    assert_eq!(of_iwd(&auri).await, Some(Vec::new()));
}

#[test]
fn the_security_is_the_best_an_access_point_offers() {
    let named = |flags, wpa, rsn| match security(flags, wpa, rsn) {
        Some(WifiSecurity::By(name)) => name,
        Some(WifiSecurity::Open) => "open",
        None => "not known",
    };
    assert_eq!(named(0, 0, 0), "open");
    assert_eq!(named(1, 0, 0), "WEP");
    assert_eq!(named(1, 0x100, 0x100), "WPA2-PSK");
    assert_eq!(named(1, 0x100, 0), "WPA-PSK");
    assert_eq!(named(1, 0, 0x500), "WPA3-SAE");
    assert_eq!(named(1, 0, 0x200), "WPA2-Enterprise");
    assert_eq!(named(0, 0, 0x800), "OWE");
    assert_eq!(named(0, 0, 0x1000), "open", "it only names an encrypted network beside it");
    assert_eq!(named(1, 0, 0x4088), "not known", "newer than WEP, whatever it is");
}

#[test]
fn a_strength_in_dbm_is_said_in_percent() {
    assert_eq!([-30.0, -50.0, -60.0, -99.5, -120.0].map(percent), [100, 100, 80, 1, 0]);
    let told = "Inter-| sta-|   Quality\n face | tus | link level noise\n wlan0: 0000   35.  -56.  -256        0\n  wlan1: 0000   90.  -56.  -256\n wlan2: 0000 0 0 0";
    assert_eq!([quality(told, "wlan0"), quality(told, "wlan1"), quality(told, "wlan2"), quality(told, "wlan")], [Some(50), Some(90), None, None]);
}

#[test]
fn iw_tells_the_network_with_the_letters_it_escapes() {
    let told = "Connected to 00:11:22:33:44:55 (on wlan0)\n\tSSID: Caf\\xc3\\xa9 \\x5cx\n\tfreq: 5180\n\tsignal: -60 dBm\n\ttx bitrate: 6.0 MBit/s";
    assert_eq!(link(told), (Some("Café \\x".into()), Some(80)));
    assert_eq!(link("Not connected."), (None, None));
    assert_eq!(unescaped("a\\x4"), b"a\\x4", "what is no code stays");
}

#[tokio::test]
async fn without_a_service_the_kernel_tells_which_wireless_devices_there_are_and_which_are_connected() {
    let files = Files::new("wifi-kernel");
    files.write("sys/class/net/eth0/operstate", "up");
    assert_eq!(of_kernel(files.root(), true).await, ResourceReport::Wifi { device: false, connections: Vec::new() });
    files.write("sys/class/net/wlan0/operstate", "down");
    files.write("sys/class/net/wlan0/phy80211/index", "0");
    assert_eq!(of_kernel(files.root(), true).await, ResourceReport::Wifi { device: true, connections: Vec::new() });
    files.write("sys/class/net/wlan0/operstate", "up");
    files.write("proc/net/wireless", " wlan0: 0000   35.  -56.  -256");
    let connection = WifiConnection { interface: "wlan0".into(), network: None, strength: Some(50), security: None };
    assert_eq!(of_kernel(files.root(), true).await, ResourceReport::Wifi { device: true, connections: vec![connection] });
}
