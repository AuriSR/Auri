//! The host, with the add-on Auri's tests run (`examples/test-addon.rs`)
//! as a real program, and this file standing in for the state owner.

use crate::bundle::tests::Scratch;
use crate::bundle::program_in;
use crate::{Host, SettingsError, Store, MANIFEST_FILE};
use auri_addon::proto::{Event, Object};
use auri_control::{AddonAsk, AddonRun, Addons};
use auri_protocol::{AddonProblem, AddonStatus};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::sync::mpsc::Receiver;

const AURI: &str = "0.1.0";

/// The test add-on's program, which cargo builds with the tests.
pub(crate) fn test_program() -> PathBuf {
    let exe = std::env::current_exe().expect("the test's own program");
    // How deep in target/debug the tests are differs between versions of Cargo.
    exe.ancestors().map(|dir| dir.join("examples/test-addon")).find(|p| p.is_file()).expect("the example test-addon is built")
}

/// Lay out the add-on `tester` with these permissions, its program being `program`.
pub(crate) fn lay_out(root: &Path, permissions: &[&str], program: &Path) -> PathBuf {
    let dir = root.join("source");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(program_in(&dir).parent().expect("bin")).expect("bin");
    let wanted: Vec<String> = permissions.iter().map(|p| format!("{p:?}")).collect();
    let manifest = format!(
        "id = \"tester\"\nname = \"Tester\"\nversion = \"1.0\"\npermissions = [{}]\n\n[locale.tr]\nname = \"Deneyici\"\n",
        wanted.join(", ")
    );
    fs::write(dir.join(MANIFEST_FILE), manifest).expect("manifest");
    fs::copy(program, program_in(&dir)).expect("program");
    dir
}

/// A host over a new store with the test add-on installed and started.
pub(crate) async fn host_with(scratch: &Scratch, permissions: &[&str]) -> (Host, Receiver<AddonAsk>) {
    let (host, mut asked) = Host::new(Store::new(scratch.0.join("config")), AURI, "en", false);
    host.install(&lay_out(&scratch.0, permissions, &test_program())).await.expect("installed");
    assert_eq!(said(&mut asked).await, "started in en");
    (host, asked)
}

pub(crate) async fn next(asked: &mut Receiver<AddonAsk>) -> AddonAsk {
    tokio::time::timeout(Duration::from_secs(10), asked.recv()).await.expect("the add-on asked nothing in time").expect("the host is gone")
}

/// What the add-on says next.
pub(crate) async fn said(asked: &mut Receiver<AddonAsk>) -> String {
    match next(asked).await {
        AddonAsk::Say { text, .. } => text,
        other => panic!("expected speech, got {other:?}"),
    }
}

