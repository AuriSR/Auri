//! The messages of the protocol, as each side reads what the other sends.

use super::*;
use serde_json::{json, Value};

#[test]
fn tiers_are_ordered_and_named_in_lower_case() {
    assert!(Tier::Basic < Tier::Observe && Tier::Observe < Tier::Control && Tier::Control < Tier::Configure);
    assert_eq!(serde_json::to_value(Tier::Observe).unwrap(), json!("observe"));
    assert_eq!(serde_json::from_value::<Tier>(json!("control")).unwrap(), Tier::Control);
    assert!(serde_json::from_value::<Tier>(json!("root")).is_err());
}

#[test]
fn every_method_is_listed_once() {
    for (i, (name, _)) in METHODS.iter().enumerate() {
        assert!(METHODS[i + 1..].iter().all(|(o, _)| o != name), "duplicate {name}");
    }
    assert!(METHODS.iter().any(|(m, t)| *m == method::OUTPUT_GET && *t == Tier::Observe));
}

#[test]
fn requests_tolerate_missing_and_unknown_fields() {
    let r: Request = serde_json::from_value(json!({"jsonrpc": "2.0", "id": 1, "method": "status.get", "future": true})).unwrap();
    assert_eq!((r.method.as_str(), r.params.clone()), ("status.get", Value::Null));
    let run: Run = serde_json::from_value(json!({"id": "read.line"})).unwrap();
    assert_eq!(run.repeat, 1);
    let get: OutputGet = serde_json::from_value(json!({})).unwrap();
    assert_eq!(get, OutputGet::default());
    let hello: Hello = serde_json::from_value(json!({"protocol": "1", "client": {"name": "t"}, "later": 1})).unwrap();
    assert!(hello.want.is_empty());
    let w: WaitSettled = serde_json::from_value(json!({"speech": "finished"})).unwrap();
    assert_eq!(w.speech, SpeechSettled::Finished);
    // The configuration messages too: what a newer side adds is ignored, what an older one lacks has a default.
    let s: SettingInfo = serde_json::from_value(
        json!({"key": "speech.rate", "category": "speech", "kind": "integer", "default": 0, "value": 30, "label": "Rate", "description": "", "later": 1}),
    )
    .unwrap();
    assert_eq!((s.min, s.dynamic, s.restart, s.choices.len()), (None, false, false, 0));
    let p: KeymapPreview = serde_json::from_value(json!({"edit": {"op": "add", "gesture": "auri+k", "command": "read.line"}})).unwrap();
    assert_eq!(p.edit, Some(KeymapEdit::Add { gesture: "auri+k".into(), command: "read.line".into(), layout: None, reassign: false }));
    assert_eq!(serde_json::from_value::<KeymapCapture>(json!({})).unwrap().timeout_ms, None);
    let c: KeymapChange = serde_json::from_value(json!({"gesture": "h", "command": "nav.heading.next"})).unwrap();
    assert!(!c.unbind && c.layer.is_none());
    // Every method that changes or describes the configuration, makes a Remote Access session,
    // reads and acts in a page for the windows of browse mode, or shows what is said in the speech
    // viewer, or describes and changes the add-ons, or presses the icons of the system tray and lists
    // the open windows, needs the tier of Auri's own interface. Two of
    // the add-ons' are for the `auri addon` commands of the same user: they change nothing by
    // themselves (one has Auri look at what is installed again, one has Auri ask the user).
    let for_the_commands = [method::ADDONS_RESCAN, method::ADDONS_OPEN];
    for (name, tier) in METHODS {
        let configuring = name.starts_with("config.")
            || (name.starts_with("addons.") && !for_the_commands.contains(name))
            || name.starts_with("keymap.")
            || name.starts_with("remote.")
            || name.starts_with("synthesizer.")
            || name.starts_with("dictionary.")
            || name.starts_with("symbols.")
            || name.starts_with("profiles.")
            || name.starts_with("interface.")
            || name.starts_with("speech-viewer.")
            || name.starts_with("tray.")
            || name.starts_with("windows.")
            // Auri Agent's chat and its API keys: no other program reads the one or sets the other.
            || name.starts_with("agent.");
        assert_eq!(configuring || is_browse_window_method(name), *tier == Tier::Configure, "{name}");
        assert!(!(configuring && is_browse_window_method(name)), "{name}");
    }
    let listed: ElementsList = serde_json::from_value(json!({})).unwrap();
    assert_eq!(listed.kind, None);
    let act: ElementsAct = serde_json::from_value(json!({"listing": 3, "item": 1})).unwrap();
    assert!(!act.activate);
    let run: FindRun = serde_json::from_value(json!({"text": "x", "later": 1})).unwrap();
    assert!(!run.case_sensitive);
    let entry: DictionaryEntryInfo = serde_json::from_value(json!({"pattern": "a", "replacement": "b", "kind": "word", "later": 1})).unwrap();
    assert!(!entry.case_sensitive && entry.comment.is_empty());
    let set: SymbolsSet = serde_json::from_value(json!({"locale": "tr"})).unwrap();
    assert!(set.changed.is_empty() && set.removed.is_empty());
    let described: FindDescription = serde_json::from_value(json!({"text": ""})).unwrap();
    assert_eq!(described.history, None, "no history: the setting is off");
    let asked: AgentStateRequest = serde_json::from_value(json!({})).unwrap();
    assert_eq!((asked.since, asked.wait_ms, asked.conversation), (0, 0, 0));
    let answer: AgentAnswer = serde_json::from_value(json!({"id": 4, "later": 1})).unwrap();
    assert_eq!((answer.choice, answer.text), (None, None), "closed without an answer");
    // An API key is never in what is written of a request.
    assert!(!format!("{:?}", AgentKeySet { provider: "anthropic".into(), key: "sk-secret".into() }).contains("sk-secret"));
    let config: ConfigDescription = serde_json::from_value(json!({"settings": [], "categories": [], "language": "en"})).unwrap();
    assert_eq!((config.profile, config.base_only_categories.len()), (None, 0), "from an Auri without profiles");
}

#[test]
fn a_requirement_is_a_value_any_of_a_list_or_any_value_but_one() {
    assert!(requirement_met(&json!(true), &json!(true)));
    assert!(!requirement_met(&json!(false), &json!(true)));
    assert!(requirement_met(&json!("existing"), &json!("existing")));
    assert!(!requirement_met(&json!("local"), &json!("existing")));
    let tones = json!(["tones", "speech-and-tones"]);
    assert!(requirement_met(&json!("tones"), &tones) && requirement_met(&json!("speech-and-tones"), &tones));
    assert!(!requirement_met(&json!("speech"), &tones) && !requirement_met(&json!("off"), &tones));
    let on = json!({ "not": "off" });
    assert!(requirement_met(&json!("speech"), &on) && requirement_met(&json!("tones"), &on));
    assert!(!requirement_met(&json!("off"), &on));
    let some = json!({"one_of": ["espeak", "eloquence"]});
    assert!(requirement_met(&json!("eloquence"), &some) && !requirement_met(&json!("speech_dispatcher"), &some));
    // An object that is not this form is a value like any other.
    assert!(requirement_met(&json!({ "a": 1 }), &json!({ "a": 1 })));
}
