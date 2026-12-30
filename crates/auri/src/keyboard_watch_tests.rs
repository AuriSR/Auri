//! The keyboard of a Wayland session against a stand-in for the key helper:
//! a socket in a directory of the test's own, and no keyboard anywhere.

use super::*;
use auri_inputd_proto::{ClientMessage, DeviceState, Features, Frames, Goodbye, HelperMessage, PROTOCOL_VERSION};
use auri_speech::recording::RecordingBackend;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};

/// A keyboard whose helper would be at a socket in `dir`, and what the state owner and the user are told.
struct Session {
    dir: PathBuf,
    keyboard: Keyboard,
    account: Account,
    commands: mpsc::UnboundedReceiver<UserInput>,
    news: mpsc::UnboundedReceiver<HostNews>,
}

impl Session {
    fn new(name: &str) -> Session {
        let dir = std::env::temp_dir().join(format!("auri-watch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let speech = auri_speech::spawn(RecordingBackend::new(Duration::from_millis(10)).0, mpsc::unbounded_channel().0);
        let ((to_owner, commands), (to_user, news)) = (mpsc::unbounded_channel(), mpsc::unbounded_channel());
        let keyboard = Keyboard::by(Route::Helper(Some(dir.join("socket"))), speech, to_owner);
        keyboard.tell_through(to_user, Language::English, Some(dir.join("state")));
        Session { dir, keyboard, account: Account::default(), commands, news }
    }

    fn setup() -> Setup {
        let bindings = Bindings { chords: auri_input::Keymap::empty(), layers: Vec::new(), display: Default::default() };
        Setup { auri_keys: vec!["insert".into()], bindings, double_press: Duration::from_millis(400) }
    }

    /// Look at the helper until something is told: the commands are back, or a text.
    async fn told(&mut self) -> String {
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            // As the thread that watches does: not on a thread of the runtime.
            tokio::task::block_in_place(|| look(&self.keyboard, &mut self.account));
            match self.commands.try_recv() {
                Ok(UserInput::KeyboardCaptured) => return "back".into(),
                Ok(UserInput::KeyboardLost) => return "lost".into(),
                _ => {}
            }
            if let Ok(HostNews::Message(text)) = self.news.try_recv() {
                return text;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("nothing was told");
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.keyboard.stop();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Serve one client: answer its greeting with `answers`, and hold the connection until told to let go.
fn helper(listener: &UnixListener, answers: Vec<HelperMessage>) -> (std::sync::mpsc::Sender<()>, std::thread::JoinHandle<()>) {
    let listener = listener.try_clone().unwrap();
    let (end, ended) = std::sync::mpsc::channel::<()>();
    let serving = std::thread::spawn(move || {
        let (mut stream, _): (UnixStream, _) = listener.accept().unwrap();
        let (mut frames, mut buffer) = (Frames::default(), [0u8; 256]);
        while !matches!(frames.next_frame().map(|f| ClientMessage::decode(&f.unwrap())), Some(Ok(ClientMessage::Hello { .. }))) {
            let n = stream.read(&mut buffer).unwrap();
            frames.push(&buffer[..n]);
        }
        for answer in answers {
            stream.write_all(&answer.encode()).unwrap();
        }
        let _ = ended.recv();
    });
    (end, serving)
}

fn welcome(devices: &[(DeviceState, &str)]) -> Vec<HelperMessage> {
    let welcome =
        HelperMessage::Welcome { version: PROTOCOL_VERSION, verdict_ms: 100, heartbeat_ms: 5000, silence_ms: 20000, features: Features::ALL };
    let devices = devices.iter().zip(1..).map(|((state, name), id)| HelperMessage::Device { id, state: *state, name: (*name).into() });
    std::iter::once(welcome).chain(devices).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_reason_there_are_no_commands_is_the_real_one() {
    let session = Session::new("reasons");
    let why = |answer: Option<Goodbye>| {
        let listener = answer.map(|reason| {
            let listener = UnixListener::bind(session.dir.join("socket")).unwrap();
            let serving = helper(&listener, vec![HelperMessage::Goodbye { reason, text: String::new() }]);
            (listener, serving)
        });
        let failed = tokio::task::block_in_place(|| session.keyboard.start(&Session::setup())).expect_err("no helper serves it");
        drop(listener);
        let _ = std::fs::remove_file(session.dir.join("socket"));
        session.keyboard.unavailable(Language::English, &failed)
    };
    assert!(why(None).ends_with("is not installed or not running"));
    assert!(why(Some(Goodbye::Refused)).contains("refused this session"));
    assert!(why(Some(Goodbye::Busy)).ends_with("is serving another program"));
    assert!(why(Some(Goodbye::Version)).ends_with("Update the key helper"));
    assert!(why(Some(Goodbye::Failed)).contains("something failed"));
    assert!(session.keyboard.pointer().is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_helper_that_comes_later_gives_the_keys_and_its_keyboards_are_told_of() {
    let mut session = Session::new("later");
    tokio::task::block_in_place(|| session.keyboard.start(&Session::setup())).expect_err("there is no helper yet");
    let listener = UnixListener::bind(session.dir.join("socket")).unwrap();
    let (end, serving) = helper(&listener, welcome(&[(DeviceState::Held, "Keys"), (DeviceState::Busy, "Pad"), (DeviceState::Program, "Remote")]));
    assert_eq!(session.told().await, "back");
    assert!(session.told().await.contains("both Shift keys and Escape"), "the first time ever");
    assert!(session.told().await.ends_with("because another program holds it: Pad"));
    assert!(session.keyboard.pointer().is_some());
    // It ends: that is told, and so is its return, without what was told before.
    let (_end, _serving) = helper(&listener, welcome(&[(DeviceState::Held, "Keys"), (DeviceState::Busy, "Pad")]));
    drop(end);
    serving.join().unwrap();
    assert_eq!(session.told().await, "lost");
    assert_eq!(session.told().await, "back");
    for _ in 0..5 {
        tokio::task::block_in_place(|| look(&session.keyboard, &mut session.account));
        assert!(session.news.try_recv().is_err());
    }
}
