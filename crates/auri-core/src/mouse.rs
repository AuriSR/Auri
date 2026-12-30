//! NVDA's mouse tracking: as the pointer moves, the text under it is said,
//! as NVDA's `mouseHandler` and its objects' `event_mouseMove` say it.
//!
//! The window system tells where the pointer went and which application
//! window is there ([`PointerNews`]); the provider finds the object in that
//! window that is at the point (NVDA's object from point), and the part of
//! its text there: the character, word, line or paragraph, as the setting
//! has it (NVDA's mouse text unit). Where a desktop tells only the place
//! inside a window, the provider also finds out where on the screen that is
//! ([`PointerNews::MovedIn`]). An object without text there is said by
//! its name, value and description (NVDA's `basicText`). What was said is
//! not said again while the pointer stays on it; anything else cuts off what
//! was being said, as NVDA cancels speech before it speaks it. The object
//! the pointer comes onto is said first when NVDA's "Report object when
//! mouse enters it" is on. A button going down stops speech. What Auri
//! does with the pointer itself comes back as a program's: see [`mouse_act`].
//!
//! Moves come in faster than they can be read: only the last of those that
//! wait is read (NVDA's `pumpAll` reads the last position). Nothing is
//! followed while tracking is off (NVDA+M), nor in an application in sleep
//! mode, nor below a lock screen (the provider answers nothing there).

use super::*;
use auri_ax::{PointerInWindow, ScreenWindow, TextUnit};
use auri_control::{MouseTextUnit, SettingValue};
use auri_i18n::{mouse_text, MouseMessage};
use auri_text::{classify, Content};

/// What the window system tells of the pointer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PointerNews {
    /// The pointer moved to `x`, `y` of the screen, over the application
    /// window `window` (`None`: over none, the desktop itself); `injected`
    /// when a program sent the move, not a mouse. With when it was told.
    Moved { x: i32, y: i32, window: Option<ScreenWindow>, injected: bool, at: Instant },
    /// The pointer moved, and the desktop tells only where in a window it is
    /// (GNOME, in a Wayland session). With when it was told.
    MovedIn { pointer: PointerInWindow, at: Instant },
    /// Where the pointer is before it moved at all, as a move there would be told.
    Rests(Box<PointerNews>),
    /// The left or right button went down; `injected` when a program pressed it.
    Pressed { button: MouseButton, injected: bool },
    /// The left or right button came up.
    Released { button: MouseButton },
    /// The pointer took another shape: the name its cursor was given, empty
    /// when it was given none.
    Shape(String),
}

/// The buttons of the pointer that are followed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
}

impl PointerNews {
    fn is_move(&self) -> bool {
        matches!(self, PointerNews::Moved { .. } | PointerNews::MovedIn { .. })
    }
}

impl MouseButton {
    pub(super) fn index(self) -> usize {
        match self {
            MouseButton::Left => 0,
            MouseButton::Right => 1,
        }
    }
}

/// A window the pointer was over, with its top-level object and how far
/// that lies from the corner of the screen, when an application shows it,
/// and when that was asked.
type WindowFound = (ScreenWindow, Option<(NodeId, (i32, i32))>, Tick);

/// The pointer, as far as it was followed.
#[derive(Default)]
pub(super) struct Mouse {
    pub(super) news: Option<mpsc::UnboundedReceiver<PointerNews>>,
    /// The window under the pointer last, with its top-level object and how
    /// far that lies from the corner of the screen (`None` when no
    /// application on the bus shows it), and when that was asked.
    window: Option<WindowFound>,
    /// How far the window under the pointer lies from the corner of the screen.
    offset: Option<(i32, i32)>,
    /// The last move told, followed or not, or where the pointer was at first.
    last: Option<PointerNews>,
    /// The object the pointer is on.
    object: Option<NodeId>,
    /// What was said of it last: the part of its text, or `None` for its name and value.
    said: Option<(NodeId, Option<(i32, i32)>)>,
    /// The application last asked where a character is by its place, and when.
    asked_place: Option<(Arc<str>, Instant)>,
    /// Whether the left and the right button are down.
    pub(super) down: [bool; 2],
    /// Until when what a program does with the pointer is taken for what
    /// Auri did, and whether a move then is read.
    pub(super) own: Option<(Tick, bool)>,
    /// The name of the pointer's shape, when it has one.
    pub(super) shape: Option<String>,
    /// When the shape is said, once it stayed so long.
    pub(super) shape_due: Option<Tick>,
}

