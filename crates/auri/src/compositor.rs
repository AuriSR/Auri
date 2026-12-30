//! What Auri's connections to a Wayland compositor have in common: waiting
//! for it and for Auri at once, and the screens with their places on the
//! desktop.

use auri_ax::Rect;
use rustix::event::{poll, PollFd, PollFlags};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::time::Duration;
use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::{Dispatch, EventQueue, QueueHandle, WEnum};
use wayland_protocols::xdg::xdg_output::zv1::client::{zxdg_output_manager_v1::ZxdgOutputManagerV1, zxdg_output_v1};

/// What wakes a thread that waits for a compositor.
pub(crate) struct Waker(UnixStream);

/// The end the thread waits at.
pub(crate) struct Woken(UnixStream);

/// Both ends.
pub(crate) fn waker() -> std::io::Result<(Waker, Woken)> {
    let (tell, told) = UnixStream::pair()?;
    tell.set_nonblocking(true)?;
    told.set_nonblocking(true)?;
    Ok((Waker(tell), Woken(told)))
}

impl Waker {
    pub fn wake(&self) {
        // Full: it is about to wake as it is.
        let _ = (&self.0).write(&[1]);
    }
}

/// Wait for the compositor, for a waker, or for `patience` to pass, and hand on
/// what came. The error is why the connection is over.
pub(crate) fn turn<S>(queue: &mut EventQueue<S>, state: &mut S, woken: Option<&Woken>, patience: Option<Duration>) -> Result<(), String> {
    let over = |e: &dyn std::fmt::Display| format!("the connection to the compositor closed: {e}");
    if queue.dispatch_pending(state).map_err(|e| over(&e))? > 0 {
        return Ok(());
    }
    // A full socket is written to again at the next turn.
    if let Err(e) = queue.flush() {
        if !matches!(&e, wayland_client::backend::WaylandError::Io(io) if io.kind() == std::io::ErrorKind::WouldBlock) {
            return Err(over(&e));
        }
    }
    let Some(reading) = queue.prepare_read() else { return Ok(()) };
    let mut waits = vec![PollFd::from_borrowed_fd(reading.connection_fd(), PollFlags::IN)];
    waits.extend(woken.map(|woken| PollFd::from_borrowed_fd(woken.0.as_fd(), PollFlags::IN)));
    let patience = patience.and_then(|p| rustix::event::Timespec::try_from(p).ok());
    match poll(&mut waits, patience.as_ref()) {
        Ok(_) | Err(rustix::io::Errno::INTR) => {}
        Err(e) => return Err(over(&e)),
    }
    let came: Vec<bool> = waits.iter().map(|wait| !wait.revents().is_empty()).collect();
    drop(waits);
    if came.get(1) == Some(&true) {
        let mut said = [0; 64];
        while woken.is_some_and(|w| (&w.0).read(&mut said).is_ok_and(|n| n > 0)) {}
    }
    if came[0] {
        match reading.read() {
            Err(wayland_client::backend::WaylandError::Io(io)) if io.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(over(&e)),
            Ok(_) => {}
        }
    } else {
        drop(reading);
    }
    queue.dispatch_pending(state).map(|_| ()).map_err(|e| over(&e))
}

/// A screen of the desktop.
pub(crate) struct Screen {
    pub output: wl_output::WlOutput,
    xdg: Option<zxdg_output_v1::ZxdgOutputV1>,
    /// Its pixels, as it is turned.
    mode: (i32, i32),
    sideways: bool,
    place: (i32, i32),
    size: Option<(i32, i32)>,
}

impl Screen {
    /// Where it is on the desktop.
    pub fn area(&self) -> Option<Rect> {
        let (width, height) = self.size.or(Some(self.pixels()))?;
        Some(Rect::new(self.place.0, self.place.1, width, height)).filter(Rect::has_area)
    }

    /// How many pixels it has, as wide and as high as it is seen.
    pub fn pixels(&self) -> (i32, i32) {
        if self.sideways {
            (self.mode.1, self.mode.0)
        } else {
            self.mode
        }
    }

    /// Where on the desktop its pixel is.
    pub fn place_of(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        let (area, (width, height)) = (self.area()?, self.pixels());
        if width <= 0 || height <= 0 {
            return None;
        }
        let part = |at: i32, size: i32, of: i32| i32::try_from(i64::from(at) * i64::from(size) / i64::from(of)).ok();
        Some((area.x.checked_add(part(x, area.width, width)?)?, area.y.checked_add(part(y, area.height, height)?)?))
    }
}

