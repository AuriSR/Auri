//! Tells the state owner when the computer is connected to a wireless
//! network or disconnected, and when wireless devices are switched on or off:
//! what NetworkManager says of it, or iwd where NetworkManager looks after no
//! wireless device. Where neither runs, nothing is told.

use crate::resources_wifi::{self as wifi, ACTIVATED, DEVICE, IWD, MANAGER, MANAGER_PATH, STATION};
use auri_core::{HostNews, WifiNews};
use futures_util::StreamExt;
use std::collections::HashMap;
use std::num::NonZeroUsize;
use tokio::sync::mpsc::UnboundedSender;
use zbus::message::Type;
use zbus::{Connection, MatchRule, Message, MessageStream, OwnedObjectPath, OwnedVariant};

/// NetworkManager's states of a device that is on no network.
const UNAVAILABLE: u32 = 20;
const DISCONNECTED: u32 = 30;
const FAILED: u32 = 120;

/// Signals that wait to be read; the bus is not read on while there are as many.
const WAITING: NonZeroUsize = NonZeroUsize::new(64).unwrap();

/// Whether a device is on a network, and on which, where its name is known.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Link {
    Down,
    Up(Option<String>),
}

/// What is known of the wireless devices, by their object on the bus.
#[derive(Default)]
struct Known {
    /// NetworkManager's.
    devices: HashMap<String, Link>,
    /// iwd's.
    stations: HashMap<String, Link>,
    /// Whether NetworkManager has wireless devices switched on.
    enabled: Option<bool>,
}

fn connected(link: &mut Link, network: Option<String>) -> Option<WifiNews> {
    let now = Link::Up(network.clone());
    // Known already: the signal told what was asked for a moment ago.
    (std::mem::replace(link, now.clone()) != now).then_some(WifiNews::Connected(network))
}

fn disconnected(link: &mut Link) -> Option<WifiNews> {
    match std::mem::replace(link, Link::Down) {
        Link::Up(network) => Some(WifiNews::Disconnected(network)),
        Link::Down => None,
    }
}

pub(crate) async fn watch(news: UnboundedSender<HostNews>) {
    // A connection of its own: what is heard on it is only what is asked for here.
    let Ok(bus) = Connection::system().await else { return };
    if let Err(e) = watch_on(&bus, news).await {
        tracing::debug!(error = %e, "the wireless network is not watched");
    }
}

async fn watch_on(bus: &Connection, news: UnboundedSender<HostNews>) -> zbus::Result<()> {
    let signals = |sender: &'static str, interface: &'static str, member: &'static str| {
        MatchRule::builder().msg_type(Type::Signal).sender(sender).interface(interface).member(member)
    };
    let changed = |sender| signals(sender, "org.freedesktop.DBus.Properties", "PropertiesChanged");
    let owner = |of: &'static str| signals("org.freedesktop.DBus", "org.freedesktop.DBus", "NameOwnerChanged").arg(0, of);
    let rules = [
        signals(MANAGER, DEVICE, "StateChanged"),
        signals(MANAGER, MANAGER, "DeviceAdded"),
        signals(MANAGER, MANAGER, "DeviceRemoved"),
        changed(MANAGER).path(MANAGER_PATH).arg(0, MANAGER),
        changed(IWD).arg(0, STATION),
        owner(MANAGER),
        owner(IWD),
    ];
    let mut streams = Vec::new();
    for rule in rules {
        streams.push(MessageStream::for_match_rule(rule.build()?, bus, Some(WAITING)).await?);
    }
    // Listened to first, then asked: nothing falls between.
    let mut heard = futures_util::stream::select_all(streams);
    let mut known = Known::default();
    known.look(bus).await;
    while let Some(message) = heard.next().await {
        let Ok(message) = message else { continue };
        // A signal sent straight to Auri can be from any user of the bus:
        // the services tell everyone, and only of that the bus sees to it
        // that the sender is the one asked for.
        if message.header().destination().is_some() {
            continue;
        }
        if let Some(told) = known.hear(bus, &message).await {
            if news.send(HostNews::Wifi(told)).is_err() {
                return Ok(());
            }
        }
    }
    Ok(())
}