/// How long after Auri asked where a character is a page that loads again is
/// taken for that question's work: Chromium builds its tree anew, busy and
/// loaded as for a new page, the first time it is asked.
const ASKED_PAGE_RELOAD: Duration = Duration::from_secs(3);

/// How long a window no application on the bus showed is taken for none
/// while the pointer stays in it: one that is starting shows itself later.
const WINDOW_RETRY: Duration = Duration::from_secs(2);

/// The news that wait, the last move alone of the moves among them.
pub(super) async fn next_news(news: &mut Option<mpsc::UnboundedReceiver<PointerNews>>) -> Vec<PointerNews> {
    let Some(rx) = news else { return std::future::pending().await };
    let Some(first) = rx.recv().await else {
        *news = None;
        return std::future::pending().await;
    };
    let mut all = vec![first];
    while let Ok(n) = rx.try_recv() {
        all.push(n);
    }
    let last_move = all.iter().rposition(PointerNews::is_move);
    all.into_iter().enumerate().filter(|(i, n)| !n.is_move() || Some(*i) == last_move).map(|(_, n)| n).collect()
}

/// What is said of text: nothing when it is blank (NVDA says nothing then).
fn speakable(language: auri_i18n::Language, text: &str) -> Option<String> {
    // An object inside the text (U+FFFC) is no text of its own, as NVDA has it: the pointer on it finds the object.
    let text: String = text.chars().filter(|c| *c != OBJECT).collect();
    match classify(&text, false) {
        Content::Blank => None,
        Content::Masked(n) => Some(auri_i18n::text(language, &Message::HiddenCount { count: n as i32 })),
        Content::Text(t) => Some(t.trim().to_string()),
    }
}

/// The character that stands for an object inside a text.
const OBJECT: char = '\u{fffc}';

/// NVDA's `basicText` of an object: its name, value and description.
fn basic_text(subject: &Snapshot) -> String {
    let value = subject.value.as_ref().map(|v| v.text.clone().unwrap_or_else(|| v.current.to_string())).unwrap_or_default();
    [subject.name.as_str(), value.as_str(), subject.description.as_str()].into_iter().filter(|t| !t.trim().is_empty()).collect::<Vec<_>>().join(" ")
}

impl<P: Provider> Core<P> {
    /// Follow the pointer the window system tells of.
    pub fn with_pointer(mut self, news: mpsc::UnboundedReceiver<PointerNews>) -> Self {
        self.mouse.news = Some(news);
        self
    }

    /// Whether what the pointer does is followed: tracking is on, and a
    /// move or click a program sent is not left alone.
    fn follows_pointer(&self, injected: bool) -> bool {
        self.cfg.mouse.tracking && !(injected && self.cfg.mouse.ignore_injected)
    }

    /// Whether a move is read: one of Auri's own (`own`) when it says so, any other as tracking has it.
    fn reads_move(&self, own: Option<bool>, injected: bool) -> bool {
        own.filter(|_| injected).unwrap_or_else(|| self.follows_pointer(injected))
    }

    pub(super) async fn on_pointer(&mut self, news: Vec<PointerNews>) {
        for n in news {
            // What Auri did itself is not a program's: a press of its own stops nothing (NVDA's own
            // clicks are let alone), a move of its own is read when it put the pointer somewhere.
            let own = self.own_pointer();
            if n.is_move() {
                self.mouse.last = Some(n.clone());
            }
            // No Wayland desktop tells who moved the pointer: soon after Auri moved it, it was Auri.
            let by_program = |injected: bool| injected || (self.cfg.wayland && own.is_some());
            match n {
                PointerNews::Pressed { button, injected } => {
                    self.mouse.down[button.index()] = true;
                    if !(injected && own.is_some()) && self.follows_pointer(injected) {
                        self.stop_say_all();
                        self.stop_reading();
                        self.speech.cancel_all();
                    }
                }
                PointerNews::Released { button } => self.mouse.down[button.index()] = false,
                PointerNews::Moved { x, y, window, injected, at } => {
                    if self.reads_move(own, by_program(injected)) {
                        self.pointer_moved(x, y, window, at).await;
                    }
                }
                PointerNews::MovedIn { pointer, at } => {
                    if self.reads_move(own, by_program(false)) {
                        self.pointer_moved_in(&pointer, at).await;
                    }
                }
                PointerNews::Rests(place) => self.mouse.last = Some(*place),
                PointerNews::Shape(name) => self.shape_changed(name),
            }
        }
    }

