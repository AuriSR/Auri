use super::*;
use auri_speech::recording::RecordingBackend;
use tokio::io::duplex;
use tokio::sync::mpsc;

const TOKEN: &str = "0123456789abcdef";

fn speech() -> SpeechHandle {
    let (backend, _recording) = RecordingBackend::new(Duration::from_millis(200));
    let (tx, _rx) = mpsc::unbounded_channel();
    auri_speech::spawn(backend, tx)
}

fn frame(kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut f = vec![kind];
    f.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    f.extend_from_slice(payload);
    f
}

/// A host on one end of a stream, the bridge's handling on the other; with `cancels`, those of every host.
async fn host_with(cancels: Arc<AtomicU64>) -> (tokio::io::DuplexStream, mpsc::UnboundedReceiver<HostNews>, SpeechHandle) {
    let (ours, theirs) = duplex(1 << 16);
    let (news, rx) = mpsc::unbounded_channel();
    let handle_speech = speech();
    let speech = handle_speech.clone();
    tokio::spawn(async move {
        let (mut read, mut write) = tokio::io::split(theirs);
        if greet(&mut read, &mut write, TOKEN).await.is_ok() {
            let _ = serve_host(&mut read, &mut write, &news, &speech, &cancels, None).await;
        }
    });
    (ours, rx, handle_speech)
}

async fn host() -> (tokio::io::DuplexStream, mpsc::UnboundedReceiver<HostNews>, SpeechHandle) {
    host_with(Arc::default()).await
}

const HOST_NONCE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

/// The host's side of the greeting, as wine/link.c greets, knowing `token`: whether Auri took it.
async fn greets(s: &mut tokio::io::DuplexStream, token: &str) -> bool {
    s.write_all(&frame(b'H', format!("{GREETING}{HOST_NONCE}").as_bytes())).await.unwrap();
    let (kind, answer) = read_frame(s).await.unwrap();
    assert_eq!((kind, answer.len()), (b'O', 2 * NONCE));
    let (theirs, auris_proof) = answer.split_at(NONCE);
    // Auri proves it knows the secret first: the host has said nothing of it yet.
    assert_eq!(std::str::from_utf8(auris_proof).unwrap(), proof("auri", TOKEN, HOST_NONCE.as_bytes()));
    s.write_all(&frame(b'A', proof("host", token, theirs).as_bytes())).await.unwrap();
    read_frame(s).await.is_ok_and(|f| f == (b'A', vec![]))
}

#[tokio::test]
async fn a_host_that_gives_the_secret_is_heard_and_its_messages_come_to_the_state_owner() {
    let (mut s, mut news, _speech) = host().await;
    assert!(greets(&mut s, TOKEN).await);
    s.write_all(&frame(b'S', "Hello from Windows".as_bytes())).await.unwrap();
    s.write_all(&frame(b'B', "Braille".as_bytes())).await.unwrap();
    s.write_all(&frame(b'C', &[])).await.unwrap();
    s.write_all(&frame(b'P', &[])).await.unwrap();
    assert_eq!(read_frame(&mut s).await.unwrap(), (b'P', vec![]));
    assert_eq!(
        news.recv().await,
        Some(HostNews::Speak { text: "Hello from Windows".into(), priority: auri_speech::Priority::Normal, symbol_level: None })
    );
    assert_eq!(news.recv().await, Some(HostNews::Braille("Braille".into())));
    assert_eq!(news.recv().await, Some(HostNews::Interrupt));
    s.write_all(&frame(b'Q', &[])).await.unwrap();
    assert_eq!(read_frame(&mut s).await.unwrap(), (b'Q', vec![0]));
}

