//! The control server against a stand-in for the state owner: transport,
//! sessions, answers, misbehaving clients. The tiers are in `tiers.rs`.
use auri_control::{serve, Config};
use auri_protocol::{method, Client, ClientError, ErrorKind, OutputPage, Status, Tier, MAX_LINE};
use serde_json::{json, Value};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;

use crate::support::*;

#[tokio::test]
async fn the_socket_is_for_its_owner_alone_and_is_never_taken_from_a_live_server() {
    let dir = Dir::new();
    // Auri's directory exists already and is too open.
    std::fs::create_dir_all(dir.socket().parent().unwrap()).unwrap();
    std::fs::set_permissions(dir.socket().parent().unwrap(), std::fs::Permissions::from_mode(0o755)).unwrap();
    // A socket file left behind by an Auri that was killed.
    drop(std::os::unix::net::UnixListener::bind(dir.socket()).unwrap());
    assert!(dir.socket().exists());
    let cfg = || Config {
        socket: dir.socket(),
        automation: Tier::Basic,
        version: "1".into(),
        commands: vec![],
        speech_backend: "x".into(),
        configurator: None,
        interface: Default::default(),
        speech_viewer: Default::default(),
    };
    let server = serve(cfg(), auri_control::link(1).0, FakeLog::new()).expect("a stale socket is replaced");
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&dir.socket()), 0o600);
    assert_eq!(mode(dir.socket().parent().unwrap()), 0o700);
    // A second server must not take the socket of the first.
    let second = serve(cfg(), auri_control::link(1).0, FakeLog::new());
    assert_eq!(second.err().map(|e| e.kind()), Some(std::io::ErrorKind::AddrInUse));
    assert!(Raw::session(&dir.socket(), &[]).await.call("status.get", Value::Null).await.get("result").is_some(), "the first still serves");
    assert_eq!(server.socket(), dir.socket());
    drop(server);
    assert!(!dir.socket().exists(), "removed when the server stops");
    // A file that is not a socket is never removed to make room.
    std::fs::write(dir.socket(), "notes").unwrap();
    let third = serve(cfg(), auri_control::link(1).0, FakeLog::new());
    assert_eq!(third.err().map(|e| e.kind()), Some(std::io::ErrorKind::AlreadyExists));
    assert_eq!(std::fs::read_to_string(dir.socket()).unwrap(), "notes");
}

#[tokio::test]
async fn a_connection_becomes_a_session_by_saying_hello_in_a_version_the_server_speaks() {
    let f = fixture(Tier::Control, Core::Answers);
    let mut c = Raw::connect(f.server.socket()).await;
    assert_eq!(kind(&c.call("status.get", Value::Null).await), "no-session");
    let wrong = c.call("hello", json!({"protocol": "2", "client": {"name": "t"}})).await;
    assert_eq!((kind(&wrong), &wrong["error"]["data"]["supported"]), ("version", &json!(["1"])));
    assert_eq!(kind(&c.call("hello", json!({"client": {"name": "t"}})).await), "invalid-params");
    assert_eq!(f.server.sessions(), 0);
    let hello = c.call("hello", json!({"protocol": "1", "client": {"name": "t", "version": "0"}, "want": ["observe"], "unknown": 1})).await;
    let r = &hello["result"];
    assert_eq!((&r["protocol"], &r["auri"]["version"], &r["granted"]), (&json!("1"), &json!("9.9.9"), &json!(["basic", "observe"])));
    assert!(r["capabilities"].as_array().unwrap().contains(&json!("wait.settled")));
    assert_eq!(kind(&c.call("hello", json!({"protocol": "1", "client": {"name": "t"}})).await), "invalid-request", "only once");
    let info = c.call("session.info", Value::Null).await;
    assert_eq!((&info["result"]["session"], &info["result"]["client"]["name"]), (&r["session"], &json!("t")));
    assert_eq!(f.server.sessions(), 1);
    assert_eq!(c.call("session.close", Value::Null).await["result"], Value::Null);
    assert!(c.line().await.is_none(), "closed by the server");
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(f.server.sessions(), 0);
}

