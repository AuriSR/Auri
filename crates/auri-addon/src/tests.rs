//! An add-on run against a stand-in for Auri: two pipes of the operating system.

use crate::proto::{method, Event, EventNote, Initialize, Message, Object, Registration, SettingKind};
use crate::{Addon, Command, Error, Setting};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::time::Duration;

/// The stand-in's ends of the conversation with an add-on that runs on a thread.
struct Host {
    to_addon: std::io::PipeWriter,
    from_addon: BufReader<std::io::PipeReader>,
    addon: Option<std::thread::JoinHandle<std::process::ExitCode>>,
}

impl Host {
    /// Start `make()` and greet it in `language` with `settings`.
    fn start<S: 'static>(make: impl FnOnce() -> Addon<S> + Send + 'static, language: &str, settings: Value) -> (Host, Registration) {
        let (addon_in, to_addon) = std::io::pipe().expect("pipe");
        let (from_addon, addon_out) = std::io::pipe().expect("pipe");
        let addon = std::thread::spawn(move || make().run_on(BufReader::new(addon_in), Box::new(addon_out)));
        let mut host = Host { to_addon, from_addon: BufReader::new(from_addon), addon: Some(addon) };
        let hello = Initialize {
            api: 1,
            auri: "0.1.0".into(),
            language: language.into(),
            id: "test".into(),
            dir: "/tmp/test".into(),
            data: "/tmp/test-data".into(),
            settings: serde_json::from_value(settings).expect("settings"),
        };
        host.send(&Message::request(1, method::INITIALIZE, serde_json::to_value(hello).expect("json")));
        let answer = host.next();
        assert_eq!(answer.id, Some(1));
        let registration = serde_json::from_value(answer.result.expect("a registration")).expect("registration");
        (host, registration)
    }

    fn send(&mut self, message: &Message) {
        writeln!(self.to_addon, "{}", message.line().expect("short")).expect("the add-on reads");
    }

    fn tell(&mut self, method: &str, params: Value) {
        self.send(&Message::notification(method, params));
    }

    fn next(&mut self) -> Message {
        let mut line = String::new();
        self.from_addon.read_line(&mut line).expect("the add-on writes");
        Message::parse(&line).unwrap_or_else(|| panic!("not a message: {line:?}"))
    }

    /// The next thing the add-on says: the method and its text.
    fn said(&mut self) -> (String, String) {
        let message = self.next();
        (message.method.unwrap_or_default(), message.params["text"].as_str().unwrap_or_default().to_string())
    }

    fn event(&mut self, event: Event, application: &str) {
        self.tell(method::EVENT, serde_json::to_value(EventNote { event, application: application.into() }).expect("json"));
    }

    fn end(mut self) -> std::process::ExitCode {
        self.tell(method::SHUTDOWN, Value::Null);
        self.addon.take().expect("running").join().expect("the add-on ended")
    }
}

fn greeter() -> Addon<u32> {
    Addon::new(0u32)
        .command(
            Command::new("hello", "Say hello")
                .description("Says hello, and how often it did")
                .name_in("tr", "Merhaba de")
                .gesture("auri+shift+h"),
            |count, auri, press| {
                *count += u32::from(press.repeat);
                auri.say_now(&format!("{} {count}", auri.tr("Hello", &[("tr", "Merhaba")])));
            },
        )
        .command(Command::new("broken", "Fails").in_app("Pluma"), |_, _, _| panic!("on purpose"))
        .command(Command::new("voice", "Voice"), |_, auri, _| auri.log(&format!("voice={}", auri.setting_text("voice"))))
        .on_focus_in(&["Firefox"], |_, auri, object| auri.say(&format!("web {}", object.name)))
        .on_spoken(|_, auri, text| auri.braille(text))
        .setting(Setting::toggle("loud", "Loud", false).label_in("tr", "Yüksek"))
        .setting(Setting::choice("voice", "Voice", &[("a", "First"), ("b", "Second")], "a").choice_in("tr", "b", "İkinci"))
        .on_settings(|_, auri| auri.log(&format!("loud={} voice={}", auri.setting_on("loud"), auri.setting_text("voice"))))
        .on_stop(|count, auri| auri.log(&format!("bye after {count}")))
}

