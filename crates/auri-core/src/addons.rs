//! Add-ons, as far as the state owner has to do with them: it hands their
//! commands on, tells them what happens, and does what they ask.
//!
//! The add-ons run elsewhere (see `auri_control::Addons`): nothing here
//! waits for one. They are told of the focus, the window and the
//! application after each thing the state owner did, when these are others
//! than they were told last; and of what is spoken as it is handed to
//! speech. While a lock screen is up, or the focus is in an application in
//! sleep mode, they are told nothing and can ask for nothing of the screen.

use super::*;
use auri_ax::State;

#[path = "addons_events.rs"]
mod events;
#[path = "addons_reach.rs"]
mod reach;
pub(in crate::core) use reach::keys_of;

use auri_control::addon_wire::{event, Event, Object, SayPriority};
use auri_control::{AddonAsk, AddonRun, Addons};

/// What the state owner knows of the add-ons.
#[derive(Default)]
pub(super) struct AddonLink {
    /// Who runs them. Without anyone, there are none.
    keeper: Option<Arc<dyn Addons>>,
    /// What they ask.
    pub(super) asks: Option<mpsc::Receiver<AddonAsk>>,
    /// What they were told last: the object with the focus, the window and the application.
    focus: Option<NodeId>,
    window: Option<(NodeId, String)>,
    application: Option<String>,
    /// What is being said is an add-on's, or of a command one ran: the
    /// add-ons are not told of it, or one that answers speech with speech
    /// would never end.
    speaking: bool,
    /// The keeper's count of add-ons started when they were told last.
    generation: u64,
    /// When a command of an add-on was handed to it last: what it says
    /// next is the answer to a key, which the speech mode "on-demand" speaks.
    commanded: Option<Instant>,
    /// The numbers the add-ons name objects by.
    handles: std::sync::Mutex<reach::Handles>,
    /// The add-on that holds the keyboard: every key pressed is given to it.
    holding: Option<String>,
}

/// How long after its command an add-on's words are the answer to the key.
const ANSWERS_WITHIN: Duration = Duration::from_secs(3);

/// Auri's commands no add-on runs: the one that ends Auri, and those that
/// decide what add-ons, or anyone beside the user, may see.
const NOT_FOR_ADDONS: [&str; 5] = ["auri.quit", "auri.restart", "auri.restart-debug", "app.sleep", "screen-curtain.toggle"];

/// The states an add-on is told, as it names them.
pub(super) const STATES: [(State, &str); 17] = [
    (State::Checked, "checked"),
    (State::Pressed, "pressed"),
    (State::Selected, "selected"),
    (State::Expanded, "expanded"),
    (State::Collapsed, "collapsed"),
    (State::Focused, "focused"),
    (State::Busy, "busy"),
    (State::Required, "required"),
    (State::InvalidEntry, "invalid-entry"),
    (State::ReadOnly, "read-only"),
    (State::Editable, "editable"),
    (State::HasPopup, "has-popup"),
    (State::Indeterminate, "indeterminate"),
    (State::Visited, "visited"),
    (State::Modal, "modal"),
    (State::MultiLine, "multi-line"),
    (State::Checkable, "checkable"),
];

