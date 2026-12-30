//! What a Wayland desktop other than GNOME Shell tells of the window in
//! front and of its size, and the pointer of the key helper.
//!
//! GNOME Shell tells both on the accessibility bus (`auri-atspi`,
//! `wayland.rs`). KWin runs a script that Auri hands it, which answers over
//! the session bus. sway is asked by its own program, `swaymsg`.
//! Elsewhere nothing tells, and Auri uses no places on the screen.

use crate::keyboard::Keyboard;
use crate::kwin_script::INTERFACE;
use auri_atspi::WaylandDesktop;
use auri_ax::{PointerAction, PointerButton, Rect};
use auri_input::helper::{Button, Direction, Pointer, PointerAct, PointerRefused};
use futures_util::future::BoxFuture;
use serde_json::Value;
use std::process::Stdio;
use std::time::Duration;
use zbus::Connection;

/// How long a desktop may take to say where its window is.
const ANSWER: Duration = Duration::from_millis(700);
/// How long a script stays in KWin at most when KWin does not answer in time.
const TIDIED: Duration = Duration::from_secs(20);

/// Who is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    KWin,
    Sway,
    Nobody,
}

/// What a desktop said of itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Told {
    front: Option<Rect>,
    size: Option<(i32, i32)>,
}

/// The desktop of the session, and the pointer there.
pub(crate) struct Desktop {
    asked: Asked,
    hand: Hand,
}

/// The pointer of the key helper. What is asked of it is answered within a bounded time.
pub(crate) struct Hand(pub Option<Keyboard>);

impl Hand {
    fn pointer(&self) -> Option<Pointer> {
        self.0.as_ref()?.pointer()
    }

    /// Do `act` where waiting for the helper keeps nothing else.
    fn does(&self, act: impl FnOnce(&Pointer) -> Result<(), PointerRefused> + Send + 'static) -> BoxFuture<'static, bool> {
        let Some(pointer) = self.pointer() else { return Box::pin(async { false }) };
        Box::pin(async move {
            let done = tokio::task::spawn_blocking(move || act(&pointer)).await;
            match done {
                Ok(Ok(())) => true,
                Ok(Err(e)) => {
                    tracing::info!(error = %e, "nothing was done with the pointer");
                    false
                }
                Err(_) => false,
            }
        })
    }
}

/// What the helper is asked to do for `button`.
fn act_of(button: PointerButton) -> PointerAct {
    match button {
        PointerButton::LeftDown => PointerAct::Press(Button::Left),
        PointerButton::LeftUp => PointerAct::Release(Button::Left),
        PointerButton::RightDown => PointerAct::Press(Button::Right),
        PointerButton::RightUp => PointerAct::Release(Button::Right),
        PointerButton::WheelUp => PointerAct::Wheel(Direction::Up),
        PointerButton::WheelDown => PointerAct::Wheel(Direction::Down),
        PointerButton::WheelLeft => PointerAct::Wheel(Direction::Left),
        PointerButton::WheelRight => PointerAct::Wheel(Direction::Right),
    }
}

impl Desktop {
    pub fn new(desktop: crate::session::Desktop, hand: Hand) -> Desktop {
        let asked = match desktop {
            crate::session::Desktop::Kde => Asked::KWin,
            _ if std::env::var_os("SWAYSOCK").is_some() => Asked::Sway,
            _ => Asked::Nobody,
        };
        Desktop { asked, hand }
    }

    async fn told(&self) -> Option<Told> {
        let asking = async {
            match self.asked {
                // A task of its own: it takes its script out of KWin also when nobody waits any more.
                Asked::KWin => tokio::spawn(tokio::time::timeout(TIDIED, async {
                    kwin(&Connection::session().await.ok()?, &crate::kwin_script::folder()?).await
                }))
                .await
                .ok()?
                .ok()?,
                Asked::Sway => {
                    let (tree, outputs) = tokio::join!(swaymsg("get_tree"), swaymsg("get_outputs"));
                    Some(Told { front: tree.as_ref().and_then(sway_front), size: outputs.as_ref().and_then(sway_size) })
                }
                Asked::Nobody => None,
            }
        };
        tokio::time::timeout(ANSWER, asking).await.ok().flatten()
    }
}

impl WaylandDesktop for Desktop {
    fn front(&self) -> BoxFuture<'_, Option<Rect>> {
        Box::pin(async { self.told().await?.front })
    }

    fn size(&self) -> BoxFuture<'_, Option<(i32, i32)>> {
        Box::pin(async { self.told().await?.size })
    }

    fn has_pointer(&self) -> bool {
        self.hand.pointer().is_some()
    }

    fn point(&self, x: u16, y: u16, action: PointerAction) -> BoxFuture<'_, bool> {
        self.hand.does(move |pointer| {
            pointer.act(PointerAct::MoveTo { x, y })?;
            match action {
                PointerAction::Move => Ok(()),
                PointerAction::LeftClick => pointer.act(PointerAct::Click(Button::Left)),
                PointerAction::RightClick => pointer.act(PointerAct::Click(Button::Right)),
            }
        })
    }

    fn press(&self, button: PointerButton) -> BoxFuture<'_, bool> {
        self.hand.does(move |pointer| pointer.act(act_of(button)))
    }
}

/// A whole number of a rectangle of JSON.
pub(crate) fn number(of: &Value, name: &str) -> Option<i32> {
    of.get(name)?.as_f64().map(|v| v.round() as i32)
}

pub(crate) fn rect(of: &Value) -> Option<Rect> {
    Some(Rect::new(number(of, "x")?, number(of, "y")?, number(of, "width")?, number(of, "height")?)).filter(Rect::has_area)
}

