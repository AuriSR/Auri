//! The keyboards of the seat, and the virtual keyboard and pointing device.
//!
//! The server sees them through [`Devices`], so that it can be run against
//! a test bench as well ([`crate::bench`]). The real thing is [`Seat`]: the
//! kernel's input devices, through the `evdev` crate.
//!
//! What counts as a keyboard is decided here, in [`classify`], from a few
//! facts about a device, so that the decision can be tested without one.

mod down;
mod keyboard;
mod lamps;
mod nodes;
mod seat;
mod uinput;

use crate::axes::Turn;
use crate::core::{DeviceId, GrabOutcome, Kind};
use auri_inputd_proto::{KeyValue, Point};
pub use seat::Seat;
use std::io;
use std::task::{Context, Poll};

/// Something that happened on the input devices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeviceEvent {
    /// A device with the keys of a keyboard was found.
    Appeared {
        /// The number it is given: never given twice.
        device: DeviceId,
        /// Its name.
        name: String,
        /// What it is.
        kind: Kind,
    },
    /// A device that was told of is gone.
    Vanished {
        /// The device.
        device: DeviceId,
    },
    /// A key changed on a keyboard, held or not.
    Key {
        /// The keyboard.
        device: DeviceId,
        /// The key.
        code: u16,
        /// What happened to it.
        value: KeyValue,
    },
    /// A wheel or a slider was turned on a keyboard, held or not.
    Turned {
        /// The keyboard.
        device: DeviceId,
        /// Everything that was turned at that moment.
        turns: Vec<Turn>,
    },
    /// The lock lights of the keyboards, after the first look at them and
    /// whenever they change.
    Lights {
        /// Num Lock is on.
        num: bool,
        /// Caps Lock is on.
        caps: bool,
        /// Scroll Lock is on.
        scroll: bool,
    },
}

/// The input devices, as the server needs them. Nothing here may wait: the
/// server has one loop, and the keyboard of the user hangs on it.
pub trait Devices {
    /// The next thing that happened. Pending while nothing did; only
    /// devices that are watched make anything happen.
    fn poll_event(&mut self, cx: &mut Context<'_>) -> Poll<DeviceEvent>;

    /// Starts looking for the keyboards of the seat, and keeps looking:
    /// every one is told of with [`DeviceEvent::Appeared`], and the lights
    /// with [`DeviceEvent::Lights`].
    fn watch(&mut self);

    /// Closes every input device, held or not. What was told of is
    /// forgotten: nothing more is said about it.
    fn unwatch(&mut self);

    /// Takes a keyboard for the helper alone. It must be refused with
    /// [`GrabOutcome::KeysDown`] while any of its keys is down, and after
    /// [`GrabOutcome::Grabbed`] only keys typed since may be read from it.
    fn grab(&mut self, device: DeviceId) -> GrabOutcome;

    /// Gives a keyboard back.
    fn ungrab(&mut self, device: DeviceId);

    /// Makes the virtual keyboard.
    fn make_virtual(&mut self) -> io::Result<()>;

    /// Takes the virtual keyboard away.
    fn drop_virtual(&mut self);

    /// Presses or releases a key on the virtual keyboard.
    fn write_key(&mut self, code: u16, pressed: bool) -> io::Result<()>;

    /// Turns wheels and sliders of the virtual keyboard, all at one moment.
    fn turn(&mut self, turns: &[Turn]) -> io::Result<()>;

    /// Makes the virtual pointing device.
    fn make_pointer(&mut self) -> io::Result<()>;

    /// Takes the virtual pointing device away.
    fn drop_pointer(&mut self);

    /// Does something with the virtual pointing device.
    fn point(&mut self, act: Point) -> io::Result<()>;
}

/// What is known of an input device when it is decided what it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// It has every key from Escape to S (the codes 1 to 31): what the
    /// device manager takes for a keyboard too. A power button, a lid, the
    /// volume keys of a headset do not.
    pub typing_keys: bool,
    /// It has buttons of a mouse, a joystick or a game pad: keys that the
    /// virtual keyboard has not ([`virtual_keyboard_has`]), and that would
    /// be dead if the device were taken.
    pub buttons: bool,
    /// It has axes that move a pointer or are a place on something
    /// ([`moves_a_pointer`](crate::axes::moves_a_pointer),
    /// [`has_a_place`](crate::axes::has_a_place)). A wheel or a slider for
    /// the volume is none.
    pub pointer_axes: bool,
    /// It has switches (a lid, a tablet mode).
    pub switches: bool,
    /// A program made it, through the kernel's interface for that.
    pub made_by_a_program: bool,
    /// It is the helper's own virtual keyboard.
    pub own: bool,
    /// The device manager gave it to another seat than the one the helper
    /// serves: it is another user's, at another screen.
    pub other_seat: bool,
}

/// What the helper does with a device: `None`, nothing, and nobody is told
/// of it.
pub fn classify(facts: Facts) -> Option<Kind> {
    // The helper's own keyboard must never be taken: every key typed on it
    // would come back to be typed on it.
    if facts.own || !facts.typing_keys {
        return None;
    }
    // The keys typed at another seat are its user's, and none of the client's business.
    if facts.other_seat {
        return None;
    }
    // A keyboard made by a program is that program's business: two programs
    // that each type what the other typed would never stop.
    if facts.made_by_a_program {
        return Some(Kind::Program);
    }
    // And one that is a pointer as well is left to the desktop whole: taken,
    // its pointer would be dead, since the virtual keyboard has none.
    if facts.buttons || facts.pointer_axes || facts.switches {
        return Some(Kind::Ignored);
    }
    Some(Kind::Keyboard)
}

