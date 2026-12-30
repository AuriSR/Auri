//! The pointer on sway.
//!
//! A program that records a screen is told where the pointer is on it, so that
//! it can draw it. Auri asks for that alone (`ext-image-copy-capture-v1`,
//! the session of a cursor) and never takes a picture. Which window is there
//! is read from the tree sway gives over its socket.

use crate::compositor::{hears_of_screens, turn, Screens};
use crate::wayland_desktop::{rect, sway_area};
use crate::x11_pointer::MOVE_INTERVAL;
use auri_ax::ScreenWindow;
use auri_core::PointerNews;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::oneshot;
use wayland_client::protocol::{wl_pointer, wl_registry, wl_seat};
use wayland_client::{delegate_noop, Connection, Dispatch, EventQueue, QueueHandle, WEnum};
use wayland_protocols::ext::image_capture_source::v1::client::ext_image_capture_source_v1::ExtImageCaptureSourceV1;
use wayland_protocols::ext::image_capture_source::v1::client::ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1;
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_cursor_session_v1::{
    self as cursor, ExtImageCopyCaptureCursorSessionV1,
};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1;

/// How long sway may take for an answer on its socket.
const ANSWER: Duration = Duration::from_millis(500);
/// How long its windows are taken to stay as they are.
const STAYS: Duration = Duration::from_millis(300);
/// The longest answer that is read.
const MOST: u32 = 16 << 20;
/// The kinds of question.
const GET_OUTPUTS: u32 = 3;
const GET_TREE: u32 = 4;
/// How often it is looked whether anyone listens still.
const LOOK: Duration = Duration::from_secs(5);

/// Ask sway over its socket.
fn ask(socket: &Path, question: u32) -> std::io::Result<Value> {
    const MAGIC: &[u8] = b"i3-ipc";
    let mut sway = UnixStream::connect(socket)?;
    sway.set_read_timeout(Some(ANSWER))?;
    sway.set_write_timeout(Some(ANSWER))?;
    let head = [MAGIC, &0u32.to_ne_bytes(), &question.to_ne_bytes()].concat();
    sway.write_all(&head)?;
    let mut head = [0; 14];
    sway.read_exact(&mut head)?;
    let length = u32::from_ne_bytes([head[6], head[7], head[8], head[9]]);
    if !head.starts_with(MAGIC) || length > MOST {
        return Err(std::io::Error::other("no answer of sway"));
    }
    let mut said = vec![0; length as usize];
    sway.read_exact(&mut said)?;
    serde_json::from_slice(&said).map_err(std::io::Error::other)
}

/// The windows that are seen, the uppermost first: one that fills its screen, those that float, the others.
fn windows(tree: &Value) -> Vec<ScreenWindow> {
    fn gather(node: &Value, floats: bool, found: &mut Vec<(u8, ScreenWindow)>) {
        let list = |name: &str| node.get(name).and_then(Value::as_array).into_iter().flatten();
        let seen = node.get("visible").and_then(Value::as_bool) == Some(true);
        if let (true, Some(pid), Some(area)) = (seen, node.get("pid").and_then(Value::as_u64), sway_area(node)) {
            let fills = node.get("fullscreen_mode").and_then(Value::as_u64).is_some_and(|mode| mode > 0);
            let window = ScreenWindow {
                id: node.get("id").and_then(Value::as_u64).unwrap_or(0) as u32,
                pid: u32::try_from(pid).ok(),
                title: node.get("name").and_then(Value::as_str).unwrap_or_default().into(),
                area,
                of: None,
            };
            found.push((if fills { 2 } else { u8::from(floats) }, window));
        }
        list("nodes").for_each(|node| gather(node, floats, found));
        list("floating_nodes").for_each(|node| gather(node, true, found));
    }
    let mut found = Vec::new();
    gather(tree, false, &mut found);
    // The last of those that float is above the others.
    found.reverse();
    found.sort_by_key(|(height, _)| std::cmp::Reverse(*height));
    found.into_iter().map(|(_, window)| window).collect()
}

/// Where a program draws above the windows (a bar, a launcher), apart from Auri itself.
fn above(outputs: &Value) -> Vec<auri_ax::Rect> {
    let mut found = Vec::new();
    for output in outputs.as_array().into_iter().flatten() {
        let Some(place) = output.get("rect").and_then(rect) else { continue };
        for surface in output.get("layer_shell_surfaces").and_then(Value::as_array).into_iter().flatten() {
            let word = |name: &str| surface.get(name).and_then(Value::as_str).unwrap_or_default();
            if matches!(word("layer"), "top" | "overlay") && !word("namespace").starts_with(super::wayland_overlay::NAMESPACE) {
                let area = surface.get("extent").and_then(rect);
                found.extend(area.map(|area| auri_ax::Rect::new(place.x + area.x, place.y + area.y, area.width, area.height)));
            }
        }
    }
    found
}

