//! What add-ons ask beyond the focus: the objects around one they know,
//! their text, acting on them, the keyboard, and other ways to say things.
//!
//! An add-on names an object by a number it was given with it (a handle).
//! The numbers are kept here, for as many objects as add-ons plausibly
//! work with at a time; when there are more, all are forgotten, and an
//! add-on that still names one is told it is not there.

use super::*;
use auri_ax::{Protection, Rect, TextUnit};
use auri_control::addon_wire::{Action, Bounds, Status, TextAnswer, TextGet, TextPart, Which};
use std::collections::HashMap;

/// How many objects are known by a number at a time.
const MOST_HANDLES: usize = 4096;
/// How many objects one answer to `object.children` holds.
const CHILDREN_AT_ONCE: usize = 20;
/// How many characters of a text one answer holds.
const MOST_TEXT: i32 = 8000;
/// How many characters of its name, its description and its value an add-on is told of an object.
const MOST_WORDS: usize = 1000;
/// How many characters are typed for an add-on at once.
const MOST_TYPED: usize = 2000;

/// The numbers add-ons name objects by.
#[derive(Default)]
pub(super) struct Handles {
    nodes: HashMap<u64, NodeId>,
    numbers: HashMap<NodeId, u64>,
    last: u64,
}

impl Handles {
    fn of(&mut self, node: &NodeId) -> u64 {
        if let Some(number) = self.numbers.get(node) {
            return *number;
        }
        if self.nodes.len() >= MOST_HANDLES {
            self.nodes.clear();
            self.numbers.clear();
        }
        self.last += 1;
        self.nodes.insert(self.last, node.clone());
        self.numbers.insert(node.clone(), self.last);
        self.last
    }
}

/// The keys held with a key, and the key, of `control+shift+t`. None when
/// it names something that is no key to press for an add-on: the Auri key
/// runs Auri's commands, which are asked for by their names.
pub(in crate::core) fn keys_of(keys: &str) -> Option<(Vec<&'static str>, String)> {
    let lower = keys.trim().to_lowercase();
    // The plus key itself is the last of `control++`.
    let (held, key) = match lower.strip_suffix("++") {
        Some(held) => (held, "+"),
        None if lower == "+" => ("", "+"),
        None => lower.rsplit_once('+').unwrap_or(("", lower.as_str())),
    };
    let mut modifiers = Vec::new();
    for name in held.split('+').map(str::trim).filter(|name| !name.is_empty()) {
        modifiers.push(match name {
            "control" | "ctrl" => "control",
            "alt" => "alt",
            "shift" => "shift",
            "super" => "super",
            _ => return None,
        });
    }
    let key = key.trim();
    (!key.is_empty()).then(|| (modifiers, key.to_string()))
}

impl<P: Provider> Core<P> {
    /// `snapshot` as an add-on is told of it, with the number it names it by.
    pub(in crate::core) fn addon_object(&self, snapshot: &Snapshot, application: &str) -> Object {
        let mut object = object_of(snapshot, application);
        // A whole paragraph may be an object's name: as much of it as an answer of many objects has room for.
        let cut = |text: &mut String| {
            if let Some((end, _)) = text.char_indices().nth(MOST_WORDS) {
                text.truncate(end);
            }
        };
        cut(&mut object.name);
        cut(&mut object.description);
        if let Some(value) = object.value.as_mut() {
            cut(value);
        }
        if let Some(node) = snapshot.node.as_ref() {
            object.handle = self.addons.handles.lock().unwrap_or_else(std::sync::PoisonError::into_inner).of(node);
        }
        object.children = u32::try_from(snapshot.child_count).unwrap_or(0);
        object
    }

    /// The object an add-on names by `handle` (0: the one with the focus),
    /// when it is one add-ons may know of now.
    fn addon_node(&self, handle: u64) -> Option<NodeId> {
        if self.hidden_from_addons() {
            return None;
        }
        let node = match handle {
            0 => self.tracker.focus.clone(),
            number => self.addons.handles.lock().unwrap_or_else(std::sync::PoisonError::into_inner).nodes.get(&number).cloned(),
        }?;
        (!self.asleep.contains(&node.app)).then_some(node)
    }

    /// The object `node` is, read now, as an add-on is told of it.
    async fn addon_read(&self, node: &NodeId) -> Option<Object> {
        if self.asleep.contains(&node.app) {
            return None;
        }
        let snapshot = self.provider.snapshot(node).await.ok().filter(|s| !s.is_unreadable())?;
        let application = if self.tracker.focus.as_ref().is_some_and(|focus| focus.app == node.app) {
            self.addon_application()
        } else {
            self.provider.application_name(node).await.unwrap_or_default()
        };
        Some(self.addon_object(&snapshot, &application))
    }

