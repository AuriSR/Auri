//! The pointer in a Wayland session, for NVDA's mouse tracking.
//!
//! A Wayland compositor tells a program of the pointer only while it is over
//! the program's own window. Three desktops tell more to who asks in their way:
//!
//! - GNOME, from 50 on, tells a screen reader where in which window it is
//!   (`gnome_pointer.rs`).
//! - Plasma 6: a script in KWin says where it is, and over which window.
//! - sway, from 1.11 on, tells it to who records the screen, also when no
//!   picture is taken, and its tree has the windows (`sway_pointer.rs`).
//!
//! None of them tells of the buttons or of the shape of the pointer.
//! Elsewhere there is no mouse tracking.

use crate::kwin_script::{No, Resident, INTERFACE, KWIN, READY};
use crate::session::Desktop;
use crate::wayland_desktop::{number, rect};
use crate::x11_pointer::MOVE_INTERVAL;
use auri_ax::ScreenWindow;
use auri_core::PointerNews;
use futures_util::{FutureExt, StreamExt};
use serde_json::Value;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use zbus::Connection;

/// How long a desktop may take to say whether it tells of the pointer.
const ANSWER: Duration = Duration::from_secs(2);
/// The script in KWin.
const SCRIPT: &str = "auri-pointer";
/// How long KWin is waited for before it is given the script again.
const AGAIN: Duration = Duration::from_secs(5);

/// The moves of the pointer from now on; `None` where the desktop does not tell of them.
pub(crate) async fn follow(desktop: Desktop) -> Option<UnboundedReceiver<PointerNews>> {
    let (tell, told) = unbounded_channel();
    let mut starts = tokio::spawn(async move {
        match desktop {
            Desktop::Gnome => super::gnome_pointer::follow(Connection::session().await.ok()?, tell).await,
            Desktop::Kde => follow_kwin(Connection::session().await.ok()?, tell).await,
            Desktop::Other => super::sway_pointer::follow(std::env::var_os("SWAYSOCK")?.into(), tell).await,
        }
    });
    // One that is busy, as at login, is waited for beside: when it says no after all, `told` ends.
    let follows = tokio::time::timeout(ANSWER, &mut starts).await.map_or(true, |said| said.ok().flatten().is_some());
    if !follows {
        tracing::info!("this desktop does not tell where the pointer is: there is no mouse tracking");
    }
    follows.then_some(told)
}

/// What runs in KWin 6. It tells a move at once, and the next ones no sooner
/// than [`MOVE_INTERVAL`] later. `own` are the windows of Auri itself: a frame
/// it draws is not what the pointer is over. While its words are not taken it
/// says no more, so nothing gathers when Auri has ended.
fn kwin_script(to: &str, at: &str, own: u32) -> String {
    let (interval, most) = (MOVE_INTERVAL.as_millis(), 40);
    format!(
        r#"(function () {{
    let unanswered = 0;
    function say(what) {{
        unanswered += 1;
        callDBus("{to}", "{at}", "{INTERFACE}", "Told", what, function () {{ unanswered = 0; }});
    }}
    if (!workspace.windowAt || !workspace.cursorPosChanged || typeof QTimer === "undefined") {{
        say("no");
        return;
    }}
    function told(window, deep) {{
        const place = window.clientGeometry;
        const of = deep > 0 && window.popupWindow && window.transientFor ? told(window.transientFor, deep - 1) : null;
        return {{ id: "" + window.internalId, pid: window.pid, title: window.caption, of: of,
            x: place.x, y: place.y, width: place.width, height: place.height }};
    }}
    function tell() {{
        const pointer = workspace.cursorPos;
        const window = workspace.windowAt(pointer, 8).find(w => w.pid !== {own});
        say(JSON.stringify({{ x: pointer.x, y: pointer.y, window: window ? told(window, 4) : null }}));
    }}
    const timer = new QTimer();
    timer.singleShot = true;
    timer.interval = {interval};
    let moved = false;
    timer.timeout.connect(function () {{
        if (moved) {{
            moved = false;
            tell();
            timer.start();
        }}
    }});
    workspace.cursorPosChanged.connect(function () {{
        if (unanswered > {most}) {{
            return;
        }}
        if (timer.active) {{
            moved = true;
            return;
        }}
        tell();
        timer.start();
    }});
    // Two words said at once may come in any order: the first place follows once the first word was taken.
    callDBus("{to}", "{at}", "{INTERFACE}", "Told", "{READY}", tell);
}})();
"#
    )
}