/// Whether the virtual keyboard has the key: the keys of the protocol
/// (`keys::is_virtual_key`), less the buttons of a game pad that lie outside
/// the protocol's one range of buttons: the direction pad (0x220 to 0x223)
/// and the extra buttons (0x2c0 to 0x2e7). The device manager takes a
/// device that has any of them for a joystick, and its rules give the user
/// at the seat the right to read a joystick: every program of that user
/// could then read what is typed on the virtual keyboard.
pub fn virtual_keyboard_has(code: u16) -> bool {
    auri_inputd_proto::keys::is_virtual_key(code) && !matches!(code, 0x220..=0x223 | 0x2c0..=0x2e7)
}

/// Whether the path of an input device in the kernel's device tree is that
/// of a device a program made: such a device has no hardware above it, and
/// sits right under the tree's place for virtual input devices. A keyboard
/// on Bluetooth Low Energy is "virtual" too, to the kernel, but has its
/// radio link above it, and is somebody's real keyboard.
pub fn made_by_a_program(sysfs_path: &std::path::Path) -> bool {
    let above = sysfs_path.parent().and_then(std::path::Path::parent);
    above == Some(std::path::Path::new("/sys/devices/virtual/input"))
}

/// The seat the device manager's record of a device (`/run/udev/data/c<major>:<minor>`)
/// gives it; a device it gives none is the first seat's, as the login manager takes it.
pub fn seat_in(record: &str) -> &str {
    record.lines().find_map(|line| line.strip_prefix("E:ID_SEAT=")).unwrap_or(crate::admission::SEAT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const KEYBOARD: Facts =
        Facts { typing_keys: true, buttons: false, pointer_axes: false, switches: false, made_by_a_program: false, own: false, other_seat: false };

    #[test]
    fn a_plain_keyboard_is_taken_and_what_is_more_than_one_is_left_alone() {
        assert_eq!(classify(KEYBOARD), Some(Kind::Keyboard));
        // (what else is true of it, what it is)
        let cases = [
            (Facts { buttons: true, ..KEYBOARD }, Some(Kind::Ignored)),
            (Facts { pointer_axes: true, ..KEYBOARD }, Some(Kind::Ignored)),
            (Facts { switches: true, ..KEYBOARD }, Some(Kind::Ignored)),
            (Facts { made_by_a_program: true, ..KEYBOARD }, Some(Kind::Program)),
            (Facts { made_by_a_program: true, buttons: true, ..KEYBOARD }, Some(Kind::Program)),
            // The helper's own keyboard is nobody's business.
            (Facts { own: true, made_by_a_program: true, ..KEYBOARD }, None),
            // Nor is a keyboard of another seat: another user types on it.
            (Facts { other_seat: true, ..KEYBOARD }, None),
            // What has no typing keys is no keyboard at all: a mouse, a power button, a lid.
            (Facts { typing_keys: false, buttons: true, pointer_axes: true, ..KEYBOARD }, None),
            (Facts { typing_keys: false, ..KEYBOARD }, None),
            (Facts { typing_keys: false, switches: true, ..KEYBOARD }, None),
            (Facts::default(), None),
        ];
        for (facts, kind) in cases {
            assert_eq!(classify(facts), kind, "{facts:?}");
        }
    }

    #[test]
    fn the_seat_of_a_device_is_read_from_the_device_managers_record() {
        assert_eq!(seat_in("I:1234\nE:ID_INPUT=1\nE:ID_INPUT_KEYBOARD=1\nE:ID_SEAT=seat1\nG:seat\n"), "seat1");
        assert_eq!(seat_in("I:1234\nE:ID_INPUT=1\nE:ID_INPUT_KEYBOARD=1\nG:seat\n"), "seat0", "no seat given is the first");
        assert_eq!(seat_in(""), "seat0");
    }

    #[test]
    fn the_virtual_keyboard_has_every_key_and_no_button() {
        for key in [1, 30, 99, 116, 248, 255, 0x160, 0x21f, 0x224, 0x2bf, 0x2e8, 0x2ff] {
            assert!(virtual_keyboard_has(key), "{key:#x}");
        }
        // Nothing, the buttons of mice, joysticks and tablets, those of a
        // game pad, and what is no code at all.
        for button in [0, 0x100, 0x110, 0x130, 0x15f, 0x220, 0x223, 0x2c0, 0x2e7, 0x300, u16::MAX] {
            assert!(!virtual_keyboard_has(button), "{button:#x}");
        }
        // Whatever the client may have typed for it, the keyboard has.
        assert!((0..=u16::MAX).filter(|code| auri_inputd_proto::keys::may_be_typed(*code)).all(virtual_keyboard_has));
        assert!(auri_inputd_proto::keys::EMERGENCY.iter().all(|key| virtual_keyboard_has(*key)));
    }

    #[test]
    fn a_device_made_by_a_program_is_told_from_a_keyboard_on_a_radio_link() {
        assert!(made_by_a_program(Path::new("/sys/devices/virtual/input/input27/event20")));
        for real in [
            "/sys/devices/platform/i8042/serio0/input/input3/event3",
            "/sys/devices/pci0000:00/0000:00:14.0/usb1/1-2/1-2:1.0/0003:046D:C31C.0001/input/input5/event5",
            "/sys/devices/virtual/misc/uhid/0005:046D:B342.0007/input/input31/event19",
            "/sys/devices/virtual/input",
            "/",
        ] {
            assert!(!made_by_a_program(Path::new(real)), "{real}");
        }
    }
}