pub(crate) fn run(host: &Host, command: &str) -> AddonRun {
    host.command(&format!("addon:tester:{command}"), 1, "Files")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_add_on_is_started_and_its_commands_reach_it() {
    let scratch = Scratch::new("host-commands");
    let (host, mut asked) = host_with(&scratch, &[]).await;
    let described = host.describe().await;
    let tester = &described.addons[0];
    assert_eq!((tester.name.as_str(), tester.status, tester.has_settings), ("Tester", AddonStatus::Enabled, true));
    assert!(tester.commands.iter().any(|c| c.id == "addon:tester:hello" && c.name == "Say hello" && c.gestures == ["auri+alt+h"]));
    assert_eq!(host.commands()[0].name, "Tester");
    // A command reaches the add-on, with how often its key was pressed.
    assert_eq!(host.command("addon:tester:hello", 2, "Files"), AddonRun::Sent);
    assert_eq!(said(&mut asked).await, "Hello 1 2");
    // One of an application is run there only, whatever the case of its name.
    assert_eq!(run(&host, "editor-only"), AddonRun::Elsewhere);
    assert_eq!(host.command("addon:tester:editor-only", 1, "editor"), AddonRun::Sent);
    assert_eq!(said(&mut asked).await, "in the editor");
    assert_eq!(run(&host, "nothing"), AddonRun::NotRunning);
    assert_eq!(host.command("addon:other:hello", 1, "Files"), AddonRun::NotRunning);
    // What needs no permission: tones, braille, stopping speech.
    assert_eq!(run(&host, "tones"), AddonRun::Sent);
    assert!(matches!(next(&mut asked).await, AddonAsk::Beep { ms: 50, volume: 50, .. }));
    assert!(matches!(next(&mut asked).await, AddonAsk::Beep { ms: 60, volume: 25, .. }));
    assert!(matches!(next(&mut asked).await, AddonAsk::Braille(text) if text == "in braille"));
    assert!(matches!(next(&mut asked).await, AddonAsk::StopSpeech));
    // A command that panics costs the add-on nothing.
    assert_eq!(run(&host, "panic"), AddonRun::Sent);
    assert_eq!(run(&host, "hello"), AddonRun::Sent);
    assert_eq!(said(&mut asked).await, "Hello 2 1");
    host.stop().await;
    assert_eq!(run(&host, "hello"), AddonRun::NotRunning);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_add_on_is_refused_what_its_manifest_does_not_ask_for() {
    let scratch = Scratch::new("host-denied");
    let (host, mut asked) = host_with(&scratch, &[]).await;
    for (command, refused) in [("focus", "focus refused"), ("clipboard", "clipboard refused"), ("run", "run refused")] {
        assert_eq!(run(&host, command), AddonRun::Sent);
        let heard = said(&mut asked).await;
        assert!(heard.starts_with(refused) && heard.contains("denied"), "{heard}");
    }
    // It is told of nothing either, though it asks to be.
    assert!(!host.listens("focus") && !host.listens("spoken") && !host.listens("window"));
    host.event(Event::Application { name: "Files".into() }, "Files");
    // A message window needs no permission.
    assert_eq!(run(&host, "message"), AddonRun::Sent);
    match next(&mut asked).await {
        AddonAsk::Message { title, text, reply } => {
            assert_eq!((title.as_str(), text.as_str()), ("Title", "Line one\nLine two"));
            reply.send(true).expect("waited for");
        }
        other => panic!("expected a message, got {other:?}"),
    }
    assert_eq!(said(&mut asked).await, "shown true");
    host.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_add_on_is_allowed_what_its_manifest_asks_for() {
    let scratch = Scratch::new("host-allowed");
    let (host, mut asked) = host_with(&scratch, &["screen", "speech", "clipboard", "commands"]).await;
    assert!(host.listens("focus") && host.listens("spoken") && host.listens("window") && host.listens("application"));
    assert_eq!(run(&host, "focus"), AddonRun::Sent);
    match next(&mut asked).await {
        AddonAsk::Focus(reply) => reply.send(Some(Object { name: "OK".into(), role: "button".into(), ..Object::default() })).expect("waited for"),
        other => panic!("expected the focus to be asked for, got {other:?}"),
    }
    assert_eq!(said(&mut asked).await, "focus is button OK");
    assert_eq!(run(&host, "clipboard"), AddonRun::Sent);
    match next(&mut asked).await {
        AddonAsk::ClipboardGet(reply) => reply.send(Some("copied".into())).expect("waited for"),
        other => panic!("expected the clipboard to be asked for, got {other:?}"),
    }
    match next(&mut asked).await {
        AddonAsk::ClipboardSet { text, reply } => {
            assert_eq!(text, "from the add-on");
            reply.send(true).expect("waited for");
        }
        other => panic!("expected the clipboard to be set, got {other:?}"),
    }
    assert_eq!(said(&mut asked).await, "clipboard is copied");
    assert_eq!(run(&host, "run"), AddonRun::Sent);
    match next(&mut asked).await {
        AddonAsk::Run { id, repeat, reply } => {
            assert_eq!((id.as_str(), repeat), ("read.time", 1));
            reply.send(true).expect("waited for");
        }
        other => panic!("expected a command to be run, got {other:?}"),
    }
    assert_eq!(said(&mut asked).await, "ran true");
    // Events reach it.
    host.event(Event::Focus { object: Object { name: "Save".into(), ..Object::default() } }, "Files");
    assert_eq!(said(&mut asked).await, "focused Save");
    host.event(Event::Window { title: "Home".into(), application: "Files".into() }, "Files");
    assert_eq!(said(&mut asked).await, "window Home of Files");
    host.event(Event::Application { name: "Files".into() }, "Files");
    assert_eq!(said(&mut asked).await, "application Files");
    host.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_settings_of_an_add_on_are_shown_changed_and_kept() {
    let scratch = Scratch::new("host-settings");
    let (host, mut asked) = host_with(&scratch, &[]).await;
    let settings = host.settings("tester").expect("it runs");
    assert_eq!(settings.name, "Tester");
    let keys: Vec<&str> = settings.settings.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(keys, ["greeting", "loud", "count", "voice"]);
    assert_eq!(settings.settings[0].value, json!("Hello"));
    // Changed from the window: the add-on is told, and it is kept.
    host.set_settings("tester", [("greeting".to_string(), json!("Hi")), ("loud".to_string(), json!(false))].into()).await.expect("set");
    assert_eq!(said(&mut asked).await, "settings Hi");
    assert_eq!(host.store().settings("tester"), [("greeting".to_string(), json!("Hi"))].into());
    assert_eq!(host.settings("tester").expect("it runs").settings[0].value, json!("Hi"));
    // What a setting cannot have changes nothing.
    assert_eq!(host.set_settings("tester", [("voice".to_string(), json!("z"))].into()).await, Err(SettingsError::Invalid("voice".into())));
    assert_eq!(host.set_settings("tester", [("nothing".to_string(), json!(1))].into()).await, Err(SettingsError::Invalid("nothing".into())));
    assert_eq!(host.set_settings("other", Default::default()).await, Err(SettingsError::NotRunning));
    // Changed by the add-on itself.
    assert_eq!(run(&host, "count"), AddonRun::Sent);
    assert_eq!(said(&mut asked).await, "count 1 true");
    assert_eq!(host.settings("tester").expect("it runs").settings[2].value, json!(1));
    // Started anew, in another language, it has them, and names itself in it.
    host.set_language("tr").await;
    assert_eq!(said(&mut asked).await, "started in tr");
    assert_eq!(host.store().settings("tester").get("count"), Some(&json!(1)));
    assert_eq!(run(&host, "hello"), AddonRun::Sent);
    assert_eq!(said(&mut asked).await, "Hi 1 1");
    let described = host.describe().await;
    assert_eq!(described.addons[0].name, "Deneyici");
    assert!(described.addons[0].commands.iter().any(|c| c.name == "Selam ver"));
    assert_eq!(host.settings("tester").expect("it runs").settings[0].label, "Selamlama");
    host.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_setting_an_add_on_changed_right_before_it_ends_is_kept() {
    let scratch = Scratch::new("host-settings-late");
    let (host, _asked) = host_with(&scratch, &[]).await;
    // As the write waits that was asked for: none has begun.
    host.0.to_save("tester", [("count".to_string(), json!(7))].into());
    assert_eq!(host.store().settings("tester").get("count"), None);
    host.set_language("tr").await;
    assert_eq!(host.settings("tester").expect("it runs").settings[2].value, json!(7));
    host.0.to_save("tester", [("count".to_string(), json!(8))].into());
    host.stop().await;
    assert_eq!(host.store().settings("tester").get("count"), Some(&json!(8)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_add_on_that_stops_working_is_told_of_and_started_again_when_enabled() {
    let scratch = Scratch::new("host-crash");
    let (host, mut asked) = host_with(&scratch, &[]).await;
    let changes = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let counted = changes.clone();
    host.on_change(move || {
        counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    });
    assert_eq!(run(&host, "crash"), AddonRun::Sent);
    assert!(matches!(next(&mut asked).await, AddonAsk::Failed { name, started: true } if name == "Tester"));
    assert_eq!(changes.load(std::sync::atomic::Ordering::Relaxed), 1);
    let tester = host.describe_one("tester").await.expect("installed");
    assert_eq!((tester.status, tester.problem, tester.commands.len()), (AddonStatus::Failed, Some(AddonProblem::Stopped), 0));
    assert_eq!(run(&host, "hello"), AddonRun::NotRunning);
    // Word of a change on the disk does not start it again while it is the same that
    // just failed; installed anew (the same version, built again), it is tried again.
    host.rescan().await;
    assert_eq!(host.describe_one("tester").await.expect("installed").status, AddonStatus::Failed);
    Store::new(scratch.0.join("config")).install(&lay_out(&scratch.0, &[], &test_program()), AURI).expect("installed anew");
    host.rescan().await;
    assert_eq!(said(&mut asked).await, "started in en");
    assert_eq!(run(&host, "crash"), AddonRun::Sent);
    assert!(matches!(next(&mut asked).await, AddonAsk::Failed { started: true, .. }));
    host.set_enabled("nothing", true).await.expect_err("not installed");
    assert_eq!(host.describe_one("tester").await.expect("installed").status, AddonStatus::Failed);
    host.set_enabled("tester", true).await.expect("enabled");
    assert_eq!(said(&mut asked).await, "started in en");
    assert_eq!(host.describe_one("tester").await.expect("installed").status, AddonStatus::Enabled);
    // Installed anew beside the host while it runs (as `auri addon dev` does):
    // on word of it the old program is ended and the new one runs.
    Store::new(scratch.0.join("config")).install(&lay_out(&scratch.0, &[], &test_program()), AURI).expect("installed anew");
    host.rescan().await;
    assert_eq!(said(&mut asked).await, "started in en");
    // Word of nothing new starts nothing anew.
    host.rescan().await;
    assert_eq!(run(&host, "hello"), AddonRun::Sent);
    assert_ne!(said(&mut asked).await, "started in en");
    // Disabled, it is ended; removed, it is gone.
    host.set_enabled("tester", false).await.expect("disabled");
    assert_eq!(run(&host, "hello"), AddonRun::NotRunning);
    assert_eq!(host.describe_one("tester").await.expect("installed").status, AddonStatus::Disabled);
    host.set_enabled("tester", true).await.expect("enabled");
    assert_eq!(said(&mut asked).await, "started in en");
    host.remove("tester").await.expect("removed");
    assert!(host.describe().await.addons.is_empty());
    assert_eq!(run(&host, "hello"), AddonRun::NotRunning);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_add_on_that_does_not_answer_is_not_run_and_none_runs_when_all_are_disabled() {
    let scratch = Scratch::new("host-silent");
    let silent = scratch.0.join("silent.sh");
    fs::write(&silent, "#!/bin/sh\necho not json\nexit 0\n").expect("script");
    let (host, mut asked) = Host::new(Store::new(scratch.0.join("config")), AURI, "en", false);
    host.install(&lay_out(&scratch.0, &[], &silent)).await.expect("installed");
    assert!(matches!(next(&mut asked).await, AddonAsk::Failed { name, started: false } if name == "Tester"));
    let tester = host.describe_one("tester").await.expect("installed");
    assert_eq!(tester.status, AddonStatus::Failed);
    assert!(matches!(tester.problem, Some(AddonProblem::DidNotStart { .. })));
    // What a bundle would install, beside what is installed.
    let source = lay_out(&scratch.0, &["screen"], &test_program());
    fs::write(source.join(MANIFEST_FILE), "id = \"tester\"\nname = \"Tester\"\nversion = \"0.9\"\npermissions = [\"screen\"]\n").expect("manifest");
    let inspection = host.inspect(&source).await.expect("inspected");
    assert_eq!((inspection.installed.as_deref(), inspection.older, inspection.addon.status), (Some("1.0"), true, AddonStatus::Enabled));
    assert_eq!(inspection.addon.permissions, ["screen"]);
    // The working version over the silent one: it runs.
    host.install(&source).await.expect("installed");
    assert_eq!(said(&mut asked).await, "started in en");
    host.stop().await;
    // A host that runs none.
    let (none, _asked) = Host::new(Store::new(scratch.0.join("config")), AURI, "en", true);
    none.start().await;
    let described = none.describe().await;
    assert!(described.all_disabled);
    assert_eq!(described.addons[0].status, AddonStatus::NotRunning);
    assert_eq!(run(&none, "hello"), AddonRun::NotRunning);
}

/// A stand-in add-on written for the shell: it answers Auri's greeting, declaring nothing, and then does `then`.
fn stand_in(scratch: &Scratch, then: &str) -> PathBuf {
    let script = scratch.0.join("stand-in.sh");
    let greeted = r#"#!/bin/sh
read -r greeting
id=$(printf '%s' "$greeting" | sed 's/^[^,]*,"id":\([0-9]*\).*/\1/')
printf '{"jsonrpc":"2.0","id":%s,"result":{"api":1}}\n' "$id"
"#;
    fs::write(&script, format!("{greeted}{then}")).expect("script");
    script
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_line_too_long_is_passed_over_and_an_add_on_that_closes_its_output_is_ended() {
    let scratch = Scratch::new("host-long-line");
    let program = stand_in(
        &scratch,
        r#"head -c 70000 /dev/zero | tr '\0' 'x'
echo
printf '{"jsonrpc":"2.0","method":"say","params":{"text":"after the long line"}}\n'
exec 1>&-
exec sleep 30
"#,
    );
    let (host, mut asked) = Host::new(Store::new(scratch.0.join("config")), AURI, "en", false);
    host.install(&lay_out(&scratch.0, &[], &program)).await.expect("installed");
    assert_eq!(said(&mut asked).await, "after the long line");
    // It can tell Auri nothing any more: it is not left listed as working.
    assert!(matches!(next(&mut asked).await, AddonAsk::Failed { name, started: true } if name == "Tester"));
    assert_eq!(host.describe_one("tester").await.expect("installed").status, AddonStatus::Failed);
    host.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_question_among_more_lines_than_auri_reads_is_answered_that_auri_is_busy() {
    let scratch = Scratch::new("host-flood");
    let program = stand_in(
        &scratch,
        // Written in one piece, so that the question is among the lines that come too fast.
        r#"awk 'BEGIN {
  for (i = 0; i < 300; i++) print "{\"jsonrpc\":\"2.0\",\"method\":\"stop-speech\"}"
  print "{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"setting.set\",\"params\":{\"key\":\"a\",\"value\":1}}"
  for (i = 0; i < 99; i++) print "{\"jsonrpc\":\"2.0\",\"method\":\"stop-speech\"}"
}'
read -r answer
sleep 1
case "$answer" in *'"id":7'*busy*) heard=busy ;; *) heard="$answer" ;; esac
printf '{"jsonrpc":"2.0","method":"say","params":{"text":"%s"}}\n' "$heard"
exec cat > /dev/null
"#,
    );
    let (host, mut asked) = Host::new(Store::new(scratch.0.join("config")), AURI, "en", false);
    host.install(&lay_out(&scratch.0, &[], &program)).await.expect("installed");
    let mut stops = 0;
    let heard = loop {
        match next(&mut asked).await {
            AddonAsk::StopSpeech => stops += 1,
            AddonAsk::Say { text, .. } => break text,
            other => panic!("expected speech, got {other:?}"),
        }
    };
    assert_eq!(heard, "busy");
    assert!((1..400).contains(&stops), "{stops} of 400 lines were heard");
    host.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_add_on_that_does_not_answer_the_greeting_in_time_is_ended_and_keeps_no_other_waiting() {
    let scratch = Scratch::new("host-slow");
    let slow = scratch.0.join("slow.sh");
    fs::write(&slow, "#!/bin/sh\nexec sleep 60\n").expect("script");
    let store = Store::new(scratch.0.join("config"));
    // Two add-ons: one never answers, the other is the test add-on.
    let silent = lay_out(&scratch.0, &[], &slow);
    fs::write(silent.join(MANIFEST_FILE), "id = \"asleep\"\nname = \"Asleep\"\nversion = \"1.0\"\n").expect("manifest");
    store.install(&silent, AURI).expect("installed");
    store.install(&lay_out(&scratch.0, &[], &test_program()), AURI).expect("installed");
    let (host, mut asked) = Host::new(store, AURI, "en", false);
    let begun = std::time::Instant::now();
    let starting = tokio::spawn({
        let host = host.clone();
        async move { host.start().await }
    });
    // The one that works runs, and has its keys, long before the other is given up.
    assert_eq!(said(&mut asked).await, "started in en");
    assert!(begun.elapsed() < crate::process::GREETING_WAIT, "it waited for the other: {:?}", begun.elapsed());
    assert_eq!(run(&host, "hello"), AddonRun::Sent);
    assert_eq!(said(&mut asked).await, "Hello 1 1");
    assert!(matches!(next(&mut asked).await, AddonAsk::Failed { name, started: false } if name == "Asleep"));
    starting.await.expect("started");
    let asleep = host.describe_one("asleep").await.expect("installed");
    assert!(matches!(asleep.problem, Some(AddonProblem::DidNotStart { .. })), "{:?}", asleep.problem);
    host.stop().await;
}

#[test]
fn what_an_add_on_declares_is_checked_before_it_is_run() {
    use auri_addon::proto::{CommandDecl, EventSub, Registration, SettingDecl, SettingKind, API};
    let command = |id: &str, name: &str| CommandDecl { id: id.into(), name: name.into(), ..Default::default() };
    let setting = |key: &str, default: Value| SettingDecl { key: key.into(), label: "Label".into(), description: String::new(), kind: SettingKind::Toggle, default };
    type Change<'a> = &'a dyn Fn(&mut Registration);
    let with = |change: Change<'_>| {
        let mut declared = Registration { api: API, commands: vec![command("hello", "Say hello")], ..Default::default() };
        change(&mut declared);
        crate::process::check(&declared)
    };
    assert_eq!(with(&|_| {}), Ok(()));
    let refused: [(&str, Change<'_>); 9] = [
        ("an interface newer than Auri's", &|d| d.api = API + 1),
        ("a command named as none can be", &|d| d.commands.push(command("Say Hello", "Say hello"))),
        ("a command declared twice", &|d| d.commands.push(command("hello", "Again"))),
        ("a command without a name", &|d| d.commands.push(command("other", " "))),
        ("a name that holds a line break", &|d| d.commands.push(command("other", "Two\nlines"))),
        ("more commands than an add-on may have", &|d| d.commands = (0..101).map(|n| command(&format!("c{n}"), "Name")).collect()),
        ("an event Auri does not know", &|d| d.events.push(EventSub { kind: "keys".into(), apps: Vec::new() })),
        ("a setting named as none can be", &|d| d.settings.push(setting("Loud!", json!(false)))),
        ("a default its setting cannot have", &|d| d.settings.push(setting("loud", json!("yes")))),
    ];
    for (what, change) in refused {
        assert!(with(change).is_err(), "{what}");
    }
}