/// `CheckBox` as `check-box`.
pub(super) fn kebab(camel: &str) -> String {
    let mut out = String::with_capacity(camel.len() + 4);
    for c in camel.chars() {
        if c.is_ascii_uppercase() && !out.is_empty() {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// An object as an add-on is told of it. What a field that may hold a
/// password holds is never part of it.
pub(super) fn object_of(snapshot: &Snapshot, application: &str) -> Object {
    let value = snapshot.value.as_ref().filter(|_| snapshot.protection == Protection::None).map(|v| match v.text.as_deref().map(str::trim) {
        Some(text) if !text.is_empty() => text.to_string(),
        _ => format!("{}", v.current),
    });
    Object {
        name: snapshot.name.trim().to_string(),
        role: snapshot.role.map(|r| kebab(&format!("{r:?}"))).unwrap_or_default(),
        states: STATES.iter().filter(|(state, _)| snapshot.states.contains(*state)).map(|(_, name)| name.to_string()).collect(),
        value,
        description: snapshot.description.trim().to_string(),
        application: application.to_string(),
        level: snapshot.level,
        position: snapshot.position,
        shortcut: snapshot.shortcut.clone(),
        bounds: None,
        handle: 0,
        children: 0,
    }
}

pub(super) async fn next_ask(asks: &mut Option<mpsc::Receiver<AddonAsk>>) -> AddonAsk {
    match asks {
        Some(rx) => match rx.recv().await {
            Some(ask) => ask,
            None => {
                // Whoever ran the add-ons is gone; stop polling it.
                *asks = None;
                std::future::pending().await
            }
        },
        None => std::future::pending().await,
    }
}

impl<P: Provider> Core<P> {
    /// Run add-ons: `addons` is told of their commands and of what
    /// happens, and what they ask comes on `asks`.
    pub fn with_addons(mut self, addons: Arc<dyn Addons>, asks: mpsc::Receiver<AddonAsk>) -> Self {
        self.addons.keeper = Some(addons);
        self.addons.asks = Some(asks);
        self
    }

    /// Whether add-ons run: the application is to be asked for its name for them.
    pub(super) fn addons_kept(&self) -> bool {
        self.addons.keeper.as_ref().is_some_and(|keeper| keeper.running())
    }

    /// The name of the application the focus is in, as the add-ons know applications.
    fn addon_application(&self) -> String {
        self.pronounce_app.as_ref().and_then(|(_, name)| name.clone()).unwrap_or_default()
    }

    /// Nothing of the screen is for the add-ons now.
    fn hidden_from_addons(&self) -> bool {
        self.lock.up || self.focus_asleep()
    }

    /// The command `id` of an add-on: handed to it. One of other
    /// applications than this one is no command here.
    pub(super) fn addon_command(&mut self, id: &str, repeat: u8, at: Instant) {
        let ran = match &self.addons.keeper {
            Some(keeper) => keeper.command(id, repeat, &self.addon_application()),
            None => AddonRun::NotRunning,
        };
        match ran {
            AddonRun::Sent => self.addons.commanded = Some(at),
            AddonRun::Elsewhere => self.skip("a command of an add-on that is for another application", None),
            AddonRun::NotRunning => self.say_result(&self.msg(Message::AddonNotRunning), Some(at)),
        }
    }

    /// Tell the add-ons what is new since they were told last: the
    /// application, the window, and the object with the focus.
    pub(super) fn addons_sync(&mut self) {
        let Some(keeper) = self.addons.keeper.clone().filter(|keeper| keeper.running()) else { return };
        if self.hidden_from_addons() {
            return;
        }
        // An add-on started since: what the others were told, it is told now.
        let generation = keeper.generation();
        if generation != self.addons.generation {
            self.addons.generation = generation;
            (self.addons.focus, self.addons.window, self.addons.application) = (None, None, None);
        }
        let application = self.addon_application();
        if self.addons.application.as_deref() != Some(application.as_str()) {
            self.addons.application = Some(application.clone());
            if !application.is_empty() && keeper.listens(event::APPLICATION) {
                keeper.event(Event::Application { name: application.clone() }, &application);
            }
        }
        if self.addons.window != self.window_title {
            self.addons.window = self.window_title.clone();
            if let Some((_, title)) = self.window_title.as_ref().filter(|_| keeper.listens(event::WINDOW)) {
                keeper.event(Event::Window { title: title.clone(), application: application.clone() }, &application);
            }
        }
        if self.addons.focus != self.tracker.focus {
            // Told once it was presented: until then it is not known what it is.
            let Some(presented) = self.tracker.presented.as_ref().filter(|p| p.node == self.tracker.focus) else { return };
            self.addons.focus = self.tracker.focus.clone();
            if keeper.listens(event::FOCUS) {
                keeper.event(Event::Focus { object: self.addon_object(presented, &application) }, &application);
            }
        }
    }

    /// What was said last was handed to speech just now.
    pub(super) fn addons_spoken(&self) {
        let Some(keeper) = self.addons.keeper.as_ref().filter(|_| !self.addons.speaking && !self.hidden_from_addons()) else { return };
        if let Some(text) = self.last_said.as_ref().filter(|_| keeper.listens(event::SPOKEN)) {
            keeper.event(Event::Spoken { text: text.clone() }, &self.addon_application());
        }
    }

    /// What the command `id` of an add-on is called and does, for input help.
    pub(super) fn addon_command_words(&self, id: &str) -> Option<String> {
        let (name, description) = self.addons.keeper.as_ref()?.describe(id)?;
        Some(if description.trim().is_empty() { name } else { format!("{name}. {description}") })
    }

    /// Something an add-on asks. Returns false when Auri must stop.
    pub(super) async fn on_addon_ask(&mut self, ask: AddonAsk) -> bool {
        match ask {
            AddonAsk::Say { text, priority } => {
                let priority = match priority {
                    SayPriority::Queued => Priority::Normal,
                    SayPriority::Next => Priority::Next,
                    SayPriority::Now => Priority::Interrupt,
                };
                // The answer to the key of an add-on's command is spoken on demand, as that of Auri's own.
                let answers = self.addons.commanded.take().is_some_and(|at| at.elapsed() < ANSWERS_WITHIN);
                self.addons.speaking = true;
                self.on_demand = answers;
                self.say_message(&text, priority, false);
                self.on_demand = false;
                self.addons.speaking = false;
            }
            AddonAsk::Braille(text) => self.braille_message(&text),
            AddonAsk::Beep { hz, ms, volume } => {
                let mut tone = Presentation { fragments: vec![auri_rules::Fragment::Cue(Cue::beep_at(hz, ms, volume))] };
                self.play_cues(&mut tone, None, None);
            }
            AddonAsk::StopSpeech => self.speech.cancel_all(),
            AddonAsk::Focus(reply) => {
                let mut object = match self.tracker.presented.as_ref() {
                    Some(presented) if !self.hidden_from_addons() && presented.node == self.tracker.focus => {
                        Some(self.addon_object(presented, &self.addon_application()))
                    }
                    _ => None,
                };
                // Where it is on the screen, where its application tells: asked for only here, not with every move of the focus.
                if let (Some(object), Some(node)) = (object.as_mut(), self.tracker.focus.clone()) {
                    object.bounds = self.addon_bounds(&node).await;
                }
                let _ = reply.send(object);
            }
            AddonAsk::ClipboardGet(reply) => match self.host.clone().filter(|_| !self.lock.up) {
                // Asked beside everything else: the clipboard may take its time.
                Some(host) => {
                    let text = host.clipboard_text();
                    tokio::spawn(async move {
                        let _ = reply.send(text.await.ok().flatten());
                    });
                }
                None => {
                    let _ = reply.send(None);
                }
            },
            AddonAsk::ClipboardSet { text, reply } => {
                let _ = reply.send(!self.lock.up && self.clipboard.as_ref().is_some_and(|copy| copy(&text)));
            }
            AddonAsk::Run { id, repeat, reply } => {
                // Auri's own commands; none while nothing of the screen is for the add-ons.
                let known = crate::lookup_command(&id).is_some() && !NOT_FOR_ADDONS.contains(&id.as_str()) && !self.hidden_from_addons();
                let _ = reply.send(known);
                if known {
                    // What the command says is not told back to the add-ons:
                    // one that ran a command for each thing said would never end.
                    self.addons.speaking = true;
                    let go_on = self.run_command(&id, repeat, Instant::now()).await;
                    self.addons.speaking = false;
                    return go_on;
                }
            }
            AddonAsk::Message { title, text, reply } => {
                // Shown, or not at all: a text for a window is not read out instead.
                let shown = !self.hidden_from_addons() && self.show_message_window(title, text);
                let _ = reply.send(shown);
            }
            AddonAsk::Failed { name, started } => {
                let text = self.msg(Message::AddonFailed { name: &name, started });
                self.say_message(&text, Priority::Normal, false);
            }
            other => self.addon_reach(other).await,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use auri_ax::Value;

    #[test]
    fn an_object_is_told_by_name_role_and_states_and_never_with_what_a_password_field_holds() {
        let snapshot = Snapshot {
            name: " Remember me ".into(),
            role: Some(Role::CheckBox),
            states: auri_ax::StateSet::of(&[State::Checked, State::Focused, State::Visible]),
            value: Some(Value { current: 1.0, text: Some("on".into()), ..Value::default() }),
            position: Some((2, 5)),
            shortcut: Some("alt+R".into()),
            ..Snapshot::default()
        };
        let object = object_of(&snapshot, "Files");
        assert_eq!((object.name.as_str(), object.role.as_str(), object.application.as_str()), ("Remember me", "check-box", "Files"));
        assert_eq!(object.states, ["checked", "focused"]);
        assert_eq!((object.value.as_deref(), object.position, object.shortcut.as_deref()), (Some("on"), Some((2, 5)), Some("alt+R")));
        let slider = Snapshot { value: Some(Value { current: 40.0, ..Value::default() }), ..Snapshot::default() };
        assert_eq!(object_of(&slider, "").value.as_deref(), Some("40"));
        for protection in [Protection::Possible, Protection::Protected] {
            let field = Snapshot { protection, value: Some(Value { text: Some("secret".into()), ..Value::default() }), ..snapshot.clone() };
            assert_eq!(object_of(&field, "Files").value, None);
        }
        assert_eq!(kebab("MenuItem"), "menu-item");
    }
}
