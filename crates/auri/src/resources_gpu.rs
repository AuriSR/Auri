//! Graphics cards: how busy and how warm they are, and their memory. The
//! open drivers tell it in `/sys/class/drm`. NVIDIA's own driver tells it
//! only through its program `nvidia-smi`, which is not run in secure mode.

use crate::resources::{sayable, text, usage};
use crate::resources_cpu::{folders, sensor};
use auri_i18n::Gpu;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

/// How long `nvidia-smi` may take: it wakes a card that sleeps.
const ANSWER: Duration = Duration::from_secs(5);
/// Where it is, where it is not in the search path.
const NVIDIA_SMI: &[&str] = &["nvidia-smi", "/usr/bin/nvidia-smi", "/run/current-system/sw/bin/nvidia-smi", "/usr/local/bin/nvidia-smi"];
const MEBIBYTE: f64 = 1024.0 * 1024.0;

/// The makers of the cards of each open driver.
const MAKERS: &[(&str, &str)] = &[("amdgpu", "AMD"), ("radeon", "AMD"), ("i915", "Intel"), ("xe", "Intel"), ("nouveau", "NVIDIA")];

/// The graphics cards, always in the same order.
pub(crate) async fn cards(root: &Path, secure: bool) -> Vec<Gpu> {
    let of = root.to_path_buf();
    let mut all = tokio::task::spawn_blocking(move || open_cards(&of)).await.unwrap_or_default();
    if !secure && root.join("sys/module/nvidia").exists() {
        all.extend(nvidia_smi().await.lines().filter_map(nvidia_card));
    }
    all
}

fn open_cards(root: &Path) -> Vec<Gpu> {
    let number = |folder: &Path| folder.file_name()?.to_str()?.strip_prefix("card")?.parse::<u32>().ok();
    let mut numbered: Vec<_> = folders(&root.join("sys/class/drm")).into_iter().filter_map(|folder| Some((number(&folder)?, folder))).collect();
    numbered.sort();
    numbered.into_iter().filter_map(|(_, folder)| open_card(&folder.join("device"))).collect()
}

fn open_card(device: &Path) -> Option<Gpu> {
    let driver = std::fs::canonicalize(device.join("driver")).ok().and_then(|d| Some(d.file_name()?.to_str()?.to_string())).unwrap_or_default();
    // NVIDIA's own driver tells nothing here.
    if driver == "nvidia" {
        return None;
    }
    let bytes = |name: &str| text(&device.join(name))?.parse::<u64>().ok();
    let maker = MAKERS.iter().find(|(of, _)| *of == driver).map(|(_, maker)| maker.to_string());
    let card = Gpu {
        name: text(&device.join("product_name"))
            .as_deref()
            .and_then(sayable)
            .or_else(|| maker.clone())
            .or_else(|| sayable(&driver))
            .unwrap_or_default(),
        usage: text(&device.join("gpu_busy_percent")).and_then(|t| t.parse::<f64>().ok()).map(|p| p.clamp(0.0, 100.0)),
        temperature: folders(&device.join("hwmon")).iter().find_map(|monitor| sensor(monitor, &["edge", "junction", "gpu", "composite"])),
        memory: bytes("mem_info_vram_used").zip(bytes("mem_info_vram_total").filter(|t| *t > 0)).map(|(used, total)| usage(used, total, total)),
    };
    // A device that is no card of a known maker is one when something is known of it.
    let known = maker.is_some() || card.usage.is_some() || card.temperature.is_some() || card.memory.is_some();
    known.then_some(card)
}