    /// Where `node` is on the screen, as an add-on is told of it: where its
    /// application tells. A toolkit that tells places in its window only
    /// (GTK 4) has them moved by where the active window is, as the visual
    /// highlight and content recognition move them; `None` where that is
    /// not known either, or the object has no size.
    pub(in crate::core) async fn addon_bounds(&self, node: &NodeId) -> Option<Bounds> {
        let rect = match self.frame_place(node).await? {
            ScreenArea::Screen(rect) => rect,
            ScreenArea::ActiveWindow(rect) => {
                let window = self.host.as_ref()?.active_window_area().await?;
                Rect { x: rect.x.saturating_add(window.x), y: rect.y.saturating_add(window.y), ..rect }
            }
        };
        let (width, height) = (rect.width.unsigned_abs(), rect.height.unsigned_abs());
        (rect.width > 0 && rect.height > 0).then_some(Bounds { x: rect.x, y: rect.y, width, height })
    }

    async fn addon_which(&mut self, which: Which, of: u64) -> Option<NodeId> {
        if self.hidden_from_addons() {
            return None;
        }
        match which {
            Which::Focus => self.tracker.focus.clone(),
            Which::Navigator => self.navigator_seen().or_else(|| self.tracker.focus.clone()),
            Which::Window => match self.window_title.as_ref() {
                Some((window, _)) => Some(window.clone()),
                None => self.provider.active_window().await.ok().flatten(),
            },
            Which::Parent => self.provider.snapshot(&self.addon_node(of)?).await.ok()?.parent,
            Which::FirstChild => self.provider.child_at(&self.addon_node(of)?, 0).await.ok().flatten(),
            Which::LastChild => {
                let node = self.addon_node(of)?;
                let count = self.provider.child_count(&node).await.ok()?;
                self.provider.child_at(&node, count.checked_sub(1)?).await.ok().flatten()
            }
            Which::Next | Which::Previous => {
                let node = self.addon_node(of)?;
                let parent = self.provider.snapshot(&node).await.ok()?.parent?;
                let index = self.provider.index_in_parent(&node).await.ok()?;
                let beside = if which == Which::Next { index.checked_add(1)? } else { index.checked_sub(1)? };
                self.provider.child_at(&parent, beside).await.ok().flatten()
            }
        }
    }

    async fn addon_children(&mut self, of: u64, from: u32) -> (Vec<Object>, bool) {
        let Some(node) = self.addon_node(of) else { return (Vec::new(), false) };
        let count = self.provider.child_count(&node).await.unwrap_or(0);
        let from = from as usize;
        let until = count.min(from.saturating_add(CHILDREN_AT_ONCE));
        let mut objects = Vec::new();
        for index in from..until {
            if let Ok(Some(child)) = self.provider.child_at(&node, index).await {
                objects.extend(self.addon_read(&child).await);
            }
        }
        (objects, until < count)
    }

    async fn addon_act(&mut self, of: u64, action: Action) -> bool {
        // An object is acted on by its number only: the focus is named by the one it was told with.
        let Some(node) = Some(of).filter(|of| *of != 0).and_then(|of| self.addon_node(of)) else { return false };
        match action {
            Action::Activate => self.provider.activate(&node).await.unwrap_or(false),
            Action::Focus => self.provider.grab_focus(&node).await.unwrap_or(false),
            Action::Scroll => self.provider.scroll_into_view(&node).await.is_ok(),
            Action::Menu => self.provider.context_menu(&node).await.unwrap_or(false),
        }
    }

