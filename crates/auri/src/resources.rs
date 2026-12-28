//! What the Resource Monitor reports of this computer, read from the kernel's
//! own files under `/proc` and `/sys`: the processor (`resources_cpu`), the
//! filesystems (`resources_storage`), graphics cards (`resources_gpu`), the
//! wireless network (`resources_wifi`), and here the rest. Where to look
//! follows the Resource Monitor add-on for NVDA, named in `auri-i18n`.
//!
//! Files are read on a thread that may wait. What is read is sorted out by
//! functions that take the folder in which `/proc` and `/sys` are, so that the
//! tests give them one of their own.

use crate::resources_cpu::Sample;
use crate::resources_storage::Asking;
use auri_core::ResourceAsk;
use auri_i18n::{ResourceReport, Usage};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::OnceCell;

/// The longest name of a network, a folder or a card that is said, in characters.
const LONGEST: usize = 200;

/// What finds out what is reported.
pub(crate) struct Resources {
    root: PathBuf,
    /// The system bus, which the wireless network is asked on.
    bus: Arc<OnceCell<zbus::Connection>>,
    /// "X11" or "Wayland".
    session: Option<&'static str>,
    /// In secure mode no other program is run.
    secure: bool,
    /// The times of the processor as they were read last.
    cpu: Mutex<Option<Sample>>,
    /// Filesystems that have been asked and have not answered.
    asking: Asking,
}

impl Resources {
    pub(crate) fn new(bus: Arc<OnceCell<zbus::Connection>>, display: &crate::session::Display, secure: bool) -> Resources {
        let session = match display {
            crate::session::Display::X11(_) => Some("X11"),
            crate::session::Display::Wayland => Some("Wayland"),
            crate::session::Display::None => None,
        };
        Resources { root: "/".into(), bus, session, secure, cpu: Mutex::default(), asking: Asking::default() }
    }

    /// The report asked for; `None` when it cannot be known.
    pub(crate) async fn report(self: Arc<Self>, ask: ResourceAsk) -> Option<ResourceReport> {
        match ask {
            ResourceAsk::Wifi => Some(crate::resources_wifi::report(self.bus.clone(), &self.root, self.secure).await),
            ResourceAsk::Gpu => Some(ResourceReport::Gpus(crate::resources_gpu::cards(&self.root, self.secure).await)),
            ResourceAsk::GpuMemory => Some(ResourceReport::GpuMemory(crate::resources_gpu::cards(&self.root, self.secure).await)),
            _ => tokio::task::spawn_blocking(move || self.read(ask)).await.ok().flatten(),
        }
    }

    /// What files alone tell. It may wait: not on a thread of the runtime.
    fn read(&self, ask: ResourceAsk) -> Option<ResourceReport> {
        let root = &self.root;
        match ask {
            ResourceAsk::Summary => {
                let load = self.processor()?;
                let memory = memory(&text(&root.join("proc/meminfo"))?)?.0;
                Some(ResourceReport::Summary { memory: memory.percent, cpu: load.average, load: load_average(root).map(|l| l[0]) })
            }
            ResourceAsk::Cpu => {
                let load = self.processor()?;
                let temperature = crate::resources_cpu::temperature(root);
                Some(ResourceReport::Cpu { average: load.average, cores: load.cores, load: load_average(root), temperature })
            }
            ResourceAsk::Memory => {
                let (memory, swap) = memory(&text(&root.join("proc/meminfo"))?)?;
                Some(ResourceReport::Memory { memory, swap })
            }
            ResourceAsk::Storage => Some(ResourceReport::Storage(crate::resources_storage::filesystems(root, &self.asking)?)),
            ResourceAsk::System => Some(ResourceReport::System {
                distribution: distribution(root),
                architecture: std::env::consts::ARCH.into(),
                kernel: sayable(&text(&root.join("proc/sys/kernel/osrelease"))?)?,
                desktop: std::env::var("XDG_CURRENT_DESKTOP").ok().and_then(|names| desktop(&names, &release(root))),
                session: self.session,
            }),
            ResourceAsk::Uptime => uptime(&text(&root.join("proc/uptime"))?).map(ResourceReport::Uptime),
            ResourceAsk::Wifi | ResourceAsk::Gpu | ResourceAsk::GpuMemory => None,
        }
    }

    fn processor(&self) -> Option<crate::resources_cpu::Load> {
        let before = self.cpu.lock().unwrap_or_else(PoisonError::into_inner).take();
        let (load, now) = crate::resources_cpu::measure(&self.root, before)?;
        *self.cpu.lock().unwrap_or_else(PoisonError::into_inner) = Some(now);
        Some(load)
    }
}

/// The text of a small file, without the space around it; `None` when it cannot be read.
pub(crate) fn text(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    Some(String::from_utf8_lossy(&bytes).trim().to_string())
}

/// `text` as it can be said: in one line, no longer than is bearable.
/// `None` when nothing is left of it.
pub(crate) fn sayable(text: &str) -> Option<String> {
    let line: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let short: String = line.trim().chars().take(LONGEST).collect();
    Some(short).filter(|t| !t.is_empty())
}