/// The screens, by their number at the compositor.
#[derive(Default)]
pub(crate) struct Screens {
    pub all: BTreeMap<u32, Screen>,
    manager: Option<ZxdgOutputManagerV1>,
}

impl Screens {
    /// One of the globals of the compositor. True when it was a screen.
    pub fn global<S>(&mut self, registry: &wl_registry::WlRegistry, (name, interface, version): (u32, &str, u32), queue: &QueueHandle<S>) -> bool
    where
        S: Dispatch<wl_output::WlOutput, u32> + Dispatch<ZxdgOutputManagerV1, ()> + Dispatch<zxdg_output_v1::ZxdgOutputV1, u32> + 'static,
    {
        match interface {
            "wl_output" => {
                let output: wl_output::WlOutput = registry.bind(name, version.min(3), queue, name);
                let xdg = self.manager.as_ref().map(|m| m.get_xdg_output(&output, queue, name));
                self.all.insert(name, Screen { output, xdg, mode: (0, 0), sideways: false, place: (0, 0), size: None });
                return true;
            }
            "zxdg_output_manager_v1" => {
                let manager: ZxdgOutputManagerV1 = registry.bind(name, version.min(3), queue, ());
                for (name, screen) in &mut self.all {
                    screen.xdg = Some(manager.get_xdg_output(&screen.output, queue, *name));
                }
                self.manager = Some(manager);
            }
            _ => {}
        }
        false
    }

    /// A global went. The screen it was.
    pub fn gone(&mut self, name: u32) -> Option<Screen> {
        let screen = self.all.remove(&name)?;
        if let Some(xdg) = &screen.xdg {
            xdg.destroy();
        }
        Some(screen)
    }

    pub fn told(&mut self, name: u32, event: &wl_output::Event) {
        use wl_output::Transform;
        let Some(screen) = self.all.get_mut(&name) else { return };
        match event {
            wl_output::Event::Geometry { x, y, transform, .. } => {
                screen.sideways = matches!(transform, WEnum::Value(Transform::_90 | Transform::_270 | Transform::Flipped90 | Transform::Flipped270));
                if screen.xdg.is_none() {
                    screen.place = (*x, *y);
                }
            }
            wl_output::Event::Mode { flags: WEnum::Value(flags), width, height, .. } if flags.contains(wl_output::Mode::Current) => {
                screen.mode = (*width, *height);
            }
            _ => {}
        }
    }

    pub fn told_place(&mut self, name: u32, event: &zxdg_output_v1::Event) {
        let Some(screen) = self.all.get_mut(&name) else { return };
        match event {
            zxdg_output_v1::Event::LogicalPosition { x, y } => screen.place = (*x, *y),
            zxdg_output_v1::Event::LogicalSize { width, height } => screen.size = Some((*width, *height)),
            _ => {}
        }
    }
}

/// Have `$state`, with the screens in its field `screens`, hear of them.
macro_rules! hears_of_screens {
    ($state:ty) => {
        impl wayland_client::Dispatch<wayland_client::protocol::wl_output::WlOutput, u32> for $state {
            fn event(
                state: &mut Self,
                _: &wayland_client::protocol::wl_output::WlOutput,
                event: wayland_client::protocol::wl_output::Event,
                name: &u32,
                _: &wayland_client::Connection,
                _: &wayland_client::QueueHandle<Self>,
            ) {
                state.screens.told(*name, &event);
            }
        }
        impl wayland_client::Dispatch<wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_v1::ZxdgOutputV1, u32> for $state {
            fn event(
                state: &mut Self,
                _: &wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_v1::ZxdgOutputV1,
                event: wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_v1::Event,
                name: &u32,
                _: &wayland_client::Connection,
                _: &wayland_client::QueueHandle<Self>,
            ) {
                state.screens.told_place(*name, &event);
            }
        }
        wayland_client::delegate_noop!($state: ignore wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_manager_v1::ZxdgOutputManagerV1);
    };
}
pub(crate) use hears_of_screens;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_waker_ends_the_wait_once() {
        let (waker, woken) = waker().unwrap();
        waker.wake();
        waker.wake();
        let mut said = [0; 64];
        assert_eq!((&woken.0).read(&mut said).unwrap(), 2);
        assert!((&woken.0).read(&mut said).is_err(), "nothing more to read, and no waiting for it");
    }
}
