//! What add-ons ask beyond speech, the focus and the clipboard: the
//! objects around one they know, text, acting, the keyboard, windows that
//! ask the user something, Auri's own settings, and what is spoken.
//!
//! As everything an add-on asks, each needs what the add-on's manifest
//! asked to be allowed, and is refused here otherwise.

use crate::host::{locked, Entry, Host, Inner};
use crate::host_serve::{busy, cut, denied, read, unavailable, ANSWER_WAIT, MAX_SAID};
use crate::process::{Answerer, Asking, Source};
use auri_addon::proto::{self, method, permission, DialogKind, Event, EventNote, WireError};
use auri_control::AddonAsk;
use auri_protocol::{AddonDialog, AddonDialogAnswer, AddonDialogKind};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

/// How long an add-on has to say what is to be spoken instead of what Auri was about to say.
const FILTER_WAIT: Duration = Duration::from_millis(50);
/// What is longer than this, in bytes, is said without asking an add-on.
const MOST_FILTERED: usize = 16 * 1024;
/// The most ways to say things otherwise one add-on may have, and how long the pattern of one may be.
const MOST_RULES: usize = 500;
const MOST_PATTERN: usize = 300;
/// The most questions to the user that wait for their window, or for their answer.
const MOST_DIALOGS: usize = 8;
/// How long a question waits for a window that never comes for it before it is forgotten.
const DIALOG_WAIT: Duration = Duration::from_secs(60);
/// The longest answer to an add-on, in bytes, that is sure to fit one message.
const ANSWER_FITS: usize = proto::MAX_LINE - 1024;

/// Auri's own settings, for the add-ons allowed to read and change them.
pub trait AuriSettings: Send + Sync + 'static {
    /// The value of the setting `key`; `None` when there is none of that name.
    fn get(&self, key: &str) -> Option<Value>;
    /// Change the setting `key` as the settings window would; whether it was changed.
    fn set(&self, key: String, value: Value) -> Pin<Box<dyn Future<Output = bool> + Send>>;
}

/// A question an add-on asks the user.
struct Question {
    id: u64,
    from: Source,
    /// The add-on's name, for the window.
    name: String,
    dialog: proto::Dialog,
    asked: Instant,
}

#[derive(Default)]
struct Questions {
    last: u64,
    /// Asked, and no window has fetched them yet.
    waiting: VecDeque<Question>,
    /// In a window: the answer is still to come.
    shown: VecDeque<Question>,
}

/// What the host keeps for these requests.
#[derive(Default)]
pub(crate) struct More {
    settings: Mutex<Option<Arc<dyn AuriSettings>>>,
    questions: Mutex<Questions>,
    /// The add-ons that hold the keyboard or have things said otherwise,
    /// by the start of them that asked: undone when that one is gone.
    engaged: Mutex<HashMap<String, u64>>,
}

/// Settings no add-on reads or changes: those that connect this computer
/// to others, those that decide what anyone beside the user may see, and
/// whether the user is told of a newer Auri.
fn closed_setting(key: &str) -> bool {
    ["remote.", "screen_curtain.", "update."].iter().any(|section| key.starts_with(section))
}

/// Wait for the state owner's answer to what an add-on asked, and pass on what `shape` makes of it.
fn later<T: Send + 'static>(answerer: &Answerer, id: u64, answered: oneshot::Receiver<T>, shape: impl FnOnce(T) -> Result<Value, WireError> + Send + 'static) {
    let answerer = answerer.clone();
    tokio::spawn(async move {
        let result = match tokio::time::timeout(ANSWER_WAIT, answered).await {
            Ok(Ok(answer)) => shape(answer),
            _ => Err(unavailable()),
        };
        answerer.answer(id, result);
    });
}

fn done(done: bool) -> Result<Value, WireError> {
    Ok(json!({ "done": done }))
}

/// As many of `objects` as are sure to fit one answer, and whether more come after them.
fn children(mut objects: Vec<proto::Object>, mut more: bool) -> Value {
    loop {
        let answer = json!({ "objects": objects, "more": more });
        if objects.len() <= 1 || answer.to_string().len() <= ANSWER_FITS {
            return answer;
        }
        objects.truncate(objects.len() / 2);
        more = true;
    }
}