#[tokio::test]
async fn ssml_is_said_as_its_text_with_nvda_s_priority_as_auri_s() {
    let (mut s, mut news, _speech) = host().await;
    assert!(greets(&mut s, TOKEN).await);
    let mut body = vec![1, 2];
    body.extend_from_slice("<speak>Fish <mark name=\"a\"/>&amp; chips<break time=\"1s\"/>now</speak>".as_bytes());
    s.write_all(&frame(b'X', &body)).await.unwrap();
    assert_eq!(
        news.recv().await,
        Some(HostNews::Speak { text: "Fish & chips now".into(), priority: auri_speech::Priority::Interrupt, symbol_level: None })
    );
    // Next: after what is being said; nothing is cancelled for either.
    s.write_all(&frame(b'X', b"\x01\x01<speak>Then</speak>")).await.unwrap();
    assert_eq!(news.recv().await, Some(HostNews::Speak { text: "Then".into(), priority: auri_speech::Priority::Next, symbol_level: None }));
    // A host that sends NVDA's symbol level: all, then the user's (NVDA's unchanged).
    s.write_all(&frame(b'Y', b"\x01\x00\x03<speak>a, b</speak>")).await.unwrap();
    let all = Some(auri_pronounce::SymbolLevel::All);
    assert_eq!(news.recv().await, Some(HostNews::Speak { text: "a, b".into(), priority: auri_speech::Priority::Normal, symbol_level: all }));
    s.write_all(&frame(b'Y', b"\x01\x00\xff<speak>c</speak>")).await.unwrap();
    assert_eq!(news.recv().await, Some(HostNews::Speak { text: "c".into(), priority: auri_speech::Priority::Normal, symbol_level: None }));
}

#[tokio::test]
async fn ssml_waited_for_is_answered_once_it_has_been_spoken() {
    let (mut s, mut news, speech) = host().await;
    assert!(greets(&mut s, TOKEN).await);
    let mut body = vec![0, 0];
    body.extend_from_slice(b"<speak>Wait</speak>");
    s.write_all(&frame(b'X', &body)).await.unwrap();
    assert_eq!(news.recv().await, Some(HostNews::Speak { text: "Wait".into(), priority: auri_speech::Priority::Normal, symbol_level: None }));
    // The state owner speaks it, as it would.
    speech.speak(auri_speech::Utterance {
        id: 1,
        text: "Wait".into(),
        priority: auri_speech::Priority::Normal,
        group: None,
        must_finish: false,
        languages: Vec::new(),
        breaks: Vec::new(),
        symbol_level: None,
        pitches: Vec::new(),
        marks: Vec::new(),
    });
    let started = std::time::Instant::now();
    assert_eq!(read_frame(&mut s).await.unwrap(), (b'X', vec![0]));
    assert!(started.elapsed() >= Duration::from_millis(150), "answered before it was spoken");
}

#[tokio::test]
async fn ssml_waited_for_and_cancelled_by_another_call_is_answered_cancelled() {
    let cancels = Arc::new(AtomicU64::new(0));
    let (mut waiting, mut news, speech) = host_with(cancels.clone()).await;
    assert!(greets(&mut waiting, TOKEN).await);
    // From a host that sends the symbol level: answered with the same kind.
    let mut body = vec![0, 0, 255];
    body.extend_from_slice(b"<speak>Long</speak>");
    waiting.write_all(&frame(b'Y', &body)).await.unwrap();
    assert_eq!(news.recv().await, Some(HostNews::Speak { text: "Long".into(), priority: auri_speech::Priority::Normal, symbol_level: None }));
    speech.speak(auri_speech::Utterance {
        id: 1,
        text: "Long".into(),
        priority: auri_speech::Priority::Normal,
        group: None,
        must_finish: false,
        languages: Vec::new(),
        breaks: Vec::new(),
        symbol_level: None,
        pitches: Vec::new(),
        marks: Vec::new(),
    });
    // The program's other thread, on the host's other connection, stops speech.
    tokio::time::sleep(Duration::from_millis(50)).await;
    cancels.fetch_add(1, Ordering::Relaxed);
    speech.cancel_all();
    assert_eq!(read_frame(&mut waiting).await.unwrap(), (b'Y', vec![1]));
}

#[tokio::test]
async fn ssml_with_marks_tells_each_mark_as_it_is_reached_then_its_end() {
    let (mut s, mut news, _speech) = host().await;
    assert!(greets(&mut s, TOKEN).await);
    let mut body = vec![0, 1, 255];
    body.extend_from_slice(b"<speak>One <mark name=\"a\"/>two<mark name='b'/></speak>");
    s.write_all(&frame(b'M', &body)).await.unwrap();
    let Some(HostNews::SpeakMarked { parts, priority, symbol_level, reached }) = news.recv().await else { panic!("no speech with marks") };
    let want = [("One".to_string(), Some("a".to_string())), ("two".into(), Some("b".into())), (String::new(), None)];
    assert_eq!((parts.as_slice(), priority, symbol_level), (want.as_slice(), auri_speech::Priority::Next, None));
    // The state owner tells the marks as the stretches before them are spoken.
    for news in [MarkNews::Reached("a".into()), MarkNews::Reached("b".into()), MarkNews::Done { cancelled: false }] {
        reached.tell(news);
    }
    assert_eq!(read_frame(&mut s).await.unwrap(), (b'K', b"a".to_vec()));
    assert_eq!(read_frame(&mut s).await.unwrap(), (b'K', b"b".to_vec()));
    assert_eq!(read_frame(&mut s).await.unwrap(), (b'Y', vec![0]));
}

