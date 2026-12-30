//! The pointer as GNOME tells it a screen reader, from GNOME 50 on.
//!
//! The compositor answers a question: where the pointer is in the window it
//! is over, and whose window that is. After an answer it says once that the
//! pointer moved, and says no more until it is asked again, so that a storm
//! of motion costs one question for each [`MOVE_INTERVAL`]. Only who has a
//! certain name on the session bus is answered. The name is the one Orca has;
//! Auri takes it from nobody, waits for it, and gives it to who asks for it.
//!
//! Where on the desktop the window is, it does not say (`wayland_point.rs`
//! in `auri-atspi`).

use crate::x11_pointer::MOVE_INTERVAL;
use auri_ax::{PointedAt, PointerInWindow};
use auri_core::PointerNews;
use futures_util::StreamExt;
use std::collections::HashMap;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;
use tokio::time::{timeout, Instant};
use zbus::{Connection, MatchRule, MessageStream, OwnedVariant, Variant};

const MANAGER: &str = "org.freedesktop.a11y.Manager";
const PATH: &str = "/org/freedesktop/a11y/Manager";
const LOCATOR: &str = "org.freedesktop.a11y.PointerLocator";
const NAME: &str = "org.gnome.Orca.KeyboardMonitor";
/// How long the compositor may take to answer.
const ANSWER: Duration = Duration::from_secs(1);
/// How long until it is asked again when it did not answer: another program has the name.
const AGAIN: Duration = Duration::from_millis(if cfg!(test) { 200 } else { 5000 });
/// How long nothing is said until it is asked whether nothing moved.
const QUIET: Duration = Duration::from_secs(60);

/// Where the pointer is, from an answer.
fn told(app: &HashMap<String, OwnedVariant>, x: f64, y: f64) -> Option<PointerInWindow> {
    let text = |name: &str| match &**app.get(name)? {
        Variant::Str(text) => Some(text.to_string()),
        Variant::ObjectPath(path) => Some(path.to_string()),
        _ => None,
    };
    let process = || match &**app.get("pid")? {
        Variant::U32(pid) => Some(*pid),
        Variant::I32(pid) => u32::try_from(*pid).ok(),
        _ => None,
    };
    let window = match (text("app-dbus-name").zip(text("toplevel-object-path")), process()) {
        (Some((bus, path)), _) => PointedAt::Object { bus, path },
        (None, Some(pid)) => PointedAt::Process(pid),
        (None, None) if app.is_empty() => PointedAt::Desktop,
        (None, None) => return None,
    };
    Some(PointerInWindow { window, x: x.floor() as i32, y: y.floor() as i32, x11_apart: false })
}

/// Why there is no place.
enum No {
    /// The window under the pointer is one it says nothing of.
    Unknown,
    /// It does not answer Auri.
    Answer,
}

async fn ask(bus: &Connection) -> Result<PointerInWindow, No> {
    let answer = match timeout(ANSWER, bus.call_method(Some(MANAGER), PATH, Some(LOCATOR), "QueryPointer", &())).await {
        Ok(Ok(answer)) => answer,
        Ok(Err(zbus::Error::MethodError(name, ..))) if name.as_str().ends_with("UnknownToplevel") => return Err(No::Unknown),
        _ => return Err(No::Answer),
    };
    let (app, x, y): (HashMap<String, OwnedVariant>, f64, f64) = answer.body().deserialize().map_err(|_| No::Unknown)?;
    told(&app, x, y).ok_or(No::Unknown)
}