    /// A part of a text. Nothing of a field made for passwords, and
    /// nothing of one that shows only the characters that stand for hidden ones.
    async fn addon_text(&mut self, ask: TextGet) -> Option<TextAnswer> {
        let node = self.addon_node(ask.of)?;
        let subject = self.provider.snapshot(&node).await.ok()?;
        if subject.protection == Protection::Protected {
            return None;
        }
        let state = self.provider.text_state(&node).await.ok()?;
        let length = state.length.max(0);
        let at = ask.at.unwrap_or(state.caret).clamp(0, length);
        let (start, end, text) = match ask.part {
            TextPart::State => (at, at, String::new()),
            TextPart::Line | TextPart::Paragraph => {
                let unit = if ask.part == TextPart::Line { TextUnit::Line } else { TextUnit::Paragraph };
                let span = self.provider.text_unit(&node, at, unit).await.ok()?;
                (span.start, span.end, span.text)
            }
            TextPart::Character | TextPart::Word => {
                let line = self.provider.text_unit(&node, at, TextUnit::Line).await.ok()?;
                let inside = usize::try_from(at.saturating_sub(line.start)).unwrap_or(0);
                if ask.part == TextPart::Character {
                    match auri_text::char_at(&line.text, inside) {
                        Some(c) => (at, at.saturating_add(1), c.to_string()),
                        None => (at, at, String::new()),
                    }
                } else {
                    let word = auri_text::word_at(&line.text, inside);
                    let place = |n: usize| line.start.saturating_add(i32::try_from(n).unwrap_or(0));
                    (place(word.start), place(word.end), auri_text::slice(&line.text, word.start, word.end).to_string())
                }
            }
            TextPart::Selection | TextPart::Range | TextPart::All => {
                let (start, end) = match ask.part {
                    TextPart::Selection => state.selection.unwrap_or((at, at)),
                    TextPart::Range => (at, ask.end.unwrap_or(length)),
                    _ => (0, length),
                };
                let start = start.clamp(0, length);
                let end = end.clamp(start, length).min(start.saturating_add(MOST_TEXT));
                let text = if end > start { self.provider.text_range(&node, start, end).await.ok()? } else { String::new() };
                (start, end, text)
            }
        };
        let hidden = subject.protection != Protection::None && matches!(auri_text::classify(&text, false), auri_text::Content::Masked(_));
        (!hidden).then_some(TextAnswer { text, start, end, caret: state.caret, length: state.length, selection: state.selection })
    }

    /// Give the keyboard back to the user, when an add-on holds it.
    pub(in crate::core) fn addon_release_keys(&mut self) {
        if self.addons.holding.take().is_some() {
            if let Some(switch) = self.input_help.as_ref() {
                let _ = switch(false);
            }
        }
    }

    /// A key was pressed while every key is given to the state owner:
    /// true when an add-on holds the keyboard, which is told of it.
    /// Escape gives the keyboard back, whatever the add-on does with it.
    pub(in crate::core) fn addon_holds_key(&mut self, gesture: &str) -> bool {
        let Some(addon) = self.addons.holding.clone() else { return false };
        let told = self.addons.keeper.as_ref().is_some_and(|keeper| keeper.key(&addon, gesture));
        if !told || gesture == "escape" {
            self.addon_release_keys();
        }
        true
    }

    fn addon_hold_keys(&mut self, addon: String, on: bool) -> bool {
        if !on {
            let held = self.addons.holding.as_deref() == Some(addon.as_str());
            if held {
                self.addon_release_keys();
            }
            return held;
        }
        if self.addons.holding.as_deref() == Some(addon.as_str()) {
            return true;
        }
        // Not while input help or another add-on has the keys, and not where add-ons are told nothing.
        if self.helping || self.addons.holding.is_some() || self.hidden_from_addons() {
            return false;
        }
        let switched = self.input_help.as_ref().is_some_and(|switch| switch(true));
        if switched {
            self.addons.holding = Some(addon);
        }
        switched
    }

    fn addon_speech_rules(&mut self, addon: &str, rules: Vec<auri_control::addon_wire::SpeechRule>) -> bool {
        use auri_pronounce::{Dictionary, Entry, EntryKind};
        let Some(pronouncer) = self.speech.pronouncer() else { return false };
        let entries: Vec<Entry> = rules
            .into_iter()
            .map(|rule| Entry {
                pattern: rule.pattern,
                replacement: rule.replacement,
                comment: String::new(),
                case_sensitive: rule.case_sensitive,
                kind: match rule.kind.as_str() {
                    "word" => EntryKind::WholeWord,
                    "regex" => EntryKind::Regex,
                    _ => EntryKind::Anywhere,
                },
            })
            .collect();
        // One that is no pattern refuses them all: half of an add-on's rules is not what it meant.
        if entries.iter().any(|entry| entry.pattern.is_empty() || entry.compile().is_err()) {
            return false;
        }
        pronouncer.write().unwrap_or_else(std::sync::PoisonError::into_inner).set_addon_rules(addon, Dictionary::new(entries));
        true
    }

    /// What is about to be said, as the add-ons that are asked have it
    /// said: `None` leaves it as it is. Their own words are not asked about.
    pub(in crate::core) fn addons_filtered(&self, text: &str) -> Option<String> {
        let keeper = self.addons.keeper.as_ref().filter(|keeper| !self.addons.speaking && keeper.running() && keeper.filters())?;
        if self.hidden_from_addons() {
            return None;
        }
        keeper.filter(text).filter(|new| new != text)
    }

