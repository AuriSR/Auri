//! The switchable groups of plain keys: which are on, and the keys held for them.
//!
//! What was asked for and what is in force are kept apart, together with the
//! keys held, behind one lock: whoever switches, re-applies after a keyboard
//! change, or interprets a key that arrived sees the three agree.

use super::keypad;
use super::tables::Keyboard;
use crate::gesture::normalize_key;
use crate::groups;
// What the groups mean is the same for every backend, and is said there.
pub(super) use crate::groups::{active, in_force};
use crate::layout::{self, Layout};
use crate::{Gesture, KeyLayer};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode, ModMask, Window};
use x11rb::rust_connection::RustConnection;

pub(super) struct Layers {
    /// The symbols that name the Auri modifier keys: held another way, and
    /// never taken for a group.
    reserved: Vec<u32>,
    state: Mutex<State>,
    /// A group in front of the others is on: only then is it asked about for
    /// every key pressed.
    front: AtomicBool,
}

#[derive(Default)]
struct State {
    /// The groups, in the order of the bits that switch them. Replaced as a
    /// whole when the user changes the keys of a group.
    groups: Arc<Vec<KeyLayer>>,
    /// The groups asked for last (a bit each). Kept whatever came of it, so
    /// that it can be tried again when the keyboard changes.
    requested: u32,
    /// The groups whose keys are held now: what a key that arrives means.
    effective: u32,
    /// (keycode, modifier mask) of every key held for them.
    held: Vec<(u8, u16)>,
    /// The keyboard those keys were chosen from: what one of them typed is
    /// read from the same.
    layout: Option<Arc<Layout>>,
    /// The keyboard as it was read last, and the keys found on it. Kept
    /// until the server says that the keyboard changed: a key pressed
    /// during a switch waits for the switch, and the switch then asks the
    /// server for nothing but the keys.
    known: Option<Known>,
    /// Whether the server tells of every change of the keyboard. Where it
    /// does not, the keyboard is read for every switch: what was read
    /// before may no longer be true.
    told_of_changes: bool,
}

struct Known {
    keyboard: Keyboard,
    /// The keys to hold for the groups in force (a bit each), for those that
    /// were in force since the keyboard was read and the bindings were set.
    plans: HashMap<u32, Arc<Plan>>,
}

/// The keys to hold while some groups are in force.
#[derive(Debug, Default, PartialEq, Eq)]
struct Plan {
    /// In the order they are asked of the server.
    order: Vec<(u8, u16)>,
    /// The same keys, for finding one among them.
    all: HashSet<(u8, u16)>,
}

/// The lock combinations the keys of a group are taken with: all of them,
/// or those without Num Lock for a group that is in force only without it.
fn locks_of<'a>(group: &KeyLayer, keyboard: &'a Keyboard) -> impl Iterator<Item = &'a u16> {
    let without = if group.num_lock_off { keyboard.num_lock } else { 0 };
    keyboard.locks.iter().filter(move |lock| *lock & without == 0)
}

/// The modifiers of a gesture as the bits a key is taken with.
pub(super) fn modifiers(gesture: &Gesture, keyboard: &Keyboard) -> u16 {
    let mut modifiers = 0u16;
    for (held, bit) in [(gesture.mods.shift, layout::SHIFT), (gesture.mods.control, layout::CONTROL), (gesture.mods.alt, keyboard.alt)] {
        if held {
            modifiers |= bit;
        }
    }
    modifiers
}

/// Every (keycode, modifiers) to take for the groups of `mask`.
pub(super) fn wanted(groups: &[KeyLayer], mask: u32, keyboard: &Keyboard) -> Vec<(u8, u16)> {
    let mut out: Vec<(u8, u16)> = Vec::new();
    // Groups share keys, and a key that types may be bound as well: each is
    // listed once, where it came up first.
    let mut listed: HashSet<(u8, u16)> = HashSet::new();
    let mut want = |grab: (u8, u16)| {
        if listed.insert(grab) {
            out.push(grab);
        }
    };
    for group in active(groups, mask) {
        for (gesture, _) in group.keymap.bindings() {
            let modifiers = modifiers(gesture, keyboard);
            for (i, _) in keyboard.names.iter().enumerate().filter(|(_, s)| normalize_key(**s) == gesture.key) {
                // With and without the lock modifiers, which are not part of a gesture.
                for lock in locks_of(group, keyboard) {
                    want((keyboard.min + i as u8, modifiers | lock));
                }
            }
        }
        if group.characters {
            // Every key that types a character, with whatever it types one
            // with: plain, with Shift, with the level-3 modifier.
            keyboard.layout.typing_keys(&keyboard.locks, keyboard.shortcut, group.but).into_iter().for_each(&mut want);
        }
    }
    out
}

