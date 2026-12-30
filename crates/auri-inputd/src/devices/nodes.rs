//! The nodes of the input devices, and what the kernel and the device
//! manager write down about the device behind each.

use super::seat_in;
use crate::admission::SEAT;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

/// Where the kernel puts its input devices.
pub(super) const NODES: &str = "/dev/input";
/// Where the device manager writes down what it knows of each device, the
/// seat it gave it among that.
const UDEV_DATA: &str = "/run/udev/data";

/// Every node of an input device there is, in order.
pub(super) fn all() -> io::Result<Vec<PathBuf>> {
    let mut nodes: Vec<PathBuf> = std::fs::read_dir(NODES)?.flatten().map(|e| e.path()).filter(|p| is_event_node(p)).collect();
    nodes.sort();
    Ok(nodes)
}

/// `/dev/input/event12`, and not `mouse0`, `mice`, `by-id`.
fn is_event_node(node: &Path) -> bool {
    let name = node.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name.strip_prefix("event").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The place of the device behind a node in the kernel's device tree.
pub(super) fn place_of(node: &Path) -> io::Result<PathBuf> {
    std::fs::canonicalize(Path::new("/sys/class/input").join(node.file_name().unwrap_or_default()))
}

/// The seat of the device behind an event node; `None` while the device
/// manager has not yet written down what it knows of it. Where no device
/// manager runs, every device is the one seat's.
pub(super) fn seat_of(node: &Path) -> Option<String> {
    if !Path::new(UDEV_DATA).is_dir() {
        return Some(SEAT.to_owned());
    }
    let number = std::fs::read_to_string(Path::new("/sys/class/input").join(node.file_name()?).join("dev")).ok()?;
    let record = std::fs::read_to_string(Path::new(UDEV_DATA).join(format!("c{}", number.trim()))).ok()?;
    Some(seat_in(&record).to_owned())
}

/// The kernel's name for the device behind a node, from the device tree:
/// `/sys/class/input/event12` leads to `…/input27/event12`.
pub(super) fn input_of(node: &Path) -> Option<OsString> {
    place_of(node).ok()?.parent()?.file_name().map(OsString::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_nodes_of_events_are_input_devices() {
        assert!(is_event_node(Path::new("/dev/input/event0")) && is_event_node(Path::new("/dev/input/event27")));
        for other in ["/dev/input/mouse0", "/dev/input/mice", "/dev/input/by-id", "/dev/input/event", "/dev/input/event1a"] {
            assert!(!is_event_node(Path::new(other)), "{other}");
        }
    }
}