#[test]
fn an_add_on_declares_itself_in_auri_s_language_and_answers_its_commands() {
    let (mut host, registration) = Host::start(greeter, "tr", json!({}));
    assert_eq!(registration.api, crate::proto::API);
    let hello = &registration.commands[0];
    assert_eq!((hello.id.as_str(), hello.name.as_str(), hello.gestures.as_slice()), ("hello", "Merhaba de", ["auri+shift+h".to_string()].as_slice()));
    // No Turkish description was written: the English one stands.
    assert_eq!(hello.description, "Says hello, and how often it did");
    assert_eq!(registration.commands[1].apps, ["Pluma"]);
    let kinds: Vec<&str> = registration.events.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(kinds, ["focus", "spoken"]);
    assert_eq!(registration.events[0].apps, ["Firefox"]);
    assert_eq!(registration.settings[0].label, "Yüksek");
    let SettingKind::Choice { choices } = &registration.settings[1].kind else { panic!("a choice") };
    assert_eq!((choices[0].label.as_str(), choices[1].label.as_str()), ("First", "İkinci"));

    host.tell(method::COMMAND, json!({ "id": "hello", "repeat": 1 }));
    assert_eq!(host.said(), ("say".into(), "Merhaba 1".into()));
    host.tell(method::COMMAND, json!({ "id": "hello", "repeat": 2 }));
    let again = host.next();
    assert_eq!((again.params["text"].as_str(), again.params["priority"].as_str()), (Some("Merhaba 3"), Some("now")));
    // A command that panics does not end the add-on; one it does not have is nothing.
    host.tell(method::COMMAND, json!({ "id": "broken" }));
    host.tell(method::COMMAND, json!({ "id": "no-such" }));
    host.tell(method::COMMAND, json!({ "id": "hello" }));
    assert_eq!(host.said().1, "Merhaba 4");
    assert_eq!(host.end(), std::process::ExitCode::SUCCESS);
}

#[test]
fn events_reach_the_handlers_of_their_kind_in_their_applications() {
    let (mut host, _) = Host::start(greeter, "en", json!({}));
    let focus = |name: &str| Event::Focus { object: Object { name: name.into(), role: "link".into(), ..Object::default() } };
    host.event(focus("elsewhere"), "Pluma");
    host.event(focus("Home"), "firefox");
    assert_eq!(host.said(), ("say".into(), "web Home".into()));
    host.event(Event::Spoken { text: "Home link".into() }, "firefox");
    assert_eq!(host.said(), ("braille".into(), "Home link".into()));
    // What a newer Auri asks that this add-on does not know is refused, not left unanswered.
    host.send(&Message::request(9, "future.question", Value::Null));
    let refused = host.next();
    assert_eq!((refused.id, refused.error.map(|e| e.kind)), (Some(9), Some("invalid".into())));
    let _ = host.end();
}

#[test]
fn settings_are_the_user_s_values_over_the_defaults_and_follow_what_auri_tells() {
    let (mut host, _) = Host::start(greeter, "en", json!({ "voice": "b" }));
    // What the user had changed before the add-on started came with Auri's greeting.
    host.tell(method::COMMAND, json!({ "id": "voice" }));
    assert_eq!(host.said(), ("log".into(), "voice=b".into()));
    host.tell(method::SETTINGS, json!({ "settings": { "loud": true, "voice": "b" } }));
    assert_eq!(host.said(), ("log".into(), "loud=true voice=b".into()));
    // Back at the defaults: what Auri no longer names is as the add-on declared it.
    host.tell(method::SETTINGS, json!({ "settings": {} }));
    assert_eq!(host.said(), ("log".into(), "loud=false voice=a".into()));
    host.tell(method::SHUTDOWN, Value::Null);
    assert_eq!(host.said(), ("log".into(), "bye after 0".into()));
}