/// What is told of the pointer on each screen.
struct Listener {
    screens: Screens,
    seat: Option<wl_seat::WlSeat>,
    pointer: Option<wl_pointer::WlPointer>,
    sources: Option<ExtOutputImageCaptureSourceManagerV1>,
    captures: Option<ExtImageCopyCaptureManagerV1>,
    cursors: BTreeMap<u32, ExtImageCopyCaptureCursorSessionV1>,
    /// Where the pointer was last on each screen, in its pixels.
    places: BTreeMap<u32, (i32, i32)>,
    on: Option<u32>,
    moved: bool,
}

impl Listener {
    /// Ask of every screen where the pointer is on it.
    fn listen(&mut self, queue: &QueueHandle<Self>) {
        let (Some(pointer), Some(sources), Some(captures)) = (&self.pointer, &self.sources, &self.captures) else { return };
        for (name, screen) in &self.screens.all {
            self.cursors.entry(*name).or_insert_with(|| {
                let source = sources.create_source(&screen.output, queue, ());
                let cursor = captures.create_pointer_cursor_session(&source, pointer, queue, *name);
                source.destroy();
                cursor
            });
        }
    }

    fn deaf(&mut self) {
        std::mem::take(&mut self.cursors).into_values().for_each(|cursor| cursor.destroy());
        self.places.clear();
        self.on = None;
    }

