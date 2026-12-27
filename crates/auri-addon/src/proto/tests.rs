use super::*;
use serde_json::json;

#[test]
fn a_line_is_a_request_a_notification_or_an_answer() {
    let ask = Message::request(3, method::FOCUS, Value::Null);
    let line = ask.line().expect("short");
    assert!(!line.contains('\n') && !line.contains("params") && !line.contains("result"));
    assert_eq!(Message::parse(&line), Some(ask));
    let tell = Message::parse(r#"{"jsonrpc":"2.0","method":"say","params":{"text":"hi"},"more":1}"#).expect("a notification");
    assert_eq!((tell.id, tell.method.as_deref()), (None, Some("say")));
    assert_eq!(serde_json::from_value::<Say>(tell.params).expect("say"), Say { text: "hi".into(), priority: SayPriority::Queued });
    for no in ["", "hello", "{}", r#"{"jsonrpc":"1.0","method":"say"}"#, r#"{"jsonrpc":"2.0"}"#, "[1]"] {
        assert_eq!(Message::parse(no), None, "{no}");
    }
    let long = Message::notification(method::SAY, json!({ "text": "x".repeat(MAX_LINE) }));
    assert_eq!(long.line(), None);
}

#[test]
fn events_and_settings_are_written_with_their_kind() {
    let focus = Event::Focus { object: Object { name: "OK".into(), role: "button".into(), ..Object::default() } };
    let written = serde_json::to_value(&focus).expect("json");
    assert_eq!(written["kind"], "focus");
    assert_eq!(written["object"]["name"], "OK");
    assert_eq!(serde_json::from_value::<Event>(written).expect("back"), focus);
    // What an older Auri or add-on does not send is not missed: a place on the screen, how loud a tone is.
    assert!(!serde_json::to_string(&focus).expect("json").contains("bounds"));
    let placed: Object = serde_json::from_value(json!({ "name": "OK", "bounds": { "x": -4, "y": 20, "width": 80, "height": 30 } })).expect("an object");
    assert_eq!(placed.bounds, Some(Bounds { x: -4, y: 20, width: 80, height: 30 }));
    assert_eq!(serde_json::from_value::<Beep>(json!({ "hz": 440.0, "ms": 50 })).expect("a beep").volume, None);
    assert_eq!(serde_json::from_value::<Beep>(json!({ "hz": 440.0, "ms": 50, "volume": 0.25 })).expect("a beep").volume, Some(0.25));
    assert_eq!(focus.kind(), event::FOCUS);
    let setting = SettingDecl {
        key: "loud".into(),
        label: "Loud".into(),
        description: String::new(),
        kind: SettingKind::Number { min: 0, max: 9 },
        default: json!(3),
    };
    let written = serde_json::to_value(&setting).expect("json");
    assert_eq!((written["kind"].as_str(), written["max"].as_i64()), (Some("number"), Some(9)));
    assert_eq!(serde_json::from_value::<SettingDecl>(written).expect("back"), setting);
    // Every kind of event names a permission there is, or none; and there are no more kinds than the host counts.
    for (kind, needs) in event::ALL {
        assert!(needs.is_empty() || permission::ALL.contains(needs), "{kind}");
    }
    assert!(event::ALL.len() < 31);
    // Every kind is written by the name the list has for it.
    let changed = Event::Changed { object: Object::default(), what: vec!["value".into()] };
    assert_eq!(serde_json::to_value(&changed).expect("json")["kind"], changed.kind());
    for event in [Event::Caret { offset: 3 }, Event::Selection { start: 1, end: 4 }, Event::Typed { text: "a".into() }, Event::Mode { browse: true }, Event::Locked { locked: true }, Event::Configured, Event::Key { gesture: "auri+k".into() }, Event::Announcement { text: "Saved".into(), source: "alert".into() }] {
        let written = serde_json::to_value(&event).expect("json");
        assert_eq!(written["kind"], event.kind());
        assert!(event::ALL.iter().any(|(kind, _)| *kind == event.kind()));
        assert_eq!(serde_json::from_value::<Event>(written).expect("back"), event);
    }
}

#[test]
fn identifiers_are_lower_case_words_joined_by_hyphens() {
    for good in ["hello", "say-time", "a1", "clock-2"] {
        assert!(is_identifier(good), "{good}");
    }
    for bad in ["", "Hello", "1a", "-a", "a-", "a b", "a.b", "a:b", "çay", &"a".repeat(49)] {
        assert!(!is_identifier(bad), "{bad}");
    }
}