/// Every key to hold while the groups of `mask` are in force: those of
/// `wanted`, and for a prompt the keypad's navigation keys, which its
/// bindings do not name. A key named by one of `reserved` is left out.
fn plan(groups: &[KeyLayer], mask: u32, keyboard: &Keyboard, reserved: &[u32]) -> Plan {
    let mut order = wanted(groups, mask, keyboard);
    let mut all: HashSet<(u8, u16)> = order.iter().copied().collect();
    for grab in keypad::wanted(groups, mask, keyboard, reserved) {
        if all.insert(grab) {
            order.push(grab);
        }
    }
    // A key that is the Auri modifier is held whole, with every
    // modifier, by its own grab: one taken here for what it types would
    // answer in its place, and giving that back would take a piece out
    // of the other. What it types reaches Auri through its own grab.
    let left_out = |code: u8| code.checked_sub(keyboard.min).and_then(|i| keyboard.names.get(usize::from(i))).is_some_and(|s| reserved.contains(s));
    order.retain(|(code, _)| !left_out(*code));
    all.retain(|(code, _)| !left_out(*code));
    Plan { order, all }
}

impl State {
    /// The keys to hold for the groups in force (`mask`), and the keyboard
    /// they are on, which `read` asks the server for when it is not known.
    /// `None` when the keyboard could not be read.
    fn keys_for(&mut self, mask: u32, reserved: &[u32], read: impl FnOnce() -> Option<Keyboard>) -> Option<(Arc<Plan>, Arc<Layout>)> {
        if self.known.is_none() || !self.told_of_changes {
            self.known = read().map(|keyboard| Known { keyboard, plans: HashMap::new() });
        }
        let Known { keyboard, plans } = self.known.as_mut()?;
        let keys = plans.entry(mask).or_insert_with(|| Arc::new(plan(&self.groups, mask, keyboard, reserved)));
        Some((keys.clone(), keyboard.layout.clone()))
    }

    /// Other bindings for the groups: the keys found for those that were
    /// are not the keys of these.
    fn rebind(&mut self, groups: Vec<KeyLayer>) {
        self.groups = Arc::new(groups);
        if let Some(known) = &mut self.known {
            known.plans.clear();
        }
    }
}

impl Layers {
    /// `told_of_changes` says whether the server tells of every change of
    /// the keyboard, so that `keyboard_changed` is called for each.
    pub(super) fn new(groups: Vec<KeyLayer>, reserved: Vec<u32>, told_of_changes: bool) -> Layers {
        Layers { reserved, state: Mutex::new(State { groups: Arc::new(groups), told_of_changes, ..State::default() }), front: AtomicBool::new(false) }
    }

    /// The keyboard changed: what was read of it is read again by whoever
    /// takes keys next.
    pub(super) fn keyboard_changed(&self) {
        self.state.lock().unwrap_or_else(PoisonError::into_inner).known = None;
    }