#[tokio::test]
async fn answers_carry_what_the_screen_reader_and_its_log_say() {
    let f = fixture(Tier::Control, Core::Answers);
    let mut c = Raw::session(f.server.socket(), &["control"]).await;
    let status: Status = serde_json::from_value(c.call("status.get", Value::Null).await["result"].clone()).unwrap();
    assert_eq!((status.version.as_str(), status.responsive, status.automation.as_str(), status.sessions), ("9.9.9", true, "control", 1));
    assert_eq!(
        (status.uptime_seconds, status.keyboard.as_deref(), status.last_output, status.speech_backend.as_str()),
        (Some(61), Some("on"), Some(7), "recording")
    );
    assert_eq!(c.call("command.list", Value::Null).await["result"]["commands"].as_array().unwrap().len(), 2);
    assert_eq!(c.call("command.describe", json!({"id": "auri.quit"})).await["result"]["tier"], "basic");
    assert_eq!(kind(&c.call("command.describe", json!({"id": "nope"})).await), "unknown-command");
    assert_eq!(kind(&c.call("command.run", json!({"id": "nope"})).await), "unknown-command");
    assert_eq!(kind(&c.call("command.run", json!({"repeat": 2})).await), "invalid-params");
    assert_eq!(c.call("command.run", json!({"id": "read.line"})).await["result"]["output"], json!({"first": 3, "last": 4}));
    assert_eq!(c.call("barrier", Value::Null).await["result"]["seq"], 7);
    assert_eq!(c.call("wait.settled", json!({"timeout_ms": 100})).await["result"], json!({"settled": true, "seq": 7}));
    assert_eq!(c.call("automation.status", Value::Null).await["result"], json!({"level": "control", "sessions": 1}));
    assert_eq!(kind(&c.call("no.such.method", Value::Null).await), "method-not-found");

    // The output log: by sequence number, in pages, and waiting for news.
    assert_eq!(c.call("output.last", Value::Null).await["result"], Value::Null);
    assert_eq!(c.call("output.get", Value::Null).await["result"], json!({"entries": [], "last": 0, "gap": false, "more": false}));
    for t in ["one", "two", "three"] {
        f.log.say(t);
    }
    let page = c.call("output.get", json!({"since": 1, "limit": 1})).await["result"].clone();
    assert_eq!(
        (&page["entries"][0]["text"], &page["entries"][0]["untrusted"], &page["more"], &page["last"]),
        (&json!("two"), &json!(true), &json!(true), &json!(3))
    );
    assert_eq!(c.call("output.last", Value::Null).await["result"]["text"], "three");
    // Nothing new: the answer waits for the next entry instead of making the client ask again and again.
    let log = f.log.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(150)).await;
        log.say("four");
    });
    let began = Instant::now();
    let page = c.call("output.get", json!({"since": 3, "wait_ms": 4000})).await["result"].clone();
    assert_eq!(page["entries"][0]["text"], "four");
    assert!(began.elapsed() >= Duration::from_millis(140) && began.elapsed() < Duration::from_secs(2), "{:?}", began.elapsed());
    // And gives up when nothing comes.
    let began = Instant::now();
    assert_eq!(c.call("output.get", json!({"since": 4, "wait_ms": 120})).await["result"]["entries"], json!([]));
    assert!(began.elapsed() >= Duration::from_millis(110));
}

#[tokio::test]
async fn messages_that_are_not_requests_get_an_error_and_too_many_end_the_connection() {
    let f = fixture(Tier::Basic, Core::Answers);
    let mut c = Raw::session(f.server.socket(), &[]).await;
    c.send(b"this is not json").await;
    let e = c.line().await.unwrap();
    assert_eq!((kind(&e), &e["id"]), ("parse", &Value::Null));
    c.send(br#"{"jsonrpc":"2.0","id":5}"#).await;
    let e = c.line().await.unwrap();
    assert_eq!((kind(&e), &e["id"]), ("invalid-request", &json!(5)));
    c.send(br#"{"jsonrpc":"1.0","id":6,"method":"status.get"}"#).await;
    assert_eq!(kind(&c.line().await.unwrap()), "invalid-request");
    c.send(br#"[1,2,3]"#).await;
    assert_eq!(kind(&c.line().await.unwrap()), "invalid-request");
    // Blank lines are nothing; a notification is acted on and not answered.
    c.send(b"   ").await;
    c.send(br#"{"jsonrpc":"2.0","method":"status.get"}"#).await;
    // The connection is still good.
    assert_eq!(c.call("status.get", Value::Null).await["result"]["version"], "9.9.9");
    // Eight in a row are the end of it.
    for _ in 0..8 {
        c.send(b"}{").await;
    }
    let mut errors = 0;
    while let Some(e) = c.line().await {
        assert_eq!(kind(&e), "parse");
        errors += 1;
    }
    assert_eq!(errors, 8);

    // A message beyond the size limit ends the connection at once.
    let mut c = Raw::session(f.server.socket(), &[]).await;
    let huge = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"status.get","params":{{"x":"{}"}}}}"#, "a".repeat(MAX_LINE));
    c.send(huge.as_bytes()).await;
    assert_eq!(kind(&c.line().await.unwrap()), "too-large");
    assert!(c.line().await.is_none());
    // One just inside it is served.
    let mut c = Raw::session(f.server.socket(), &[]).await;
    let big = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"status.get","params":{{"x":"{}"}}}}"#, "a".repeat(MAX_LINE - 200));
    c.send(big.as_bytes()).await;
    assert!(c.line().await.unwrap().get("result").is_some());
}

