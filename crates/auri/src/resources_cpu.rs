//! The load of the processor, from the times the kernel counts for it, and
//! how warm it is.

use crate::resources::text;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The load is measured over at least this long: the kernel counts in
/// hundredths of a second.
const SHORTEST: Duration = Duration::from_millis(300);
/// What was read longer ago than this says too little of the load now.
const LONGEST: Duration = Duration::from_secs(5);

/// The time a processor was busy, and all of it, since the computer started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Times {
    busy: u64,
    all: u64,
}

/// The times as they were at one moment: of all cores together, and of each by its number.
pub(crate) struct Sample {
    at: Instant,
    together: Times,
    cores: BTreeMap<usize, Times>,
}

/// In percent.
#[derive(Debug, PartialEq)]
pub(crate) struct Load {
    pub(crate) average: f64,
    /// The cores counted from 1.
    pub(crate) cores: Vec<(usize, f64)>,
}

/// The load since `before`, when that was read a moment ago, or else over a
/// moment that is waited for; and what was read now.
pub(crate) fn measure(root: &Path, before: Option<Sample>) -> Option<(Load, Sample)> {
    let read = || sample(&text(&root.join("proc/stat"))?, Instant::now());
    let before = match before.filter(|b| (SHORTEST..=LONGEST).contains(&b.at.elapsed())) {
        Some(before) => before,
        None => {
            let first = read()?;
            std::thread::sleep(SHORTEST);
            first
        }
    };
    let now = read()?;
    Some((load(&before, &now), now))
}

fn sample(stat: &str, at: Instant) -> Option<Sample> {
    let mut sample = Sample { at, together: Times::default(), cores: BTreeMap::new() };
    let mut found = false;
    for line in stat.lines() {
        let Some((name, times)) = line.strip_prefix("cpu").and_then(|line| line.split_once(' ')) else { continue };
        let Some(times) = times_of(times) else { continue };
        if name.is_empty() {
            sample.together = times;
            found = true;
        } else if let Ok(core) = name.parse::<usize>() {
            sample.cores.insert(core, times);
        }
    }
    found.then_some(sample)
}

/// user, nice, system, idle, iowait, irq, softirq and steal; what follows is counted in user and nice already.
fn times_of(line: &str) -> Option<Times> {
    let times: Vec<u64> = line.split_whitespace().take(8).map_while(|n| n.parse().ok()).collect();
    if times.len() < 4 {
        return None;
    }
    let idle = times[3].saturating_add(times.get(4).copied().unwrap_or(0));
    let all = times.iter().fold(0u64, |sum, n| sum.saturating_add(*n));
    Some(Times { busy: all.saturating_sub(idle), all })
}

fn load(before: &Sample, now: &Sample) -> Load {
    let percent = |before: Times, now: Times| {
        let all = now.all.saturating_sub(before.all);
        if all == 0 {
            return 0.0;
        }
        (now.busy.saturating_sub(before.busy) as f64 / all as f64 * 100.0).clamp(0.0, 100.0)
    };
    // A core that was switched on in between has nothing to be compared with yet.
    let cores = now.cores.iter().filter_map(|(core, now)| Some((core + 1, percent(*before.cores.get(core)?, *now)))).collect();
    Load { average: percent(before.together, now.together), cores }
}

/// The drivers that measure the processor, the best first, each with the
/// names of the sensors that stand for all of it.
const DRIVERS: &[(&str, &[&str])] = &[
    ("k10temp", &["tdie", "tctl"]),
    ("zenpower", &["tdie", "tctl"]),
    ("coretemp", &["package id 0"]),
    ("cpu_thermal", &[]),
    ("soc_thermal", &[]),
    ("thinkpad", &["cpu"]),
    ("dell_smm", &["cpu"]),
    ("acpitz", &[]),
];

/// The kinds of thermal zones that are the processor's.
const ZONES: &[&str] = &["x86_pkg_temp", "cpu-thermal", "soc-thermal", "TCPU"];