    fn groups(&self) -> Arc<Vec<KeyLayer>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner).groups.clone()
    }

    /// Whether a group of `mask` stands alone (one of Auri's prompts).
    pub(super) fn stands_alone(&self, mask: u32) -> bool {
        groups::stands_alone(&self.groups(), mask)
    }

    /// Give the groups other keys: the same groups, in the same order, with
    /// the bindings the user changed. The keys of the groups that are on
    /// are given back and taken as the new bindings say.
    pub(super) fn replace(&self, conn: &RustConnection, root: Window, groups: Vec<KeyLayer>, allowed: &dyn Fn() -> bool) -> bool {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.rebind(groups);
        if state.requested == 0 && state.held.is_empty() {
            return true;
        }
        self.apply(&mut state, conn, root, allowed())
    }

    /// The groups in force, and the keyboard their keys were chosen from.
    /// Waits for a switch that is under way: a key that arrives is read by
    /// the groups whose keys are held, not by those of a moment before.
    pub(super) fn now(&self) -> (u32, Option<Arc<Layout>>) {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        (state.effective, state.layout.clone())
    }

    /// The command a gesture runs in the groups of `mask`. A group that is
    /// in force only without Num Lock is not looked at while it is on: the
    /// key then arrived for another group, and types.
    pub(super) fn command(&self, mask: u32, gesture: &Gesture, num_lock: bool) -> Option<String> {
        groups::command(&self.groups(), mask, gesture, num_lock).map(str::to_string)
    }

    /// Whether this is a key of a group in front of the others that is on.
    pub(super) fn in_front(&self, gesture: &Gesture) -> bool {
        if !self.front.load(Ordering::SeqCst) {
            return false;
        }
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        groups::in_front(&state.groups, state.effective, gesture)
    }

    /// The groups in front of the others go off, and their keys are the
    /// application's when this returns.
    pub(super) fn drop_front(&self, conn: &RustConnection, root: Window, allowed: &dyn Fn() -> bool) {
        if !self.front.load(Ordering::SeqCst) {
            return;
        }
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.requested = groups::without_front(&state.groups, state.requested);
        self.apply(&mut state, conn, root, allowed());
    }

    /// Whether a group of `mask` takes the keys that type this character.
    pub(super) fn takes(&self, mask: u32, character: char) -> bool {
        groups::takes(&self.groups(), mask, Some(character))
    }

    /// Ask for these groups, and take their keys. `allowed` is asked under
    /// the lock: false gives every key back, whatever is asked for.
    pub(super) fn request(&self, conn: &RustConnection, root: Window, mask: u32, allowed: &dyn Fn() -> bool) -> bool {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.requested = mask;
        self.apply(&mut state, conn, root, allowed())
    }

    /// Take the keys of the groups asked for again: they are taken by where
    /// they are on the keyboard, and the keyboard may have changed. What is
    /// asked for is read under the lock, so a switch made meanwhile is not
    /// undone.
    pub(super) fn reapply(&self, conn: &RustConnection, root: Window, allowed: &dyn Fn() -> bool) -> bool {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.requested == 0 && state.held.is_empty() {
            return true;
        }
        self.apply(&mut state, conn, root, allowed())
    }

    /// Give back every key held for the groups on the key `code`, do
    /// `between`, and take them again, unless `allowed` says that no key
    /// may be taken any more. A switch of the groups waits meanwhile: what
    /// is taken again is what is held, not what was held before it.
    pub(super) fn without_key(&self, conn: &RustConnection, root: Window, code: u8, allowed: &dyn Fn() -> bool, between: impl FnOnce()) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let given: Vec<(u8, u16)> = state.held.iter().filter(|(c, _)| *c == code).copied().collect();
        for (c, modifiers) in &given {
            let _ = conn.ungrab_key(*c, root, ModMask::from(*modifiers));
        }
        between();
        state.held.retain(|(c, _)| *c != code);
        if allowed() {
            let asked: Vec<_> =
                given.iter().map(|(c, m)| ((*c, *m), conn.grab_key(false, root, ModMask::from(*m), *c, GrabMode::ASYNC, GrabMode::ASYNC))).collect();
            for (grab, cookie) in asked {
                if cookie.ok().and_then(|c| c.check().ok()).is_some() {
                    state.held.push(grab);
                } else {
                    tracing::warn!("a key passed on to the application could not be taken for Auri again");
                }
            }
        }
        // The server has done it all when this returns.
        let _ = conn.get_input_focus().map(|c| c.reply());
    }

    /// Only what differs from the keys already held is asked of the server:
    /// a keyboard notice that changes nothing must not leave a moment in
    /// which no key is Auri's.
    fn apply(&self, state: &mut State, conn: &RustConnection, root: Window, allowed: bool) -> bool {
        let mut mask = if allowed { in_force(&state.groups, state.requested) } else { 0 };
        let mut complete = true;
        // Without the keyboard no key can be taken: then none stays taken
        // either, rather than those of the groups that were on. What was
        // asked for is remembered for the next keyboard notice.
        let plan = if mask != 0 { state.keys_for(mask, &self.reserved, || Keyboard::read(conn)) } else { None };
        if mask != 0 && plan.is_none() {
            tracing::warn!("the keyboard could not be read: no plain key is taken for Auri");
            mask = 0;
            complete = false;
        }
        let (wanted, layout) = plan.map(|(keys, layout)| (keys, Some(layout))).unwrap_or_default();
        for (code, modifiers) in state.held.iter().filter(|g| !wanted.all.contains(g)) {
            let _ = conn.ungrab_key(*code, root, ModMask::from(*modifiers));
        }
        state.held.retain(|g| wanted.all.contains(g));
        let held: HashSet<(u8, u16)> = state.held.iter().copied().collect();
        // All asked at once, then all answers read: one wait, not one a key.
        let asked: Vec<_> = wanted
            .order
            .iter()
            .filter(|g| !held.contains(g))
            .map(|(code, modifiers)| {
                ((*code, *modifiers), conn.grab_key(false, root, ModMask::from(*modifiers), *code, GrabMode::ASYNC, GrabMode::ASYNC))
            })
            .collect();
        let mut refused = 0usize;
        for (grab, cookie) in asked {
            if cookie.ok().and_then(|c| c.check().ok()).is_some() {
                state.held.push(grab);
            } else {
                refused += 1;
            }
        }
        if refused != 0 {
            tracing::warn!(refused, taken = state.held.len(), "some keys could not be taken for Auri (another program holds them)");
            complete = false;
        }
        state.effective = mask;
        self.front.store(active(&state.groups, mask).any(|g| g.front), Ordering::SeqCst);
        state.layout = layout;
        // Wait until the server has done it all: when this returns, a key
        // that was given back is the application's, not merely about to be.
        let _ = conn.get_input_focus().map(|c| c.reply());
        complete
    }
}

#[cfg(test)]
#[path = "layers_tests.rs"]
mod tests;
