use super::*;
use crate::Language::{English, Turkish};
use crate::{choice_label, setting_category, setting_category_name, setting_label};

fn said(report: ResourceReport) -> String {
    resource_report(English, &report, ResourceUnits::default())
}

const GIB: u64 = 1 << 30;

#[test]
fn a_size_is_written_in_the_notation_chosen_in_the_largest_unit_there_is_one_of() {
    let all = |bytes: u64| {
        use SizeNotation::*;
        [Traditional, Alternative, Verbose, Iec, Si].map(|notation| size(English, bytes, notation))
    };
    assert_eq!(all(6_871_947_674), ["6.40G", "6.40 GB", "6.40 gigabytes", "6.40 GiB", "6.87 GB"]);
    assert_eq!(all(1), ["1B", "1 byte", "1 byte", "1 B", "1 B"]);
    assert_eq!(all(0), ["0B", "0 bytes", "0 bytes", "0 B", "0 B"]);
    assert_eq!(all(1000), ["1000B", "1000 bytes", "1000 bytes", "1000 B", "1.00 kB"]);
    // What would be written as 1024.00 is one of the next unit.
    assert_eq!(all(GIB - 1)[1..4], ["1.00 GB", "1.00 gigabyte", "1.00 GiB"]);
    assert_eq!(size(English, u64::MAX, SizeNotation::Traditional), "16.00E");
    assert_eq!(SizeNotation::from_key("verbose"), SizeNotation::Verbose);
    assert_eq!(SizeNotation::from_key("anything"), SizeNotation::Alternative);
}

#[test]
fn a_number_has_no_decimals_that_say_nothing() {
    assert_eq!([number(12.34, 1), number(12.0, 1), number(100.0, 1), number(0.04, 1), number(-0.04, 1)], ["12.3", "12", "100", "0", "0"]);
}

#[test]
fn the_summary_and_the_processor_are_said_with_what_is_known_of_them() {
    let summary = |load| ResourceReport::Summary { memory: 41.26, cpu: 7.0, load };
    assert_eq!(said(summary(Some(0.5))), "41.3% RAM used, CPU at 7%, load average 0.50.");
    assert_eq!(said(summary(None)), "41.3% RAM used, CPU at 7%.");
    let cpu = |cores: Vec<(usize, f64)>, temperature| ResourceReport::Cpu { average: 12.5, cores, load: Some([0.5, 0.42, 0.3]), temperature };
    assert_eq!(
        said(cpu(vec![(1, 10.0), (3, 15.0)], Some(45.0))),
        "12.5% average CPU load. Temperature: 45 degrees Celsius. Load average: 0.50, 0.42, 0.30. Core 1: 10%, Core 3: 15%"
    );
    assert_eq!(said(cpu(vec![(1, 12.5)], None)), "12.5% CPU load. Load average: 0.50, 0.42, 0.30.");
    let fahrenheit = ResourceUnits { fahrenheit: true, ..Default::default() };
    let warm = ResourceReport::Cpu { average: 1.0, cores: Vec::new(), load: None, temperature: Some(45.5) };
    assert_eq!(resource_report(English, &warm, fahrenheit), "1% CPU load. Temperature: 113.9 degrees Fahrenheit.");
    assert_eq!((degrees(English, 1.0, false), degrees(English, -1.0, false)), ("1 degree Celsius".into(), "-1 degree Celsius".into()));
}

#[test]
fn memory_and_storage_are_said_as_used_of_total() {
    let half = Usage { used: 8 * GIB, total: 16 * GIB, percent: 50.0 };
    assert_eq!(
        said(ResourceReport::Memory { memory: half, swap: Some(Usage { used: 0, total: 2 * GIB, percent: 0.0 }) }),
        "RAM: 8.00 GB of 16.00 GB used (50%). Swap: 0 bytes of 2.00 GB used (0%)."
    );
    assert_eq!(said(ResourceReport::Memory { memory: half, swap: None }), "RAM: 8.00 GB of 16.00 GB used (50%). Swap: not configured.");
    let one = |folder: &str, kind: &str, place, usage| Filesystem { mounted_on: folder.into(), kind: kind.into(), place, usage };
    assert_eq!(
        said(ResourceReport::Storage(vec![
            one("/", "ext4", FilesystemPlace::Local, Some(half)),
            one("/run/media/ada/STICK", "vfat", FilesystemPlace::Removable, Some(half)),
            one("/mnt/nas", "nfs4", FilesystemPlace::Network, None),
        ])),
        "/ (ext4): 8.00 GB of 16.00 GB used (50%). /run/media/ada/STICK (vfat, removable): 8.00 GB of 16.00 GB used (50%). \
         /mnt/nas (nfs4, network): not available."
    );
    assert_eq!(said(ResourceReport::Storage(Vec::new())), "No storage information available.");
}

