//! A picture of the screen in a Wayland session. No program can take one
//! there by itself: the desktop is asked, through its portal
//! (`org.freedesktop.portal.Screenshot`). The first time, the desktop asks
//! the user whether that is allowed, in a window of its own that Auri reads,
//! and remembers the answer. On sway and the like, `grim` takes the picture
//! when it is installed, without a question.
//!
//! The portal leaves the picture as a file, some of them in the user's folder
//! of pictures. It is removed as soon as it was read.

use crate::agent_screen::Picture;
use crate::session_lock::ask as ask_bus;
use auri_ax::Rect;
use futures_util::StreamExt;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::time::Instant;
use zbus::proxy::CacheProperties;
use zbus::{Connection, OwnedVariant, Variant};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
/// How long the desktop may take: it may ask the user, who hears the question first.
const LONGEST: Duration = Duration::from_secs(90);
/// An answer that took longer than this is one the user was asked for.
const USER_ASKED: Duration = Duration::from_millis(1200);
/// How long the window with the question takes to go from the screen.
const QUESTION_GONE: Duration = Duration::from_millis(500);
/// How long `grim` may take.
const PROGRAM: Duration = Duration::from_secs(5);
/// The largest picture read: the bytes of its file, and its pixels.
const MAX_FILE: u64 = 256 << 20;
const MAX_PIXELS: usize = 16_384 * 16_384 / 2;

/// Why there is no picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoPicture {
    /// The user said no, now or before, or the desktop did not let Auri ask.
    Refused,
    Failed,
}

/// The whole desktop as it is now. One picture is taken at a time: while the
/// user is asked for one, another waits, and the desktop asks once.
pub(crate) async fn taken() -> Result<Picture, NoPicture> {
    static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let alone = ONE_AT_A_TIME.lock().await;
    // A task of its own: what nobody waits for any more is still read and removed from the disk.
    let taking = tokio::spawn(async move {
        let _alone = alone;
        take().await
    });
    taking.await.unwrap_or(Err(NoPicture::Failed))
}

async fn take() -> Result<Picture, NoPicture> {
    if std::env::var_os("SWAYSOCK").is_some() || std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        if let Some(picture) = grim().await {
            return Ok(picture);
        }
    }
    // A connection for each time: the portal keeps who is behind one.
    let connect = async || {
        Connection::session().await.map_err(|e| {
            tracing::warn!(error = %e, "no session bus to ask for a picture of the screen");
            NoPicture::Failed
        })
    };
    let (bus, asked) = (connect().await?, Instant::now());
    let picture = of_the_portal(&bus).await;
    // Refused before anybody could answer.
    if picture == Err(NoPicture::Refused) && asked.elapsed() < USER_ASKED && as_a_part_of_the_session(&bus).await {
        return of_the_portal(&connect().await?).await;
    }
    picture
}