impl Known {
    /// How things stand, which is no news.
    async fn look(&mut self, bus: &Connection) {
        *self = Known::default();
        for (device, state) in wifi::managed_devices(bus).await {
            let link = if state == ACTIVATED { Link::Up(wifi::network_of(bus, &device).await) } else { Link::Down };
            self.devices.insert(device, link);
        }
        if !self.devices.is_empty() {
            self.enabled = wifi::property(bus, MANAGER, MANAGER_PATH, MANAGER, "WirelessEnabled").await;
        }
        for (station, state) in wifi::stations(bus).await {
            let link = if wifi::on_a_network(&state) { Link::Up(wifi::iwd_network_of(bus, &station).await) } else { Link::Down };
            self.stations.insert(station, link);
        }
    }

    async fn hear(&mut self, bus: &Connection, message: &Message) -> Option<WifiNews> {
        let header = message.header();
        let path = header.path()?.to_string();
        let body = message.body();
        match header.member()?.as_str() {
            // A service came or went: its objects are others now.
            "NameOwnerChanged" => {
                self.look(bus).await;
                None
            }
            "StateChanged" => {
                let (new, old, _reason) = body.deserialize::<(u32, u32, u32)>().ok()?;
                self.device_state(bus, path, new, old).await
            }
            "DeviceAdded" => {
                let device = body.deserialize::<OwnedObjectPath>().ok()?.to_string();
                if self.devices.contains_key(&device) || !wifi::is_wireless(bus, &device).await {
                    return None;
                }
                self.devices.insert(device, Link::Down);
                Some(WifiNews::Device { enabled: true })
            }
            "DeviceRemoved" => {
                let device = body.deserialize::<OwnedObjectPath>().ok()?;
                self.devices.remove(device.as_str()).map(|_| WifiNews::Device { enabled: false })
            }
            "PropertiesChanged" => {
                let (interface, mut changed, _) = body.deserialize::<(String, HashMap<String, OwnedVariant>, Vec<String>)>().ok()?;
                if interface == STATION {
                    let state = String::try_from(changed.remove("State")?).ok()?;
                    return self.station_state(bus, path, &state).await;
                }
                let enabled = bool::try_from(changed.remove("WirelessEnabled")?).ok()?;
                let before = self.enabled.replace(enabled);
                (before.is_some_and(|before| before != enabled)).then_some(WifiNews::Device { enabled })
            }
            _ => None,
        }
    }

    async fn device_state(&mut self, bus: &Connection, device: String, new: u32, old: u32) -> Option<WifiNews> {
        if new == old || ![ACTIVATED, DISCONNECTED, UNAVAILABLE, FAILED].contains(&new) {
            return None;
        }
        if !self.devices.contains_key(&device) && !wifi::is_wireless(bus, &device).await {
            return None;
        }
        let network = if new == ACTIVATED { wifi::network_of(bus, &device).await } else { None };
        let link = self.devices.entry(device).or_insert(Link::Down);
        if new == ACTIVATED {
            connected(link, network)
        } else {
            disconnected(link)
        }
    }

    async fn station_state(&mut self, bus: &Connection, station: String, state: &str) -> Option<WifiNews> {
        // iwd may do NetworkManager's work, which tells the same.
        if !self.devices.is_empty() {
            return None;
        }
        let up = wifi::on_a_network(state);
        if !up && state != "disconnected" {
            return None;
        }
        let network = if up { wifi::iwd_network_of(bus, &station).await } else { None };
        let link = self.stations.entry(station).or_insert(Link::Down);
        if up {
            connected(link, network)
        } else {
            disconnected(link)
        }
    }
}

#[cfg(test)]
#[path = "resources_wifi_watch_tests.rs"]
mod tests;