/// `used` of `total`, in percent of `of`.
pub(crate) fn usage(used: u64, total: u64, of: u64) -> Usage {
    let percent = if of == 0 { 0.0 } else { used as f64 / of as f64 * 100.0 };
    Usage { used, total, percent: percent.clamp(0.0, 100.0) }
}

fn load_average(root: &Path) -> Option<[f64; 3]> {
    let line = text(&root.join("proc/loadavg"))?;
    let mut numbers = line.split_whitespace().map_while(|n| n.parse::<f64>().ok());
    Some([numbers.next()?, numbers.next()?, numbers.next()?])
}

/// The memory, and the swap space where there is any, from `/proc/meminfo`.
/// Used is what programs could not have: the kernel's caches are given back
/// when they are needed, and do not count.
fn memory(meminfo: &str) -> Option<(Usage, Option<Usage>)> {
    let bytes = |name: &str| {
        let line = meminfo.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
        line.split_whitespace().next()?.parse::<u64>().ok()?.checked_mul(1024)
    };
    let total = bytes("MemTotal").filter(|total| *total > 0)?;
    let available = bytes("MemAvailable").or_else(|| {
        // A kernel older than 3.14.
        let caches = ["Buffers", "Cached", "SReclaimable"].into_iter().filter_map(bytes).sum::<u64>();
        Some((bytes("MemFree")? + caches).saturating_sub(bytes("Shmem").unwrap_or(0)))
    })?;
    let used = total.saturating_sub(available);
    let swap = bytes("SwapTotal").filter(|total| *total > 0).zip(bytes("SwapFree"));
    let swap = swap.map(|(total, free)| usage(total.saturating_sub(free), total, total));
    Some((usage(used, total, total), swap))
}

fn uptime(line: &str) -> Option<u64> {
    let seconds = line.split_whitespace().next()?.parse::<f64>().ok()?;
    (seconds.is_finite() && seconds >= 0.0).then_some(seconds as u64)
}

/// What the distribution says of itself.
fn release(root: &Path) -> String {
    ["etc/os-release", "usr/lib/os-release"].iter().find_map(|file| text(&root.join(file))).unwrap_or_default()
}

/// The name of the distribution as it writes it itself.
fn distribution(root: &Path) -> String {
    let release = release(root);
    let value = |name: &str| {
        let written = release.lines().find_map(|line| line.trim().strip_prefix(name)?.strip_prefix('='))?;
        sayable(&unquoted(written.trim()))
    };
    let named = || {
        let name = value("NAME")?;
        Some(match value("VERSION").or_else(|| value("VERSION_ID")) {
            Some(version) => format!("{name} {version}"),
            None => name,
        })
    };
    value("PRETTY_NAME").or_else(named).unwrap_or_else(|| "Linux".into())
}

/// A value of `os-release`, which is quoted as in a shell.
fn unquoted(value: &str) -> String {
    let inside = |quote: char| value.strip_prefix(quote).and_then(|v| v.strip_suffix(quote));
    if let Some(inside) = inside('\'') {
        return inside.into();
    }
    let mut plain = String::new();
    let mut characters = inside('"').unwrap_or(value).chars();
    while let Some(c) = characters.next() {
        plain.extend(if c == '\\' { characters.next() } else { Some(c) });
    }
    plain
}

/// The desktop, from its names: the first is the most exact one ("Budgie:GNOME"),
/// but some distributions put their own before it ("ubuntu:GNOME").
fn desktop(names: &str, release: &str) -> Option<String> {
    let of_release = |name: &str| {
        let ids = release.lines().filter_map(|line| line.trim().strip_prefix("ID=").or_else(|| line.trim().strip_prefix("ID_LIKE=")));
        ids.flat_map(|ids| unquoted(ids).split_whitespace().map(str::to_string).collect::<Vec<_>>()).any(|id| id.eq_ignore_ascii_case(name))
    };
    let mut names = names.split(':').map(str::trim).filter(|name| !name.is_empty()).peekable();
    let first = names.peek().copied()?;
    sayable(names.find(|name| !of_release(name)).unwrap_or(first).trim_start_matches("X-"))
}

/// What a program writes, from the first of the places it is found in; nothing when it fails or takes too long.
pub(crate) async fn told_by(places: &[&str], arguments: &[&str], within: Duration) -> String {
    let asked = async {
        for program in places {
            let ran = tokio::process::Command::new(program)
                .args(arguments)
                .env("LC_ALL", "C")
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .output()
                .await;
            match ran {
                Ok(done) if done.status.success() => return String::from_utf8_lossy(&done.stdout).into_owned(),
                Ok(_) => return String::new(),
                // Not there: the next place.
                Err(_) => {}
            }
        }
        String::new()
    };
    tokio::time::timeout(within, asked).await.unwrap_or_default()
}

#[cfg(test)]
#[path = "resources_tests.rs"]
pub(crate) mod tests;