/// What an add-on asks in a window, as the window is told of it. None when it is nothing to ask.
fn dialog_of(mut dialog: proto::Dialog) -> Option<proto::Dialog> {
    dialog.tag = cut(&dialog.tag, 100);
    dialog.title = cut(dialog.title.trim(), 200);
    dialog.text = cut(dialog.text.trim(), MAX_SAID);
    let lines = |words: &[String], most: usize, long: usize| -> Option<Vec<String>> {
        let words: Vec<String> = words.iter().map(|w| cut(w.trim(), long)).filter(|w| !w.is_empty()).collect();
        (!words.is_empty() && words.len() <= most).then_some(words)
    };
    dialog.kind = match dialog.kind {
        DialogKind::Question { buttons } => DialogKind::Question { buttons: lines(&buttons, 6, 60)? },
        DialogKind::Prompt { value, secret } => DialogKind::Prompt { value: cut(&value, 1000), secret },
        DialogKind::Choice { items } => DialogKind::Choice { items: lines(&items, 500, 200)? },
    };
    (!dialog.title.is_empty()).then_some(dialog)
}

impl Inner {
    fn core(&self, ask: AddonAsk) -> Result<(), WireError> {
        self.asks.try_send(ask).map_err(|_| busy())
    }

    /// One of the requests of this file, of the add-on `from`.
    pub(crate) fn reach(self: &Arc<Self>, from: &Source, id: u64, name: &str, params: Value, answerer: &Answerer) -> Result<(), WireError> {
        let addon = from.addon.as_str();
        let entry_name = {
            let running = locked(&self.running);
            let entry = running.get(addon).filter(|e| e.running.instance == from.instance).ok_or_else(unavailable)?;
            let needed = match name {
                method::OBJECT_GET | method::OBJECT_CHILDREN | method::TEXT_GET => permission::SCREEN,
                method::OBJECT_ACT | method::TEXT_SET_CARET | method::TEXT_INSERT => permission::CONTROL,
                method::KEYS_SEND | method::KEYS_TYPE | method::KEYS_HOLD => permission::KEYS,
                method::CONFIG_GET | method::CONFIG_SET => permission::SETTINGS,
                method::SPEECH_RULES => permission::SPEECH,
                method::DIALOG | method::STATUS => "",
                other => return Err(WireError::new("invalid", format!("Auri knows no request {other:?}"))),
            };
            if !entry.manifest.allows(needed) {
                return Err(denied(needed));
            }
            entry.name.clone()
        };
        match name {
            method::OBJECT_GET => {
                let get: proto::ObjectGet = read(params)?;
                let (reply, answered) = oneshot::channel();
                self.core(AddonAsk::Object { which: get.which, of: get.of, reply })?;
                later(answerer, id, answered, |object| Ok(json!({ "object": object })));
            }
            method::OBJECT_CHILDREN => {
                let get: proto::ChildrenGet = read(params)?;
                let (reply, answered) = oneshot::channel();
                self.core(AddonAsk::Children { of: get.of, from: get.from, reply })?;
                later(answerer, id, answered, |(objects, more)| Ok(children(objects, more)));
            }
            method::OBJECT_ACT => {
                let act: proto::ObjectAct = read(params)?;
                let (reply, answered) = oneshot::channel();
                self.core(AddonAsk::Act { of: act.of, action: act.action, reply })?;
                later(answerer, id, answered, done);
            }
            method::TEXT_GET => {
                let ask: proto::TextGet = read(params)?;
                let (reply, answered) = oneshot::channel();
                self.core(AddonAsk::Text { ask, reply })?;
                later(answerer, id, answered, |text: Option<proto::TextAnswer>| match text {
                    Some(text) => serde_json::to_value(text).map_err(|_| unavailable()),
                    None => Err(WireError::new("unavailable", "there is no text there that can be read")),
                });
            }
            method::TEXT_SET_CARET => {
                let set: proto::CaretSet = read(params)?;
                let (reply, answered) = oneshot::channel();
                self.core(AddonAsk::SetCaret { of: set.of, offset: set.offset, reply })?;
                later(answerer, id, answered, done);
            }
            method::TEXT_INSERT => {
                let insert: proto::TextInsert = read(params)?;
                let (reply, answered) = oneshot::channel();
                self.core(AddonAsk::Insert { of: insert.of, text: insert.text, at: insert.at, reply })?;
                later(answerer, id, answered, done);
            }
            method::KEYS_SEND => {
                let send: proto::KeysSend = read(params)?;
                let (reply, answered) = oneshot::channel();
                self.core(AddonAsk::SendKey { keys: cut(&send.keys, 60), reply })?;
                later(answerer, id, answered, done);
            }
            method::KEYS_TYPE => {
                let text: proto::Text = read(params)?;
                let (reply, answered) = oneshot::channel();
                self.core(AddonAsk::Type { text: text.text, reply })?;
                later(answerer, id, answered, done);
            }
            method::KEYS_HOLD => {
                let hold: proto::KeysHold = read(params)?;
                let (reply, answered) = oneshot::channel();
                self.core(AddonAsk::HoldKeys { addon: addon.to_string(), on: hold.on, reply: Some(reply) })?;
                locked(&self.more.engaged).insert(addon.to_string(), from.instance);
                later(answerer, id, answered, done);
            }
            method::SPEECH_RULES => {
                let rules: proto::SpeechRules = read(params)?;
                if rules.rules.len() > MOST_RULES || rules.rules.iter().any(|rule| rule.pattern.chars().count() > MOST_PATTERN) {
                    return Err(WireError::new("invalid", "too many rules, or one whose pattern is too long"));
                }
                let (reply, answered) = oneshot::channel();
                self.core(AddonAsk::SpeechRules { addon: addon.to_string(), rules: rules.rules, reply: Some(reply) })?;
                locked(&self.more.engaged).insert(addon.to_string(), from.instance);
                later(answerer, id, answered, done);
            }
            method::STATUS => {
                let (reply, answered) = oneshot::channel();
                self.core(AddonAsk::Status(reply))?;
                later(answerer, id, answered, |status: proto::Status| serde_json::to_value(status).map_err(|_| unavailable()));
            }
            method::CONFIG_GET => {
                let get: proto::ConfigGet = read(params)?;
                let settings = locked(&self.more.settings).clone().ok_or_else(unavailable)?;
                let value = Some(get.key.as_str()).filter(|key| !closed_setting(key)).and_then(|key| settings.get(key));
                answerer.answer(id, Ok(json!({ "value": value })));
            }
            method::CONFIG_SET => {
                let set: proto::ConfigSet = read(params)?;
                let settings = locked(&self.more.settings).clone().ok_or_else(unavailable)?;
                if closed_setting(&set.key) {
                    return Err(WireError::new("denied", "no add-on changes this setting"));
                }
                tracing::info!(%addon, key = %set.key, "an add-on changes one of Auri's settings");
                let answerer = answerer.clone();
                tokio::spawn(async move {
                    let changed = tokio::time::timeout(ANSWER_WAIT * 3, settings.set(set.key, set.value)).await.unwrap_or(false);
                    answerer.answer(id, done(changed));
                });
            }
            _ => {
                let dialog = dialog_of(read(params)?).ok_or_else(|| WireError::new("invalid", "a window needs a title, and something to choose from"))?;
                let question = {
                    let mut questions = locked(&self.more.questions);
                    // A window that never came, or went without an answer, keeps no other question out.
                    questions.waiting.retain(|q| q.asked.elapsed() < DIALOG_WAIT);
                    if questions.shown.len() >= MOST_DIALOGS {
                        questions.shown.pop_front();
                    }
                    if questions.waiting.len() >= MOST_DIALOGS {
                        return Err(busy());
                    }
                    questions.last += 1;
                    let question = questions.last;
                    questions.waiting.push_back(Question { id: question, from: from.clone(), name: entry_name, dialog, asked: Instant::now() });
                    question
                };
                let (reply, answered) = oneshot::channel();
                if let Err(refused) = self.core(AddonAsk::Open { what: "addon-dialog", reply }) {
                    locked(&self.more.questions).waiting.retain(|q| q.id != question);
                    return Err(refused);
                }
                let host = self.clone();
                later(answerer, id, answered, move |shown: bool| {
                    if !shown {
                        locked(&host.more.questions).waiting.retain(|q| q.id != question);
                    }
                    done(shown)
                });
            }
        }
        Ok(())
    }

