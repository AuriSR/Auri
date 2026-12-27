use super::*;

const ALL: Abilities = Abilities { recognize: true, screenshots: true, pointer: true };

fn call(name: &str, input: Value) -> Call {
    Call { id: "c".into(), name: name.into(), input }
}

fn names(abilities: Abilities) -> Vec<&'static str> {
    specs(abilities).iter().map(|t| t.name).collect()
}

#[test]
fn only_what_can_be_done_here_is_offered() {
    assert_eq!(
        names(ALL),
        [
            "read_screen",
            "find_objects",
            "read_text",
            "recognize_text",
            "take_screenshot",
            "activate",
            "focus",
            "set_text",
            "type_text",
            "press_key",
            "click",
            "wait",
            "ask_user",
            "auri_commands",
            "run_auri_command"
        ]
    );
    let bare = names(Abilities::default());
    assert!(!bare.contains(&"recognize_text") && !bare.contains(&"take_screenshot") && !bare.contains(&"click"));
    // A tool that is not offered is not run either, should the model name it all the same.
    assert_eq!(parse(&call("click", json!({ "x": 1, "y": 2, "note": "n" })), Abilities::default()), Err("there is no tool `click`".into()));
    assert_eq!(parse(&call("take_screenshot", json!({})), Abilities::default()), Err("there is no tool `take_screenshot`".into()));
}

#[test]
fn every_tool_is_described_by_a_schema_of_an_object() {
    for tool in specs(ALL) {
        assert_eq!(tool.parameters["type"], "object", "{}", tool.name);
        let properties = tool.parameters["properties"].as_object().unwrap();
        for required in tool.parameters["required"].as_array().unwrap() {
            assert!(properties.contains_key(required.as_str().unwrap()), "{}: {required}", tool.name);
        }
        assert!(tool.description.len() > 20, "{}", tool.name);
    }
    // Every step in the window says what it does, for the user.
    for tool in
        specs(ALL).iter().filter(|t| ["activate", "focus", "set_text", "type_text", "press_key", "click", "run_auri_command"].contains(&t.name))
    {
        assert!(tool.parameters["required"].as_array().unwrap().contains(&json!("note")), "{}", tool.name);
        assert!(tool.parameters["properties"]["risky"].is_object(), "{}", tool.name);
    }
}

#[test]
fn an_object_is_named_by_its_number_in_the_list() {
    let step = Step { note: "Pressing OK".into(), risky: true };
    assert_eq!(
        parse(&call("activate", json!({ "object": 3, "note": " Pressing OK ", "risky": true })), ALL),
        Ok(Tool::Act(Action::Activate { object: 2 }, step))
    );
    // Digits in a text and a whole number written with a point are numbers too.
    assert_eq!(parse(&call("focus", json!({ "object": "7", "note": "" })), ALL), Ok(Tool::Act(Action::Focus { object: 6 }, Step::default())));
    assert_eq!(parse(&call("read_text", json!({ "object": 2.0 })), ALL), Ok(Tool::ReadText { object: 1, from: 0 }));
    for wrong in [json!({}), json!({ "object": 0 }), json!({ "object": -4 }), json!({ "object": "first" }), json!({ "object": 1.5 })] {
        assert!(parse(&call("activate", wrong.clone()), ALL).is_err(), "{wrong}");
    }
}

