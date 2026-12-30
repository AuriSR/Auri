//! The virtual keyboard and the virtual pointing device: made through
//! `/dev/uinput` with the `input-linux` crate, which hides the kernel's
//! interface behind code that needs no `unsafe` here. (The `evdev` crate
//! makes such devices too, but none with lamps.)
//!
//! What the pointing device has is what a virtual machine's tablet has: the
//! three buttons, a place from 0 to 65535 in both directions, and wheels.
//! The device manager calls a device with places and mouse buttons a mouse
//! as long as it has nothing of a touchscreen, a pen or a finger, and the
//! desktop's input library then takes a place for one of the whole desktop.
//! It reads the wheels of any such device, so one device is enough.

use crate::axes::{Axis, Turn, NOTCH, VOLUME_MAX};
use auri_inputd_proto::{keys, Button, Direction, Point, POINTER_MAX, POINTER_NAME, VIRTUAL_NAME};
use evdev::{EventType, InputEvent};
use input_linux::{sys, AbsoluteAxis, AbsoluteInfo, AbsoluteInfoSetup, EventKind, InputId, Key, LedKind, RelativeAxis, UInputHandle};
use rustix::fs::{Mode, OFlags};
use std::ffi::OsString;
use std::io;
use std::os::fd::OwnedFd;

/// The node, as the helper sees it (see the service unit).
const NODE: &str = "/dev/uinput";
/// Who made them: "AU", "RI". The keyboard is 0x5249, the pointer 0x524a.
const VENDOR: u16 = 0x4155;
const KEYBOARD: u16 = 0x5249;
const POINTER: u16 = 0x524a;
/// The kernel's numbers of the three buttons.
const BUTTONS: [(Button, u16); 3] = [(Button::Left, 0x110), (Button::Right, 0x111), (Button::Middle, 0x112)];
/// The kernel's numbers of the axes of a place.
const PLACE: [u16; 2] = [0x00, 0x01];

/// A virtual device. It goes when this is dropped.
pub(super) struct Virtual {
    handle: UInputHandle<OwnedFd>,
}

/// An event as the kernel takes it: its kind, its number, its value.
type Event = (EventType, u16, i32);

impl Virtual {
    fn open() -> io::Result<Virtual> {
        let node = rustix::fs::open(NODE, OFlags::RDWR | OFlags::NONBLOCK | OFlags::CLOEXEC, Mode::empty())?;
        Ok(Virtual { handle: UInputHandle::new(node) })
    }

    fn create(&self, product: u16, name: &str, absolute: &[AbsoluteInfoSetup]) -> io::Result<()> {
        let id = InputId { bustype: sys::BUS_VIRTUAL, vendor: VENDOR, product, version: 1 };
        self.handle.create(&id, name.as_bytes(), 0, absolute)
    }

    /// The virtual keyboard: every key `has` says it has, wheels and a
    /// slider for those of the keyboards, and lamps for the desktop to
    /// write to.
    pub(super) fn keyboard(has: impl Fn(u16) -> bool) -> io::Result<Virtual> {
        let made = Virtual::open()?;
        made.handle.set_evbit(EventKind::Key)?;
        for key in Key::iter().filter(|key| key.code() <= keys::MAX && has(key.code())) {
            made.handle.set_keybit(key)?;
        }
        made.handle.set_evbit(EventKind::Led)?;
        for lamp in [LedKind::NumLock, LedKind::CapsLock, LedKind::ScrollLock, LedKind::Compose, LedKind::Kana] {
            made.handle.set_ledbit(lamp)?;
        }
        made.handle.set_evbit(EventKind::Relative)?;
        made.handle.set_evbit(EventKind::Absolute)?;
        let mut sliders = Vec::new();
        for (number, relative) in Axis::all().map(Axis::number) {
            if relative {
                made.handle.set_relbit(relative_axis(number)?)?;
            } else {
                sliders.push(slider(number, VOLUME_MAX)?);
            }
        }
        made.create(KEYBOARD, VIRTUAL_NAME, &sliders)?;
        Ok(made)
    }

    /// The virtual pointing device.
    pub(super) fn pointer() -> io::Result<Virtual> {
        let made = Virtual::open()?;
        made.handle.set_evbit(EventKind::Key)?;
        for (_, number) in BUTTONS {
            made.handle.set_keybit(Key::from_code(number).map_err(unknown)?)?;
        }
        made.handle.set_evbit(EventKind::Relative)?;
        for axis in [Axis::Wheel, Axis::WheelFine, Axis::SideWheel, Axis::SideWheelFine] {
            made.handle.set_relbit(relative_axis(axis.number().0)?)?;
        }
        made.handle.set_evbit(EventKind::Absolute)?;
        let place = [slider(PLACE[0], POINTER_MAX.into())?, slider(PLACE[1], POINTER_MAX.into())?];
        made.create(POINTER, POINTER_NAME, &place)?;
        Ok(made)
    }

    /// The kernel's name for the device ("input27").
    pub(super) fn input(&self) -> Option<OsString> {
        self.handle.sys_path().ok()?.file_name().map(OsString::from)
    }