    /// What the add-ons that are gone, or were started anew, held or had
    /// said otherwise is undone. Called with the add-ons that run held.
    pub(crate) fn release_gone(&self, running: &HashMap<String, Entry>) {
        let mut engaged = locked(&self.more.engaged);
        engaged.retain(|addon, instance| {
            let runs = running.get(addon).is_some_and(|e| e.running.instance == *instance);
            if !runs {
                let _ = self.asks.try_send(AddonAsk::HoldKeys { addon: addon.clone(), on: false, reply: None });
                let _ = self.asks.try_send(AddonAsk::SpeechRules { addon: addon.clone(), rules: Vec::new(), reply: None });
            }
            runs
        });
        // What they asked the user is not asked any more; a window that shows one is answered by nobody.
        let mut questions = locked(&self.more.questions);
        let runs = |q: &Question| running.get(&q.from.addon).is_some_and(|e| e.running.instance == q.from.instance);
        questions.waiting.retain(runs);
        questions.shown.retain(runs);
    }

    /// The key `gesture` was pressed while the add-on `addon` holds the keyboard.
    pub(crate) fn key(&self, addon: &str, gesture: &str) -> bool {
        let running = locked(&self.running);
        let Some(entry) = running.get(addon).filter(|e| e.manifest.allows(permission::KEYS)) else { return false };
        let note = EventNote { event: Event::Key { gesture: gesture.to_string() }, application: String::new() };
        entry.running.tell(method::EVENT, serde_json::to_value(note).unwrap_or(Value::Null))
    }