#[test]
fn what_is_typed_and_pressed_is_checked() {
    assert_eq!(
        parse(&call("set_text", json!({ "object": 1, "text": "", "note": "Clearing the field" })), ALL),
        Ok(Tool::Act(Action::SetText { object: 0, text: String::new() }, Step { note: "Clearing the field".into(), risky: false }))
    );
    assert!(parse(&call("set_text", json!({ "object": 1 })), ALL).is_err());
    assert!(parse(&call("type_text", json!({ "text": "" })), ALL).is_err());
    assert!(parse(&call("type_text", json!({ "text": "a".repeat(MOST_TEXT + 1) })), ALL).is_err());
    assert_eq!(
        parse(&call("press_key", json!({ "keys": " control+s ", "times": 400, "note": "Saving" })), ALL),
        Ok(Tool::Act(Action::PressKey { keys: "control+s".into(), times: 30 }, Step { note: "Saving".into(), risky: false }))
    );
    assert!(parse(&call("press_key", json!({ "keys": " " })), ALL).is_err());
    // A number no list has, down to the smallest a model can write.
    for number in [0, -1, i64::MIN] {
        assert!(parse(&call("focus", json!({ "object": number, "note": "n" })), ALL).is_err(), "{number}");
    }
    assert_eq!(
        parse(&call("run_auri_command", json!({ "command": "read.time", "note": "" })), ALL),
        Ok(Tool::Act(Action::RunCommand { command: "read.time".into() }, Step::default()))
    );
}

#[test]
fn a_click_goes_to_an_object_or_to_a_point() {
    let click = |input: Value| parse(&call("click", input), ALL);
    assert_eq!(
        click(json!({ "object": 5 })),
        Ok(Tool::Act(Action::Click { place: Place::Object(4), button: Button::Left, double: false }, Step::default()))
    );
    assert_eq!(
        click(json!({ "x": 40, "y": "12", "button": "right", "double": true })),
        Ok(Tool::Act(Action::Click { place: Place::Point(40, 12), button: Button::Right, double: true }, Step::default()))
    );
    // A model that fills what it does not use with null means the other.
    assert_eq!(
        click(json!({ "object": null, "x": 1, "y": 2 })),
        Ok(Tool::Act(Action::Click { place: Place::Point(1, 2), button: Button::Left, double: false }, Step::default()))
    );
    for wrong in [
        json!({}),
        json!({ "x": 4 }),
        json!({ "object": 1, "x": 4, "y": 4 }),
        json!({ "x": -1, "y": 4 }),
        json!({ "x": 1, "y": 2, "button": "middle" }),
    ] {
        assert!(click(wrong.clone()).is_err(), "{wrong}");
    }
    assert_eq!(Action::Click { place: Place::Object(4), button: Button::Left, double: false }.object(), Some(4));
    assert_eq!(Action::Click { place: Place::Point(1, 2), button: Button::Left, double: false }.object(), None);
}

#[test]
fn reading_waiting_and_asking_are_read() {
    assert_eq!(parse(&call("read_screen", json!({})), ALL), Ok(Tool::ReadScreen { page: None }));
    assert_eq!(parse(&call("read_screen", json!({ "page": 2 })), ALL), Ok(Tool::ReadScreen { page: Some(2) }));
    assert_eq!(parse(&call("read_screen", json!({ "page": 0 })), ALL), Ok(Tool::ReadScreen { page: None }));
    assert_eq!(
        parse(&call("find_objects", json!({ "text": "", "role": "button" })), ALL),
        Ok(Tool::Find { text: String::new(), role: Some("button".into()) })
    );
    assert!(parse(&call("find_objects", json!({ "text": " " })), ALL).is_err());
    assert_eq!(parse(&call("wait", json!({ "seconds": 900 })), ALL), Ok(Tool::Wait { seconds: MOST_WAIT }));
    assert_eq!(parse(&call("wait", json!({ "seconds": "2" })), ALL), Ok(Tool::Wait { seconds: 2.0 }));
    assert_eq!(
        parse(&call("ask_user", json!({ "question": " Which one? ", "choices": ["First", " ", 4, "Second"] })), ALL),
        Ok(Tool::AskUser { question: "Which one?".into(), choices: vec!["First".into(), "Second".into()] })
    );
    assert!(parse(&call("ask_user", json!({})), ALL).is_err());
    assert_eq!(parse(&call("auri_commands", json!({ "query": "speech rate" })), ALL), Ok(Tool::Commands { query: "speech rate".into() }));
    assert_eq!(parse(&call("shell", json!({ "command": "rm -rf /" })), ALL), Err("there is no tool `shell`".into()));
}
