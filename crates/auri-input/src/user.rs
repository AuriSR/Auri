//! The user's own keyboard shortcuts, laid over the built-in ones.
//!
//! The user's changes are a list: shortcuts added, and built-in shortcuts
//! taken away. Each names a shortcut and a command, and may be for one
//! keyboard layout only. A shortcut without the Auri modifier belongs to a
//! group of plain keys (see [`Keymap::layers`]) and is a command only while
//! that group is on. Everything here is pure: the same list always gives
//! the same keys.

use crate::{Gesture, KeyLayer, Keymap, Layout};

/// The names of the groups of plain keys, in the order of [`Keymap::layers`].
/// A new group is added at the end of both.
pub const LAYER_NAMES: &[&str] = &["browse", "letters", "tab", "escape", "modal", "review", "open", "touch", "office-table", "result", "math", "office-browse", "resources", "said", "read-only", "first-letter", "notification"];

/// The groups whose keys the user may change. The others hold keys that
/// Auri's own prompts and the way out of focus mode depend on.
pub const EDITABLE_LAYERS: &[&str] = &["browse", "letters", "review", "said"];

/// The group the commands of a family belong to when no built-in key says
/// so: (start of the command's identifier, name of the group). A new family
/// is added at the end.
const HOME_LAYERS: &[(&str, &str)] =
    &[("nav.", "letters"), ("browse.", "browse"), ("select.", "browse"), ("table.", "browse"), ("review.", "review"), ("object.", "review"), ("said.", "said")];

/// Every layout, in the order they are listed.
pub const LAYOUTS: &[Layout] = &[Layout::Desktop, Layout::Laptop];

/// The group of browse mode in a text document of an office program.
const OFFICE_BROWSE: &str = "office-browse";

/// The place of the group called `name`.
pub fn layer_index(name: &str) -> Option<usize> {
    LAYER_NAMES.iter().position(|n| *n == name)
}

/// One change the user made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserBinding {
    pub gesture: Gesture,
    pub command: String,
    /// The layout it is for; `None` is every layout.
    pub layout: Option<Layout>,
    /// The group of plain keys it belongs to; `None` is the shortcuts typed
    /// with the Auri modifier.
    pub layer: Option<usize>,
    /// It takes a built-in shortcut away instead of adding one.
    pub unbind: bool,
}

impl UserBinding {
    fn is_for(&self, layout: Layout) -> bool {
        self.layout.is_none_or(|l| l == layout)
    }
}

/// One shortcut that is in force, and where it comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub gesture: Gesture,
    pub command: String,
    /// The layout it is in force in; `None` is every layout.
    pub layout: Option<Layout>,
    pub layer: Option<usize>,
    /// The user added it; false for a built-in one.
    pub user: bool,
}

/// The keys in force for one layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bindings {
    /// The shortcuts typed with the Auri modifier.
    pub chords: Keymap,
    /// The groups of plain keys, in the order of [`Keymap::layers`].
    pub layers: Vec<KeyLayer>,
    /// The braille display's keys: the key's name (BRLTTY's), and its command.
    pub display: Vec<(String, String)>,
}

impl Bindings {
    /// Whether the keys that type and are no command in browse mode are
    /// kept from the page (NVDA's "trap all non-command gestures"): the
    /// group of single letters then takes every key that types, as it does
    /// by default. Off, it takes only its own keys, and the others reach
    /// the page.
    pub fn trapping(mut self, trap: bool) -> Bindings {
        if let Some(letters) = layer_index("letters").and_then(|i| self.layers.get_mut(i)) {
            letters.characters = trap;
        }
        self
    }
}

/// A shortcut of one layout: its group, the shortcut, the command, and
/// whether the user added it.
type Row = (Option<usize>, Gesture, String, bool);

