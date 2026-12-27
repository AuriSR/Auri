//! The parts of an utterance as a speech server is sent them: a server of
//! the test's own on a socket in a directory of its own, which takes every
//! command, lists two voices, and keeps what changes the voice and what is
//! spoken; it reports the marks of what it speaks, or, as some output
//! modules, none.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::net::UnixListener;

const VOICES: &[&str] = &["Turkish\ttr\tnone", "English\ten\tnone"];

struct Server {
    dir: PathBuf,
    said: Arc<Mutex<Vec<String>>>,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Server {
    fn start() -> Server {
        Server::start_with(true)
    }

    fn start_with(reports_marks: bool) -> Server {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("auri-ssip-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).expect("a directory for the socket");
        let listener = UnixListener::bind(dir.join("speechd.sock")).expect("a socket");
        let said = Arc::new(Mutex::new(Vec::new()));
        let kept = said.clone();
        tokio::spawn(async move {
            let messages = Arc::new(AtomicUsize::new(0));
            while let Ok((stream, _)) = listener.accept().await {
                let (kept, messages) = (kept.clone(), messages.clone());
                tokio::spawn(async move {
                    let (r, mut w) = stream.into_split();
                    let mut lines = BufReader::new(r).lines();
                    let mut in_ssml = false;
                    while let Ok(Some(line)) = lines.next_line().await {
                        let line = line.trim_end().to_string();
                        let answer = if line == "SPEAK" {
                            let _ = w.write_all(b"230 OK RECEIVING DATA\r\n").await;
                            let mut text = Vec::new();
                            while let Ok(Some(l)) = lines.next_line().await {
                                if l.trim_end() == "." {
                                    break;
                                }
                                text.push(l.trim_end().to_string());
                            }
                            let text = text.join(" ");
                            kept.lock().unwrap().push(format!("SPEAK {text}"));
                            let message = messages.fetch_add(1, Ordering::Relaxed) + 1;
                            // Its marks, reached as it is spoken.
                            let marks: String = text
                                .split("<mark name=\"")
                                .skip(1)
                                .filter(|_| reports_marks)
                                .filter_map(|m| m.split('"').next())
                                .map(|m| format!("700-{message}\r\n700-1\r\n700-{m}\r\n700 INDEX MARK\r\n"))
                                .collect();
                            // Taken, then spoken at once: it begins and ends.
                            format!(
                                "225-{message}\r\n225 OK MESSAGE QUEUED\r\n\
                                 701-{message}\r\n701-1\r\n701 BEGIN\r\n{marks}702-{message}\r\n702-1\r\n702 END\r\n"
                            )
                        } else if line.starts_with("LIST SYNTHESIS_VOICES") {
                            kept.lock().unwrap().push("LIST".into());
                            VOICES.iter().map(|v| format!("249-{v}\r\n")).collect::<String>() + "249 OK VOICE LIST SENT\r\n"
                        } else if line == "QUIT" {
                            break;
                        } else {
                            // SSML is off on every connection: said only as it comes back after being on.
                            let ssml = line.starts_with("SET SELF SSML_MODE");
                            if ssml && (line.ends_with("on") || in_ssml) {
                                in_ssml = line.ends_with("on");
                                kept.lock().unwrap().push(line.trim_start_matches("SET SELF ").to_string());
                            }
                            if line.starts_with("SET SELF SYNTHESIS_VOICE") || line.starts_with("SET SELF LANGUAGE") {
                                kept.lock().unwrap().push(line.trim_start_matches("SET SELF ").to_string());
                            }
                            "208 OK\r\n".to_string()
                        };
                        let _ = w.write_all(answer.as_bytes()).await;
                    }
                });
            }
        });
        Server { dir, said }
    }

    async fn connect(&self, settings: SpeechSettings) -> SsipBackend {
        let config = SsipConfig { socket: Some(self.dir.join("speechd.sock")), autospawn: false, settings };
        let backend = SsipBackend::connect(config).await.expect("connected");
        self.said.lock().unwrap().clear();
        backend
    }

    fn said(&self) -> Vec<String> {
        std::mem::take(&mut *self.said.lock().unwrap())
    }
}

fn part(text: &str, language: Option<&str>) -> crate::Part {
    crate::Part::new(text, language)
}

/// A part set apart from the one before it.
fn apart(text: &str, language: Option<&str>) -> crate::Part {
    crate::Part { apart: true, ..part(text, language) }
}

fn settings(voice: Option<&str>, language: Option<&str>) -> SpeechSettings {
    SpeechSettings { voice: voice.map(str::to_string), language: language.map(str::to_string), auto_language: true, ..Default::default() }
}

#[tokio::test]
async fn parts_in_the_voice_set_are_one_message_and_the_voice_comes_back() {
    let server = Server::start();
    let mut b = server.connect(settings(Some("Turkish"), Some("tr"))).await;
    // Auri's words and the page's Turkish are one message; English is another.
    let parts = [part("bağlantı, ", None), part("Merhaba", Some("tr")), part(", bağlantı, ", None), part("Hello", Some("en"))];
    assert_eq!(b.speak_parts(1, &parts).await.unwrap(), 2);
    assert_eq!(server.said(), ["LIST", "SPEAK bağlantı, Merhaba, bağlantı,", "SYNTHESIS_VOICE English", "SPEAK Hello"]);
    assert_eq!(b.speak_parts(2, &[part("sonra", None)]).await.unwrap(), 1);
    assert_eq!(server.said(), ["SYNTHESIS_VOICE Turkish", "SPEAK sonra"]);
}

#[tokio::test]
async fn with_only_a_language_set_the_language_changes_and_comes_back() {
    let server = Server::start();
    let mut b = server.connect(settings(None, Some("tr"))).await;
    assert_eq!(b.speak_parts(1, &[part("bir ", None), part("two", Some("en"))]).await.unwrap(), 2);
    assert_eq!(server.said(), ["LIST", "SPEAK bir", "LANGUAGE en", "SPEAK two"]);
    // New settings between utterances set the language again: nothing more is needed to come back.
    b.configure(&SpeechSettings { rate: Some(10), ..settings(None, Some("tr")) }).await.unwrap();
    assert_eq!(server.said(), ["LANGUAGE tr"]);
    b.speak_parts(2, &[part("üç", None)]).await.unwrap();
    assert_eq!(server.said(), ["SPEAK üç"]);
}

#[tokio::test]
async fn with_neither_a_voice_nor_a_language_set_nothing_is_listed_or_changed() {
    let server = Server::start();
    let mut b = server.connect(settings(None, None)).await;
    assert_eq!(b.speak_parts(1, &[part("bir ", None), part("two", Some("en"))]).await.unwrap(), 1);
    assert_eq!(server.said(), ["SPEAK bir two"]);
}

#[tokio::test]
async fn a_part_set_apart_is_a_message_of_its_own_in_the_same_voice() {
    let server = Server::start();
    let mut b = server.connect(settings(Some("Turkish"), Some("tr"))).await;
    // An indentation and its line: two messages, nothing between them changes the voice.
    assert_eq!(b.speak_parts(1, &[part("sekme  ", None), apart("merhaba", None)]).await.unwrap(), 2);
    assert_eq!(server.said(), ["SPEAK sekme", "SPEAK merhaba"]);
    // Without the break the same parts are one message, as before.
    assert_eq!(b.speak_parts(2, &[part("sekme, ", None), part("merhaba", None)]).await.unwrap(), 1);
    assert_eq!(server.said(), ["SPEAK sekme, merhaba"]);
    // Apart from a part in the page's language that the voice set speaks: still two.
    assert_eq!(b.speak_parts(3, &[part("sekme  ", None), apart("Merhaba", Some("tr"))]).await.unwrap(), 2);
    assert_eq!(server.said(), ["LIST", "SPEAK sekme", "SPEAK Merhaba"]);
}

#[tokio::test]
async fn every_message_of_an_utterance_crossing_the_kept_ids_says_when_it_begins_and_ends() {
    let server = Server::start();
    let mut b = server.connect(settings(Some("Turkish"), Some("tr"))).await;
    // As many messages of earlier utterances as are kept: the second
    // message of the next utterance goes past the bound.
    b.ids.extend((0..256).map(|n| (format!("earlier-{n}"), 0)));
    let parts = [part("sekme  ", None), apart("merhaba", None), apart("dünya", None)];
    assert_eq!(b.speak_parts(7, &parts).await.unwrap(), 3);
    let mut heard = Vec::new();
    for _ in 0..6 {
        let event = tokio::time::timeout(Duration::from_secs(2), b.next_event()).await.expect("an event for every message");
        heard.push(event);
    }
    let (began, ended) = (Some(BackendEvent::Began(7)), Some(BackendEvent::Ended(7)));
    assert_eq!(heard, [began, ended, began, ended, began, ended]);
}

#[tokio::test]
async fn with_switching_off_the_page_language_is_spoken_in_the_voice_set() {
    let server = Server::start();
    let mut b = server.connect(SpeechSettings { auto_language: false, ..settings(Some("Turkish"), Some("tr")) }).await;
    assert_eq!(b.speak_parts(1, &[part("bir ", None), part("two", Some("en"))]).await.unwrap(), 1);
    assert_eq!(server.said(), ["SPEAK bir two"]);
}

/// The events of an utterance, to its end.
async fn heard(b: &mut SsipBackend) -> Vec<BackendEvent> {
    let mut events = Vec::new();
    while let Ok(Some(ev)) = tokio::time::timeout(Duration::from_millis(300), b.next_event()).await {
        events.push(ev);
    }
    events
}

#[tokio::test]
async fn marks_are_sent_in_ssml_and_told_as_the_server_reaches_them() {
    let server = Server::start();
    let mut b = server.connect(SpeechSettings::default()).await;
    let parts = crate::languages::parts_marked("one a < b", &[], &[], &[(0, 1), (4, 2)]);
    assert_eq!(b.speak_parts(1, &parts).await.unwrap(), 1);
    assert_eq!(server.said(), ["SSML_MODE on", "SPEAK <speak><mark name=\"1\"/>one <mark name=\"2\"/>a &lt; b</speak>", "SSML_MODE off"]);
    // The first as it begins, once; the other as the server reaches it.
    let (began, mark, ended) = (BackendEvent::Began(1), |m| BackendEvent::Mark(1, m), BackendEvent::Ended(1));
    assert_eq!(heard(&mut b).await, [began, mark(1), mark(2), ended]);
    // Marks only at its beginning: no SSML.
    assert_eq!(b.speak_parts(2, &crate::languages::parts_marked("two", &[], &[], &[(0, 3)])).await.unwrap(), 1);
    assert_eq!(server.said(), ["SPEAK two"]);
}

#[tokio::test]
async fn an_output_module_that_reports_no_marks_has_them_told_as_it_ends_and_then_its_messages_cut_at_them() {
    let server = Server::start_with(false);
    let mut b = server.connect(SpeechSettings::default()).await;
    let parts = crate::languages::parts_marked("one two", &[], &[], &[(0, 1), (4, 2)]);
    b.speak_parts(1, &parts).await.unwrap();
    server.said();
    let (mark, ended) = (|m| BackendEvent::Mark(1, m), BackendEvent::Ended(1));
    assert_eq!(heard(&mut b).await, [BackendEvent::Began(1), mark(1), mark(2), ended]);
    // Known now: each mark begins a message of its own.
    assert_eq!(b.speak_parts(1, &parts).await.unwrap(), 2);
    assert_eq!(server.said(), ["SPEAK one", "SPEAK two"]);
    assert_eq!(heard(&mut b).await, [BackendEvent::Began(1), mark(1), ended, BackendEvent::Began(1), mark(2), ended]);
}