    /// Writes events that belong to one moment, with the report that makes
    /// the kernel pass them on.
    pub(super) fn write(&self, events: &[Event]) -> io::Result<()> {
        let report = (EventType::SYNCHRONIZATION, 0, 0);
        let events: Vec<sys::input_event> =
            events.iter().chain([&report]).map(|(kind, code, value)| *InputEvent::new(kind.0, *code, *value).as_ref()).collect();
        let written = self.handle.write(&events)?;
        if written == events.len() {
            Ok(())
        } else {
            Err(io::Error::new(io::ErrorKind::WriteZero, "the kernel took only a part of what was written"))
        }
    }
}

fn unknown(_: impl std::fmt::Debug) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "no such key or axis")
}

fn relative_axis(number: u16) -> io::Result<RelativeAxis> {
    RelativeAxis::from_code(number).map_err(unknown)
}

fn slider(number: u16, maximum: i32) -> io::Result<AbsoluteInfoSetup> {
    Ok(AbsoluteInfoSetup { axis: AbsoluteAxis::from_code(number).map_err(unknown)?, info: AbsoluteInfo { maximum, ..Default::default() } })
}

/// What is written to the virtual keyboard for what was turned.
pub(super) fn turned(turns: &[Turn]) -> Vec<Event> {
    let event = |turn: &Turn| {
        let (number, relative) = turn.axis.number();
        (if relative { EventType::RELATIVE } else { EventType::ABSOLUTE }, number, turn.value)
    };
    turns.iter().map(event).collect()
}

/// What is written to the virtual pointing device for something to do.
pub(super) fn pointed(act: Point) -> Vec<Event> {
    match act {
        Point::MoveTo { x, y } => vec![(EventType::ABSOLUTE, PLACE[0], x.into()), (EventType::ABSOLUTE, PLACE[1], y.into())],
        Point::Button { button, pressed } => {
            BUTTONS.iter().filter(|(b, _)| *b == button).map(|(_, number)| (EventType::KEY, *number, i32::from(pressed))).collect()
        }
        Point::Wheel { direction } => {
            // Up and right count upwards, as the kernel has it. A notch is
            // said in both ways of counting, as a mouse says it.
            let (notches, parts, value) = match direction {
                Direction::Up => (Axis::Wheel, Axis::WheelFine, 1),
                Direction::Down => (Axis::Wheel, Axis::WheelFine, -1),
                Direction::Right => (Axis::SideWheel, Axis::SideWheelFine, 1),
                Direction::Left => (Axis::SideWheel, Axis::SideWheelFine, -1),
            };
            turned(&[Turn { axis: notches, value }, Turn { axis: parts, value: value * NOTCH }])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_done_with_the_pointer_is_written_as_a_mouse_says_it() {
        assert_eq!(pointed(Point::MoveTo { x: 7, y: u16::MAX }), [(EventType::ABSOLUTE, 0, 7), (EventType::ABSOLUTE, 1, 65535)]);
        assert_eq!(pointed(Point::Button { button: Button::Right, pressed: true }), [(EventType::KEY, 0x111, 1)]);
        assert_eq!(pointed(Point::Button { button: Button::Left, pressed: false }), [(EventType::KEY, 0x110, 0)]);
        assert_eq!(pointed(Point::Wheel { direction: Direction::Down }), [(EventType::RELATIVE, 8, -1), (EventType::RELATIVE, 0x0b, -120)]);
        assert_eq!(pointed(Point::Wheel { direction: Direction::Right }), [(EventType::RELATIVE, 6, 1), (EventType::RELATIVE, 0x0c, 120)]);
    }

    #[test]
    fn every_axis_and_every_key_of_the_virtual_devices_is_one_the_library_knows() {
        for (number, relative) in Axis::all().map(Axis::number) {
            assert!(if relative { relative_axis(number).is_ok() } else { slider(number, VOLUME_MAX).is_ok() }, "{number:#x}");
        }
        assert!(PLACE.iter().all(|number| slider(*number, 1).is_ok()));
        assert!(BUTTONS.iter().all(|(_, number)| Key::from_code(*number).is_ok()));
        assert!((0..=keys::MAX).all(|code| Key::from_code(code).is_ok_and(|key| key.code() == code)));
        assert_eq!(Key::iter().filter(|key| key.code() <= keys::MAX).count(), usize::from(keys::MAX) + 1);
    }

    #[test]
    fn what_was_turned_on_a_keyboard_is_written_as_it_was_read() {
        let turns = [Turn { axis: Axis::Volume, value: 300 }, Turn { axis: Axis::Wheel, value: -1 }];
        assert_eq!(turned(&turns), [(EventType::ABSOLUTE, 0x20, 300), (EventType::RELATIVE, 8, -1)]);
    }

    /// systemd sets the bind up for the commands that make the node too. If
    /// the node had to be there, the service would never start.
    #[test]
    fn the_unit_shows_the_helper_its_own_node_and_starts_where_it_is_not_there_yet() {
        let unit = include_str!("../../../../config/auri-inputd/auri-inputd.service");
        let has = |line: &str| unit.lines().any(|l| l == line);
        assert!(has(&format!("BindPaths=-/dev/auri-uinput:{NODE}")));
        assert!(has("ExecStartPre=+/usr/bin/mknod -m 0600 /dev/auri-uinput c 10 223"));
    }
}
