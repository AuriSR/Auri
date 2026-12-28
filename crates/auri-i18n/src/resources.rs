//! What Auri says of the computer's resources (the Resource Monitor): each
//! report in whole sentences, sizes in the notation the user chose, what is
//! told of the wireless network by itself, and the settings of its category.
//!
//! What is reported, and most of the words, are those of the Resource
//! Monitor add-on for NVDA (https://github.com/kefaslungu/resourceMonitor)
//! by Alex Hall, Joseph Lee, Kefas Lungu, Beqa Gozalishvili, Tuukka Ojala,
//! Ethin Probst, Kevin Derome, Wencong, Jonathan Rodriguez and other NVDA
//! contributors.

use crate::catalog::get;
use crate::settings::Words;
use crate::{count, say, Language};

/// How sizes of memory and storage are written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SizeNotation {
    /// "6.40G", by 1024.
    Traditional,
    /// "6.40 GB", by 1024.
    #[default]
    Alternative,
    /// "6.40 gigabytes", by 1024.
    Verbose,
    /// "6.40 GiB", by 1024.
    Iec,
    /// "6.87 GB", by 1000.
    Si,
}

impl SizeNotation {
    /// From the value of the setting; anything else is the default.
    pub fn from_key(value: &str) -> SizeNotation {
        match value {
            "traditional" => SizeNotation::Traditional,
            "verbose" => SizeNotation::Verbose,
            "iec" => SizeNotation::Iec,
            "si" => SizeNotation::Si,
            _ => SizeNotation::Alternative,
        }
    }
}

/// What the user chose of how values are said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResourceUnits {
    pub sizes: SizeNotation,
    pub fahrenheit: bool,
}

/// How much of something is used, in bytes, and that in percent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Usage {
    pub used: u64,
    pub total: u64,
    pub percent: f64,
}

/// Where a filesystem is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilesystemPlace {
    Local,
    Removable,
    Network,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Filesystem {
    /// The folder it is mounted on.
    pub mounted_on: String,
    /// Its type, as the kernel names it.
    pub kind: String,
    pub place: FilesystemPlace,
    /// `None`: it did not answer.
    pub usage: Option<Usage>,
}

