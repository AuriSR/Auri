//! Which lock lights are on.
//!
//! The desktop decides that and writes it to every keyboard that has lamps.
//! Many laptops have none, and tell nothing then. So the virtual keyboard
//! has lamps of its own, which the desktop writes to as well. But a virtual
//! keyboard that nobody wrote to says "off" just as one whose lights are
//! off, and the kernel's text console writes its own lights to a new
//! keyboard before the desktop does. So the lamps of the keyboards are
//! believed at first, where they have any, and the virtual keyboard's from
//! the first time that something is written to it while keyboards are held:
//! only the desktop does that then.
//!
//! What is written to the virtual keyboard is read as it is from any other:
//! from its own node, while the devices are watched.

/// Num, Caps, Scroll.
pub(super) type Lights = (bool, bool, bool);

/// The lamps of the virtual keyboard.
#[derive(Debug, Default)]
pub(super) struct Lamps {
    /// As they were written last.
    written: Lights,
    /// They were written while keyboards were held.
    sure: bool,
}

impl Lamps {
    /// The virtual keyboard was opened, and its lamps show this.
    pub(super) fn opened(lights: Lights) -> Lamps {
        Lamps { written: lights, sure: false }
    }

    /// The virtual keyboard's lamp for this light (the kernel's number of
    /// it) was switched. `holding`: keyboards are held.
    pub(super) fn wrote(&mut self, lamp: u16, on: bool, holding: bool) {
        set(&mut self.written, lamp, on);
        self.sure |= holding;
    }

    /// The lights that are on. `keyboards`: what the lamps of the keyboards
    /// say; `None`, when none of them has any.
    pub(super) fn lights(&self, keyboards: Option<Lights>) -> Lights {
        if self.sure {
            self.written
        } else {
            keyboards.unwrap_or(self.written)
        }
    }

    /// What the lamps of the keyboards are to show, once that is certain.
    pub(super) fn to_show(&self) -> Option<Lights> {
        self.sure.then_some(self.written)
    }
}

/// Switches one of the lights, by the kernel's number of its lamp.
pub(super) fn set(lights: &mut Lights, lamp: u16, on: bool) {
    match lamp {
        0 => lights.0 = on,
        1 => lights.1 = on,
        2 => lights.2 = on,
        _ => {}
    }
}

/// The lights that are on with any of these keyboards; `None` when none of
/// them has lamps.
pub(super) fn together(keyboards: impl Iterator<Item = Option<Lights>>) -> Option<Lights> {
    keyboards.flatten().reduce(|a, b| (a.0 | b.0, a.1 | b.1, a.2 | b.2))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAPS: u16 = 1;
    const OFF: Lights = (false, false, false);

    #[test]
    fn a_keyboard_without_lamps_has_the_lights_the_desktop_writes_to_the_virtual_one() {
        let mut lamps = Lamps::default();
        assert_eq!(lamps.lights(None), OFF);
        lamps.wrote(CAPS, true, true);
        assert_eq!(lamps.lights(None), (false, true, false));
        lamps.wrote(CAPS, false, true);
        assert_eq!(lamps.lights(None), OFF);
    }

    #[test]
    fn the_lamps_of_the_keyboards_are_believed_until_the_desktop_writes_to_a_held_one() {
        let mut lamps = Lamps::default();
        // The console switches Num Lock on when the virtual keyboard is new.
        lamps.wrote(0, true, false);
        assert_eq!(lamps.lights(Some(OFF)), OFF);
        assert_eq!(lamps.to_show(), None, "nothing is written to a keyboard on the console's word");
        // The desktop writes all it has when Caps Lock is pressed.
        lamps.wrote(0, false, true);
        lamps.wrote(CAPS, true, true);
        assert_eq!(lamps.lights(Some(OFF)), (false, true, false));
        assert_eq!(lamps.to_show(), Some((false, true, false)));
        // After a while on another console, where somebody else wrote to them.
        let lamps = Lamps::opened((false, false, true));
        assert_eq!(lamps.lights(Some(OFF)), OFF);
        assert_eq!(lamps.lights(None), (false, false, true));
        assert_eq!(lamps.to_show(), None);
    }

    #[test]
    fn a_light_is_on_when_one_keyboard_with_lamps_shows_it() {
        assert_eq!(together([None, Some((true, false, false)), Some((false, false, true))].into_iter()), Some((true, false, true)));
        assert_eq!(together([None, None].into_iter()), None);
    }
}