#[tokio::test]
async fn a_wrong_secret_or_no_greeting_closes_the_connection() {
    let (mut s, mut news, _speech) = host().await;
    assert!(!greets(&mut s, "0123456789abcdeX").await);
    assert_eq!(news.recv().await, None);
    // The secret itself, as the first version of the greeting gave it, is no greeting.
    let (mut s, mut news, _speech) = host().await;
    s.write_all(&frame(b'H', format!("auri-wine 1 {TOKEN}").as_bytes())).await.unwrap();
    assert!(read_frame(&mut s).await.is_err());
    assert_eq!(news.recv().await, None);
    let (mut s, mut news, _speech) = host().await;
    s.write_all(&frame(b'S', b"no greeting")).await.unwrap();
    assert!(read_frame(&mut s).await.is_err());
    assert_eq!(news.recv().await, None);
}

#[test]
fn the_text_of_ssml() {
    assert_eq!(ssml::text("<speak><p>One</p><p>Two &lt;3&gt; &#x41;&#66;</p></speak>"), "One Two <3> AB");
    assert_eq!(ssml::text("Tom & Jerry"), "Tom & Jerry");
    assert_eq!(ssml::text("<speak>a<break/>b</speak>"), "a b");
    // What a program may send cut off, or wrong.
    assert_eq!(ssml::text("health <"), "health");
    assert_eq!(ssml::text("a <break"), "a");
    assert_eq!(ssml::text("<>x</"), "x");
    assert_eq!(ssml::text("&"), "&");
    assert_eq!(ssml::text("&amp"), "&amp");
    assert_eq!(ssml::text("&#;&#x;&#99999999;"), "&#;&#x;&#99999999;");
}

#[test]
fn ssml_in_stretches_ended_by_marks() {
    let none = |t: &str| (t.to_string(), None);
    let marked = |t: &str, m: &str| (t.to_string(), Some(m.to_string()));
    assert_eq!(ssml::marked("<speak>No marks</speak>"), [none("No marks")]);
    assert_eq!(
        ssml::marked("<speak><mark name=\"start\"/>Fish <emphasis>&amp;</emphasis> chips<mark name = 'x&amp;y' /> end</speak>"),
        [marked("", "start"), marked("Fish & chips", "x&y"), none("end")]
    );
    // A mark without a name marks nothing; one cut off at the end is still a mark.
    assert_eq!(ssml::marked("a<mark/>b<mark name=\"z\""), [marked("ab", "z"), none("")]);
    assert_eq!(cut("é".as_bytes(), 1), b"");
}