/// What `swaymsg` prints for `question`.
async fn swaymsg(question: &str) -> Option<Value> {
    let run = tokio::process::Command::new("swaymsg")
        .args(["--raw", "--type", question])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    serde_json::from_slice(&run.await.ok().filter(|out| out.status.success())?.stdout).ok()
}

/// What the program of a window in the tree of sway draws.
pub(crate) fn sway_area(window: &Value) -> Option<Rect> {
    let (outer, inner) = (rect(window.get("rect")?)?, window.get("window_rect").and_then(rect));
    Some(inner.map_or(outer, |inner| Rect::new(outer.x + inner.x, outer.y + inner.y, inner.width, inner.height)))
}

/// The window with the focus in the tree of sway: what its program draws of it.
fn sway_front(tree: &Value) -> Option<Rect> {
    let inside = |list: &str| tree.get(list).and_then(Value::as_array).into_iter().flatten().find_map(sway_front);
    let own = || {
        // A workspace has the focus when it has no window: none is in front.
        tree.get("pid")?;
        tree.get("focused")?.as_bool()?.then_some(())?;
        sway_area(tree)
    };
    inside("nodes").or_else(|| inside("floating_nodes")).or_else(own)
}

/// The size of the desktop: the corner of its last screen. The first starts at 0, 0.
fn sway_size(outputs: &Value) -> Option<(i32, i32)> {
    let screens: Vec<Rect> = outputs.as_array()?.iter().filter_map(|o| rect(o.get("rect")?)).collect();
    if screens.iter().any(|s| s.x < 0 || s.y < 0) {
        return None;
    }
    Some((screens.iter().map(|s| s.x + s.width).max()?, screens.iter().map(|s| s.y + s.height).max()?))
}

/// What the script reads in KWin 5 and 6, and where it sends it.
fn kwin_script(to: &str, at: &str) -> String {
    format!(
        r#"(function () {{
    const window = workspace.activeWindow !== undefined ? workspace.activeWindow : workspace.activeClient;
    const place = window ? window.clientGeometry || window.geometry : null;
    const size = workspace.virtualScreenSize;
    const front = place ? {{ x: place.x, y: place.y, width: place.width, height: place.height }} : null;
    const told = {{ front: front, size: {{ width: size.width, height: size.height }} }};
    callDBus("{to}", "{at}", "{INTERFACE}", "Told", JSON.stringify(told));
}})();
"#
    )
}

/// What the script said.
fn kwin_told(said: &str) -> Option<Told> {
    let said: Value = serde_json::from_str(said).ok()?;
    let size = said.get("size").and_then(|size| Some((number(size, "width")?, number(size, "height")?))).filter(|(w, h)| *w > 0 && *h > 0);
    Some(Told { front: said.get("front").and_then(rect), size })
}

/// Ask KWin through a script, in `folder`, that is there for this one question.
async fn kwin(bus: &Connection, folder: &std::path::Path) -> Option<Told> {
    kwin_told(&crate::kwin_script::ask(bus, folder, "front", ANSWER / 2, kwin_script).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_window_in_front_on_sway_is_what_its_program_draws_of_the_focused_one() {
        let window = |focused: bool, x: i32| json!({ "pid": 5, "focused": focused, "rect": { "x": x, "y": 30, "width": 640, "height": 770 }, "window_rect": { "x": 2, "y": 0, "width": 636, "height": 768 }, "nodes": [], "floating_nodes": [] });
        let tree = |inside: Value| json!({ "focused": false, "nodes": [{ "focused": false, "nodes": [inside], "floating_nodes": [] }] });
        assert_eq!(sway_front(&tree(json!({ "nodes": [window(false, 0), window(true, 640)] }))), Some(Rect::new(642, 30, 636, 768)));
        assert_eq!(sway_front(&tree(json!({ "nodes": [], "floating_nodes": [window(true, 100)] }))), Some(Rect::new(102, 30, 636, 768)));
        // An empty workspace with the focus is no window.
        assert_eq!(sway_front(&tree(json!({ "focused": true, "rect": { "x": 0, "y": 0, "width": 1280, "height": 800 }, "nodes": [] }))), None);
    }

    #[test]
    fn the_desktop_is_as_large_as_all_its_screens() {
        let screen = |x, y, width, height| json!({ "rect": { "x": x, "y": y, "width": width, "height": height } });
        assert_eq!(sway_size(&json!([screen(0, 0, 1920, 1080), screen(1920, 200, 1280, 1024)])), Some((3200, 1224)));
        assert_eq!(sway_size(&json!([])), None);
        // Counted from elsewhere: a part of the desktop would be another place.
        assert_eq!(sway_size(&json!([screen(-1280, 0, 1280, 800), screen(0, 0, 1280, 800)])), None);
    }

    #[test]
    fn what_the_script_in_kwin_says_is_read_with_a_window_and_without_one() {
        let told = kwin_told(r#"{"front":{"x":10.4,"y":37,"width":640,"height":480},"size":{"width":1280,"height":800}}"#);
        assert_eq!(told, Some(Told { front: Some(Rect::new(10, 37, 640, 480)), size: Some((1280, 800)) }));
        assert_eq!(kwin_told(r#"{"front":null,"size":{"width":1280,"height":800}}"#).unwrap().front, None);
        assert_eq!(kwin_told("undefined"), None);
        assert!(kwin_script(":1.5", "/org/auri/Windows/3").contains(r#"callDBus(":1.5", "/org/auri/Windows/3", "org.auri.Windows", "Told""#));
    }
}