/// How a wireless network is secured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WifiSecurity {
    Open,
    /// By a protocol, by its name.
    By(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WifiConnection {
    /// The network device it is on.
    pub interface: String,
    /// The network's name; `None` where it is hidden or not known.
    pub network: Option<String>,
    /// In percent.
    pub strength: Option<u8>,
    pub security: Option<WifiSecurity>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gpu {
    pub name: String,
    /// In percent.
    pub usage: Option<f64>,
    /// In degrees Celsius.
    pub temperature: Option<f64>,
    pub memory: Option<Usage>,
}

/// What the computer answered to one of the reports.
#[derive(Clone, Debug, PartialEq)]
pub enum ResourceReport {
    /// In percent, and the load average of the last minute.
    Summary {
        memory: f64,
        cpu: f64,
        load: Option<f64>,
    },
    Cpu {
        average: f64,
        /// The number of each core, from 1, and its load in percent.
        cores: Vec<(usize, f64)>,
        /// Over one, five and fifteen minutes.
        load: Option<[f64; 3]>,
        /// In degrees Celsius.
        temperature: Option<f64>,
    },
    /// `swap` is `None` where there is none.
    Memory {
        memory: Usage,
        swap: Option<Usage>,
    },
    Storage(Vec<Filesystem>),
    /// `device` says whether there is a wireless device at all.
    Wifi {
        device: bool,
        connections: Vec<WifiConnection>,
    },
    System {
        distribution: String,
        architecture: String,
        kernel: String,
        desktop: Option<String>,
        /// "X11" or "Wayland".
        session: Option<&'static str>,
    },
    /// In seconds.
    Uptime(u64),
    Gpus(Vec<Gpu>),
    GpuMemory(Vec<Gpu>),
}

/// The words for `report` in `language`.
pub fn resource_report(language: Language, report: &ResourceReport, units: ResourceUnits) -> String {
    match report {
        ResourceReport::Summary { memory, cpu, load } => {
            let (memory, cpu) = (number(*memory, 1), number(*cpu, 1));
            match load {
                Some(load) => say!(language, "{memory}% RAM used, CPU at {cpu}%, load average {load}.", memory, cpu, load = format!("{load:.2}")),
                None => say!(language, "{memory}% RAM used, CPU at {cpu}%.", memory, cpu),
            }
        }
        ResourceReport::Cpu { average, cores, load, temperature } => {
            let average = number(*average, 1);
            let mut said = vec![if cores.len() > 1 {
                say!(language, "{average}% average CPU load.", average)
            } else {
                say!(language, "{average}% CPU load.", average)
            }];
            if let Some(celsius) = temperature {
                said.push(say!(language, "Temperature: {temperature}.", temperature = degrees(language, *celsius, units.fahrenheit)));
            }
            if let Some([one, five, fifteen]) = load.map(|l| l.map(|v| format!("{v:.2}"))) {
                // Translators: the load average of the last one, five and fifteen minutes.
                said.push(say!(language, "Load average: {one}, {five}, {fifteen}.", one, five, fifteen));
            }
            if cores.len() > 1 {
                let each: Vec<String> =
                    cores.iter().map(|(core, load)| say!(language, "Core {core}: {load}%", core, load = number(*load, 1))).collect();
                said.push(each.join(", "));
            }
            said.join(" ")
        }
        ResourceReport::Memory { memory, swap } => {
            let (used, total, percent) = amounts(language, memory, units.sizes);
            let memory = say!(language, "RAM: {used} of {total} used ({percent}%).", used, total, percent);
            let swap = match swap.as_ref().map(|swap| amounts(language, swap, units.sizes)) {
                Some((used, total, percent)) => say!(language, "Swap: {used} of {total} used ({percent}%).", used, total, percent),
                None => get(language, "Swap: not configured.").to_string(),
            };
            format!("{memory} {swap}")
        }
        ResourceReport::Storage(all) if all.is_empty() => get(language, "No storage information available.").to_string(),
        ResourceReport::Storage(all) => all.iter().map(|one| filesystem(language, one, units.sizes)).collect::<Vec<_>>().join(" "),
        ResourceReport::Wifi { device: false, .. } => get(language, "No wireless devices.").to_string(),
        ResourceReport::Wifi { connections, .. } if connections.is_empty() => get(language, "No wireless connections.").to_string(),
        ResourceReport::Wifi { connections, .. } => {
            connections.iter().map(|one| connection(language, one, connections.len() > 1)).collect::<Vec<_>>().join(" ")
        }
        ResourceReport::System { distribution, architecture, kernel, desktop, session } => match (desktop, session) {
            (Some(desktop), Some(session)) => say!(
                language,
                "{distribution} ({architecture}), kernel {kernel}, {desktop} on {session}.",
                distribution,
                architecture,
                kernel,
                desktop,
                session
            ),
            (Some(last), None) => {
                say!(language, "{distribution} ({architecture}), kernel {kernel}, {desktop}.", distribution, architecture, kernel, desktop = last)
            }
            (None, Some(last)) => {
                say!(language, "{distribution} ({architecture}), kernel {kernel}, {desktop}.", distribution, architecture, kernel, desktop = last)
            }
            (None, None) => say!(language, "{distribution} ({architecture}), kernel {kernel}.", distribution, architecture, kernel),
        },
        ResourceReport::Uptime(seconds) => uptime(language, *seconds),
        ResourceReport::Gpus(all) if all.is_empty() => get(language, "No GPU information available.").to_string(),
        ResourceReport::Gpus(all) => all.iter().enumerate().map(|(i, one)| gpu(language, i + 1, one, units.fahrenheit)).collect::<Vec<_>>().join(" "),
        ResourceReport::GpuMemory(all) => {
            let of_each: Vec<String> = all
                .iter()
                .enumerate()
                .filter_map(|(i, one)| {
                    let (used, total, percent) = amounts(language, one.memory.as_ref()?, units.sizes);
                    let name = &one.name;
                    Some(say!(language, "GPU {number} ({name}): {used} of {total} used ({percent}%).", number = i + 1, name, used, total, percent))
                })
                .collect();
            if of_each.is_empty() {
                return get(language, "No GPU memory information available.").to_string();
            }
            of_each.join(" ")
        }
    }
}

/// `value` with so many decimals at most, and none that say nothing.
fn number(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    let short = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
    if short == "-0" {
        "0".into()
    } else {
        short.into()
    }
}

/// What `value` counts as where a language has forms for numbers: itself when it is whole, and as several otherwise.
fn counts_as(value: f64) -> u64 {
    if value.fract() == 0.0 {
        value.abs() as u64
    } else {
        2
    }
}

fn degrees(language: Language, celsius: f64, fahrenheit: bool) -> String {
    let exact = if fahrenheit { celsius * 9.0 / 5.0 + 32.0 } else { celsius };
    let rounded = (exact * 10.0).round() / 10.0;
    let (of, value) = (counts_as(rounded), number(rounded, 1));
    if fahrenheit {
        count!(language, of, "{value} degree Fahrenheit", "{value} degrees Fahrenheit", value)
    } else {
        count!(language, of, "{value} degree Celsius", "{value} degrees Celsius", value)
    }
}

/// Used, total and percent, as they are written.
fn amounts(language: Language, usage: &Usage, sizes: SizeNotation) -> (String, String, String) {
    (size(language, usage.used, sizes), size(language, usage.total, sizes), number(usage.percent, 1))
}

/// `bytes` in the largest unit there is at least one of, with two decimals.
fn size(language: Language, bytes: u64, notation: SizeNotation) -> String {
    let step = if notation == SizeNotation::Si { 1000.0 } else { 1024.0 };
    let mut value = bytes as f64;
    let mut unit = 0;
    // By what is written: 1023.999 KB is 1.00 MB.
    while (value * 100.0).round() / 100.0 >= step && unit < 6 {
        value /= step;
        unit += 1;
    }
    let written = if unit == 0 { bytes.to_string() } else { format!("{value:.2}") };
    match notation {
        SizeNotation::Traditional => format!("{written}{}", ["B", "K", "M", "G", "T", "P", "E"][unit]),
        SizeNotation::Iec => format!("{written} {}", ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"][unit]),
        SizeNotation::Si => format!("{written} {}", ["B", "kB", "MB", "GB", "TB", "PB", "EB"][unit]),
        SizeNotation::Alternative if unit > 0 => format!("{written} {}", ["", "KB", "MB", "GB", "TB", "PB", "EB"][unit]),
        SizeNotation::Alternative | SizeNotation::Verbose => {
            let (of, value) = (counts_as((value * 100.0).round() / 100.0), written);
            match unit {
                0 => count!(language, of, "{value} byte", "{value} bytes", value),
                1 => count!(language, of, "{value} kilobyte", "{value} kilobytes", value),
                2 => count!(language, of, "{value} megabyte", "{value} megabytes", value),
                3 => count!(language, of, "{value} gigabyte", "{value} gigabytes", value),
                4 => count!(language, of, "{value} terabyte", "{value} terabytes", value),
                5 => count!(language, of, "{value} petabyte", "{value} petabytes", value),
                _ => count!(language, of, "{value} exabyte", "{value} exabytes", value),
            }
        }
    }
}

fn filesystem(language: Language, one: &Filesystem, sizes: SizeNotation) -> String {
    use FilesystemPlace::*;
    let Filesystem { mounted_on: folder, kind, place, usage } = one;
    match (usage.as_ref().map(|usage| amounts(language, usage, sizes)), place) {
        (Some((used, total, percent)), Local) => {
            say!(language, "{folder} ({kind}): {used} of {total} used ({percent}%).", folder, kind, used, total, percent)
        }
        (Some((used, total, percent)), Removable) => {
            say!(language, "{folder} ({kind}, removable): {used} of {total} used ({percent}%).", folder, kind, used, total, percent)
        }
        (Some((used, total, percent)), Network) => {
            say!(language, "{folder} ({kind}, network): {used} of {total} used ({percent}%).", folder, kind, used, total, percent)
        }
        (None, Local) => say!(language, "{folder} ({kind}): not available.", folder, kind),
        (None, Removable) => say!(language, "{folder} ({kind}, removable): not available.", folder, kind),
        (None, Network) => say!(language, "{folder} ({kind}, network): not available.", folder, kind),
    }
}

/// `named`: there are several, and each is told with the device it is on.
fn connection(language: Language, one: &WifiConnection, named: bool) -> String {
    let interface = Some(&one.interface).filter(|name| named && !name.is_empty());
    let mut said = vec![match (&one.network, interface) {
        (Some(network), None) => say!(language, "Connected to {network}.", network),
        (Some(network), Some(interface)) => say!(language, "Connected to {network} on {interface}.", network, interface),
        (None, None) => get(language, "Connected to a wireless network.").to_string(),
        (None, Some(interface)) => say!(language, "Connected to a wireless network on {interface}.", interface),
    }];
    if let Some(strength) = one.strength {
        said.push(say!(language, "Signal strength: {strength}%.", strength));
    }
    match one.security {
        Some(WifiSecurity::Open) => said.push(get(language, "Security: open.").to_string()),
        Some(WifiSecurity::By(protocol)) => said.push(say!(language, "Security: {protocol}.", protocol)),
        None => {}
    }
    said.join(" ")
}

fn uptime(language: Language, seconds: u64) -> String {
    let parts = [(seconds / 86_400, 0), (seconds / 3600 % 24, 1), (seconds / 60 % 60, 2), (seconds % 60, 3)];
    let said: Vec<String> = parts
        .into_iter()
        // What there is none of is left out, but for a computer that started this second.
        .filter(|(n, part)| *n > 0 || (seconds == 0 && *part == 3))
        .map(|(n, part)| match part {
            0 => count!(language, n, "1 day", "{count} days"),
            1 => count!(language, n, "1 hour", "{count} hours"),
            2 => count!(language, n, "1 minute", "{count} minutes"),
            _ => count!(language, n, "1 second", "{count} seconds"),
        })
        .collect();
    said.join(", ")
}

fn gpu(language: Language, number_of_it: usize, one: &Gpu, fahrenheit: bool) -> String {
    let (number_of_it, name) = (number_of_it, &one.name);
    let temperature = one.temperature.map(|celsius| degrees(language, celsius, fahrenheit));
    match (one.usage.map(|usage| number(usage, 1)), temperature) {
        (Some(usage), Some(temperature)) => {
            say!(language, "GPU {number} ({name}): usage {usage}%, temperature {temperature}.", number = number_of_it, name, usage, temperature)
        }
        (Some(usage), None) => say!(language, "GPU {number} ({name}): usage {usage}%.", number = number_of_it, name, usage),
        (None, Some(temperature)) => say!(language, "GPU {number} ({name}): temperature {temperature}.", number = number_of_it, name, temperature),
        (None, None) => say!(language, "GPU {number} ({name}): usage and temperature not available.", number = number_of_it, name),
    }
}

/// What is said of the Resource Monitor besides its reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceMessage<'a> {
    /// Its keys are on.
    Entered,
    /// They were left with Escape.
    Left,
    /// The computer was connected to a wireless network, by its name where it is known.
    WifiConnected(Option<&'a str>),
    WifiDisconnected(Option<&'a str>),
    /// Wireless devices were switched on or off, or one was plugged in or pulled out.
    WifiDevice {
        enabled: bool,
    },
}

/// The words for `message` in `language`.
pub fn resource_text(language: Language, message: ResourceMessage<'_>) -> String {
    use ResourceMessage::*;
    let fixed = |text: &'static str| get(language, text).to_string();
    match message {
        Entered => fixed("Resource Monitor"),
        Left => fixed("Resource Monitor closed"),
        WifiConnected(Some(network)) => say!(language, "Connected to {network}", network),
        WifiConnected(None) => fixed("Connected to a wireless network"),
        WifiDisconnected(Some(network)) => say!(language, "Disconnected from {network}", network),
        WifiDisconnected(None) => fixed("Disconnected from the wireless network"),
        WifiDevice { enabled: true } => fixed("A wireless device has been enabled"),
        WifiDevice { enabled: false } => fixed("A wireless device has been disabled"),
    }
}

const fn words(key: &'static str, label: &'static str) -> Words {
    Words { key, category: "resources", label }
}

const LOCK: &str = "resource_monitor.lock_layer";
const TEMPERATURE: &str = "resource_monitor.temperature_unit";
const NOTICES: &str = "resource_monitor.wifi_notices";
const SIZES: &str = "resource_monitor.size_notation";

/// The settings of the add-on's panel, with its labels.
pub(crate) const SETTINGS: &[Words] = &[
    words(LOCK, "Lock Resource Monitor layer when the layer command is pressed"),
    words(TEMPERATURE, "Temperature unit"),
    words(NOTICES, "Wi-Fi connect/disconnect status notification"),
    words(SIZES, "Memory and storage size notation"),
];

pub(crate) const CHOICES: &[(&str, &str, &str)] = &[
    (LOCK, "once", "Once"),
    (LOCK, "repeatedly", "Repeatedly"),
    (TEMPERATURE, "celsius", "Celsius"),
    (TEMPERATURE, "fahrenheit", "Fahrenheit"),
    (NOTICES, "off", "Off"),
    (NOTICES, "message", "Message"),
    (NOTICES, "sound", "Sound"),
    (NOTICES, "both", "Message and sound"),
    (SIZES, "traditional", "Traditional (K, M, G)"),
    (SIZES, "alternative", "Alternative (KB, MB, GB)"),
    (SIZES, "verbose", "Verbose (kilobytes, megabytes)"),
    (SIZES, "iec", "IEC (KiB, MiB, GiB)"),
    (SIZES, "si", "SI decimal (kB, MB, GB)"),
];

#[cfg(test)]
#[path = "resources_tests.rs"]
mod tests;
