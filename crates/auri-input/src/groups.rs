//! The switchable groups of plain keys, as far as no backend is asked:
//! which of them are in force, and what a key means in them.
//!
//! How the keys of a group come to Auri differs (grabs on an X server, a
//! verdict to the key helper); what they mean does not, and is said here.

use crate::gesture::keysym;
use crate::{keypad_equivalent, Gesture, KeyLayer};

/// The groups that are in force when these are asked for: a group that
/// stands alone (one of Auri's prompts, a cursor of Auri's) silences every
/// other, and of two such the first one counts: a prompt comes before a
/// cursor. A group in front of the others is silenced by none and silences
/// none, and neither does one that is beside them. Bits that name no group
/// count for nothing.
pub(crate) fn in_force(groups: &[KeyLayer], requested: u32) -> u32 {
    let known = groups.iter().enumerate().fold(0u32, |all, (i, _)| all | 1u32.checked_shl(i as u32).unwrap_or(0));
    let asked = requested & known;
    let kept = groups.iter().enumerate().filter(|(i, g)| (g.front || g.beside) && asked & (1 << i) != 0).fold(0, |all, (i, _)| all | 1 << i);
    match groups.iter().enumerate().find(|(i, g)| g.exclusive && asked & (1 << i) != 0) {
        Some((i, _)) => 1 << i | kept,
        None => asked,
    }
}

/// The groups whose bit is set in `mask`.
pub(crate) fn active(groups: &[KeyLayer], mask: u32) -> impl Iterator<Item = &KeyLayer> {
    groups.iter().enumerate().filter(move |(i, _)| 1u32.checked_shl(*i as u32).is_some_and(|bit| mask & bit != 0)).map(|(_, g)| g)
}

/// The command a gesture runs in the groups of `mask`: a group in front of
/// the others is looked at first. A group that is in force only without Num
/// Lock is not looked at while it is on: the key is then no key of that
/// group, and types.
pub(crate) fn command<'a>(groups: &'a [KeyLayer], mask: u32, gesture: &Gesture, num_lock: bool) -> Option<&'a str> {
    let of = |front: bool| active(groups, mask).filter(move |g| g.front == front && !(g.num_lock_off && num_lock));
    of(true).chain(of(false)).find_map(|g| g.keymap.command(gesture))
}

/// Whether a group of `mask` that is in front of the others binds this gesture.
pub(crate) fn in_front(groups: &[KeyLayer], mask: u32, gesture: &Gesture) -> bool {
    active(groups, mask).any(|g| g.front && g.keymap.command(gesture).is_some())
}

/// The groups of `mask` without those in front of the others. The first key
/// that is none of theirs ends them, and the backend sees to that itself: the
/// state owner hears of the key too, but may be waiting for an application
/// while the user types on.
pub(crate) fn without_front(groups: &[KeyLayer], mask: u32) -> u32 {
    groups.iter().enumerate().filter(|(i, g)| g.front && *i < 32).fold(mask, |mask, (i, _)| mask & !(1 << i))
}

/// Whether a group of `mask` takes a key that types `character`, or for
/// `None` one that types none by itself (a dead key).
pub(crate) fn takes(groups: &[KeyLayer], mask: u32, character: Option<char>) -> bool {
    active(groups, mask).any(|g| g.characters && character.is_none_or(|c| !g.but.contains(c)))
}

/// Whether a group of `mask` stands alone (one of Auri's prompts).
pub(crate) fn stands_alone(groups: &[KeyLayer], mask: u32) -> bool {
    active(groups, mask).any(|g| g.exclusive)
}

/// Whether this symbol is one of the keypad's navigation keys: what its keys
/// are while Num Lock is off, and its Enter, which no lock changes.
pub(crate) fn navigates(sym: u32) -> bool {
    sym == keysym::KP_ENTER || (0xff95..=0xff9f).contains(&sym)
}

/// The key a navigation key of the keypad does the work of. The middle key
/// (5) does the work of no other key.
pub(crate) fn stands_for(sym: u32) -> u32 {
    match sym {
        keysym::KP_ENTER => keysym::RETURN,
        keysym::KP_INSERT => keysym::INSERT,
        other => keypad_equivalent(other, false),
    }
}