    /// How far the window under the pointer lies from the corner of the
    /// screen, when `node` is the object the pointer is on there.
    pub(super) fn pointer_window_offset(&self, node: &NodeId) -> Option<(i32, i32)> {
        self.mouse.offset.filter(|_| self.mouse.object.as_ref() == Some(node))
    }

    /// The top-level object of the window under the pointer, and its place
    /// on the screen; asked anew only when another window is there, or it moved.
    async fn mouse_window(&mut self, window: ScreenWindow) -> Option<(NodeId, (i32, i32))> {
        if let Some((known, found, asked)) = &self.mouse.window {
            if *known == window && (found.is_some() || asked.elapsed() < WINDOW_RETRY) {
                return found.clone();
            }
        }
        let found = match self.provider.window_at(&window).await {
            Ok(found) => found,
            // Asked again at the next move.
            Err(_) => return None,
        };
        self.mouse.window = Some((window, found.clone(), Tick::now()));
        found
    }

    async fn pointer_moved(&mut self, x: i32, y: i32, window: Option<ScreenWindow>, at: Instant) {
        let found = match window {
            Some(window) => self.mouse_window(window).await,
            None => None,
        };
        self.pointer_at_place(x, y, found, at).await;
    }

    /// The same, where the desktop tells only where in a window the pointer is.
    async fn pointer_moved_in(&mut self, pointer: &PointerInWindow, at: Instant) {
        // Where it is cannot be told, or is not answered: what was said stays said.
        let Ok(Some(pointed)) = self.provider.pointed(pointer).await else { return };
        let (x, y) = pointed.at;
        self.pointer_at_place(x, y, pointed.window.map(|top| (top.node, top.offset)), at).await;
    }

    /// Where the pointer is on the screen, in a session whose desktop tells
    /// of its moves alone; `None` before it told anything.
    pub(super) async fn pointer_place(&self) -> Option<(i32, i32)> {
        match self.mouse.last.as_ref()? {
            PointerNews::Moved { x, y, .. } => Some((*x, *y)),
            PointerNews::MovedIn { pointer, .. } => self.provider.pointed(pointer).await.ok().flatten().map(|pointed| pointed.at),
            _ => None,
        }
    }

    /// The pointer is at `x`, `y` of the screen, over the window `found`.
    async fn pointer_at_place(&mut self, x: i32, y: i32, found: Option<(NodeId, (i32, i32))>, at: Instant) {
        self.mouse.offset = found.as_ref().map(|(_, offset)| *offset);
        let Some((root, (dx, dy))) = found else {
            // Over nothing that is read: what comes next is new again.
            (self.mouse.object, self.mouse.said) = (None, None);
            return;
        };
        let (x, y) = (x - dx, y - dy);
        let node = match self.provider.object_at(&root, x, y).await {
            Ok(Some(node)) => node,
            Ok(None) => root,
            Err(AxError::Gone) => {
                self.mouse.window = None;
                return;
            }
            Err(_) => return,
        };
        if self.asleep.contains(&node.app) || self.provider.withheld(&node).await {
            return;
        }
        let entered = self.mouse.object.as_ref() != Some(&node);
        self.mouse.object = Some(node.clone());
        // An object come onto is new, as NVDA's object made from the point is: what was said of
        // the one before, also of this one when the pointer was here before, is said again.
        if entered {
            self.mouse.said = None;
        }
        if self.cfg.review_follow_mouse && entered {
            self.review_to_object(node.clone());
        }
        let mut cut_off = false;
        if entered && self.cfg.mouse.report_object {
            cut_off = self.say_pointer_object(&node, at).await;
        }
        let Some((range, text)) = self.text_under_pointer(&node, x, y).await else { return };
        let said = (node.clone(), range);
        if self.mouse.said.as_ref() == Some(&said) {
            return;
        }
        self.mouse.said = Some(said);
        let Some(text) = speakable(self.cfg.language, &text) else { return };
        // What the object was said as comes first; the text after it, as NVDA queues it.
        let priority = if cut_off { Priority::Normal } else { Priority::Interrupt };
        self.say(Presentation::message(text), Some(node), Some(at), None, priority, false);
    }

    /// The object the pointer came onto, said as NVDA speaks an object the
    /// mouse enters; true when something was said.
    async fn say_pointer_object(&mut self, node: &NodeId, at: Instant) -> bool {
        let Ok(subject) = self.provider.snapshot(node).await else { return false };
        if subject.is_unreadable() {
            return false;
        }
        let details = self.provider.details(subject).await;
        let p = present(&details, Reason::Focus, &Context::default(), &self.cfg.settings);
        self.say(p, Some(node.clone()), Some(at), None, Priority::Interrupt, false).is_some()
    }