/// The groups that can be on at the same time as `layer`, itself included:
/// a shortcut means one thing among them. The shortcuts with the Auri
/// modifier (`None`) are a world of their own, and so is a group that
/// stands alone, but for the one that is beside every other. The keys of browse mode in a text of an office program
/// stand behind every other group: what they keep from the document is kept
/// whatever the user gives those keys to elsewhere. Those of a group in
/// front of the others mean what they mean there for as long as it is on.
fn together(layers: &[KeyLayer], layer: Option<usize>, other: Option<usize>) -> bool {
    let behind = layer_index(OFFICE_BROWSE);
    let in_front = |group: Option<usize>| group.and_then(|i| layers.get(i)).is_some_and(|l| l.front);
    match (layer, other) {
        (None, None) => true,
        (a, b) if a != b && (a == behind || b == behind || in_front(a) || in_front(b)) => false,
        (Some(a), Some(b)) if a == b => true,
        (Some(a), Some(b)) => match (layers.get(a), layers.get(b)) {
            (Some(a), Some(b)) => a.beside || b.beside || !(a.exclusive || b.exclusive),
            _ => false,
        },
        _ => false,
    }
}

/// A shortcut an add-on proposes for one of its commands: in force like a
/// built-in one, where no built-in shortcut and no earlier proposal has
/// the keys. The user's changes come after it, as after the built-in ones.
pub type Proposed = (Gesture, String);