#[tokio::test]
async fn the_file_names_the_port_and_the_secret_for_the_user_alone() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("auri-wine-test-{}", std::process::id()));
    let info = dir.join("auri").join("wine.json");
    let (news, _rx) = mpsc::unbounded_channel();
    let bridge = serve(info.clone(), news, speech(), None).await.unwrap();
    let written = std::fs::read_to_string(&info).unwrap();
    assert!(written.contains("\"port\": ") && written.contains("\"token\": \""), "{written}");
    assert_eq!(std::fs::metadata(&info).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::metadata(info.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
    drop(bridge);
    assert!(!info.exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_server_is_served_with_the_wine_beside_it_its_prefix_and_its_environment() {
    use crate::wine_discovery::server_trusting;
    let dir = std::env::temp_dir().join(format!("auri-wine-server-{}", std::process::id()));
    let bin = dir.join("proton/files/bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("wine"), "").unwrap();
    let prefix = dir.join("pfx");
    std::fs::create_dir_all(&prefix).unwrap();
    std::fs::write(prefix.join("system.reg"), "WINE REGISTRY Version 2\n;; All keys relative to \\\\Machine\n\n#arch=win32\n").unwrap();
    let environ = format!("HOME=/home/someone\0WINEPREFIX={}\0WINEESYNC=1\0", prefix.display());
    let anything = |_: &std::path::Path| true;
    let server = server_trusting(42, &bin.join("wineserver"), environ.as_bytes(), anything).unwrap();
    assert_eq!((server.pid, &server.prefix, &server.loader, server.win32), (42, &prefix, &bin.join("wine"), true));
    assert!(server.environment.contains(&("WINEESYNC".into(), "1".into())));
    // Without WINEPREFIX, the default prefix of the user the server runs for; the `wine` beside the server, never
    // the one its environment names.
    let server = server_trusting(43, &bin.join("wineserver"), b"HOME=/home/someone\0WINELOADER=/opt/wine/bin/wine\0", anything).unwrap();
    assert_eq!(
        (server.prefix.as_path(), server.loader.as_path(), server.win32),
        (std::path::Path::new("/home/someone/.wine"), bin.join("wine").as_path(), false)
    );
    let nothing_beside = server_trusting(44, &dir.join("wineserver"), b"HOME=/home/someone\0WINELOADER=/usr/bin/wine\0", anything);
    assert!(nothing_beside.is_none());
    // A Wine of the user's own (or a program that only calls itself a server) is not served by itself.
    assert!(crate::wine_discovery::server(45, &bin.join("wineserver"), environ.as_bytes()).is_none());
    assert!(!crate::wine_discovery::of_the_system(&bin.join("wine")) && !crate::wine_discovery::of_the_system(&bin));
    assert!(crate::wine_discovery::of_the_system(std::path::Path::new("/usr/bin")));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_game_run_from_steam_sees_the_bridge_and_proton_starts_the_host_beside_it() {
    let host = std::path::Path::new("/games/pfx/drive_c/Program Files/Auri/auri-wine-host64.exe");
    let set = crate::wine_setup::run_environment(Some(std::path::Path::new("/run/user/1000")), Some(host), |name| {
        (name == "PRESSURE_VESSEL_FILESYSTEMS_RO").then(|| "/opt/fonts".into())
    });
    assert_eq!(
        set,
        [
            // The bridge's own directory only: not Auri's control socket, nor the other bridges' files.
            ("PRESSURE_VESSEL_FILESYSTEMS_RO".to_string(), "/opt/fonts:/run/user/1000/auri/wine".into()),
            ("AURI_WINE_INFO".to_string(), "/run/user/1000/auri/wine/wine.json".into()),
            ("PROTON_REMOTE_DEBUG_CMD".to_string(), "'/games/pfx/drive_c/Program Files/Auri/auri-wine-host64.exe'".into()),
        ]
    );
    // Auri's own bridge's file is in that directory.
    if let Some(info) = crate::wine::info_path() {
        assert_eq!(info.parent().and_then(|d| d.file_name()), Some(std::ffi::OsStr::new("wine")));
    }
    // A command Proton already starts beside the game is left as it is.
    let set = crate::wine_setup::run_environment(None, Some(host), |name| (name == "PROTON_REMOTE_DEBUG_CMD").then(|| "msvsmon.exe".into()));
    assert!(set.is_empty());
}

#[test]
fn only_a_program_of_the_users_under_wine_has_its_prefix_served() {
    use crate::wine_discovery::{is_users_program, is_wine_process};
    assert!(is_wine_process(std::path::Path::new("/usr/lib/wine/x86_64-unix/wine-preloader")));
    assert!(is_wine_process(std::path::Path::new("/opt/proton/files/bin/wine64")));
    assert!(!is_wine_process(std::path::Path::new("/usr/bin/wineserver")));
    assert!(!is_wine_process(std::path::Path::new("/usr/bin/bash")));
    assert!(is_users_program(b"C:\\Games\\Game.exe\0--windowed\0"));
    assert!(is_users_program(b"/home/someone/game/game.exe\0"));
    assert!(!is_users_program(b"C:\\windows\\system32\\services.exe\0"));
    assert!(!is_users_program(b"C:\\windows\\system32\\Explorer.EXE\0/desktop\0"));
    assert!(!is_users_program(b"/usr/lib/auri/wine/auri-wine-host64.exe\0"));
    assert!(!is_users_program(b""));
}

#[test]
fn only_wine_servers_of_auris_own_session_are_served() {
    use crate::wine_discovery::in_session;
    let ours = Some(std::path::Path::new("/run/user/1000"));
    let environment = |run: &str| vec![("XDG_RUNTIME_DIR".into(), run.into()), ("HOME".into(), "/home/someone".into())];
    assert!(in_session(&environment("/run/user/1000"), ours));
    // A test's session, or another Auri's.
    assert!(!in_session(&environment("/tmp/auri-e2e.x/run"), ours));
    assert!(in_session(&[("HOME".into(), "/home/someone".into())], ours));
}