/// GNOME lets a program that was started from its menu ask the user only
/// while it has the focus, which Auri never has, and lets the services of
/// the session ask at any time. So Auri goes from the unit of a program that
/// was started into one beside the session's services, where an Auri that
/// starts with the session is from the first. False when it is not in the
/// unit of a program, or stays there.
async fn as_a_part_of_the_session(bus: &Connection) -> bool {
    let of_a_program = || std::fs::read_to_string("/proc/self/cgroup").is_ok_and(|unit| of_a_program(&unit));
    if !of_a_program() {
        return false;
    }
    let pid = std::process::id();
    let properties: Vec<(&str, Variant<'_>)> =
        vec![("Description", Variant::from("Auri")), ("Slice", Variant::from("session.slice")), ("PIDs", Variant::from(vec![pid]))];
    let others: Vec<(&str, Vec<(&str, Variant<'_>)>)> = Vec::new();
    let unit = format!("auri-{pid}.scope");
    let (systemd, path, manager) = ("org.freedesktop.systemd1", "/org/freedesktop/systemd1", "org.freedesktop.systemd1.Manager");
    let what = (unit.as_str(), "fail", properties, others);
    if let Err(e) = ask_bus::<_, zbus::OwnedObjectPath>(bus, systemd, path, manager, "StartTransientUnit", &what).await {
        tracing::info!(error = %e, "Auri stays in the unit it was started in");
        return false;
    }
    for _ in 0..50 {
        if !of_a_program() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    false
}

/// Whether a line of `/proc/PID/cgroup` names the unit a desktop makes for a program it starts.
fn of_a_program(cgroup: &str) -> bool {
    cgroup
        .lines()
        .filter_map(|line| line.rsplit('/').next())
        .any(|unit| unit.starts_with("app-") && (unit.ends_with(".scope") || unit.ends_with(".service")))
}

async fn of_the_portal(bus: &Connection) -> Result<Picture, NoPicture> {
    let asked = Instant::now();
    let picture = ask(bus).await?;
    if asked.elapsed() < USER_ASKED {
        return Ok(picture);
    }
    // The desktop asked the user: its window may still be on the picture.
    tokio::time::sleep(QUESTION_GONE).await;
    ask(bus).await
}

/// Ask the portal once.
async fn ask(bus: &Connection) -> Result<Picture, NoPicture> {
    let uri = match tokio::time::timeout(LONGEST, screenshot(bus)).await {
        Ok(Ok(Some(uri))) => uri,
        Ok(Ok(None)) => return Err(NoPicture::Refused),
        Ok(Err(e)) => {
            tracing::warn!(error = %e, "the desktop could not be asked for a picture of the screen");
            return Err(NoPicture::Failed);
        }
        Err(_) => return Err(NoPicture::Failed),
    };
    let read = tokio::task::spawn_blocking(move || {
        let path = file_of(&uri)?;
        let bytes = bytes_of(&path);
        if let Err(e) = std::fs::remove_file(&path) {
            tracing::warn!(error = %e, "the picture the desktop left could not be removed");
        }
        decoded(&bytes?)
    });
    read.await.ok().flatten().ok_or(NoPicture::Failed)
}

/// Where the portal left the picture; `None` when it was refused.
async fn screenshot(bus: &Connection) -> zbus::Result<Option<String>> {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    let token = format!("auri{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let name = bus.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    let service = |path: String, interface: &'static str| async move {
        zbus::proxy::Builder::<zbus::Proxy<'_>>::new(bus)
            .destination(PORTAL)
            .path(path)
            .interface(interface)
            .cache_properties(CacheProperties::No)
            .build()
            .await
    };
    // Listened to before it is asked: the answer may come first.
    let request = service(format!("{PORTAL_PATH}/request/{name}/{token}"), "org.freedesktop.portal.Request").await?;
    let mut answers = request.receive_signal("Response").await?;
    let portal = service(PORTAL_PATH.to_string(), "org.freedesktop.portal.Screenshot").await?;
    let options: HashMap<&str, Variant<'_>> =
        HashMap::from([("handle_token", Variant::from(token.as_str())), ("interactive", Variant::from(false)), ("modal", Variant::from(false))]);
    portal.call_method("Screenshot", &("", options)).await?;
    let Some(answer) = answers.next().await else { return Ok(None) };
    let (outcome, mut results) = answer.body().deserialize::<(u32, HashMap<String, OwnedVariant>)>()?;
    if outcome != 0 {
        tracing::info!(outcome, "the desktop gave no picture of the screen");
        return Ok(None);
    }
    Ok(results.remove("uri").and_then(|uri| String::try_from(uri).ok()))
}

/// The file a `file:` address leads to.
fn file_of(uri: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let path = uri.strip_prefix("file://")?;
    let bytes = path.as_bytes();
    let mut plain = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let coded = (bytes[at] == b'%').then(|| path.get(at + 1..at + 3).and_then(|hex| u8::from_str_radix(hex, 16).ok())).flatten();
        plain.push(coded.unwrap_or(bytes[at]));
        at += if coded.is_some() { 3 } else { 1 };
    }
    let path = PathBuf::from(std::ffi::OsString::from_vec(plain));
    path.is_absolute().then_some(path)
}

fn bytes_of(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(MAX_FILE).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// The picture of a PNG file, without what is transparent in it.
fn decoded(file: &[u8]) -> Option<Picture> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let size = reader.output_buffer_size().filter(|size| *size <= MAX_PIXELS * 4)?;
    let mut data = vec![0; size];
    let info = reader.next_frame(&mut data).ok()?;
    data.truncate(info.buffer_size());
    let rgb = match info.color_type {
        png::ColorType::Rgb => data,
        png::ColorType::Rgba => data.as_chunks::<4>().0.iter().flat_map(|[r, g, b, _]| [*r, *g, *b]).collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|v| [*v; 3]).collect(),
        png::ColorType::GrayscaleAlpha => data.as_chunks::<2>().0.iter().flat_map(|[v, _]| [*v; 3]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some(Picture { rgb, width: info.width, height: info.height })
}

/// The desktop as `grim` takes it; `None` without the program.
async fn grim() -> Option<Picture> {
    let run = tokio::process::Command::new("grim").args(["-l", "1", "-"]).stdin(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true).output();
    let out = tokio::time::timeout(PROGRAM, run).await.ok()?.ok().filter(|out| out.status.success())?;
    tokio::task::spawn_blocking(move || decoded(&out.stdout)).await.ok().flatten()
}

/// The part `area` of the picture of a desktop of the size `desktop`: what of
/// it is on the desktop, where that is, and how many pixels one of the
/// desktop's places has.
pub(crate) fn part(picture: &Picture, desktop: (i32, i32), area: Rect) -> Option<(Picture, Rect, f64)> {
    let (left, top) = (area.x.max(0), area.y.max(0));
    let (right, bottom) = (area.x.saturating_add(area.width).min(desktop.0), area.y.saturating_add(area.height).min(desktop.1));
    let place = Rect::new(left, top, right.saturating_sub(left), bottom.saturating_sub(top));
    if !place.has_area() || picture.width == 0 {
        return None;
    }
    let density = f64::from(picture.width) / f64::from(desktop.0);
    let pixel = |at: i32, most: u32| ((f64::from(at) * density).round() as usize).min(most as usize);
    let (x0, x1) = (pixel(left, picture.width), pixel(right, picture.width));
    let (y0, y1) = (pixel(top, picture.height), pixel(bottom, picture.height));
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let row = picture.width as usize * 3;
    let rgb = (y0..y1).flat_map(|y| picture.rgb[y * row + x0 * 3..y * row + x1 * 3].iter().copied()).collect();
    Some((Picture { rgb, width: (x1 - x0) as u32, height: (y1 - y0) as u32 }, place, density))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::private_bus::PrivateBus;
    use std::sync::{Arc, Mutex};

    /// Two by two pixels: red, green, blue, white.
    const COLOURS: [u8; 12] = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255];

    fn png_file(rgb: &[u8], width: u32, height: u32) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.write_header().unwrap().write_image_data(rgb).unwrap();
        file
    }

    /// A portal that leaves a picture, or refuses.
    struct Portal {
        dir: PathBuf,
        refuses: bool,
        asked: Arc<Mutex<u32>>,
    }

    #[zbus::interface(name = "org.freedesktop.portal.Screenshot")]
    impl Portal {
        async fn screenshot(
            &self,
            _parent: String,
            options: HashMap<String, OwnedVariant>,
            #[zbus(header)] header: zbus::message::Header<'_>,
            #[zbus(connection)] bus: &Connection,
        ) -> zbus::OwnedObjectPath {
            *self.asked.lock().unwrap() += 1;
            let token = String::try_from(options["handle_token"].try_clone().unwrap()).unwrap();
            assert!(!bool::try_from(options["interactive"].try_clone().unwrap()).unwrap());
            let to = header.sender().unwrap().to_owned();
            let path = format!("{PORTAL_PATH}/request/{}/{token}", to.trim_start_matches(':').replace('.', "_"));
            let mut results: HashMap<&str, Variant<'_>> = HashMap::new();
            let file = self.dir.join("a shot.png");
            if !self.refuses {
                std::fs::write(&file, png_file(&COLOURS, 2, 2)).unwrap();
                results.insert("uri", Variant::from(format!("file://{}/a%20shot.png", self.dir.display())));
            }
            let outcome = u32::from(self.refuses) * 2;
            bus.emit_signal(Some(to), path.as_str(), "org.freedesktop.portal.Request", "Response", &(outcome, results)).await.unwrap();
            zbus::OwnedObjectPath::try_from(path).unwrap()
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_picture_the_desktop_leaves_is_read_and_removed_and_a_refusal_is_told_from_a_failure() {
        for refuses in [false, true] {
            let Some(daemon) = PrivateBus::start("picture") else { return };
            let dir = std::env::temp_dir().join(format!("auri-picture-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let (service, bus, asked) = (daemon.connect().await, daemon.connect().await, Arc::new(Mutex::new(0)));
            assert_eq!(of_the_portal(&bus).await, Err(NoPicture::Failed), "no portal at all");
            service.object_server().at(PORTAL_PATH, Portal { dir: dir.clone(), refuses, asked: asked.clone() }).await.unwrap();
            service.request_name(PORTAL).await.unwrap();
            let taken = of_the_portal(&bus).await;
            if refuses {
                assert_eq!(taken, Err(NoPicture::Refused));
            } else {
                assert_eq!(taken, Ok(Picture { rgb: COLOURS.to_vec(), width: 2, height: 2 }));
            }
            assert_eq!(*asked.lock().unwrap(), 1);
            assert!(!dir.join("a shot.png").exists(), "nothing of the screen stays on the disk");
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn the_part_of_a_desktop_drawn_twice_as_large_is_cut_at_its_pixels() {
        // Four places by one, each two by two pixels: their column is their colour.
        let row: Vec<u8> = (0u8..8).flat_map(|x| [x / 2; 3]).collect();
        let picture = Picture { rgb: [row.clone(), row].concat(), width: 8, height: 2 };
        let (cut, place, density) = part(&picture, (4, 1), Rect::new(1, 0, 2, 1)).unwrap();
        assert_eq!((cut.width, cut.height, place, density), (4, 2, Rect::new(1, 0, 2, 1), 2.0));
        assert_eq!(cut.rgb[..12], [1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2]);
        // What lies outside is left out, and what is wholly outside is nothing.
        assert_eq!(part(&picture, (4, 1), Rect::new(-5, -5, 7, 20)).unwrap().1, Rect::new(0, 0, 2, 1));
        assert!(part(&picture, (4, 1), Rect::new(4, 0, 2, 1)).is_none());
    }

    #[test]
    fn the_unit_of_a_program_the_desktop_started_is_told_from_a_service() {
        assert!(of_a_program("0::/user.slice/user-1000.slice/user@1000.service/app.slice/app-gnome-auri-4711.scope\n"));
        assert!(of_a_program("0::/user.slice/user-1000.slice/user@1000.service/app.slice/app-auri@autostart.service\n"));
        assert!(!of_a_program("0::/user.slice/user-1000.slice/user@1000.service/session.slice/auri.service\n"));
        assert!(!of_a_program("0::/user.slice/user-1000.slice/session-2.scope\n"));
    }

    #[test]
    fn a_file_address_is_a_path_and_nothing_else_is() {
        assert_eq!(file_of("file:///home/a/G%C3%B6r%20100%.png"), Some(PathBuf::from("/home/a/Gör 100%.png")));
        assert_eq!(file_of("https://example.org/x.png"), None);
        assert_eq!(file_of("file://relative.png"), None);
    }
}