#[test]
fn a_question_is_answered_refused_or_lost() {
    let asker = || {
        Addon::new(()).command(Command::new("ask", "Ask"), |_, auri, _| {
            let told = match auri.focus() {
                Ok(Some(object)) => format!("focus {}", object.name),
                Ok(None) => "nothing".to_string(),
                Err(Error::Refused(why)) => format!("refused {}", why.kind),
                Err(Error::Lost) => "lost".to_string(),
                Err(other) => format!("{other}"),
            };
            auri.say(&told);
        })
    };
    let (mut host, _) = Host::start(asker, "en", json!({}));
    host.tell(method::COMMAND, json!({ "id": "ask" }));
    let question = host.next();
    assert_eq!(question.method.as_deref(), Some("focus"));
    host.send(&Message::answer(question.id.expect("a request"), json!({ "object": { "name": "OK", "role": "button" } })));
    assert_eq!(host.said().1, "focus OK");
    host.tell(method::COMMAND, json!({ "id": "ask" }));
    let question = host.next();
    host.send(&Message::refusal(question.id.expect("a request"), crate::proto::WireError::new("denied", "needs screen")));
    assert_eq!(host.said().1, "refused denied");
    // Auri goes away while the add-on waits: the question is lost at once, and the add-on ends.
    host.tell(method::COMMAND, json!({ "id": "ask" }));
    let _ = host.next();
    let Host { to_addon, mut from_addon, addon } = host;
    let gone = std::time::Instant::now();
    drop(to_addon);
    let mut rest = String::new();
    from_addon.read_line(&mut rest).expect("the add-on writes");
    assert!(rest.contains("lost"), "{rest}");
    assert!(gone.elapsed() < Duration::from_secs(2), "it waited for an answer that could not come: {:?}", gone.elapsed());
    let ended = addon.expect("running").join().expect("ended");
    assert_eq!(ended, std::process::ExitCode::SUCCESS);
}

#[test]
fn what_does_not_fit_one_message_is_not_sent_and_a_question_says_so() {
    let big = || {
        Addon::new(()).command(Command::new("big", "Big"), |_, auri, _| {
            let text = "x".repeat(crate::proto::MAX_LINE);
            auri.say(&text);
            let asked = auri.set_clipboard(&text);
            auri.say(&format!("{asked:?}"));
        })
    };
    let (mut host, _) = Host::start(big, "en", json!({}));
    host.tell(method::COMMAND, json!({ "id": "big" }));
    // Neither the text nor the question came; the add-on goes on.
    assert_eq!(host.said().1, "Err(TooLong)");
    let _ = host.end();
}

#[test]
fn an_add_on_wakes_itself_from_a_thread_and_after_a_while() {
    let make = || {
        Addon::new(0u32)
            .command(Command::new("go", "Go"), |_, auri, _| {
                let from_thread = auri.clone();
                std::thread::spawn(move || from_thread.wake("thread")).join().expect("woke");
                auri.wake_after(Duration::from_millis(40), "timer");
            })
            .on_wake(|count, auri, tag| {
                *count += 1;
                auri.say(&format!("{tag} {count}"));
            })
    };
    let (mut host, _) = Host::start(make, "en", json!({}));
    host.tell(method::COMMAND, json!({ "id": "go" }));
    // Each is handled on the add-on's own loop, with what it remembers.
    assert_eq!(host.said(), ("say".to_string(), "thread 1".to_string()));
    assert_eq!(host.said(), ("say".to_string(), "timer 2".to_string()));
    assert_eq!(host.end(), std::process::ExitCode::SUCCESS);
}