    /// What an add-on asks beyond the focus, speech and the clipboard.
    pub(in crate::core) async fn addon_reach(&mut self, ask: AddonAsk) {
        match ask {
            AddonAsk::Object { which, of, reply } => {
                let object = match self.addon_which(which, of).await {
                    // One object asked for is told with where it is; those of `object.children` are not.
                    Some(node) => match self.addon_read(&node).await {
                        Some(object) => Some(Object { bounds: self.addon_bounds(&node).await, ..object }),
                        None => None,
                    },
                    None => None,
                };
                let _ = reply.send(object);
            }
            AddonAsk::Children { of, from, reply } => {
                let _ = reply.send(self.addon_children(of, from).await);
            }
            AddonAsk::Act { of, action, reply } => {
                let _ = reply.send(self.addon_act(of, action).await);
            }
            AddonAsk::Text { ask, reply } => {
                let _ = reply.send(self.addon_text(ask).await);
            }
            AddonAsk::SetCaret { of, offset, reply } => {
                let done = match self.addon_node(of) {
                    Some(node) => self.provider.set_caret(&node, offset).await.is_ok(),
                    None => false,
                };
                let _ = reply.send(done);
            }
            AddonAsk::Insert { of, text, at, reply } => {
                let done = match self.addon_node(of) {
                    Some(node) => {
                        let at = match at {
                            Some(at) => Some(at),
                            None => self.provider.text_state(&node).await.ok().map(|state| state.caret),
                        };
                        match at {
                            Some(at) => self.provider.insert_text(&node, at, &text).await.unwrap_or(false),
                            None => false,
                        }
                    }
                    None => false,
                };
                let _ = reply.send(done);
            }
            AddonAsk::SendKey { keys, reply } => {
                let typed = match keys_of(&keys).filter(|_| !self.hidden_from_addons()) {
                    Some((modifiers, key)) => self.typing.as_ref().is_some_and(|typing| typing(Typing::Key { key, modifiers })),
                    None => false,
                };
                let _ = reply.send(typed);
            }
            AddonAsk::Type { text, reply } => {
                let text: String = text.chars().take(MOST_TYPED).collect();
                let typed = !text.is_empty() && !self.hidden_from_addons() && self.typing.as_ref().is_some_and(|typing| typing(Typing::Text(text)));
                let _ = reply.send(typed);
            }
            AddonAsk::HoldKeys { addon, on, reply } => {
                let held = self.addon_hold_keys(addon, on);
                if let Some(reply) = reply {
                    let _ = reply.send(held);
                }
            }
            AddonAsk::Open { what, reply } => {
                let shown = !self.hidden_from_addons() && self.windows && self.interface.as_ref().is_some_and(|open| open(what));
                let _ = reply.send(shown);
            }
            AddonAsk::Status(reply) => {
                let hidden = self.hidden_from_addons();
                let _ = reply.send(Status {
                    browse_mode: (!hidden && self.browse.document.is_some()).then(|| self.in_browse_mode()),
                    speech_mode: self.speech_mode.key().to_string(),
                    braille_cells: u32::try_from(self.braille_cells()).unwrap_or(0),
                    language: self.cfg.language.code().to_string(),
                });
            }
            AddonAsk::SpeechRules { addon, rules, reply } => {
                let set = self.addon_speech_rules(&addon, rules);
                if let Some(reply) = reply {
                    let _ = reply.send(set);
                }
            }
            // The rest is answered in `on_addon_ask`.
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_for_an_add_on_is_written_with_the_keys_held_with_it() {
        assert_eq!(keys_of("Control+Shift+T"), Some((vec!["control", "shift"], "t".to_string())));
        assert_eq!(keys_of("ctrl+f4"), Some((vec!["control"], "f4".to_string())));
        assert_eq!(keys_of("enter"), Some((Vec::new(), "enter".to_string())));
        assert_eq!(keys_of("control++"), Some((vec!["control"], "+".to_string())));
        assert_eq!(keys_of("+"), Some((Vec::new(), "+".to_string())));
        // The Auri key runs Auri's commands: no add-on presses it.
        for no in ["auri+q", "hyper+a", "", "control+"] {
            assert_eq!(keys_of(no), None, "{no}");
        }
    }

    #[test]
    fn an_object_keeps_its_number_until_there_are_too_many() {
        let mut handles = Handles::default();
        let (a, b) = (auri_testkit_node(1), auri_testkit_node(2));
        let first = handles.of(&a);
        assert_eq!((handles.of(&a), handles.of(&b)), (first, first + 1));
        assert_eq!(handles.nodes.get(&first), Some(&a));
        for n in 3..(MOST_HANDLES as u32 + 3) {
            handles.of(&auri_testkit_node(n));
        }
        // All were forgotten: the old number names nothing, and no new object takes it.
        assert_eq!(handles.nodes.get(&first), None);
        assert!(handles.of(&a) > first + 1);
    }

    fn auri_testkit_node(n: u32) -> NodeId {
        NodeId { app: ":1.7".into(), path: format!("/node/{n}").into(), generation: 0 }
    }
}