#[test]
fn a_wireless_connection_is_said_with_its_device_only_beside_another() {
    let wifi = |connections| ResourceReport::Wifi { device: true, connections };
    let home =
        WifiConnection { interface: "wlan0".into(), network: Some("Home".into()), strength: Some(80), security: Some(WifiSecurity::By("WPA2-PSK")) };
    let hidden = WifiConnection { interface: "wlan1".into(), network: None, strength: None, security: Some(WifiSecurity::Open) };
    assert_eq!(said(wifi(vec![home.clone()])), "Connected to Home. Signal strength: 80%. Security: WPA2-PSK.");
    assert_eq!(said(wifi(vec![hidden.clone()])), "Connected to a wireless network. Security: open.");
    assert_eq!(
        said(wifi(vec![home, hidden])),
        "Connected to Home on wlan0. Signal strength: 80%. Security: WPA2-PSK. Connected to a wireless network on wlan1. Security: open."
    );
    assert_eq!(said(wifi(Vec::new())), "No wireless connections.");
    assert_eq!(said(ResourceReport::Wifi { device: false, connections: Vec::new() }), "No wireless devices.");
}

#[test]
fn the_uptime_leaves_out_what_there_is_none_of() {
    assert_eq!(said(ResourceReport::Uptime(2 * 86_400 + 3600 + 5 * 60 + 1)), "2 days, 1 hour, 5 minutes, 1 second");
    assert_eq!(said(ResourceReport::Uptime(86_400 + 30)), "1 day, 30 seconds");
    assert_eq!(said(ResourceReport::Uptime(0)), "0 seconds");
}

#[test]
fn the_system_is_said_with_its_desktop_where_it_is_known() {
    let system = |desktop: Option<&str>, session| ResourceReport::System {
        distribution: "Debian GNU/Linux 13".into(),
        architecture: "x86_64".into(),
        kernel: "6.12.1".into(),
        desktop: desktop.map(Into::into),
        session,
    };
    assert_eq!(said(system(Some("MATE"), Some("X11"))), "Debian GNU/Linux 13 (x86_64), kernel 6.12.1, MATE on X11.");
    assert_eq!(said(system(None, Some("Wayland"))), "Debian GNU/Linux 13 (x86_64), kernel 6.12.1, Wayland.");
    assert_eq!(said(system(None, None)), "Debian GNU/Linux 13 (x86_64), kernel 6.12.1.");
}

#[test]
fn graphics_cards_are_numbered_as_they_are_in_both_reports() {
    let first = Gpu { name: "Intel".into(), usage: None, temperature: None, memory: None };
    let second = Gpu {
        name: "AMD Radeon".into(),
        usage: Some(12.0),
        temperature: Some(51.0),
        memory: Some(Usage { used: GIB, total: 4 * GIB, percent: 25.0 }),
    };
    let both = vec![first.clone(), second];
    assert_eq!(
        said(ResourceReport::Gpus(both.clone())),
        "GPU 1 (Intel): usage and temperature not available. GPU 2 (AMD Radeon): usage 12%, temperature 51 degrees Celsius."
    );
    assert_eq!(said(ResourceReport::GpuMemory(both)), "GPU 2 (AMD Radeon): 1.00 GB of 4.00 GB used (25%).");
    assert_eq!(said(ResourceReport::GpuMemory(vec![first])), "No GPU memory information available.");
    assert_eq!(said(ResourceReport::Gpus(Vec::new())), "No GPU information available.");
}

#[test]
fn the_settings_are_in_a_category_of_their_own() {
    assert_eq!(setting_category(LOCK), "resources");
    assert_eq!(setting_category_name(English, "resources"), "Resource Monitor");
    assert_eq!(setting_label(English, TEMPERATURE), "Temperature unit");
    assert_eq!(choice_label(English, SIZES, "si"), "SI decimal (kB, MB, GB)");
    assert_ne!(choice_label(Turkish, NOTICES, "both"), "Message and sound", "there is Turkish for it");
}