/// Follow the pointer. `None` when this GNOME does not tell of it.
pub(crate) async fn follow(bus: Connection, tell: UnboundedSender<PointerNews>) -> Option<()> {
    let about = bus.call_method(Some(MANAGER), PATH, Some("org.freedesktop.DBus.Introspectable"), "Introspect", &()).await.ok()?;
    about.body().deserialize::<String>().ok()?.contains(LOCATOR).then_some(())?;
    let rule =
        MatchRule::builder().msg_type(zbus::message::Type::Signal).path(PATH).interface(LOCATOR).member("PointerPositionChanged").build().ok()?;
    let mut moves = MessageStream::for_match_rule(rule, &bus, None).await.ok()?;
    let dbus = zbus::fdo::DBusProxy::new(&bus).await.ok()?;
    dbus.request_name(NAME.try_into().ok()?, zbus::fdo::RequestNameFlags::ALLOW_REPLACEMENT).await.ok()?;
    // On a screen drawn larger, Mutter 51 tells the place in a window of X11 multiplied twice.
    let x11 = zbus::Proxy::new(&bus, "org.gnome.Mutter.X11", "/org/gnome/Mutter/X11", "org.gnome.Mutter.X11").await.ok()?;
    tokio::spawn(async move {
        let mut last = None;
        while !tell.is_closed() {
            let asked = Instant::now();
            match ask(&bus).await {
                Ok(mut pointer) => {
                    // Asked once: the proxy hears of its changes.
                    let factor = timeout(ANSWER, x11.get_property::<i32>("UiScalingFactor")).await;
                    pointer.x11_apart = factor.is_ok_and(|factor| factor.is_ok_and(|factor| factor > 1));
                    if last.as_ref() != Some(&pointer) {
                        let news = PointerNews::MovedIn { pointer: pointer.clone(), at: std::time::Instant::now() };
                        let _ = tell.send(if last.is_none() { PointerNews::Rests(Box::new(news)) } else { news });
                        last = Some(pointer);
                    }
                }
                Err(No::Unknown) => {}
                Err(No::Answer) => {
                    // What is told another program meanwhile is let go of: a full queue would hold up the answers too.
                    let _ = timeout(AGAIN, async { while moves.next().await.is_some() {} }).await;
                    tokio::time::sleep_until(asked + AGAIN).await;
                    continue;
                }
            }
            tokio::select! {
                () = tell.closed() => return,
                moved = timeout(QUIET, moves.next()) => if matches!(moved, Ok(None)) {
                    return tracing::info!("the session bus closed: the pointer is no longer followed");
                },
            }
            tokio::time::sleep_until(asked + MOVE_INTERVAL).await;
        }
    });
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::private_bus::PrivateBus;
    use std::sync::{Arc, Mutex};

    fn app(of: &[(&str, Variant<'static>)]) -> HashMap<String, OwnedVariant> {
        of.iter().map(|(name, value)| (name.to_string(), value.try_to_owned().unwrap())).collect()
    }

    #[test]
    fn whose_window_the_pointer_is_in_is_told_by_its_object_its_process_or_not_at_all() {
        let gtk = app(&[("app-dbus-name", ":1.7".into()), ("toplevel-object-path", "/a/b".into()), ("pid", 3u32.into())]);
        let window = PointedAt::Object { bus: ":1.7".into(), path: "/a/b".into() };
        assert_eq!(told(&gtk, 374.0, 268.9), Some(PointerInWindow { window, x: 374, y: 268, x11_apart: false }));
        assert_eq!(told(&app(&[("pid", 9u32.into())]), 0.5, 0.0).unwrap().window, PointedAt::Process(9));
        assert_eq!(told(&app(&[]), 640.0, 10.0).unwrap().window, PointedAt::Desktop);
        assert_eq!(told(&app(&[("something", "new".into())]), 1.0, 1.0), None);
    }

    /// The compositor: the places it answers one after the other. It says that the pointer moved after each.
    struct Locator(Arc<Mutex<Vec<f64>>>);

    #[zbus::interface(name = "org.freedesktop.a11y.PointerLocator")]
    impl Locator {
        async fn query_pointer(&self, #[zbus(connection)] bus: &Connection) -> zbus::fdo::Result<(HashMap<String, OwnedVariant>, f64, f64)> {
            let (x, more) = {
                let mut places = self.0.lock().unwrap();
                let x = if places.len() > 1 { places.remove(0) } else { places[0] };
                (x, places.len() > 1 || places[0] != x)
            };
            let bus = bus.clone();
            if more {
                tokio::spawn(async move { bus.emit_signal(None::<&str>, PATH, LOCATOR, "PointerPositionChanged", &()).await });
            }
            Ok((HashMap::new(), x, 5.0))
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn where_the_pointer_is_at_first_is_no_move_and_each_place_after_that_is_one() {
        let Some(daemon) = PrivateBus::start("gnome-pointer") else { return };
        let desktop = daemon.connect().await;
        desktop.object_server().at(PATH, Locator(Arc::new(Mutex::new(vec![1.0, 2.0, 2.0, 3.0])))).await.unwrap();
        desktop.request_name(MANAGER).await.unwrap();
        let (tell, mut told) = tokio::sync::mpsc::unbounded_channel();
        assert!(follow(daemon.connect().await, tell).await.is_some());
        let mut places = Vec::new();
        for _ in 0..3 {
            let news = timeout(Duration::from_secs(5), told.recv()).await.unwrap().unwrap();
            places.push(match news {
                PointerNews::Rests(at) => match *at {
                    PointerNews::MovedIn { pointer, .. } => (pointer.x, false),
                    other => panic!("{other:?}"),
                },
                PointerNews::MovedIn { pointer, .. } => (pointer.x, true),
                other => panic!("{other:?}"),
            });
        }
        assert_eq!(places, [(1, false), (2, true), (3, true)]);
    }

    /// A compositor that first tells another program, again and again, and answers Auri nothing.
    struct Elsewhere(std::sync::atomic::AtomicBool);

    #[zbus::interface(name = "org.freedesktop.a11y.PointerLocator")]
    impl Elsewhere {
        async fn query_pointer(&self, #[zbus(connection)] bus: &Connection) -> zbus::fdo::Result<(HashMap<String, OwnedVariant>, f64, f64)> {
            if self.0.swap(false, std::sync::atomic::Ordering::Relaxed) {
                for _ in 0..500 {
                    bus.emit_signal(None::<&str>, PATH, LOCATOR, "PointerPositionChanged", &()).await.unwrap();
                }
                return Err(zbus::fdo::Error::AccessDenied("not Orca".into()));
            }
            Ok((HashMap::new(), 7.0, 5.0))
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn while_another_program_is_told_of_the_pointer_auri_waits_for_its_turn() {
        let Some(daemon) = PrivateBus::start("gnome-pointer-other") else { return };
        let desktop = daemon.connect().await;
        desktop.object_server().at(PATH, Elsewhere(true.into())).await.unwrap();
        desktop.request_name(MANAGER).await.unwrap();
        let (tell, mut told) = tokio::sync::mpsc::unbounded_channel();
        assert!(follow(daemon.connect().await, tell).await.is_some());
        assert!(matches!(timeout(Duration::from_secs(5), told.recv()).await, Ok(Some(PointerNews::Rests(_)))));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_gnome_that_does_not_tell_of_the_pointer_is_not_followed() {
        let Some(daemon) = PrivateBus::start("gnome-no-pointer") else { return };
        let (tell, _told) = tokio::sync::mpsc::unbounded_channel();
        assert!(follow(daemon.connect().await, tell).await.is_none());
    }
}