/// The temperature of the processor in degrees Celsius, where a sensor tells it.
pub(crate) fn temperature(root: &Path) -> Option<f64> {
    let monitors: Vec<(String, PathBuf)> =
        folders(&root.join("sys/class/hwmon")).into_iter().filter_map(|folder| Some((text(&folder.join("name"))?, folder))).collect();
    let measured = DRIVERS.iter().find_map(|(driver, sensors)| {
        monitors.iter().filter(|(name, _)| name.eq_ignore_ascii_case(driver)).find_map(|(_, folder)| sensor(folder, sensors))
    });
    measured.or_else(|| {
        let zones: Vec<(String, PathBuf)> =
            folders(&root.join("sys/class/thermal")).into_iter().filter_map(|folder| Some((text(&folder.join("type"))?, folder))).collect();
        ZONES.iter().find_map(|kind| zones.iter().filter(|(name, _)| name == kind).find_map(|(_, folder)| degrees(&folder.join("temp"))))
    })
}

/// What a monitor of the kernel measures: the first of `preferred` it has, or else its first sensor.
pub(crate) fn sensor(monitor: &Path, preferred: &[&str]) -> Option<f64> {
    let mut sensors: Vec<(usize, String, f64)> = folders(monitor)
        .into_iter()
        .filter_map(|file| {
            let number = file.file_name()?.to_str()?.strip_prefix("temp")?.strip_suffix("_input")?.parse().ok()?;
            let label = text(&monitor.join(format!("temp{number}_label"))).unwrap_or_default();
            Some((number, label.to_lowercase(), degrees(&file)?))
        })
        .collect();
    sensors.sort_by_key(|sensor| sensor.0);
    let named = preferred.iter().find_map(|name| sensors.iter().find(|sensor| sensor.1 == *name));
    named.or(sensors.first()).map(|sensor| sensor.2)
}

/// A temperature the kernel writes in thousandths of a degree, when it can be true.
fn degrees(file: &Path) -> Option<f64> {
    let degrees = text(file)?.parse::<i64>().ok()? as f64 / 1000.0;
    (-40.0..=150.0).contains(&degrees).then_some(degrees)
}

/// What is in a folder, by name.
pub(crate) fn folders(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    all.sort();
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::tests::Files;

    #[test]
    fn the_load_is_the_part_of_the_time_between_two_readings_that_was_not_idle() {
        let now = Instant::now();
        let before = sample("cpu  100 0 100 700 100 0 0 0 0 0\ncpu0 50 0 50 350 50 0 0 0\ncpu2 50 0 50 350 50 0 0 0\nintr 5", now).unwrap();
        let after = sample("cpu  150 0 100 800 150 0 0 0 0 0\ncpu0 100 0 50 350 50 0 0 0\ncpu2 50 0 50 450 50 0 0 0\ncpu3 9 9 9 9", now).unwrap();
        // A core without a first reading is left out, and a number nobody has does not shift the others.
        assert_eq!(load(&before, &after), Load { average: 25.0, cores: vec![(1, 100.0), (3, 0.0)] });
        assert_eq!(load(&after, &after).average, 0.0, "no time went by");
        assert_eq!(load(&after, &before).average, 0.0, "counters that went back");
        assert!(sample("intr 5", now).is_none());
    }

    #[test]
    fn the_temperature_is_that_of_the_whole_processor_from_the_driver_that_knows_it_best() {
        let files = Files::new("cpu-temperature");
        assert_eq!(temperature(files.root()), None);
        files.write("sys/class/thermal/thermal_zone0/type", "acpitz");
        files.write("sys/class/thermal/thermal_zone0/temp", "20000");
        assert_eq!(temperature(files.root()), None, "a zone that is not the processor's");
        files.write("sys/class/thermal/thermal_zone1/type", "x86_pkg_temp");
        files.write("sys/class/thermal/thermal_zone1/temp", "41000");
        assert_eq!(temperature(files.root()), Some(41.0));
        files.write("sys/class/hwmon/hwmon0/name", "acpitz");
        files.write("sys/class/hwmon/hwmon0/temp1_input", "28000");
        assert_eq!(temperature(files.root()), Some(28.0));
        files.write("sys/class/hwmon/hwmon1/name", "coretemp");
        files.write("sys/class/hwmon/hwmon1/temp2_input", "50000");
        files.write("sys/class/hwmon/hwmon1/temp2_label", "Core 0");
        files.write("sys/class/hwmon/hwmon1/temp10_input", "52500");
        files.write("sys/class/hwmon/hwmon1/temp10_label", "Package id 0");
        assert_eq!(temperature(files.root()), Some(52.5));
        // What cannot be true is not read.
        files.write("sys/class/hwmon/hwmon1/temp10_input", "-128000");
        assert_eq!(temperature(files.root()), Some(50.0));
    }
}
