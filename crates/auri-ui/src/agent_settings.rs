//! The Auri Agent category of the settings window, below its settings:
//! the API key of the provider chosen, and a test of the connection.
//!
//! A key is not a setting: it is kept in the keyring of the desktop, never
//! in the configuration file, and it is kept or removed at once, not
//! with OK. The window is never told a key that is kept, only whether
//! there is one: then it says so and offers to remove it, and there is no
//! field to type one into.
//!
//! Keeping a key and testing the connection may take as long as the user
//! takes to type the keyring's password: they are asked over a connection
//! of their own, which every other request does not wait behind.

use crate::link::{Failure, Link};
use crate::{dialogs, Ctx};
use auri_i18n::{agent_ui, AgentUi, Ui};
use auri_protocol::{method, AgentDescription, AgentKeyKept, AgentModels};
use gtk::prelude::*;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// How long Auri may take to keep a key or to ask the provider for its
/// models: a locked keyring asks the user for its password first.
const KEYRING_WITHIN: Duration = Duration::from_secs(160);

/// The mark of a field in which Enter is the field's own for now (it
/// keeps what was typed in it), not the window's OK.
const OWN_ENTER: &str = "auri-own-enter";

/// Whether the focus is in a field so marked.
pub(crate) fn enter_is_own(focus: &gtk::Widget) -> bool {
    std::iter::successors(Some(focus.clone()), |widget| widget.parent()).any(|widget| widget.has_css_class(OWN_ENTER))
}

/// What the controls show, and what they are about.
struct Keys {
    ctx: Rc<Ctx>,
    /// The connection of their own, made when it is first needed.
    connect: Rc<dyn Fn() -> Link>,
    link: RefCell<Option<Link>>,
    window: gtk::glib::WeakRef<gtk::Window>,
    /// The provider chosen in the window, as its drop-down has it now.
    provider: Rc<dyn Fn() -> Value>,
    /// The field with its label, there only while the provider has no key.
    line: gtk::Box,
    label: gtk::Label,
    entry: gtk::PasswordEntry,
    status: gtk::Label,
    save: gtk::Button,
    remove: gtk::Button,
    /// What Auri last said about the providers and their keys; none before it answered.
    described: RefCell<Option<AgentDescription>>,
}

/// Put the controls into the category's panel. `provider` reads the provider
/// chosen in the window; what it is run with follows the choice.
pub fn key_controls(
    ctx: &Rc<Ctx>,
    connect: Rc<dyn Fn() -> Link>,
    window: &gtk::Window,
    panel: &gtk::Box,
    provider: Rc<dyn Fn() -> Value>,
) -> Rc<dyn Fn()> {
    let words = |text| agent_ui(ctx.language.get(), text);
    let status = gtk::Label::builder().xalign(0.0).wrap(true).build();
    let entry = gtk::PasswordEntry::builder().hexpand(true).build();
    let label = gtk::Label::builder().use_underline(true).mnemonic_widget(&entry).xalign(0.0).build();
    entry.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
    let line = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).build();
    line.append(&label);
    line.append(&entry);
    panel.append(&line);
    panel.append(&status);
    let buttons = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).build();
    let button = |text: AgentUi<'static>| {
        let text = words(text);
        let b = gtk::Button::with_mnemonic(&text);
        b.update_property(&[gtk::accessible::Property::Label(text.replace('_', "").as_str())]);
        buttons.append(&b);
        b
    };
    let (save, remove, test) = (button(AgentUi::SaveKey), button(AgentUi::RemoveKey), button(AgentUi::Test));
    panel.append(&buttons);
    panel.append(&gtk::Label::builder().label(words(AgentUi::Privacy)).xalign(0.0).wrap(true).max_width_chars(70).build());
    // With a key typed, Enter in the field keeps the key; the window's OK would close the window with the key lost.
    entry.connect_changed(|entry| match entry.text().is_empty() {
        true => entry.remove_css_class(OWN_ENTER),
        false => entry.add_css_class(OWN_ENTER),
    });
    let (link, window, described) = (RefCell::default(), window.downgrade(), RefCell::default());
    let keys = Rc::new(Keys { ctx: ctx.clone(), connect, link, window, provider, line, label, entry, status, save, remove, described });
    keys.show();
    keys.describe();
    // The buttons hold the controls; nothing of the controls holds the buttons' handlers but the buttons.
    keys.save.connect_clicked(weakly(&keys, |keys| keys.keep()));
    keys.remove.connect_clicked(weakly(&keys, |keys| keys.ask_to_remove()));
    keys.entry.connect_activate(weakly(&keys, |keys| keys.keep()));
    test.connect_clicked(weakly(&keys, |keys| keys.test()));
    // The panel keeps them as long as it is there.
    let held = keys.clone();
    panel.connect_destroy(move |_| held.entry.set_text(""));
    let weak = Rc::downgrade(&keys);
    Rc::new(move || {
        if let Some(keys) = weak.upgrade() {
            keys.show();
        }
    })
}