async fn nvidia_smi() -> String {
    let asked = async {
        for program in NVIDIA_SMI {
            let ran = tokio::process::Command::new(program)
                .args(["--query-gpu=name,utilization.gpu,temperature.gpu,memory.used,memory.total", "--format=csv,noheader,nounits"])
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
    tokio::time::timeout(ANSWER, asked).await.unwrap_or_default()
}

/// A line of `nvidia-smi`: the name, percent, degrees Celsius, and the memory used and all of it in MiB.
/// What the card does not tell stands as "[N/A]" or "[Not Supported]".
fn nvidia_card(line: &str) -> Option<Gpu> {
    let mut fields = line.rsplitn(5, ',').map(str::trim);
    let mut number = || Some(fields.next()?.parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 0.0));
    let (total, used, temperature, busy) = (number()?, number()?, number()?, number()?);
    let name = fields.next()?;
    let bytes = |mebibytes: f64| (mebibytes * MEBIBYTE) as u64;
    let memory = used.zip(total.filter(|t| *t > 0.0)).map(|(used, total)| usage(bytes(used), bytes(total), bytes(total)));
    if busy.is_none() && temperature.is_none() && memory.is_none() {
        return None;
    }
    Some(Gpu { name: sayable(name).unwrap_or_else(|| "NVIDIA".into()), usage: busy.map(|b| b.min(100.0)), temperature, memory })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::tests::Files;

    #[test]
    fn the_cards_of_the_open_drivers_are_read_in_the_order_of_their_numbers() {
        let files = Files::new("gpu");
        let card = |n: u32, driver: &str| {
            files.write(&format!("sys/bus/pci/drivers/{driver}/bind"), "");
            files.write(&format!("sys/class/drm/card{n}/device/vendor"), "0x0");
            files.link(&format!("sys/class/drm/card{n}/device/driver"), &format!("sys/bus/pci/drivers/{driver}"));
        };
        card(10, "amdgpu");
        card(2, "i915");
        card(0, "nvidia");
        card(3, "simpledrm");
        files.write("sys/class/drm/card2-eDP-1/status", "connected");
        let amd = "sys/class/drm/card10/device";
        for (name, value) in [
            ("gpu_busy_percent", "12"),
            ("mem_info_vram_used", "1073741824"),
            ("mem_info_vram_total", "4294967296"),
            ("hwmon/hwmon3/temp1_input", "60000"),
            ("hwmon/hwmon3/temp1_label", "junction"),
            ("hwmon/hwmon3/temp2_input", "51000"),
            ("hwmon/hwmon3/temp2_label", "edge"),
        ] {
            files.write(&format!("{amd}/{name}"), value);
        }
        let cards = open_cards(files.root());
        let memory = usage(1 << 30, 4 << 30, 4 << 30);
        assert_eq!(
            cards,
            [
                Gpu { name: "Intel".into(), usage: None, temperature: None, memory: None },
                Gpu { name: "AMD".into(), usage: Some(12.0), temperature: Some(51.0), memory: Some(memory) },
            ]
        );
        files.write(&format!("{amd}/product_name"), "Radeon PRO W7900");
        assert_eq!(open_cards(files.root())[1].name, "Radeon PRO W7900");
    }

    #[test]
    fn a_line_of_nvidias_program_is_read_with_what_the_card_does_not_tell_left_out() {
        let card = nvidia_card("NVIDIA GeForce RTX 5070, 7, 48, 512, 8192").unwrap();
        assert_eq!((card.name.as_str(), card.usage, card.temperature), ("NVIDIA GeForce RTX 5070", Some(7.0), Some(48.0)));
        assert_eq!(card.memory, Some(usage(512 << 20, 8192 << 20, 8192 << 20)));
        let old = nvidia_card("Quadro, the old one, [N/A], 48, [Not Supported], [N/A]").unwrap();
        assert_eq!((old.name.as_str(), old.usage, old.temperature, old.memory), ("Quadro, the old one", None, Some(48.0), None));
        assert_eq!(nvidia_card("NVIDIA-SMI has failed because it couldn't communicate with the NVIDIA driver."), None);
        assert_eq!(nvidia_card("A, [N/A], [N/A], [N/A], [N/A]"), None);
        assert_eq!(nvidia_card(""), None);
    }
}