    /// Where the pointer is on the desktop.
    fn place(&self) -> Option<(i32, i32)> {
        let on = self.on?;
        let (x, y) = *self.places.get(&on)?;
        self.screens.all.get(&on)?.place_of(x, y)
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for Listener {
    fn event(state: &mut Self, registry: &wl_registry::WlRegistry, event: wl_registry::Event, (): &(), _: &Connection, queue: &QueueHandle<Self>) {
        match event {
            wl_registry::Event::Global { name, interface, version } => {
                state.screens.global(registry, (name, &interface, version), queue);
                match interface.as_str() {
                    "wl_seat" if state.seat.is_none() => state.seat = Some(registry.bind(name, version.min(5), queue, ())),
                    "ext_output_image_capture_source_manager_v1" => state.sources = Some(registry.bind(name, 1, queue, ())),
                    "ext_image_copy_capture_manager_v1" => state.captures = Some(registry.bind(name, 1, queue, ())),
                    _ => {}
                }
                state.listen(queue);
            }
            wl_registry::Event::GlobalRemove { name } => {
                state.screens.gone(name);
                state.places.remove(&name);
                state.on = state.on.filter(|on| *on != name);
                if let Some(cursor) = state.cursors.remove(&name) {
                    cursor.destroy();
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Listener {
    fn event(state: &mut Self, seat: &wl_seat::WlSeat, event: wl_seat::Event, (): &(), _: &Connection, queue: &QueueHandle<Self>) {
        let wl_seat::Event::Capabilities { capabilities: WEnum::Value(can) } = event else { return };
        if !can.contains(wl_seat::Capability::Pointer) {
            // Unplugged: the one that is plugged in next is asked for anew.
            state.deaf();
            state.pointer = None;
        } else if state.pointer.is_none() {
            state.pointer = Some(seat.get_pointer(queue, ()));
            state.listen(queue);
        }
    }
}

impl Dispatch<ExtImageCopyCaptureCursorSessionV1, u32> for Listener {
    fn event(state: &mut Self, _: &ExtImageCopyCaptureCursorSessionV1, event: cursor::Event, name: &u32, _: &Connection, _: &QueueHandle<Self>) {
        match event {
            cursor::Event::Enter => state.on = Some(*name),
            cursor::Event::Leave if state.on == Some(*name) => state.on = None,
            cursor::Event::Position { x, y } => {
                state.places.insert(*name, (x, y));
            }
            _ => return,
        }
        state.moved = true;
    }
}

hears_of_screens!(Listener);
delegate_noop!(Listener: ignore wl_pointer::WlPointer);
delegate_noop!(Listener: ExtOutputImageCaptureSourceManagerV1);
delegate_noop!(Listener: ExtImageCaptureSourceV1);
delegate_noop!(Listener: ExtImageCopyCaptureManagerV1);

/// Follow the pointer. `None` when this sway does not tell of it.
pub(crate) async fn follow(socket: PathBuf, tell: UnboundedSender<PointerNews>) -> Option<()> {
    let (ready, is_ready) = oneshot::channel();
    let thread = std::thread::Builder::new().name("auri-pointer".into());
    thread.spawn(move || run(&socket, ready, &tell)).ok()?;
    is_ready.await.ok()
}

/// Until the compositor ends, or nobody listens. `ready` is let go of when it cannot tell of the pointer.
fn run(socket: &Path, ready: oneshot::Sender<()>, tell: &UnboundedSender<PointerNews>) {
    let Ok(connection) = Connection::connect_to_env() else { return };
    let mut queue: EventQueue<Listener> = connection.new_event_queue();
    connection.display().get_registry(&queue.handle(), ());
    let mut listener = Listener {
        screens: Screens::default(),
        seat: None,
        pointer: None,
        sources: None,
        captures: None,
        cursors: BTreeMap::new(),
        places: BTreeMap::new(),
        on: None,
        moved: false,
    };
    if queue.roundtrip(&mut listener).is_err() || listener.sources.is_none() || listener.captures.is_none() || ask(socket, GET_TREE).is_err() {
        return;
    }
    let _ = ready.send(());
    let mut shown: Option<(Instant, Vec<ScreenWindow>, Vec<auri_ax::Rect>)> = None;
    let (mut told, mut last) = (Instant::now(), None);
    while !tell.is_closed() {
        let wait = if listener.moved { MOVE_INTERVAL.saturating_sub(told.elapsed()) } else { LOOK };
        if !wait.is_zero() {
            if let Err(why) = turn(&mut queue, &mut listener, None, Some(wait)) {
                return tracing::info!("the pointer is no longer followed: {why}");
            }
        }
        if !listener.moved || told.elapsed() < MOVE_INTERVAL {
            continue;
        }
        (listener.moved, told) = (false, Instant::now());
        let Some((x, y)) = listener.place().filter(|place| last != Some(*place)) else { continue };
        if shown.as_ref().is_none_or(|(asked, ..)| asked.elapsed() >= STAYS) {
            let Ok(tree) = ask(socket, GET_TREE) else { continue };
            let bars = ask(socket, GET_OUTPUTS).map(|outputs| above(&outputs)).unwrap_or_default();
            shown = Some((Instant::now(), windows(&tree), bars));
        }
        let window = shown.as_ref().filter(|(.., bars)| !bars.iter().any(|bar| bar.contains(x, y)));
        let window = window.and_then(|(_, windows, _)| windows.iter().find(|w| w.area.contains(x, y)).cloned());
        let news = PointerNews::Moved { x, y, window, injected: false, at: told };
        let _ = tell.send(if last.is_none() { PointerNews::Rests(Box::new(news)) } else { news });
        last = Some((x, y));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use auri_ax::Rect;
    use serde_json::json;

    #[test]
    fn the_window_under_the_pointer_is_the_uppermost_that_is_seen() {
        let view = |id: u32, name: &str, x: i32, visible: bool, fills: u32| {
            json!({ "id": id, "pid": 40 + id, "name": name, "visible": visible, "fullscreen_mode": fills, "nodes": [], "floating_nodes": [],
                "rect": { "x": x, "y": 30, "width": 640, "height": 770 }, "window_rect": { "x": 2, "y": 2, "width": 636, "height": 766 } })
        };
        let desk = |tiled: Value, floating: Value| json!({ "nodes": [{ "name": "1", "nodes": tiled, "floating_nodes": floating }] });
        let names = |tree: Value| windows(&tree).into_iter().map(|w| w.title).collect::<Vec<_>>();
        let tree = desk(
            json!([view(1, "left", 0, true, 0), view(2, "behind a tab", 0, false, 0)]),
            json!([view(3, "low", 100, true, 0), view(4, "high", 200, true, 0)]),
        );
        assert_eq!(names(tree.clone()), ["high", "low", "left"]);
        let left = windows(&tree).pop().unwrap();
        assert_eq!((left.id, left.pid, left.area), (1, Some(41), Rect::new(2, 32, 636, 766)));
        assert_eq!(names(desk(json!([view(1, "all of it", 0, true, 1)]), json!([view(3, "floats", 100, true, 0)]))), ["all of it", "floats"]);
    }

    #[test]
    fn a_bar_or_a_launcher_is_above_the_windows_and_what_auri_draws_is_not() {
        let surface = |namespace: &str, layer: &str| json!({ "namespace": namespace, "layer": layer, "extent": { "x": 0, "y": 0, "width": 1280, "height": 30 } });
        let outputs = json!([{ "rect": { "x": 1280, "y": 0, "width": 1280, "height": 800 },
            "layer_shell_surfaces": [surface("waybar", "top"), surface("wallpaper", "background"), surface("auri-highlight", "overlay")] }]);
        assert_eq!(above(&outputs), [Rect::new(1280, 0, 1280, 30)]);
    }

    #[test]
    fn sway_is_asked_over_its_socket() {
        let path = std::env::temp_dir().join(format!("auri-sway-{}", std::process::id()));
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let sway = std::thread::spawn(move || {
            let (mut asked, _) = listener.accept().unwrap();
            let mut head = [0; 14];
            asked.read_exact(&mut head).unwrap();
            let said = br#"{"id":1}"#;
            asked.write_all(&[b"i3-ipc".as_slice(), &8u32.to_ne_bytes(), &GET_TREE.to_ne_bytes(), said].concat()).unwrap();
            head
        });
        let answer = ask(&path, GET_TREE);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(answer.unwrap(), json!({ "id": 1 }));
        assert_eq!(sway.join().unwrap()[10..], GET_TREE.to_ne_bytes());
    }
}