/// The groups the group `layer` borrows keys from, with the commands whose
/// keys it borrows: those of browse mode that work in the texts of an
/// office program too. The user has one shortcut for them, not two.
fn lenders(layer: usize) -> Vec<(usize, Vec<&'static str>)> {
    let borrowed: &[(&str, &[(&str, &'static str)])] = match LAYER_NAMES.get(layer) {
        Some(&"office-table") => &[("browse", crate::keymap::OFFICE_TABLE_BINDINGS)],
        Some(&"read-only") => &[("browse", crate::keymap::READ_ONLY_BINDINGS)],
        Some(&OFFICE_BROWSE) => &[("browse", crate::keymap::OFFICE_BROWSE_BINDINGS), ("tab", crate::keymap::OFFICE_BROWSE_BINDINGS)],
        _ => &[],
    };
    borrowed.iter().filter_map(|(name, keys)| Some((layer_index(name)?, keys.iter().map(|(_, command)| *command).collect()))).collect()
}

/// Every shortcut in force in `layout`: the built-in ones, then those the
/// add-ons propose (`proposed`) that take nothing away, with the user's
/// changes applied in the order they were made.
fn rows(layout: Layout, proposed: &[Proposed], user: &[UserBinding]) -> Vec<Row> {
    let layers = Keymap::layers_for(layout);
    let mut rows: Vec<Row> = Keymap::for_layout(layout).bindings().map(|(g, c)| (None, *g, c.to_string(), false)).collect();
    // The braille display's keys NVDA's BRLTTY driver binds: shortcuts of every layout, in no group.
    for (name, command) in auri_braille::keys::BUILT_IN {
        if let Some(gesture) = Gesture::parse(&auri_braille::key_names::gesture(name)) {
            rows.push((None, gesture, command.to_string(), false));
        }
    }
    for (i, layer) in layers.iter().enumerate() {
        let from = lenders(i);
        // A key borrowed from browse mode is listed there.
        let lent = |g: &Gesture, c: &str| from.iter().any(|(lender, _)| layers.get(*lender).is_some_and(|l| l.keymap.command(g) == Some(c)));
        rows.extend(layer.keymap.bindings().filter(|(g, c)| !lent(g, c)).map(|(g, c)| (Some(i), *g, c.to_string(), false)));
    }
    // The keys kept for commands to come are no add-on's either.
    let kept: Vec<Gesture> = crate::keymap::RESERVED.iter().filter(|(_, _, of)| of.is_none_or(|of| of == layout)).filter_map(|(key, _, _)| Gesture::parse(key)).collect();
    for (gesture, command) in proposed {
        // Only a shortcut with the Auri modifier that is free: an add-on never takes a key away.
        let free = gesture.mods.auri
            && gesture.display_key().is_none()
            && !kept.contains(gesture)
            && !rows.iter().any(|(layer, g, _, _)| layer.is_none() && g == gesture);
        if free {
            rows.push((None, *gesture, command.clone(), false));
        }
    }
    for change in user.iter().filter(|u| u.is_for(layout)) {
        if change.unbind {
            rows.retain(|(layer, gesture, command, _)| !(*layer == change.layer && *gesture == change.gesture && *command == change.command));
        } else {
            // The shortcut now means this, wherever it could be met.
            rows.retain(|(layer, gesture, _, _)| !(*gesture == change.gesture && together(&layers, change.layer, *layer)));
            rows.push((change.layer, change.gesture, change.command.clone(), true));
        }
    }
    rows
}

/// The keys in force for `layout` with the user's changes.
pub fn effective(layout: Layout, user: &[UserBinding]) -> Bindings {
    effective_with(layout, &[], user)
}

/// The keys in force for `layout` with what the add-ons propose and the user's changes.
pub fn effective_with(layout: Layout, proposed: &[Proposed], user: &[UserBinding]) -> Bindings {
    let mut chords = Keymap::empty();
    let mut layers = Keymap::layers_for(layout);
    for layer in &mut layers {
        layer.keymap = Keymap::empty();
    }
    let rows = rows(layout, proposed, user);
    let mut display = Vec::new();
    for (layer, gesture, command, _) in &rows {
        if let Some(name) = gesture.display_key() {
            display.push((name.to_string(), command.clone()));
            continue;
        }
        match layer {
            None => chords.bind(*gesture, command.clone()),
            Some(i) => {
                if let Some(l) = layers.get_mut(*i) {
                    l.keymap.bind(*gesture, command.clone());
                }
            }
        }
    }
    // Keys for a text of an office program that are browse mode's, as the
    // user has them. A key the group has of its own stays what it is there.
    for (i, layer) in layers.iter_mut().enumerate() {
        for (lender, commands) in lenders(i) {
            for (_, gesture, command, _) in rows.iter().filter(|r| r.0 == Some(lender) && commands.contains(&r.2.as_str())) {
                if layer.keymap.command(gesture).is_none() {
                    layer.keymap.bind(*gesture, command.clone());
                }
            }
        }
        // One the user took from its command would write into the text there.
        if Some(i) == layer_index(OFFICE_BROWSE) {
            for gesture in crate::keymap::OFFICE_BROWSE_BINDINGS.iter().filter_map(|(key, _)| Gesture::parse(key)) {
                if layer.keymap.command(&gesture).is_none() {
                    layer.keymap.bind(gesture, crate::keymap::KEEP_KEY);
                }
            }
        }
    }
    Bindings { chords, layers, display }
}

/// Every shortcut in force in any layout, each once: one that is the same
/// in every layout is listed for all of them. In a stable order: by
/// command, then the built-in ones first.
pub fn listed(user: &[UserBinding]) -> Vec<Listed> {
    listed_with(&[], user)
}

/// [`listed`], with what the add-ons propose: listed as built-in shortcuts are.
pub fn listed_with(proposed: &[Proposed], user: &[UserBinding]) -> Vec<Listed> {
    let per_layout: Vec<(Layout, Vec<Row>)> = LAYOUTS.iter().map(|l| (*l, rows(*l, proposed, user))).collect();
    let mut out: Vec<Listed> = Vec::new();
    for (layout, rows) in &per_layout {
        for (layer, gesture, command, user) in rows {
            let everywhere = per_layout.iter().all(|(_, other)| other.iter().any(|r| r.0 == *layer && r.1 == *gesture && r.2 == *command));
            let entry = Listed { gesture: *gesture, command: command.clone(), layout: (!everywhere).then_some(*layout), layer: *layer, user: *user };
            if !out.iter().any(|o| o.gesture == entry.gesture && o.command == entry.command && o.layout == entry.layout && o.layer == entry.layer) {
                out.push(entry);
            }
        }
    }
    out.sort_by_key(|l| (l.command.clone(), l.user, l.layer, l.gesture.to_string(), l.layout.map(|x| x as u8)));
    out
}

/// The group a command's plain keys belong to: the one its built-in keys
/// are in, or the one of its family. `None` for a command that is reached
/// with the Auri modifier only.
pub fn home_layer(command: &str) -> Option<usize> {
    let by_key = Keymap::layers().iter().position(|l| l.keymap.bindings().any(|(_, c)| c == command));
    by_key.or_else(|| HOME_LAYERS.iter().find(|(prefix, _)| command.starts_with(prefix)).and_then(|(_, name)| layer_index(name)))
}

/// Whether the user may change the keys of this group.
pub fn editable(layer: Option<usize>) -> bool {
    layer.is_none_or(|i| LAYER_NAMES.get(i).is_some_and(|n| EDITABLE_LAYERS.contains(n)))
}

/// Why a shortcut cannot be given to a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The command is reached with the Auri modifier only, and the shortcut has none.
    NeedsAuri,
    /// The keys of the group the command belongs to cannot be changed.
    ReadOnly,
    /// The command has this shortcut already.
    SameCommand,
}

/// What stands in the way of giving a shortcut to a command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Check {
    Free,
    /// Another command has it, where both could be met.
    Taken {
        command: String,
    },
    Refused(Refusal),
}

/// Where a shortcut for `command` goes: with the Auri modifier among the
/// chords, without it into the group the command belongs to.
pub fn place(gesture: &Gesture, command: &str) -> Result<Option<usize>, Refusal> {
    // A key of a braille display is in no group: it is no key of the keyboard.
    if gesture.mods.auri || gesture.display_key().is_some() {
        return Ok(None);
    }
    match home_layer(command) {
        None => Err(Refusal::NeedsAuri),
        Some(layer) if !editable(Some(layer)) => Err(Refusal::ReadOnly),
        // The keys of review are Auri's whatever has focus: only a key of
        // the keypad may join them, or a key that types would be lost everywhere.
        Some(layer) if layer_index("review") == Some(layer) && !on_keypad(gesture.key) => Err(Refusal::NeedsAuri),
        // So are those for what Auri said, which the function keys serve.
        Some(layer) if layer_index("said") == Some(layer) && !is_function_key(gesture.key) => Err(Refusal::NeedsAuri),
        Some(layer) => Ok(Some(layer)),
    }
}

/// Whether this is a key of the numeric keypad, under the name it has while Num Lock is off or on.
fn on_keypad(key: u32) -> bool {
    key == 0xff8d || (0xff95..=0xff9f).contains(&key) || (0xffaa..=0xffb9).contains(&key)
}

/// Whether this is one of the function keys, F1 to F35.
fn is_function_key(key: u32) -> bool {
    (0xffbe..=0xffe0).contains(&key)
}

fn layouts_of(layout: Option<Layout>) -> impl Iterator<Item = Layout> {
    LAYOUTS.iter().copied().filter(move |l| layout.is_none_or(|x| x == *l))
}

/// Whether `gesture` can be given to `command` for `layout` (`None`: every
/// layout), with the user's changes so far.
pub fn check(user: &[UserBinding], gesture: &Gesture, command: &str, layout: Option<Layout>) -> Check {
    check_with(&[], user, gesture, command, layout)
}

/// [`check`], with what the add-ons propose.
pub fn check_with(proposed: &[Proposed], user: &[UserBinding], gesture: &Gesture, command: &str, layout: Option<Layout>) -> Check {
    let layer = match place(gesture, command) {
        Ok(layer) => layer,
        Err(refusal) => return Check::Refused(refusal),
    };
    let layers = Keymap::layers();
    let mut taken = None;
    let mut same = 0;
    let mut asked = 0;
    for l in layouts_of(layout) {
        asked += 1;
        for (other, g, c, _) in rows(l, proposed, user) {
            if g != *gesture || !together(&layers, layer, other) {
                continue;
            }
            if c == command {
                same += 1;
            } else if !editable(other) {
                return Check::Refused(Refusal::ReadOnly);
            } else {
                taken.get_or_insert(c);
            }
        }
    }
    match taken {
        Some(command) => Check::Taken { command },
        None if asked > 0 && same == asked => Check::Refused(Refusal::SameCommand),
        None => Check::Free,
    }
}

/// Give `gesture` to `command` for `layout`. Whatever else had the
/// shortcut where both could be met loses it, in that layout only: the
/// other layout keeps what it had. The caller has asked [`check`] first; a
/// shortcut that is refused there changes nothing here.
pub fn add(user: &mut Vec<UserBinding>, gesture: Gesture, command: &str, layout: Option<Layout>) {
    add_with(&[], user, gesture, command, layout);
}

/// [`add`], with what the add-ons propose.
pub fn add_with(proposed: &[Proposed], user: &mut Vec<UserBinding>, gesture: Gesture, command: &str, layout: Option<Layout>) {
    let Ok(layer) = place(&gesture, command) else { return };
    let layers = Keymap::layers();
    // Taking a built-in shortcut away and giving it back is no change at all.
    narrow(user, layout, |u| u.unbind && u.gesture == gesture && u.command == command && u.layer == layer);
    // What the user gave this shortcut to before, where it could be met with the new one.
    narrow(user, layout, |u| !u.unbind && u.gesture == gesture && together(&layers, layer, u.layer) && u.command != command);
    // A built-in shortcut of another command that is in the way is taken away by name.
    let mut in_the_way: Vec<(Option<usize>, String)> = Vec::new();
    for l in layouts_of(layout) {
        for (other, g, c, _) in rows(l, proposed, user) {
            if g == gesture && c != command && together(&layers, layer, other) && !in_the_way.contains(&(other, c.clone())) {
                in_the_way.push((other, c));
            }
        }
    }
    for (other, c) in in_the_way {
        user.push(UserBinding { gesture, command: c, layout, layer: other, unbind: true });
    }
    let already = layouts_of(layout).all(|l| rows(l, proposed, user).iter().any(|r| r.0 == layer && r.1 == gesture && r.2 == command));
    if !already {
        user.push(UserBinding { gesture, command: command.to_string(), layout, layer, unbind: false });
    }
}

fn overlap(a: Option<Layout>, b: Option<Layout>) -> bool {
    a.is_none() || b.is_none() || a == b
}

/// Forget the changes `chosen` picks out for `layout` (`None`: every
/// layout), and only for it: a change made for every layout stays, in its
/// place, for each of the other layouts.
fn narrow(user: &mut Vec<UserBinding>, layout: Option<Layout>, chosen: impl Fn(&UserBinding) -> bool) {
    let mut kept = Vec::with_capacity(user.len());
    for change in user.drain(..) {
        if !chosen(&change) || !overlap(change.layout, layout) {
            kept.push(change);
        } else if let (None, Some(taken)) = (change.layout, layout) {
            kept.extend(LAYOUTS.iter().filter(|l| **l != taken).map(|l| UserBinding { layout: Some(*l), ..change.clone() }));
        }
    }
    *user = kept;
}

/// Take a shortcut away from a command: one the user added is forgotten,
/// a built-in one is recorded as taken away. `layout` and `layer` are those
/// the shortcut is listed with.
pub fn remove(user: &mut Vec<UserBinding>, gesture: Gesture, command: &str, layout: Option<Layout>, layer: Option<usize>) {
    remove_with(&[], user, gesture, command, layout, layer);
}

/// [`remove`], with what the add-ons propose: a proposed shortcut is taken away as a built-in one is.
pub fn remove_with(proposed: &[Proposed], user: &mut Vec<UserBinding>, gesture: Gesture, command: &str, layout: Option<Layout>, layer: Option<usize>) {
    if !editable(layer) {
        return;
    }
    narrow(user, layout, |u| !u.unbind && u.gesture == gesture && u.command == command && u.layer == layer);
    let still = layouts_of(layout).any(|l| rows(l, proposed, user).iter().any(|r| r.0 == layer && r.1 == gesture && r.2 == command));
    if still {
        user.push(UserBinding { gesture, command: command.to_string(), layout, layer, unbind: true });
    }
}

#[cfg(test)]
#[path = "user_tests.rs"]
mod tests;
