//! The keyboard as the compositor of a Wayland session describes it to every
//! program: the whole description of its layouts, and how a held key
//! repeats. Auri asks on a connection of its own and opens no window, so it
//! is not told which of the layouts is in use: sway and Plasma tell that in
//! their own ways (`layout_feed.rs`).

use std::io;
use std::os::fd::OwnedFd;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use wayland_client::protocol::{wl_keyboard, wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};

/// The largest description that is read: the usual ones have 60 KB.
const MAX_KEYMAP: u32 = 4 << 20;
/// The version of a seat that is asked for: the first whose keyboards tell how keys repeat has 4.
const SEAT_VERSION: u32 = 7;

/// What a compositor tells of its keyboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Told {
    Keymap(Arc<str>),
    /// After how long a held key repeats, and how often; an interval of zero: never.
    Repeat(Duration, Duration),
}

/// What the compositor of this session tells, from now on. `None` when there is none to ask.
pub(crate) fn listen() -> Option<UnboundedReceiver<Told>> {
    let connection = Connection::connect_to_env().map_err(|e| tracing::debug!(error = %e, "the compositor is not asked for the layout")).ok()?;
    let (tell, told) = unbounded_channel();
    let thread = std::thread::Builder::new().name("auri-layout".into());
    thread.spawn(move || follow(&connection, tell)).ok().map(|_| told)
}

/// Until the compositor ends, or nobody listens.
fn follow(connection: &Connection, tell: UnboundedSender<Told>) {
    let mut queue = connection.new_event_queue();
    connection.display().get_registry(&queue.handle(), ());
    let mut listener = Listener { tell, seat: None, keyboard: None };
    while !listener.tell.is_closed() {
        if let Err(e) = queue.blocking_dispatch(&mut listener) {
            return tracing::debug!(error = %e, "the compositor tells no more of the layout");
        }
    }
}

struct Listener {
    tell: UnboundedSender<Told>,
    /// The first seat: a second one is another person's keyboard.
    seat: Option<wl_seat::WlSeat>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for Listener {
    fn event(state: &mut Self, registry: &wl_registry::WlRegistry, event: wl_registry::Event, (): &(), _: &Connection, queue: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, version } = event {
            if interface == "wl_seat" && state.seat.is_none() {
                state.seat = Some(registry.bind(name, version.min(SEAT_VERSION), queue, ()));
            }
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Listener {
    fn event(state: &mut Self, seat: &wl_seat::WlSeat, event: wl_seat::Event, (): &(), _: &Connection, queue: &QueueHandle<Self>) {
        let wl_seat::Event::Capabilities { capabilities: WEnum::Value(can) } = event else { return };
        if !can.contains(wl_seat::Capability::Keyboard) {
            // Unplugged: the one that is plugged in next is asked for anew.
            if let Some(keyboard) = state.keyboard.take().filter(|_| seat.version() >= 3) {
                keyboard.release();
            }
        } else if state.keyboard.is_none() {
            state.keyboard = Some(seat.get_keyboard(queue, ()));
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Listener {
    fn event(state: &mut Self, _: &wl_keyboard::WlKeyboard, event: wl_keyboard::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        let told = match event {
            wl_keyboard::Event::Keymap { format: WEnum::Value(wl_keyboard::KeymapFormat::XkbV1), fd, size } => match keymap(fd, size) {
                Ok(text) => Told::Keymap(text.into()),
                Err(e) => return tracing::debug!(error = %e, "the layout the compositor gave could not be read"),
            },
            wl_keyboard::Event::RepeatInfo { rate, delay } => match repeat(rate, delay) {
                Some((delay, interval)) => Told::Repeat(delay, interval),
                None => return,
            },
            // Which keys are pressed in which window is told to that window alone.
            _ => return,
        };
        let _ = state.tell.send(told);
    }
}

/// The text in the file a compositor handed over, whose place to read from is every program's.
fn keymap(fd: OwnedFd, size: u32) -> io::Result<String> {
    use std::os::unix::fs::FileExt;
    if size > MAX_KEYMAP {
        return Err(io::Error::other("it is too large"));
    }
    let mut bytes = vec![0; size as usize];
    std::fs::File::from(fd).read_exact_at(&mut bytes, 0)?;
    // It ends with a zero, and what may follow is nothing.
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    bytes.truncate(end);
    String::from_utf8(bytes).map_err(io::Error::other)
}

/// From keys a second and milliseconds.
fn repeat(rate: i32, delay: i32) -> Option<(Duration, Duration)> {
    let (rate, delay) = (u32::try_from(rate).ok()?, u64::try_from(delay).ok()?);
    let interval = if rate == 0 { Duration::ZERO } else { Duration::from_secs(1) / rate };
    Some((Duration::from_millis(delay), interval))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Seek, SeekFrom, Write};

    #[test]
    fn a_layout_is_read_from_its_start_whoever_read_the_file_before() {
        let path = std::env::temp_dir().join(format!("auri-keymap-{}", std::process::id()));
        let mut file = std::fs::File::options().read(true).write(true).create(true).truncate(true).open(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        file.write_all(b"xkb_keymap { };\0\0").unwrap();
        file.seek(SeekFrom::End(0)).unwrap();
        assert_eq!(keymap(file.try_clone().unwrap().into(), 17).unwrap(), "xkb_keymap { };");
        assert!(keymap(file.try_clone().unwrap().into(), 18).is_err(), "shorter than was said");
        assert!(keymap(file.into(), MAX_KEYMAP + 1).is_err());
    }

    #[test]
    fn how_keys_repeat_is_told_in_keys_a_second() {
        let ms = Duration::from_millis;
        assert_eq!(repeat(25, 600), Some((ms(600), ms(40))));
        assert_eq!(repeat(0, 600), Some((ms(600), Duration::ZERO)), "a held key does not repeat");
        assert_eq!(repeat(-1, 600), None);
    }
}
