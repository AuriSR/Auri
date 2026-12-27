//! Beyond the focus: the objects around one the add-on knows, their text,
//! acting on them, and the keyboard.

use crate::proto::{self, method, Action, Object, TextAnswer, TextPart, Which};
use crate::{Auri, Error};
use serde_json::{json, Value};

/// The most objects [`Auri::children`] brings: a list of thousands is asked for a part at a time.
const MOST_CHILDREN: usize = 2000;

fn params<T: serde::Serialize>(what: &T) -> Value {
    serde_json::to_value(what).unwrap_or(Value::Null)
}

/// The handle of the object meant, where the focus is meant by none.
fn handle(of: Option<&Object>) -> u64 {
    of.map_or(0, |object| object.handle)
}

impl Auri {
    fn object_asked(&self, which: Which, of: u64) -> Result<Option<Object>, Error> {
        self.ask::<proto::FocusAnswer>(method::OBJECT_GET, params(&proto::ObjectGet { which, of })).map(|answer| answer.object)
    }

    /// The object next to `of` in the way `which` says; nothing where `of` cannot be named.
    fn beside(&self, which: Which, of: &Object) -> Result<Option<Object>, Error> {
        if of.handle == 0 {
            return Ok(None);
        }
        self.object_asked(which, of.handle)
    }

    /// The object Auri's navigation is on: where the review keys, the Auri
    /// Cursor or browse mode are, which need not be where the focus is; the
    /// focus when they are on nothing. With where it is on the screen
    /// ([`Object::bounds`]). Needs the permission `screen`. NVDA's
    /// `api.getNavigatorObject`.
    pub fn navigator(&self) -> Result<Option<Object>, Error> {
        self.object_asked(Which::Navigator, 0)
    }

    /// The window in front. Needs the permission `screen`. NVDA's `api.getForegroundObject`.
    pub fn window(&self) -> Result<Option<Object>, Error> {
        self.object_asked(Which::Window, 0)
    }

    /// The object that holds `of`; `None` at the top. This and the other
    /// ways around an object need the permission `screen`.
    pub fn parent(&self, of: &Object) -> Result<Option<Object>, Error> {
        self.beside(Which::Parent, of)
    }

    /// The first of the objects `of` holds.
    pub fn first_child(&self, of: &Object) -> Result<Option<Object>, Error> {
        self.beside(Which::FirstChild, of)
    }

    /// The last of the objects `of` holds.
    pub fn last_child(&self, of: &Object) -> Result<Option<Object>, Error> {
        self.beside(Which::LastChild, of)
    }

    /// The object after `of`, of those their parent holds.
    pub fn next(&self, of: &Object) -> Result<Option<Object>, Error> {
        self.beside(Which::Next, of)
    }

    /// The object before `of`, of those their parent holds.
    pub fn previous(&self, of: &Object) -> Result<Option<Object>, Error> {
        self.beside(Which::Previous, of)
    }

    /// The objects `of` holds, in their order (the first two thousand of a longer list).
    pub fn children(&self, of: &Object) -> Result<Vec<Object>, Error> {
        let mut all = Vec::new();
        if of.handle == 0 {
            return Ok(all);
        }
        loop {
            let ask = proto::ChildrenGet { of: of.handle, from: all.len() as u32 };
            let answer: proto::ChildrenAnswer = self.ask(method::OBJECT_CHILDREN, params(&ask))?;
            let none = answer.objects.is_empty();
            all.extend(answer.objects);
            if none || !answer.more || all.len() >= MOST_CHILDREN {
                return Ok(all);
            }
        }
    }

    fn act(&self, object: &Object, action: Action) -> Result<bool, Error> {
        if object.handle == 0 {
            return Ok(false);
        }
        self.ask::<proto::Done>(method::OBJECT_ACT, params(&proto::ObjectAct { of: object.handle, action })).map(|done| done.done)
    }

    /// Do to `object` what Enter or a click does. False when it could not
    /// be done. This and the other ways to act need the permission `control`.
    pub fn activate(&self, object: &Object) -> Result<bool, Error> {
        self.act(object, Action::Activate)
    }