fn weakly<W>(keys: &Rc<Keys>, act: impl Fn(&Rc<Keys>) + 'static) -> impl Fn(&W) + 'static {
    let weak = Rc::downgrade(keys);
    move |_| {
        if let Some(keys) = weak.upgrade() {
            act(&keys);
        }
    }
}

impl Keys {
    fn words(&self, text: AgentUi<'_>) -> String {
        agent_ui(self.ctx.language.get(), text)
    }

    /// The provider chosen in the window.
    fn chosen(&self) -> String {
        (self.provider)().as_str().unwrap_or_default().to_string()
    }

    /// Ask Auri which providers have a key, and show it.
    fn describe(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.ctx.link.call(method::AGENT_DESCRIBE, Value::Null, move |described: Result<AgentDescription, Failure>| {
            let Some(keys) = weak.upgrade() else { return };
            // Not answered: as if there were no key, so that one can still be typed.
            *keys.described.borrow_mut() = Some(described.unwrap_or_default());
            keys.show();
        });
    }

    /// Show what is known about the key of the provider chosen: the field
    /// for one while there is none, and the button that removes it while there is.
    fn show(&self) {
        let described = self.described.borrow();
        let chosen = self.chosen();
        let provider = described.iter().flat_map(|d| &d.providers).find(|p| p.id == chosen);
        let name = provider.map_or(chosen.as_str(), |p| p.name.as_str());
        let label = self.words(AgentUi::ApiKey { provider: name });
        self.label.set_text_with_mnemonic(&label);
        self.entry.update_property(&[gtk::accessible::Property::Label(label.replace(['_', ':'], "").as_str())]);
        let needs = provider.is_none_or(|p| p.needs_key);
        let has = provider.is_some_and(|p| p.has_key);
        let status = match (needs, has, provider.and_then(|p| p.variable.as_deref())) {
            (false, _, _) => self.words(AgentUi::NoKeyNeeded),
            (true, true, _) if described.as_ref().is_some_and(|d| d.keyring) => self.words(AgentUi::KeyKept { provider: name }),
            (true, true, _) => self.words(AgentUi::KeyKeptUntilExit { provider: name }),
            (true, false, Some(variable)) => self.words(AgentUi::KeyOfVariable { variable }),
            (true, false, None) => self.words(AgentUi::NoKeyKept { provider: name }),
        };
        // Nothing is claimed before Auri has answered.
        let known = described.is_some();
        let status = if known { status.as_str() } else { "" };
        self.status.set_text(status);
        // No key goes to the line itself: it is said with what has the focus, the field or the button.
        for control in [self.entry.upcast_ref::<gtk::Widget>(), self.remove.upcast_ref()] {
            control.update_property(&[gtk::accessible::Property::Description(status)]);
        }
        let (types, removes) = (known && needs && !has, known && needs && has);
        // The focus goes from what is taken away to what takes its place.
        let focus = self.window.upgrade().and_then(|window| gtk::prelude::GtkWindowExt::focus(&window));
        let within = |widget: &gtk::Widget| focus.as_ref().is_some_and(|focus| focus == widget || focus.is_ancestor(widget));
        let (had_field, had_button) = (within(self.line.upcast_ref()) || within(self.save.upcast_ref()), within(self.remove.upcast_ref()));
        self.line.set_visible(types);
        self.save.set_visible(types);
        self.remove.set_visible(removes);
        if had_field && removes {
            self.remove.grab_focus();
        } else if had_button && types {
            self.entry.grab_focus();
        }
    }

    /// The connection the keyring is asked over.
    fn link(&self) -> Link {
        self.link.borrow_mut().get_or_insert_with(|| (self.connect)()).clone()
    }

    /// Say why Auri did not do it. A connection that was lost is made anew for the next request.
    fn failed(&self, failure: Failure, what: Option<AgentUi<'_>>) {
        let why = match failure {
            Failure::Refused(why) | Failure::Unavailable(why) => why,
            Failure::Lost(why) => {
                self.link.borrow_mut().take();
                why
            }
        };
        self.tell(&what.map_or(why.clone(), |what| format!("{} {why}", self.words(what))));
    }

    fn tell(&self, text: &str) {
        let window = self.window.upgrade();
        dialogs::tell(&self.ctx.app, window.as_ref(), &self.words(AgentUi::TestTitle), text, &self.ctx.text(Ui::Ok), || {});
    }

    /// Keep the key that was typed for the provider chosen.
    fn keep(self: &Rc<Self>) {
        let key = self.entry.text().trim().to_string();
        if !key.is_empty() {
            let provider = self.chosen();
            self.set(provider, key, AgentUi::KeyNotSaved, |lasting| if lasting { AgentUi::KeySaved } else { AgentUi::KeySavedUntilExit });
        }
    }

    /// Remove the key kept for the provider chosen, once the user has said
    /// so: no provider shows a key a second time.
    fn ask_to_remove(self: &Rc<Self>) {
        let chosen = self.chosen();
        let name = self.described.borrow().iter().flat_map(|d| &d.providers).find(|p| p.id == chosen).map(|p| p.name.clone());
        let question = self.words(AgentUi::RemoveKeyQuestion { provider: name.as_deref().unwrap_or(&chosen) });
        let answers = [self.ctx.text(Ui::Yes), self.ctx.text(Ui::No)];
        let title = self.words(AgentUi::RemoveKey).replace('_', "");
        let weak = Rc::downgrade(self);
        dialogs::ask(&self.ctx.app, self.window.upgrade().as_ref(), &title, &question, &answers, (1, 1), move |answer| {
            if let (0, Some(keys)) = (answer, weak.upgrade()) {
                keys.set(chosen, String::new(), AgentUi::KeyNotRemoved, |_| AgentUi::KeyRemoved);
            }
        });
    }

    /// Have Auri keep `key` for `provider`, or remove the one it keeps when `key` is empty, and say what came of it.
    fn set(self: &Rc<Self>, provider: String, key: String, failed: AgentUi<'static>, done: impl FnOnce(bool) -> AgentUi<'static> + 'static) {
        let weak = Rc::downgrade(self);
        let asked = json!({ "provider": provider, "key": key });
        self.link().call_within(method::AGENT_KEY_SET, asked, KEYRING_WITHIN, move |kept: Result<AgentKeyKept, Failure>| {
            let Some(keys) = weak.upgrade() else { return };
            match kept {
                Ok(kept) => {
                    // What was typed is not left in the window.
                    keys.entry.set_text("");
                    keys.describe();
                    keys.tell(&keys.words(done(kept.lasting)));
                }
                Err(failure) => keys.failed(failure, Some(failed)),
            }
        });
    }

    /// Ask the provider chosen for its models, with the key kept and the settings in force.
    fn test(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        let asked = json!({ "provider": self.chosen() });
        self.link().call_within(method::AGENT_MODELS, asked, KEYRING_WITHIN, move |models: Result<AgentModels, Failure>| {
            let Some(keys) = weak.upgrade() else { return };
            match models {
                Ok(models) => keys.tell(&keys.words(AgentUi::TestWorks { models: models.models.len() })),
                Err(failure) => keys.failed(failure, None),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the<T: IsA<gtk::Widget>>(window: &gtk::Window, which: usize) -> T {
        crate::testing::everything_in(window)
            .iter()
            .filter_map(|(_, w)| w.upgrade().and_then(|w| w.downcast::<T>().ok()))
            .nth(which)
            .expect("the control")
    }

    #[test]
    fn a_key_is_typed_only_while_there_is_none_and_one_that_is_there_can_be_removed() {
        crate::testing::with_toolkit(|| {
            let (ctx, asked) = crate::testing::interface();
            let window = gtk::Window::builder().application(&ctx.app).title("Settings").build();
            let panel = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
            window.set_child(Some(&panel));
            let chosen = Rc::new(RefCell::new("anthropic".to_string()));
            let read: Rc<dyn Fn() -> Value> = {
                let chosen = chosen.clone();
                Rc::new(move || json!(*chosen.borrow()))
            };
            // The connection of their own is the recorded one here: nothing of the test reaches an Auri that runs.
            let (own, connected) = (ctx.link.clone(), Rc::new(std::cell::Cell::new(0)));
            let connect: Rc<dyn Fn() -> Link> = {
                let connected = connected.clone();
                Rc::new(move || {
                    connected.set(connected.get() + 1);
                    own.clone()
                })
            };
            let follow = key_controls(&ctx, connect, &window, &panel, read);
            let described = |anthropic: bool| {
                json!({ "keyring": true, "providers": [
                    { "id": "anthropic", "name": "Anthropic", "needs_key": true, "has_key": anthropic, "default_model": "claude-haiku-5-5" },
                    { "id": "ollama", "name": "Ollama", "needs_key": false, "has_key": false, "default_model": "qwen3:8b" },
                ] })
            };
            let (entry, label, status): (gtk::PasswordEntry, gtk::Label, gtk::Label) = (the(&window, 0), the(&window, 0), the(&window, 1));
            let (save, remove, test): (gtk::Button, gtk::Button, gtk::Button) = (the(&window, 0), the(&window, 1), the(&window, 2));
            window.present();
            // What there is to type into and to press: the field with its button, and the button that removes the key.
            let offered = {
                let (entry, save, remove) = (entry.clone(), save.clone(), remove.clone());
                move || (entry.is_mapped(), save.is_mapped(), remove.is_mapped())
            };
            // Before Auri has answered, neither is offered and nothing is claimed.
            assert_eq!((offered(), status.text().as_str()), ((false, false, false), ""));
            crate::testing::answer_all(&asked, |_| described(false));
            assert_eq!(label.text(), "API key for Anthropic:");
            assert_eq!(status.text(), "No API key is configured for Anthropic.");
            assert_eq!(offered(), (true, true, false));

            // Nothing typed: nothing kept, and Enter in the field is the window's OK. A key typed is kept for the
            // provider chosen, and taken out of the window; Enter in the field is then the field's own.
            save.emit_clicked();
            assert!(asked.try_recv().is_err());
            assert!(!enter_is_own(entry.upcast_ref()) && connected.get() == 0);
            entry.grab_focus();
            entry.set_text(" secret-key ");
            assert!(enter_is_own(entry.upcast_ref()) && !enter_is_own(save.upcast_ref()));
            save.emit_clicked();
            let kept = asked.try_recv().expect("the key is given to Auri");
            assert_eq!((kept.method(), kept.params()), (method::AGENT_KEY_SET, &json!({ "provider": "anthropic", "key": "secret-key" })));
            kept.answer(Ok(json!({ "lasting": true })));
            assert_eq!(entry.text(), "");
            crate::testing::answer_all(&asked, |_| described(true));
            assert_eq!(status.text(), "An API key is configured for Anthropic. It is kept in the keyring.");
            // The field is gone, and the focus that was in it is on what took its place.
            assert_eq!(offered(), (false, false, true));
            let focus = || gtk::prelude::GtkWindowExt::focus(&window);
            assert_eq!(focus().as_ref(), Some(remove.upcast_ref::<gtk::Widget>()));
            dialogs::pending().expect("the message that it was saved").close();

            // Removed only once the user has said so: an empty key.
            let answer = |label: &str| {
                let question = dialogs::pending().expect("the question");
                let button = crate::testing::everything_in(&question)
                    .iter()
                    .filter_map(|(_, w)| w.upgrade().and_then(|w| w.downcast::<gtk::Button>().ok()))
                    .find(|b| b.label().is_some_and(|l| l == label))
                    .expect("the answer");
                button.emit_clicked();
            };
            remove.emit_clicked();
            answer("No");
            assert!(asked.try_recv().is_err());
            remove.emit_clicked();
            answer("Yes");
            let removed = asked.try_recv().expect("Auri is told to remove it");
            assert_eq!(removed.params(), &json!({ "provider": "anthropic", "key": "" }));
            removed.answer(Ok(json!({ "lasting": true })));
            crate::testing::answer_all(&asked, |_| described(false));
            assert_eq!(offered(), (true, true, false));
            assert!(focus().is_some_and(|focus| focus.is_ancestor(&entry)));
            dialogs::pending().expect("the message that it was removed").close();

            // A key of the environment is named by its variable, and one can still be typed in its place.
            entry.set_text("another");
            save.emit_clicked();
            asked.try_recv().expect("the key is given to Auri").answer(Ok(json!({ "lasting": true })));
            crate::testing::answer_all(&asked, |_| {
                let mut described = described(false);
                described["providers"][0]["variable"] = json!("ANTHROPIC_API_KEY");
                described
            });
            dialogs::pending().expect("the message that it was saved").close();
            assert!(status.text().contains("ANTHROPIC_API_KEY"));
            assert_eq!(offered(), (true, true, false));

            // Another provider chosen in the window: the controls are about it. Ollama needs no key.
            *chosen.borrow_mut() = "ollama".into();
            follow();
            assert_eq!(label.text(), "API key for Ollama:");
            assert_eq!(status.text(), agent_ui(ctx.language.get(), AgentUi::NoKeyNeeded));
            assert_eq!(offered(), (false, false, false));
            // The test asks the provider chosen, and says why it failed in Auri's words.
            test.emit_clicked();
            let tested = asked.try_recv().expect("the provider is asked");
            assert_eq!((tested.method(), tested.params()), (method::AGENT_MODELS, &json!({ "provider": "ollama" })));
            tested.answer(Err(Failure::Unavailable("The provider could not be reached.".into())));
            dialogs::pending().expect("why it failed").close();
            // Auri took longer than it may (the keyring's question stayed up): said, and the interface goes on;
            // the next request has a connection of its own again.
            test.emit_clicked();
            asked.try_recv().expect("asked again").answer(Err(Failure::Lost("Auri did not answer in time".into())));
            dialogs::pending().expect("that it did not answer").close();
            assert_eq!(connected.get(), 1);
            test.emit_clicked();
            asked.try_recv().expect("asked over a new connection").answer(Ok(json!({ "models": ["qwen3:8b"] })));
            dialogs::pending().expect("that it works").close();
            assert_eq!(connected.get(), 2);

            let widgets = crate::testing::everything_in(&window);
            window.destroy();
            drop((entry, label, status, save, remove, test, offered, window, panel, follow));
            assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new());
        });
    }
}