#[tokio::test]
async fn arbitrary_bytes_never_stop_the_server() {
    let f = fixture(Tier::Control, Core::Answers);
    // A fixed pseudo-random stream, so a failure can be repeated.
    let mut state = 0x9e3779b97f4a7c15u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let pieces: [&[u8]; 12] = [b"{", b"}", b"\"", b"jsonrpc", b":", b"2.0", b"id", b"method", b"hello", b"[", b"\xff\xfe", b"command.run"];
    for round in 0..60 {
        let mut c = Raw::connect(f.server.socket()).await;
        if round % 2 == 0 {
            let _ = c.call("hello", json!({"protocol": "1", "client": {"name": "fuzz"}, "want": ["control"]})).await;
        }
        for _ in 0..6 {
            let mut line = Vec::new();
            for _ in 0..(next() % 24) {
                let r = next();
                if r % 3 == 0 {
                    line.push((r >> 8) as u8);
                } else {
                    line.extend_from_slice(pieces[(r >> 8) as usize % pieces.len()]);
                }
            }
            line.retain(|b| *b != b'\n');
            if c.writer.write_all(&line).await.is_err() || c.writer.write_all(b"\n").await.is_err() {
                break;
            }
        }
    }
    let mut c = Raw::session(f.server.socket(), &["control"]).await;
    assert_eq!(c.call("barrier", Value::Null).await["result"]["seq"], 7, "still serving, and correctly");
}

#[tokio::test]
async fn a_flooding_session_is_slowed_down_and_nobody_else_is() {
    let f = fixture(Tier::Control, Core::Answers);
    let mut flood = Raw::session(f.server.socket(), &["control"]).await;
    let mut other = Raw::session(f.server.socket(), &["control"]).await;
    // Far more requests than the allowance, written without reading the answers.
    let total = 1200;
    let mut batch = Vec::new();
    for i in 0..total {
        batch.extend_from_slice(json!({"jsonrpc": "2.0", "id": i + 100, "method": "command.list"}).to_string().as_bytes());
        batch.push(b'\n');
    }
    let writer = tokio::spawn(async move {
        flood.writer.write_all(&batch).await.unwrap();
        let (mut ok, mut busy) = (0, 0);
        for _ in 0..total {
            let a = flood.line().await.expect("every request is answered");
            if a.get("result").is_some() {
                ok += 1;
            } else {
                assert_eq!(kind(&a), "busy");
                busy += 1;
            }
        }
        (ok, busy)
    });
    // Meanwhile another session is served at once.
    let began = Instant::now();
    assert_eq!(other.call("barrier", Value::Null).await["result"]["seq"], 7);
    assert!(began.elapsed() < Duration::from_millis(500), "{:?}", began.elapsed());
    let (ok, busy) = writer.await.unwrap();
    assert!(ok >= 150 && busy >= 300, "served {ok}, refused {busy}");
}