#[test]
fn an_add_on_says_what_is_spoken_otherwise_and_hears_what_the_user_answered() {
    let make = || {
        Addon::new(())
            .setting(Setting::decimal("warmth", "Warmth", 0.0, 2.0, 1, 0.7))
            .command(Command::new("warmth", "Warmth"), |_, auri, _| auri.say(&format!("{:.1}", auri.setting_decimal("warmth"))))
            .on_speech(|_, _, text| match text {
                "quiet" => crate::Speech::Silence,
                text if text.contains("cat") => crate::Speech::Replace(text.replace("cat", "dog")),
                _ => crate::Speech::Keep,
            })
            .on_answer(|_, auri, answer| auri.say(&format!("{} {:?} {:?} {:?} {}", answer.tag, answer.button, answer.text, answer.item, answer.cancelled())))
    };
    let (mut host, declared) = Host::start(make, "en", json!({}));
    assert!(declared.speech_filter);
    // A number with a decimal point is declared in whole steps, and read as it is.
    assert_eq!(declared.settings[0].kind, SettingKind::Decimal { min: 0, max: 20, places: 1 });
    assert_eq!(declared.settings[0].default, json!(0.7));
    host.tell(method::COMMAND, json!({ "id": "warmth" }));
    assert_eq!(host.said().1, "0.7");
    host.tell(method::SETTINGS, json!({ "settings": { "warmth": 1.5 } }));
    host.tell(method::COMMAND, json!({ "id": "warmth" }));
    assert_eq!(host.said().1, "1.5");
    // Asked what to say: another text, none at all, or nothing to change.
    for (n, (text, answer)) in [("a cat", json!("a dog")), ("quiet", json!("")), ("as it is", Value::Null)].into_iter().enumerate() {
        host.send(&Message::request(10 + n as u64, method::SPEECH_FILTER, json!({ "text": text })));
        let answered = host.next();
        assert_eq!((answered.id, answered.result.expect("an answer")["text"].clone()), (Some(10 + n as u64), answer), "{text}");
    }
    host.tell(method::ANSWER, json!({ "tag": "sure", "button": 1 }));
    assert_eq!(host.said().1, "sure Some(1) None None false");
    host.tell(method::ANSWER, json!({ "tag": "name" }));
    assert_eq!(host.said().1, "name None None None true");
    assert!(!Host::start(greeter, "en", json!({})).1.speech_filter);
    let _ = host.end();
}

#[test]
fn what_an_add_on_asks_about_objects_text_keys_and_windows_is_asked_as_auri_reads_it() {
    let make = || {
        Addon::new(()).command(Command::new("go", "Go"), |_, auri, _| {
            let window = auri.window().expect("answered").expect("a window");
            let children = auri.children(&window).expect("answered");
            let line = auri.text(Some(&children[0]), crate::TextPart::Line).expect("answered");
            let none = auri.text(None, crate::TextPart::Word).is_err();
            let sent = auri.send_key("control+t").expect("answered");
            let asked = auri.ask_choice("which", "Which?", "Choose one", &["One", "Two"]).expect("answered");
            auri.say(&format!("{} {} {:?} {none} {sent} {asked}", window.handle, children.len(), line.text));
        })
    };
    let (mut host, _) = Host::start(make, "en", json!({}));
    host.tell(method::COMMAND, json!({ "id": "go" }));
    let mut asked = |method: &str, params: Value, answer: Result<Value, &str>| {
        let question = host.next();
        assert_eq!((question.method.as_deref(), &question.params), (Some(method), &params));
        let id = question.id.expect("a request");
        host.send(&match answer {
            Ok(answer) => Message::answer(id, answer),
            Err(kind) => Message::refusal(id, crate::proto::WireError::new(kind, "no")),
        });
    };
    asked("object.get", json!({ "which": "window", "of": 0 }), Ok(json!({ "object": { "name": "Notes", "handle": 2, "children": 3 } })));
    asked("object.children", json!({ "of": 2, "from": 0 }), Ok(json!({ "objects": [{ "name": "A", "handle": 3 }, { "name": "B", "handle": 4 }], "more": true })));
    asked("object.children", json!({ "of": 2, "from": 2 }), Ok(json!({ "objects": [{ "name": "C", "handle": 5 }], "more": false })));
    asked("text.get", json!({ "of": 3, "part": "line" }), Ok(json!({ "text": "a line", "start": 0, "end": 6, "caret": 2, "length": 6 })));
    asked("text.get", json!({ "of": 0, "part": "word" }), Err("unavailable"));
    asked("keys.send", json!({ "keys": "control+t" }), Ok(json!({ "done": true })));
    asked("dialog", json!({ "tag": "which", "title": "Which?", "text": "Choose one", "kind": "choice", "items": ["One", "Two"] }), Ok(json!({ "done": true })));
    assert_eq!(host.said().1, "2 3 \"a line\" true true true");
    let _ = host.end();
}