    /// Move the focus to `object`.
    pub fn focus_on(&self, object: &Object) -> Result<bool, Error> {
        self.act(object, Action::Focus)
    }

    /// Bring `object` into the part of its window that shows.
    pub fn scroll_to(&self, object: &Object) -> Result<bool, Error> {
        self.act(object, Action::Scroll)
    }

    /// Open the context menu of `object`.
    pub fn open_menu(&self, object: &Object) -> Result<bool, Error> {
        self.act(object, Action::Menu)
    }

    /// A part of the text of `of` (`None`: of the object with the focus) at
    /// its caret: `TextPart::Line` is the line the caret is in. With what
    /// is asked come the caret, the length of the text and what is
    /// selected. Needs the permission `screen`; refused for a field that
    /// hides what it holds, and for what has no text.
    pub fn text(&self, of: Option<&Object>, part: TextPart) -> Result<TextAnswer, Error> {
        self.ask(method::TEXT_GET, params(&proto::TextGet { of: handle(of), part, at: None, end: None }))
    }

    /// [`Auri::text`], at the character `at` (counted from 0) instead of at the caret.
    pub fn text_at(&self, of: Option<&Object>, part: TextPart, at: i32) -> Result<TextAnswer, Error> {
        self.ask(method::TEXT_GET, params(&proto::TextGet { of: handle(of), part, at: Some(at), end: None }))
    }

    /// The text of `of` from the character `start` up to the character `end`.
    pub fn text_range(&self, of: Option<&Object>, start: i32, end: i32) -> Result<TextAnswer, Error> {
        self.ask(method::TEXT_GET, params(&proto::TextGet { of: handle(of), part: TextPart::Range, at: Some(start), end: Some(end) }))
    }

    /// Put the caret before the character `offset` of the text of `of`
    /// (`None`: of the object with the focus). Needs the permission `control`.
    pub fn set_caret(&self, of: Option<&Object>, offset: i32) -> Result<bool, Error> {
        self.ask::<proto::Done>(method::TEXT_SET_CARET, params(&proto::CaretSet { of: handle(of), offset })).map(|done| done.done)
    }

    /// Write `text` into the text of `of` (`None`: of the object with the
    /// focus) at its caret. Needs the permission `control`.
    pub fn insert_text(&self, of: Option<&Object>, text: &str) -> Result<bool, Error> {
        let ask = proto::TextInsert { of: handle(of), text: text.to_string(), at: None };
        self.ask::<proto::Done>(method::TEXT_INSERT, params(&ask)).map(|done| done.done)
    }

    /// Press a key for the user, with the keys held with it: `control+t`,
    /// `alt+f4`, `shift+tab`, `enter`. The application gets it as if it
    /// were typed. Needs the permission `keys`. NVDA's `KeyboardInputGesture.send`.
    pub fn send_key(&self, keys: &str) -> Result<bool, Error> {
        self.ask::<proto::Done>(method::KEYS_SEND, json!({ "keys": keys })).map(|done| done.done)
    }

    /// Type `text` for the user, into whatever has the focus. Needs the permission `keys`.
    pub fn type_text(&self, text: &str) -> Result<bool, Error> {
        self.ask::<proto::Done>(method::KEYS_TYPE, json!({ "text": text })).map(|done| done.done)
    }

    /// Hold the keyboard: every key the user presses from now on comes to
    /// the handler given to `Addon::on_key`, and neither Auri nor the
    /// application acts on it. For commands of several keys (a key, then a
    /// letter that says what to do). Escape always gives the keyboard
    /// back, as [`Auri::release_keys`] does, and so does the end of the
    /// add-on; the handler is told of that Escape. Needs the permission `keys`.
    pub fn hold_keys(&self) -> Result<bool, Error> {
        self.ask::<proto::Done>(method::KEYS_HOLD, json!({ "on": true })).map(|done| done.done)
    }

    /// Give the keyboard back after [`Auri::hold_keys`].
    pub fn release_keys(&self) -> Result<bool, Error> {
        self.ask::<proto::Done>(method::KEYS_HOLD, json!({ "on": false })).map(|done| done.done)
    }
}
