//! The axes of keyboards. Many keyboards have a wheel or a slider for the
//! volume, or say that they have one, which makes them no pointer: they are
//! taken as any keyboard, and what is turned on them is passed on to the
//! desktop at once. No client is asked about it or told of it.
//!
//! What an axis is follows from its number in the kernel
//! (`linux/input-event-codes.h`).

/// An axis that is passed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    /// The wheel, in notches.
    Wheel,
    /// The wheel, in parts of a notch: 120 are one.
    WheelFine,
    /// The wheel that goes sideways, in notches.
    SideWheel,
    /// The wheel that goes sideways, in parts of a notch.
    SideWheelFine,
    /// A dial.
    Dial,
    /// The slider of the volume, from 0 to [`VOLUME_MAX`].
    Volume,
}

/// How far an axis was turned, or where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Turn {
    /// The axis.
    pub axis: Axis,
    /// By how much; for the volume, where to.
    pub value: i32,
}

/// The parts of one notch of a wheel.
pub const NOTCH: i32 = 120;
/// The far end of the volume on the virtual keyboard.
pub const VOLUME_MAX: i32 = 1023;

/// The relative axes that are passed on, by their numbers.
const RELATIVE: [(u16, Axis); 5] =
    [(0x06, Axis::SideWheel), (0x07, Axis::Dial), (0x08, Axis::Wheel), (0x0b, Axis::WheelFine), (0x0c, Axis::SideWheelFine)];
/// The number of the volume among the absolute axes.
const VOLUME: u16 = 0x20;
/// The number of the first absolute axis that belongs to fingers.
const FINGERS: u16 = 0x2f;

impl Axis {
    /// The relative axis with this number, if it is passed on.
    pub fn relative(code: u16) -> Option<Axis> {
        RELATIVE.iter().find(|(number, _)| *number == code).map(|(_, axis)| *axis)
    }

    /// The absolute axis with this number, if it is passed on.
    pub fn absolute(code: u16) -> Option<Axis> {
        (code == VOLUME).then_some(Axis::Volume)
    }

    /// Its number, and whether it is a relative axis.
    pub fn number(self) -> (u16, bool) {
        RELATIVE.iter().find(|(_, axis)| *axis == self).map_or((VOLUME, false), |(number, _)| (*number, true))
    }

    /// Every axis there is.
    pub fn all() -> impl Iterator<Item = Axis> {
        RELATIVE.iter().map(|(_, axis)| *axis).chain([Axis::Volume])
    }
}

/// Whether a relative axis moves a pointer: the first six do, in two
/// directions, in depth, and turning. After them come wheels, dials and
/// what has no name.
pub fn moves_a_pointer(relative: u16) -> bool {
    relative < 0x06
}

/// Whether one of these absolute axes is a place on something, or belongs
/// to a stick, a pen or fingers. The volume does not, nor what has no name:
/// that begins at 0x28, and each further one a device has gets the next
/// number. The axes of fingers begin at 0x2f; a device that has 0x2e as well
/// has no fingers on it, but counted on into them.
pub fn has_a_place(absolute: &[u16]) -> bool {
    let counted_on = absolute.contains(&(FINGERS - 1)) && absolute.contains(&FINGERS);
    absolute.iter().any(|axis| *axis < VOLUME || (*axis >= FINGERS && !counted_on))
}

/// Everything turned at one moment, as the desktop expects it: a keyboard
/// that counts only whole notches has their parts added. A device that says
/// it has the parts and then leaves them out is called broken by the
/// desktop, and the virtual keyboard says it has them.
pub fn whole(mut turns: Vec<Turn>) -> Vec<Turn> {
    for (notches, parts) in [(Axis::Wheel, Axis::WheelFine), (Axis::SideWheel, Axis::SideWheelFine)] {
        if turns.iter().any(|t| t.axis == parts) {
            continue;
        }
        if let Some(turned) = turns.iter().find(|t| t.axis == notches) {
            turns.push(Turn { axis: parts, value: turned.value.saturating_mul(NOTCH) });
        }
    }
    turns
}

/// Where a slider that goes from `low` to `high` stands, on the virtual
/// keyboard's own scale.
pub fn scaled(value: i32, low: i32, high: i32) -> i32 {
    let span = i64::from(high) - i64::from(low);
    if span <= 0 {
        return 0;
    }
    let along = (i64::from(value) - i64::from(low)).clamp(0, span);
    i32::try_from(along * i64::from(VOLUME_MAX) / span).unwrap_or(VOLUME_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wheel_and_a_volume_slider_are_no_pointer() {
        // Sideways, a dial, the wheel, without a name, reserved, and the parts of a notch.
        assert!((0x06..=0x0f).all(|code| !moves_a_pointer(code)));
        assert!((0x00..=0x05).all(moves_a_pointer));
        // The volume, the next one, and what has no name, also when there is so much of it that it goes on where the
        // fingers begin.
        assert!((0x20..=0x2e).all(|code| !has_a_place(&[code])));
        assert!(!has_a_place(&[0x20, 0x28, 0x2e, 0x2f, 0x30]) && !has_a_place(&[]));
        // Places, sticks, pedals, hats, pens, and fingers.
        assert!((0x00..=0x1f).chain(0x2f..=0x3f).all(|code| has_a_place(&[0x20, code])));
        assert!(has_a_place(&[0x00, 0x2e, 0x2f]));
    }

    #[test]
    fn every_axis_is_found_again_by_its_number() {
        for axis in Axis::all() {
            let (number, relative) = axis.number();
            assert_eq!(if relative { Axis::relative(number) } else { Axis::absolute(number) }, Some(axis));
            assert!(if relative { !moves_a_pointer(number) } else { !has_a_place(&[number]) });
        }
        assert_eq!((Axis::relative(0x00), Axis::relative(0x09), Axis::absolute(0x28)), (None, None, None));
    }

    #[test]
    fn a_wheel_that_counts_whole_notches_gets_their_parts() {
        let notch = |value| Turn { axis: Axis::Wheel, value };
        let parts = |value| Turn { axis: Axis::WheelFine, value };
        assert_eq!(whole(vec![notch(-2)]), [notch(-2), parts(-240)]);
        // One that counts them itself is passed on as it is, between two notches as well.
        assert_eq!(whole(vec![parts(30), notch(1)]), [parts(30), notch(1)]);
        assert_eq!(whole(vec![parts(30)]), [parts(30)]);
        let sideways = Turn { axis: Axis::SideWheel, value: 1 };
        assert_eq!(whole(vec![sideways]), [sideways, Turn { axis: Axis::SideWheelFine, value: 120 }]);
        let volume = Turn { axis: Axis::Volume, value: 7 };
        assert_eq!(whole(vec![volume]), [volume]);
    }

    #[test]
    fn a_slider_keeps_its_place_on_the_virtual_keyboards_scale() {
        assert_eq!([scaled(0, 0, 100), scaled(50, 0, 100), scaled(100, 0, 100)], [0, 511, VOLUME_MAX]);
        assert_eq!([scaled(-10, -10, 10), scaled(99, -10, 10)], [0, VOLUME_MAX]);
        // A slider without a scale stands nowhere.
        assert_eq!(scaled(5, 0, 0), 0);
        assert_eq!(scaled(i32::MAX, i32::MIN, i32::MAX), VOLUME_MAX);
    }
}