    /// The part of the text of `node` at the point `x`, `y` of its window,
    /// as much of it as the setting says, with where it is in the text; an
    /// object that has no text gives its name, value and description
    /// (`None` for where). `None` when the point is on none of its text.
    async fn text_under_pointer(&mut self, node: &NodeId, x: i32, y: i32) -> Option<(Option<(i32, i32)>, String)> {
        self.mouse.asked_place = Some((node.app.clone(), Instant::now()));
        match self.provider.offset_at_point(node, x, y).await {
            Ok(offset) if offset >= 0 => self.text_unit_at(node, offset).await.map(|(start, end, text)| (Some((start, end)), text)),
            // An object with text, but none of it is there. The labels of Qt Quick never say that any is.
            Ok(_) => {
                let subject = self.provider.snapshot(node).await.ok()?;
                (subject.toolkit == auri_ax::Toolkit::Qt && subject.role() == Role::Label).then(|| (None, basic_text(&subject)))
            }
            // Qt says of an object without text that there is none, though it answers all else.
            Err(AxError::NotSupported | AxError::Gone) => self.provider.snapshot(node).await.ok().map(|subject| (None, basic_text(&subject))),
            Err(_) => None,
        }
    }

    /// Auri just asked the application of `document` where a character is:
    /// the page may load again for that alone (Chromium).
    pub(super) fn asked_place_lately(&self, document: &NodeId) -> bool {
        self.mouse.asked_place.as_ref().is_some_and(|(app, at)| *app == document.app && at.elapsed() < ASKED_PAGE_RELOAD)
    }

    /// The character, word, line or paragraph of the text of `node` that
    /// `offset` is in: its start, end and text.
    async fn text_unit_at(&self, node: &NodeId, offset: i32) -> Option<(i32, i32, String)> {
        let unit = match self.cfg.mouse.text_unit {
            MouseTextUnit::Paragraph => TextUnit::Paragraph,
            _ => TextUnit::Line,
        };
        let span = self.provider.text_unit(node, offset, unit).await.ok()?;
        let inside = usize::try_from(offset - span.start).ok()?;
        let chars: Vec<char> = span.text.chars().collect();
        let range = match self.cfg.mouse.text_unit {
            MouseTextUnit::Line => return Some((span.start, span.end, span.text)),
            // NVDA's paragraph ends at a line break, where a toolkit's may not (GTK 4's label).
            MouseTextUnit::Paragraph => auri_text::paragraph_at(&span.text, inside),
            MouseTextUnit::Word => auri_text::layout::word_around(&chars, inside),
            MouseTextUnit::Character if inside < chars.len() => auri_text::Range { start: inside, end: inside + 1 },
            MouseTextUnit::Character => return None,
        };
        let text: String = chars.get(range.start..range.end)?.iter().collect();
        let start = span.start + i32::try_from(range.start).ok()?;
        Some((start, start + i32::try_from(range.len()).ok()?, text))
    }

    /// Whether where the pointer goes is told here: always on X11, and by some desktops of Wayland.
    pub(super) fn pointer_is_told(&self) -> bool {
        !self.cfg.wayland || self.mouse.news.is_some()
    }

    /// NVDA+M: mouse tracking on and off.
    pub(super) fn toggle_mouse_tracking(&mut self, at: Instant) {
        if !self.pointer_is_told() {
            return self.say_result(&self.msg(Message::NotInWayland), Some(at));
        }
        let on = !self.cfg.mouse.tracking;
        self.cfg.mouse.tracking = on;
        (self.mouse.object, self.mouse.said) = (None, None);
        self.say_result(&mouse_text(self.cfg.language, &MouseMessage::Tracking(on)).unwrap_or_default(), Some(at));
        self.keep_setting("mouse.tracking", SettingValue::Bool(on));
    }

    /// NVDA's toggle of the mouse text unit: the character, word, line, paragraph, and the character again.
    pub(super) fn cycle_mouse_text_unit(&mut self, at: Instant) {
        if !self.pointer_is_told() {
            return self.say_result(&self.msg(Message::NotInWayland), Some(at));
        }
        let next = self.cfg.mouse.text_unit.next();
        self.cfg.mouse.text_unit = next;
        self.mouse.said = None;
        self.say_result(&mouse_text(self.cfg.language, &MouseMessage::TextUnit(next.key())).unwrap_or_default(), Some(at));
        self.keep_setting("mouse.text_unit", SettingValue::Text(next.key().into()));
    }
}
