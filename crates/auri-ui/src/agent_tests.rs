//! The tests of Auri Agent's chat window.

use super::*;

fn state(conversation: u64, entries: &[(u64, &str, &str)], working: bool) -> Value {
    json!({
        "enabled": true,
        "provider": "Anthropic",
        "model": "claude-haiku-5-5",
        "revision": conversation * 100 + entries.last().map_or(0, |e| e.0) + u64::from(working),
        "conversation": conversation,
        "last": entries.last().map_or(0, |e| e.0),
        "entries": entries.iter().map(|(number, kind, text)| json!({ "number": number, "kind": kind, "text": text })).collect::<Vec<_>>(),
        "working": working,
    })
}

fn shown(win: &Win) -> String {
    let buffer = win.view.buffer();
    buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).to_string()
}

#[test]
fn the_chat_shows_what_auri_has_and_what_comes_and_starts_anew_with_a_new_conversation() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let (link, waits) = Link::recording();
        let win = make(&ctx, link);
        win.window.present();
        let take = |value: Value| win.take(&serde_json::from_value::<AgentState>(value).expect("a state"));
        take(state(1, &[(1, "user", "press OK"), (2, "step", "Pressing OK"), (3, "agent", "I pressed OK.")], false));
        assert_eq!(shown(&win), "You: press OK\nStep: Pressing OK\nAgent: I pressed OK.\n");
        // The caret is where the answer starts; who is asked is the status, and what the message field is described with.
        let buffer = win.view.buffer();
        assert_eq!(buffer.iter_at_mark(&buffer.get_insert()).line(), 2);
        assert_eq!(win.status.text(), "Anthropic, claude-haiku-5-5");
        assert!(win.send.is_sensitive() && !win.stop.is_sensitive() && win.new.is_sensitive());

        // What is new is asked for after what is shown, and added; what was shown already is not shown twice.
        poll(&win);
        let wait = waits.try_recv().expect("it waits for what is new");
        assert_eq!((wait.method(), &wait.params()["since"], &wait.params()["conversation"]), (method::AGENT_STATE, &json!(3), &json!(1)));
        wait.answer(Ok(state(1, &[(3, "agent", "I pressed OK."), (4, "user", "and Cancel"), (5, "notice", "Stopped.")], true)));
        assert_eq!(shown(&win), "You: press OK\nStep: Pressing OK\nAgent: I pressed OK.\nYou: and Cancel\nStopped.\n");
        // While the agent works it can be stopped. A message sent then is given to Auri, which says that the
        // agent still works: the window stays, with the message in it.
        assert_eq!(win.status.text(), agent_ui(ctx.language.get(), AgentUi::WorkingStatus));
        assert!(!win.send.is_sensitive() && win.stop.is_sensitive() && !win.new.is_sensitive());
        win.entry.set_text("more");
        win.entry.emit_activate();
        win.stop.emit_clicked();
        assert_eq!(
            crate::testing::calls(&asked),
            [(method::AGENT_SEND.to_string(), json!({ "text": "more" })), (method::AGENT_STOP.to_string(), Value::Null)]
        );
        assert!(ctx.agent_chat.borrow().is_some() && win.entry.text() == "more");

        // A chat too long for one answer comes in parts: the rest is asked for at once, after the last entry given.
        let wait = waits.try_recv().expect("it waits again");
        assert_eq!((&wait.params()["since"], wait.params()["wait_ms"].as_u64().is_some_and(|ms| ms > 0)), (&json!(5), true));
        let mut part = state(1, &[(6, "agent", "A long answer.")], false);
        part["more"] = json!(true);
        wait.answer(Ok(part));
        let wait = waits.try_recv().expect("the rest is asked for");
        assert_eq!((&wait.params()["since"], &wait.params()["wait_ms"]), (&json!(6), &json!(0)));
        wait.answer(Ok(state(1, &[(7, "notice", "Stopped.")], false)));
        assert!(shown(&win).ends_with("Agent: A long answer.\nStopped.\n"));

        // A new conversation: what was shown is of the one before.
        let wait = waits.try_recv().expect("it waits again");
        assert_eq!(wait.params()["since"], json!(7));
        wait.answer(Ok(state(2, &[], false)));
        assert_eq!(shown(&win), "");
        win.new.emit_clicked();
        assert_eq!(crate::testing::calls(&asked), [(method::AGENT_NEW.to_string(), Value::Null)]);
        // Closed, it is the interface's no more.
        win.window.close();
        assert!(ctx.agent_chat.borrow().is_none());
    });
}

#[test]
fn a_message_sent_leaves_the_screen_to_the_agent_and_a_closed_chat_leaves_nothing_in_memory() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let (link, waits) = Link::recording();
        let win = make(&ctx, link);
        win.take(&serde_json::from_value::<AgentState>(state(1, &[], false)).expect("a state"));
        win.window.present();
        poll(&win);
        let widgets = crate::testing::everything_in(&win.window);
        // Nothing written: nothing sent, and the window stays.
        win.entry.set_text("   ");
        win.send.emit_clicked();
        assert!(ctx.agent_chat.borrow().is_some());
        win.entry.set_text(" press the Play button ");
        win.entry.emit_activate();
        assert_eq!(crate::testing::calls(&asked), [(method::AGENT_SEND.to_string(), json!({ "text": "press the Play button" }))]);
        assert!(ctx.agent_chat.borrow().is_none(), "the chat goes, so that the agent's window has the keyboard");
        // What it still waited for is answered into nothing.
        let wait = waits.try_recv().expect("it waited for what is new");
        drop(win);
        wait.answer(Ok(state(1, &[(1, "user", "press the Play button")], true)));
        assert!(waits.try_recv().is_err(), "a closed chat asks no more");
        assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new());
    });
}

#[test]
fn without_an_api_key_the_chat_says_so_and_sends_nothing_and_turned_off_it_is_a_message() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let (link, _waits) = Link::recording();
        let win = make(&ctx, link);
        let mut unready = state(1, &[], false);
        unready["unready"] = json!("No API key is kept for Anthropic.");
        win.take(&serde_json::from_value::<AgentState>(unready).expect("a state"));
        assert_eq!(win.status.text(), "No API key is kept for Anthropic.");
        win.window.present();
        win.entry.set_text("press OK");
        win.entry.emit_activate();
        // Sent all the same: Auri says why nothing comes of it, and the window stays with the message in it.
        assert_eq!(crate::testing::calls(&asked), [(method::AGENT_SEND.to_string(), json!({ "text": "press OK" }))]);
        assert!(ctx.agent_chat.borrow().is_some());
        assert_eq!(win.entry.text(), "press OK");
        win.window.close();
        drop(win);

        // Turned off: no chat, a message that says so.
        open(&ctx);
        crate::testing::answer_all(
            &asked,
            |_| json!({ "enabled": false, "unready": "Auri Agent is turned off.", "provider": "", "model": "", "conversation": 0, "last": 0, "entries": [], "working": false }),
        );
        assert!(ctx.agent_chat.borrow().is_none());
        dialogs::pending().expect("the message that the agent is off").close();
        assert!(dialogs::pending().is_none());
    });
}