#[tokio::test]
async fn a_screen_reader_that_does_not_answer_is_reported_not_waited_for() {
    // It takes requests and never answers: status says so within about a second.
    let f = fixture(Tier::Control, Core::Silent);
    let mut c = Raw::session(f.server.socket(), &["control"]).await;
    let began = Instant::now();
    let status = c.call("status.get", Value::Null).await["result"].clone();
    assert_eq!((&status["responsive"], &status["version"], status.get("uptime_seconds")), (&json!(false), &json!("9.9.9"), None));
    assert!(began.elapsed() < Duration::from_secs(3));

    // It takes nothing at all: once its small queue is full, requests are refused at once.
    let f = fixture(Tier::Control, Core::Stuck);
    let mut waiting = Vec::new();
    for _ in 0..2 {
        let mut c = Raw::session(f.server.socket(), &["control"]).await;
        c.send(br#"{"jsonrpc":"2.0","id":1,"method":"barrier"}"#).await;
        waiting.push(c);
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    let mut c = Raw::session(f.server.socket(), &["control"]).await;
    let began = Instant::now();
    let refused = c.call("command.run", json!({"id": "read.line"})).await;
    assert_eq!((kind(&refused), refused["error"]["message"].as_str()), ("busy", Some("Auri is busy")));
    assert!(began.elapsed() < Duration::from_millis(500));
    // What needs no state owner still works.
    assert!(c.call("output.get", Value::Null).await.get("result").is_some());
    assert!(c.call("command.list", Value::Null).await.get("result").is_some());
}

#[tokio::test]
async fn more_connections_than_the_limit_are_turned_away_politely() {
    let f = fixture(Tier::Basic, Core::Answers);
    let mut held = Vec::new();
    for _ in 0..32 {
        held.push(Raw::session(f.server.socket(), &[]).await);
    }
    assert_eq!(f.server.sessions(), 32);
    let mut extra = Raw::connect(f.server.socket()).await;
    let e = extra.line().await.unwrap();
    assert_eq!(kind(&e), "busy");
    assert!(extra.line().await.is_none());
    // A place frees up when a session ends.
    held.pop();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(Raw::session(f.server.socket(), &[]).await.call("status.get", Value::Null).await.get("result").is_some());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_blocking_client_speaks_the_same_protocol() {
    let f = fixture(Tier::Observe, Core::Answers);
    let path = f.server.socket().to_path_buf();
    f.log.say("hello there");
    tokio::task::spawn_blocking(move || {
        let mut c = Client::connect(&path, "client-test", &[Tier::Control]).expect("connects");
        assert!(c.has(Tier::Observe) && !c.has(Tier::Control), "granted what automation allows: {:?}", c.hello.granted);
        assert_eq!(c.hello.auri.version, "9.9.9");
        let status: Status = c.call(method::STATUS_GET, Value::Null).unwrap();
        assert!(status.responsive);
        let page: OutputPage = c.call(method::OUTPUT_GET, auri_protocol::OutputGet::default()).unwrap();
        assert_eq!(page.entries[0].text, "hello there");
        match c.call::<Value>(method::COMMAND_RUN, auri_protocol::Run { id: "read.line".into(), repeat: 1 }) {
            Err(ClientError::Rpc(e)) => assert_eq!(e.kind(), Some(ErrorKind::Denied)),
            other => panic!("expected a refusal, got {other:?}"),
        }
        // The connection survives a refusal.
        let barrier: auri_protocol::Barrier = c.call(method::BARRIER, Value::Null).unwrap();
        assert_eq!(barrier.seq, 7);
        let missing = path.with_file_name("nobody.sock");
        assert!(matches!(Client::connect(&missing, "x", &[]), Err(ClientError::NotRunning(_))));
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_of_output_always_fits_in_one_message() {
    let f = fixture(Tier::Observe, Core::Answers);
    // Far more than one line may hold: a thousand entries of about 150 bytes.
    for i in 0..1000 {
        f.log.say(&format!("{i:04} {}", "word ".repeat(24)));
    }
    // And one entry that is too long for a line all by itself.
    let giant = f.log.say(&"x".repeat(MAX_LINE * 2));
    f.log.say("the end");
    let path = f.server.socket().to_path_buf();
    tokio::task::spawn_blocking(move || {
        // The bundled client refuses any answer longer than a line.
        let mut c = Client::connect(&path, "pager", &[Tier::Observe]).expect("connects");
        let (mut since, mut seen, mut pages) = (0u64, Vec::new(), 0);
        loop {
            let get = auri_protocol::OutputGet { since, limit: Some(1000), ..Default::default() };
            let page: OutputPage = c.call(method::OUTPUT_GET, get).expect("every page fits");
            assert!(!page.entries.is_empty(), "a page always makes progress");
            pages += 1;
            since = page.entries.last().unwrap().seq;
            for e in &page.entries {
                if e.seq == giant {
                    // Cut to fit, and marked as cut.
                    assert!(e.text.len() < MAX_LINE && e.text.ends_with('…'), "{} bytes", e.text.len());
                }
            }
            seen.extend(page.entries.iter().map(|e| e.seq));
            if !page.more {
                break;
            }
            assert!(pages < 100, "paging does not end");
        }
        // Nothing lost, nothing twice, in order; and it took more than one page.
        assert_eq!(seen, (1..=1002).collect::<Vec<u64>>());
        assert!(pages > 1);
    })
    .await
    .unwrap();
}
