//! Auri's own windows in front, with the keyboard, when the user asks for one.
//!
//! On X11 the time of the key that asked lets the window manager bring an
//! open window forward. A Wayland compositor gives the keyboard to a window
//! that comes up, and to an open one only with a token that is made for a key
//! pressed in a window of the one who asks. Auri has no window when its key
//! is pressed: the compositor would only show a notice that the window is
//! "ready". So an open window that is behind is taken away and shown again.
//!
//! Where the keyboard does not come even so (a compositor may be set to give
//! it to no new window), Auri says that the window is open behind the others.

use crate::Ctx;
use gtk::glib;
use gtk::prelude::*;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// How long a window that came up has to get the keyboard.
const COMES_FORWARD: Duration = Duration::from_millis(1500);

thread_local! {
    /// How often a window of the interface got the keyboard.
    static CAME_FORWARD: Cell<u64> = const { Cell::new(0) };
    /// That number when Auri was last told of a window that did not.
    static TOLD_AT: Cell<Option<u64>> = const { Cell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// The tests have a display of X11 only: whether it counts as one of Wayland.
    pub(crate) static AS_ON_WAYLAND: Cell<bool> = const { Cell::new(false) };
}

fn on_wayland(window: &gtk::Window) -> bool {
    #[cfg(test)]
    if AS_ON_WAYLAND.get() {
        return true;
    }
    WidgetExt::display(window).type_().name() == "GdkWaylandDisplay"
}

/// Show a window the user asked for: a new one, or the one that is open.
pub fn bring(window: &gtk::Window) {
    if window.is_mapped() && !window.is_active() && on_wayland(window) {
        window.set_visible(false);
        crate::focus_again_when_active(window);
    }
    window.present();
}

/// Whether Auri is to be told of a window that came up a while ago, when
/// windows had got the keyboard `before` times: it is still there, neither it
/// nor another one of the interface got the keyboard since, and Auri was not
/// told of one that came up with it.
fn stayed_behind(still_there: bool, one_is_active: bool, before: u64) -> bool {
    still_there && !one_is_active && CAME_FORWARD.get() == before && TOLD_AT.replace(Some(before)) != Some(before)
}

/// Tell Auri of every window of the interface that comes up and does not get the keyboard.
pub fn watch(ctx: &Rc<Ctx>) {
    let weak = Rc::downgrade(ctx);
    ctx.app.connect_window_added(move |_, window| {
        if !on_wayland(window) {
            return;
        }
        window.connect_is_active_notify(|window| {
            if window.is_active() {
                CAME_FORWARD.set(CAME_FORWARD.get() + 1);
            }
        });
        let weak = weak.clone();
        window.connect_map(move |window| {
            let (weak, window, before) = (weak.clone(), window.downgrade(), CAME_FORWARD.get());
            glib::timeout_add_local_once(COMES_FORWARD, move || {
                let (Some(ctx), Some(window)) = (weak.upgrade(), window.upgrade()) else { return };
                let active = ctx.app.windows().iter().any(|w| w.is_active());
                if stayed_behind(window.is_mapped(), active, before) {
                    ctx.link.call("interface.window-behind", serde_json::Value::Null, |_: Result<serde_json::Value, crate::link::Failure>| {});
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    /// Let the main loop run until `done`, or for `limit`.
    fn run(limit: Duration, done: impl Fn() -> bool) {
        let until = std::time::Instant::now() + limit;
        while !done() && std::time::Instant::now() < until {
            glib::MainContext::default().iteration(false);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn an_open_window_that_is_behind_comes_up_again_when_it_is_asked_for_on_wayland() {
        testing::with_toolkit(|| {
            let window = gtk::Window::builder().title("Auri Settings").build();
            let came_up = Rc::new(Cell::new(0));
            let counted = came_up.clone();
            window.connect_map(move |_| counted.set(counted.get() + 1));
            bring(&window);
            assert_eq!(came_up.get(), 1);
            // On X11 the window manager is asked, and the window stays where it is until then.
            bring(&window);
            assert_eq!(came_up.get(), 1);
            AS_ON_WAYLAND.set(true);
            bring(&window);
            AS_ON_WAYLAND.set(false);
            assert_eq!(came_up.get(), 2);
            assert!(window.is_visible());
            window.destroy();
        });
    }

    #[test]
    fn auri_is_told_once_of_windows_that_came_up_and_did_not_get_the_keyboard() {
        testing::on_main_loop(|| {
            CAME_FORWARD.set(4);
            TOLD_AT.set(None);
            assert!(!stayed_behind(false, false, 4), "closed meanwhile");
            assert!(!stayed_behind(true, true, 4), "it has the keyboard");
            assert!(!stayed_behind(true, false, 3), "one got it, and the user went elsewhere since");
            assert!(stayed_behind(true, false, 4));
            assert!(!stayed_behind(true, false, 4), "a second one that came up with it");
            CAME_FORWARD.set(5);
            assert!(stayed_behind(true, false, 5), "another time");
        });
    }

    #[test]
    fn nothing_is_told_of_a_window_that_was_closed_at_once() {
        testing::with_toolkit(|| {
            let (ctx, asked) = testing::interface();
            AS_ON_WAYLAND.set(true);
            watch(&ctx);
            let window = gtk::Window::builder().application(&ctx.app).build();
            AS_ON_WAYLAND.set(false);
            bring(&window);
            window.destroy();
            run(COMES_FORWARD + Duration::from_millis(200), || false);
            assert!(asked.try_iter().next().is_none());
        });
    }
}
