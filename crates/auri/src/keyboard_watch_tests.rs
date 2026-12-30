//! The keyboard of a Wayland session against a stand-in for the key helper:
//! a socket in a directory of the test's own, and no keyboard anywhere.

use super::*;
use auri_inputd_proto::{ClientMessage, DeviceState, Features, Frames, Goodbye, HelperMessage, KeyValue, PROTOCOL_VERSION};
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

/// The helper's side of a connection, whose greeting was heard and not answered yet.
struct Client {
    stream: UnixStream,
    frames: Frames,
}

impl Client {
    fn accept(listener: &UnixListener) -> Client {
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut client = Client { stream, frames: Frames::default() };
        assert!(matches!(client.hear(), Some(ClientMessage::Hello { .. })));
        client
    }

    /// What it says next besides that it is alive; `None` once it is gone.
    fn hear(&mut self) -> Option<ClientMessage> {
        let mut buffer = [0u8; 256];
        loop {
            match self.frames.next_frame().map(|frame| ClientMessage::decode(&frame.unwrap()).unwrap()) {
                Some(ClientMessage::Heartbeat { .. }) => {}
                Some(message) => return Some(message),
                None => match self.stream.read(&mut buffer) {
                    Ok(0) => return None,
                    Ok(n) => self.frames.push(&buffer[..n]),
                    Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => return None,
                    Err(e) => panic!("the client says nothing, and does not go: {e}"),
                },
            }
        }
    }

    /// It lets go of the keyboards and ends the connection.
    fn goes(&mut self) {
        let heard: Vec<ClientMessage> = std::iter::from_fn(|| self.hear()).take(3).collect();
        assert!(matches!(heard[..], [ClientMessage::Start, ClientMessage::Stop]), "{heard:?}");
    }

    fn say(&mut self, messages: Vec<HelperMessage>) {
        messages.iter().for_each(|message| self.stream.write_all(&message.encode()).unwrap());
    }
}

/// Serve one client: answer its greeting with `answers`, and hold the connection until told to let go.
fn helper(listener: &UnixListener, answers: Vec<HelperMessage>) -> (std::sync::mpsc::Sender<()>, std::thread::JoinHandle<()>) {
    let listener = listener.try_clone().unwrap();
    let (end, ended) = std::sync::mpsc::channel::<()>();
    let serving = std::thread::spawn(move || {
        let mut client = Client::accept(&listener);
        client.say(answers);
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

/// Start the keyboard on a thread of its own: it waits for the helper.
fn starting(keyboard: &Keyboard) -> std::thread::JoinHandle<Result<Vec<String>, InputError>> {
    let keyboard = keyboard.clone();
    std::thread::spawn(move || keyboard.start(&Session::setup()))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nobody_waits_for_a_helper_that_is_long_in_answering_and_nothing_asked_for_meanwhile_is_lost() {
    let mut session = Session::new("slow");
    let listener = UnixListener::bind(session.dir.join("socket")).unwrap();
    let started = starting(&session.keyboard);
    let mut client = Client::accept(&listener);
    // As the state owner and the desktop do, whatever the keyboard is busy with.
    let asked = Instant::now();
    let mut bindings = Session::setup().bindings;
    bindings.chords.bind(auri_input::Gesture::parse("auri+t").unwrap(), "read.window-title");
    session.keyboard.set_bindings(&bindings);
    session.keyboard.set_layout(XkbNames { layout: "de".into(), ..XkbNames::default() });
    session.keyboard.typed_switch()(true);
    assert!(session.keyboard.pointer().is_none() && !session.keyboard.is_running());
    assert!(!session.keyboard.typing(auri_core::Typing::Text("a".into())));
    assert!(asked.elapsed() < Duration::from_secs(1));
    client.say(welcome(&[(DeviceState::Held, "Keys")]));
    assert_eq!(started.join().unwrap().unwrap(), Vec::<String>::new());
    assert!(session.keyboard.is_running());
    // The key right of T types a Z on a German keyboard, and Insert+T has its command.
    let key = |seq, code, value| HelperMessage::Key { seq, device: 1, code, value, asks: value == KeyValue::Press };
    client.say(vec![key(1, 21, KeyValue::Press), key(2, 21, KeyValue::Release), key(3, 110, KeyValue::Press), key(4, 20, KeyValue::Press)]);
    let (mut typed, mut command) = (None, None);
    while command.is_none() {
        match tokio::time::timeout(Duration::from_secs(5), session.commands.recv()).await.expect("the keys do what they were given to do") {
            Some(UserInput::TypedThrough { character, .. }) => typed = Some(character),
            Some(UserInput::Command { id, .. }) => command = Some(id),
            _ => {}
        }
    }
    assert_eq!((typed, command.as_deref()), (Some('z'), Some("read.window-title")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn keys_that_are_turned_off_while_the_helper_is_asked_stay_off() {
    let session = Session::new("off");
    // Wanted, and not to be had: from here on the helper is asked again.
    tokio::task::block_in_place(|| session.keyboard.start(&Session::setup())).expect_err("there is no helper yet");
    let listener = UnixListener::bind(session.dir.join("socket")).unwrap();
    let keyboard = session.keyboard.clone();
    let again = std::thread::spawn(move || look(&keyboard, &mut Account::default()));
    let mut client = Client::accept(&listener);
    let asked = Instant::now();
    session.keyboard.stop();
    assert!(asked.elapsed() < Duration::from_secs(1), "whoever turns them off does not wait for the helper either");
    client.say(welcome(&[]));
    again.join().unwrap();
    assert!(!session.keyboard.is_running());
    client.goes();
    // The same of a start that the user asked for: it is no failure.
    let started = starting(&session.keyboard);
    let mut client = Client::accept(&listener);
    session.keyboard.stop();
    client.say(welcome(&[]));
    assert_eq!(started.join().unwrap().unwrap(), Vec::<String>::new());
    assert!(!session.keyboard.is_running());
    client.goes();
    // And nobody asks the helper any more.
    listener.set_nonblocking(true).unwrap();
    tokio::task::block_in_place(|| look(&session.keyboard, &mut Account::default()));
    assert!(listener.accept().is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn keys_that_are_given_back_while_the_helper_is_asked_are_not_kept() {
    let session = Session::new("released");
    let listener = UnixListener::bind(session.dir.join("socket")).unwrap();
    let started = starting(&session.keyboard);
    let mut client = Client::accept(&listener);
    // The guardian, when Auri stopped responding: it does this once.
    session.keyboard.release();
    client.say(welcome(&[]));
    assert!(started.join().unwrap().is_ok());
    assert!(matches!((client.hear(), client.hear()), (Some(ClientMessage::Start), Some(ClientMessage::Stop))));
}