/// A window as the script tells it.
fn kwin_window(of: &Value) -> Option<ScreenWindow> {
    let mut hasher = DefaultHasher::new();
    of.get("id")?.as_str()?.hash(&mut hasher);
    Some(ScreenWindow {
        id: hasher.finish() as u32,
        pid: of.get("pid").and_then(Value::as_u64).and_then(|pid| u32::try_from(pid).ok()).filter(|pid| *pid > 0),
        title: of.get("title").and_then(Value::as_str).unwrap_or_default().into(),
        area: rect(of)?,
        of: of.get("of").and_then(kwin_window).map(Box::new),
    })
}

/// What the script said of the pointer.
fn kwin_told(said: &str, at: Instant) -> Option<PointerNews> {
    let said: Value = serde_json::from_str(said).ok()?;
    let (x, y) = (number(&said, "x")?, number(&said, "y")?);
    Some(PointerNews::Moved { x, y, window: said.get("window").and_then(kwin_window), injected: false, at })
}

async fn kwin_resident(bus: &Connection) -> Result<Resident, No> {
    let (own, folder) = (std::process::id(), crate::kwin_script::folder().ok_or(No::Cannot)?);
    let starts = Resident::start(bus, &folder, SCRIPT, ANSWER / 2, |to, at| kwin_script(to, at, own));
    tokio::time::timeout(AGAIN, starts).await.unwrap_or(Err(No::NotNow))
}

/// Follow the pointer through KWin. `None` when it cannot tell of it. As the
/// session starts, Auri may be there first: then KWin is waited for.
async fn follow_kwin(bus: Connection, tell: UnboundedSender<PointerNews>) -> Option<()> {
    let dbus = zbus::fdo::DBusProxy::new(&bus).await.ok()?;
    let mut owners = dbus.receive_name_owner_changed_with_args(&[(0, KWIN)]).await.ok()?;
    let mut script = match kwin_resident(&bus).await {
        Ok(runs) => Some(runs),
        Err(No::NotNow) => None,
        Err(No::Cannot) => return None,
    };
    tokio::spawn(async move {
        loop {
            let mut first = true;
            while let Some(running) = &mut script {
                tokio::select! {
                    () = tell.closed() => return,
                    said = running.told.recv() => match said.map(|said| kwin_told(&said, Instant::now())) {
                        Some(Some(news)) => {
                            let _ = tell.send(if std::mem::take(&mut first) { PointerNews::Rests(Box::new(news)) } else { news });
                        }
                        Some(None) => {}
                        None => script = None,
                    },
                    // KWin ended, and what it ran with it.
                    _ = owners.next() => script = None,
                }
            }
            tokio::select! {
                () = tell.closed() => return,
                () = tokio::time::sleep(AGAIN) => {}
            }
            // What was heard of KWin until now is no news of the script it gets next.
            while owners.next().now_or_never().flatten().is_some() {}
            script = match kwin_resident(&bus).await {
                Err(No::Cannot) => return,
                runs => runs.ok(),
            };
        }
    });
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use auri_ax::Rect;

    #[test]
    fn what_kwin_says_of_the_pointer_is_a_move_over_a_window() {
        let now = Instant::now();
        let window = r#"{"id":"{5}","pid":12,"title":"Notes","of":null,"x":10,"y":20,"width":640,"height":480}"#;
        let menu =
            format!(r#"{{"x":40.6,"y":50,"window":{{"id":"{{6}}","pid":12,"title":"","of":{window},"x":30,"y":40,"width":200,"height":300}}}}"#);
        let Some(PointerNews::Moved { x: 41, y: 50, window: Some(menu), injected: false, .. }) = kwin_told(&menu, now) else { panic!() };
        assert_eq!((menu.pid, menu.area), (Some(12), Rect::new(30, 40, 200, 300)));
        let of = menu.of.unwrap();
        assert_eq!((of.title.as_str(), of.area, of.of), ("Notes", Rect::new(10, 20, 640, 480), None));
        assert_ne!(of.id, menu.id);
        // Over nothing, and an answer that is none.
        assert!(matches!(kwin_told(r#"{"x":1,"y":2,"window":null}"#, now), Some(PointerNews::Moved { x: 1, y: 2, window: None, .. })));
        assert!(kwin_told("undefined", now).is_none());
    }
}
