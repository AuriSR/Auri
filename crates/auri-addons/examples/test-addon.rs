//! The add-on Auri's own tests run: one command for each thing an add-on
//! can do, and every kind of event answered by saying what it was.

use auri_addon::{Addon, Command, Object, Setting, Speech, SpeechRule};

fn main() -> std::process::ExitCode {
    Addon::new(0u32)
        .setting(Setting::text("greeting", "Greeting", "Hello").label_in("tr", "Selamlama"))
        .setting(Setting::toggle("loud", "Loud", false))
        .setting(Setting::number("count", "Count", 0, 100, 0))
        .setting(Setting::choice("voice", "Voice", &[("a", "First"), ("b", "Second")], "a"))
        .command(Command::new("hello", "Say hello").name_in("tr", "Selam ver").description("Says the greeting.").gesture("auri+alt+h"), |times, auri, press| {
            *times += 1;
            auri.say(&format!("{} {} {}", auri.setting_text("greeting"), times, press.repeat));
        })
        .command(Command::new("focus", "Say the focus"), |_, auri, _| match auri.focus() {
            Ok(Some(object)) => auri.say(&format!("focus is {} {}", object.role, object.name)),
            Ok(None) => auri.say("no focus"),
            Err(e) => auri.say(&format!("focus refused: {e}")),
        })
        .command(Command::new("clipboard", "Say the clipboard"), |_, auri, _| match auri.clipboard() {
            Ok(text) => {
                let _ = auri.set_clipboard("from the add-on");
                auri.say(&format!("clipboard is {}", text.unwrap_or_default()));
            }
            Err(e) => auri.say(&format!("clipboard refused: {e}")),
        })
        .command(Command::new("run", "Run a command"), |_, auri, _| match auri.run_command("read.time") {
            Ok(done) => auri.say(&format!("ran {done}")),
            Err(e) => auri.say(&format!("run refused: {e}")),
        })
        .command(Command::new("count", "Count"), |_, auri, _| {
            let next = auri.setting_number("count") + 1;
            let kept = auri.set_setting("count", next).unwrap_or(false);
            auri.say(&format!("count {next} {kept}"));
        })
        .command(Command::new("message", "Show a message"), |_, auri, _| {
            let shown = auri.show_message("Title", "Line one\nLine two").unwrap_or(false);
            auri.say(&format!("shown {shown}"));
        })
        .command(Command::new("tones", "Tones"), |_, auri, _| {
            auri.beep(880.0, 50);
            auri.beep_at(440.0, 60, 0.25);
            auri.braille("in braille");
            auri.stop_speech();
            auri.log("tones played");
        })
        .command(Command::new("around", "Say what is in the window"), |_, auri, _| {
            let around = auri.window().and_then(|window| match window {
                Some(window) => Ok(format!("{}: {}", window.name, auri.children(&window)?.iter().map(|o| o.name.as_str()).collect::<Vec<_>>().join(", "))),
                None => Ok("no window".to_string()),
            });
            auri.say(&around.unwrap_or_else(|e| format!("around refused: {e}")));
        })
        .command(Command::new("press", "Press an object, and a key"), |_, auri, _| {
            let pressed = auri.activate(&Object { handle: 7, ..Object::default() }).map_or_else(|e| format!("refused: {e}"), |done| done.to_string());
            let key = auri.send_key("control+t").map_or_else(|e| format!("refused: {e}"), |done| done.to_string());
            auri.say(&format!("pressed {pressed}; key {key}"));
        })
        .command(Command::new("hold", "Hold the keyboard"), |_, auri, _| match auri.hold_keys() {
            Ok(held) => auri.say(&format!("held {held}")),
            Err(e) => auri.say(&format!("hold refused: {e}")),
        })
        .command(Command::new("ask", "Ask the user"), |_, auri, _| {
            let asked = auri.ask_question("sure", "Sure?", "Really do it?", &["Yes", "No"]).map_or_else(|e| format!("refused: {e}"), |done| done.to_string());
            let named = auri.ask_text("name", "Name", "What is it called?", "Untitled").map_or_else(|e| format!("refused: {e}"), |done| done.to_string());
            auri.say(&format!("asked {asked} {named}"));
        })
        .command(Command::new("rate", "Auri's rate"), |_, auri, _| {
            let rate = auri.auri_setting("speech.rate").map_or_else(|e| format!("refused: {e}"), |value| format!("{value:?}"));
            let set = auri.set_auri_setting("speech.rate", 60).map_or_else(|e| format!("refused: {e}"), |done| done.to_string());
            let closed = auri.auri_setting("remote.key").map_or_else(|e| format!("refused: {e}"), |value| format!("{value:?}"));
            let shut = auri.set_auri_setting("screen_curtain.enabled", true).map_or_else(|e| format!("refused: {e}"), |done| done.to_string());
            auri.say(&format!("rate {rate}; set {set}; closed {closed}; shut {shut}"));
        })
        .command(Command::new("rules", "Say things otherwise"), |_, auri, _| {
            let rules = auri.set_speech_rules(&[SpeechRule::word("Auri", "Ory")]).map_or_else(|e| format!("refused: {e}"), |done| done.to_string());
            let status = auri.status().map_or_else(|e| format!("refused: {e}"), |status| status.speech_mode);
            auri.say(&format!("rules {rules}; speech {status}"));
        })
        .command(Command::new("later", "Wake later"), |_, auri, _| auri.wake_after(std::time::Duration::from_millis(20), "tick"))
        .on_wake(|_, auri, tag| auri.say(&format!("woke {tag}")))
        .on_key(|_, auri, gesture| auri.say(&format!("key {gesture}")))
        .on_answer(|_, auri, answer| auri.say(&format!("answer {} {:?} {:?} {:?}", answer.tag, answer.button, answer.text, answer.item)))
        .on_speech(|_, _, text| match text {
            text if text.contains("secret") => Speech::Silence,
            text if text.contains("cat") => Speech::Replace(text.replace("cat", "dog")),
            _ => Speech::Keep,
        })
        // Done once when it is installed, and once before it is removed: a file says it was.
        .on_install(|_, place| {
            let data = place.data_dir.clone().expect("a folder of its own");
            std::fs::write(data.join("installed"), place.dir.join("addon.toml").is_file().to_string()).expect("written");
        })
        .on_uninstall(|_, place| {
            let data = place.data_dir.clone().expect("a folder of its own");
            std::fs::write(data.with_extension("gone"), "removed").expect("written");
        })
        .command(Command::new("crash", "Crash"), |_, _, _| std::process::exit(3))
        .command(Command::new("panic", "Panic"), |_, _, _| panic!("a handler panicked"))
        .command(Command::new("editor-only", "Only in the editor").in_app("Editor"), |_, auri, _| auri.say("in the editor"))
        .on_focus(|_, auri, object| auri.say(&format!("focused {}", object.name)))
        .on_window(|_, auri, title, application| auri.say(&format!("window {title} of {application}")))
        .on_application(|_, auri, name| auri.say(&format!("application {name}")))
        .on_spoken(|_, auri, text| auri.log(&format!("spoken {text}")))
        .on_settings(|_, auri| auri.say(&format!("settings {}", auri.setting_text("greeting"))))
        .on_start(|_, auri| auri.say(&format!("started in {}", auri.language())))
        .run()
}