    /// `text` is about to be said: what the add-ons that are asked have said instead.
    pub(crate) fn filter(&self, text: &str) -> Option<String> {
        if text.len() > MOST_FILTERED {
            return None;
        }
        let mut asked: Vec<(String, Arc<Asking>)> = locked(&self.running)
            .iter()
            .filter(|(_, e)| e.running.registration.speech_filter && e.manifest.allows(permission::SPEECH))
            .map(|(id, e)| (id.clone(), e.running.asking.clone()))
            .collect();
        asked.sort_by(|a, b| a.0.cmp(&b.0));
        // The answer is waited for here, which only works where other threads go on reading what the add-ons write.
        let threads = tokio::runtime::Handle::try_current().is_ok_and(|runtime| runtime.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread);
        if asked.is_empty() || !threads {
            return None;
        }
        tokio::task::block_in_place(|| {
            let (mut now, mut changed) = (text.to_string(), false);
            for (_, asking) in asked {
                let Some(answer) = asking.ask(method::SPEECH_FILTER, json!({ "text": now }), FILTER_WAIT) else { continue };
                if let Ok(proto::SpeechFiltered { text: Some(other) }) = serde_json::from_value(answer) {
                    now = cut(&other, MAX_SAID);
                    changed = true;
                    if now.trim().is_empty() {
                        break;
                    }
                }
            }
            changed.then_some(now)
        })
    }
}

impl Host {
    /// Auri's own settings are read and changed through `settings` for the add-ons allowed to.
    pub fn with_settings(&self, settings: Arc<dyn AuriSettings>) {
        *locked(&self.0.more.settings) = Some(settings);
    }

    /// The question of an add-on that has waited longest for its window: it is in a window from now on.
    pub fn dialog(&self) -> Option<AddonDialog> {
        let mut questions = locked(&self.0.more.questions);
        let question = questions.waiting.pop_front()?;
        let (kind, buttons, items, value, secret) = match &question.dialog.kind {
            DialogKind::Question { buttons } => (AddonDialogKind::Question, buttons.clone(), Vec::new(), String::new(), false),
            DialogKind::Prompt { value, secret } => (AddonDialogKind::Prompt, Vec::new(), Vec::new(), value.clone(), *secret),
            DialogKind::Choice { items } => (AddonDialogKind::Choice, Vec::new(), items.clone(), String::new(), false),
        };
        let shown = AddonDialog {
            id: question.id,
            addon: question.name.clone(),
            title: question.dialog.title.clone(),
            text: question.dialog.text.clone(),
            kind,
            buttons,
            items,
            value,
            secret,
        };
        questions.shown.push_back(question);
        Some(shown)
    }

    /// The user answered a question an add-on asked, or closed its window:
    /// the add-on is told. False when nobody waits for that answer any more.
    pub fn dialog_answered(&self, answer: AddonDialogAnswer) -> bool {
        let question = {
            let mut questions = locked(&self.0.more.questions);
            let Some(at) = questions.shown.iter().position(|q| q.id == answer.id) else { return false };
            questions.shown.remove(at)
        };
        let Some(question) = question else { return false };
        // Only what the question asked for is an answer to it.
        let (button, text, item) = match &question.dialog.kind {
            DialogKind::Question { buttons } => (answer.button.filter(|b| (*b as usize) < buttons.len()), None, None),
            DialogKind::Prompt { .. } => (None, answer.text.map(|t| cut(&t, 4000)), None),
            DialogKind::Choice { items } => (None, None, answer.item.filter(|i| (*i as usize) < items.len())),
        };
        let told = proto::DialogAnswer { tag: question.dialog.tag.clone(), button, text, item };
        let running = locked(&self.0.running);
        running
            .get(&question.from.addon)
            .filter(|e| e.running.instance == question.from.instance)
            .is_some_and(|e| e.running.tell(method::ANSWER, serde_json::to_value(told).unwrap_or(Value::Null)))
    }
}
