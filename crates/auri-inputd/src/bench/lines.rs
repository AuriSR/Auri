//! The lines the bench and its scripts write to each other (see the list at
//! the top of the module).

use crate::axes::{Axis, Turn};
use auri_inputd_proto::{Button, Direction, KeyValue, Point};

/// What a script said.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Said {
    Key(u16, KeyValue),
    Turn(Turn),
    Leds(u8),
}

/// The names of the axes.
const AXES: [(Axis, &str); 6] = [
    (Axis::Wheel, "wheel"),
    (Axis::WheelFine, "wheel-fine"),
    (Axis::SideWheel, "side-wheel"),
    (Axis::SideWheelFine, "side-wheel-fine"),
    (Axis::Dial, "dial"),
    (Axis::Volume, "volume"),
];

/// What a script's line says; `None` for what is no line of a script.
pub(super) fn parse(line: &str) -> Option<Said> {
    let mut words = line.split_ascii_whitespace();
    let said = match (words.next()?, words.next()?) {
        ("key", code) => {
            let value = match words.next()? {
                "0" => KeyValue::Release,
                "1" => KeyValue::Press,
                "2" => KeyValue::Repeat,
                _ => return None,
            };
            Said::Key(code.parse().ok()?, value)
        }
        ("turn", name) => {
            let axis = AXES.iter().find(|(_, n)| *n == name).map(|(axis, _)| *axis)?;
            Said::Turn(Turn { axis, value: words.next()?.parse().ok()? })
        }
        ("leds", lights) => Said::Leds(lights.parse::<u8>().ok().filter(|n| *n <= 7)?),
        _ => return None,
    };
    words.next().is_none().then_some(said)
}

/// The line for something turned on the virtual keyboard.
pub(super) fn turned(turn: &Turn) -> String {
    let name = AXES.iter().find(|(axis, _)| *axis == turn.axis).map_or("", |(_, name)| name);
    format!("turn {name} {}", turn.value)
}

/// The line for something done with the pointer.
pub(super) fn pointed(act: Point) -> String {
    match act {
        Point::MoveTo { x, y } => format!("point {x} {y}"),
        Point::Button { button, pressed } => {
            let name = match button {
                Button::Left => "left",
                Button::Right => "right",
                Button::Middle => "middle",
            };
            format!("button {name} {}", u8::from(pressed))
        }
        Point::Wheel { direction } => {
            let name = match direction {
                Direction::Up => "up",
                Direction::Down => "down",
                Direction::Left => "left",
                Direction::Right => "right",
            };
            format!("wheel {name}")
        }
    }
}
