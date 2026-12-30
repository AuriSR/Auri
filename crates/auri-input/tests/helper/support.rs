//! What every test of the key helper backend stands on: a helper that is
//! none, the backend under test, and what it reported.
//!
//! The helper here is a socket in a directory of its own that speaks the
//! frames of the protocol and does what the test says: no keyboard is held
//! and no key is typed anywhere.

use auri_input::helper::{HelperBackend, HelperConfig, XkbNames};
use auri_input::{AuriKey, Gesture, InputError, InputEvent, KeyLayer, Keymap};
use auri_inputd_proto::{ClientMessage, Features, Frames, HelperMessage, KeyValue, PROTOCOL_VERSION};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

/// The codes the kernel gives the keys the tests press.
pub const ESC: u16 = 1;
pub const TAB: u16 = 15;
pub const Q: u16 = 16;
pub const T: u16 = 20;
pub const A: u16 = 30;
pub const H: u16 = 35;
pub const LEFT_SHIFT: u16 = 42;
pub const LEFT_ALT: u16 = 56;
pub const KP_0: u16 = 82;
pub const LEFT: u16 = 105;
pub const DOWN: u16 = 108;
pub const INSERT: u16 = 110;

/// The groups of plain keys the backend under test is started with, as the
/// bits that switch them.
pub const MOVING: u32 = 1;
pub const PROMPT: u32 = 1 << 1;
/// Opening a combo box: its key is bound with Alt.
pub const OPEN: u32 = 1 << 2;

/// How long anything may take before a test gives up on it.
pub const PATIENCE: Duration = Duration::from_secs(5);

static SOCKETS: AtomicU32 = AtomicU32::new(0);

/// A place for a helper's socket, removed with it.
pub struct Place {
    dir: PathBuf,
    pub socket: PathBuf,
}

impl Place {
    pub fn new() -> Place {
        let dir = std::env::temp_dir().join(format!("auri-helper-{}-{}", std::process::id(), SOCKETS.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).unwrap();
        Place { socket: dir.join("socket"), dir }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A helper that listens, and serves whoever connects as the test says.
pub struct Fake {
    pub place: Place,
    listener: UnixListener,
}

impl Fake {
    pub fn new() -> Fake {
        let place = Place::new();
        let listener = UnixListener::bind(&place.socket).unwrap();
        Fake { place, listener }
    }

    /// The client that connects next.
    pub fn accept(&self) -> Served {
        let (stream, _) = self.listener.accept().unwrap();
        stream.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
        Served {
            stream,
            frames: Frames::default(),
            seq: 0,
            heartbeats: Vec::new(),
            emitted: Vec::new(),
            answers_heartbeats: true,
            features: Features::ALL,
        }
    }
}

/// The client ended the connection.
#[derive(Debug, PartialEq, Eq)]
pub struct Gone;

/// The helper's side of one connection.
pub struct Served {
    stream: UnixStream,
    frames: Frames,
    /// Counts the keys sent, as the helper does.
    pub seq: u32,
    /// The count of every heartbeat heard.
    pub heartbeats: Vec<u32>,
    /// Every key the client asked to have typed, and when it was heard.
    pub emitted: Vec<(u32, u16, bool, Instant)>,
    /// Whether a heartbeat is answered, as a helper that is well does.
    pub answers_heartbeats: bool,
    /// What it grants a client that asks for everything.
    pub features: Features,
}

/// The greeting of the client.
pub fn hello() -> ClientMessage {
    ClientMessage::Hello { version: PROTOCOL_VERSION, features: Features::ALL }
}

impl Served {
    pub fn say(&mut self, message: HelperMessage) {
        self.stream.write_all(&message.encode()).unwrap();
    }

    /// End the connection, as a helper that stops or dies does.
    pub fn hang_up(&mut self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }

    /// Bytes that are no frame of the protocol.
    pub fn say_raw(&mut self, bytes: &[u8]) {
        self.stream.write_all(bytes).unwrap();
    }

    /// The next message of the client that is no heartbeat and no key to
    /// type (those are answered and noted), if one comes in `within`.
    /// `Err` when the client ended the connection.
    pub fn hear_within(&mut self, within: Duration) -> Result<Option<ClientMessage>, Gone> {
        let until = Instant::now() + within;
        let mut buffer = [0u8; 512];
        loop {
            while let Some(frame) = self.frames.next_frame() {
                match ClientMessage::decode(&frame.expect("the client sends whole frames")).expect("the client sends messages of the protocol") {
                    ClientMessage::Heartbeat { count } => {
                        self.heartbeats.push(count);
                        if self.answers_heartbeats {
                            self.say(HelperMessage::Heartbeat { count });
                        }
                    }
                    ClientMessage::Emit { tag, code, pressed } => {
                        self.emitted.push((tag, code, pressed, Instant::now()));
                        self.say(HelperMessage::Emitted { tag, outcome: auri_inputd_proto::Emitted::Out });
                    }
                    other => return Ok(Some(other)),
                }
            }
            if Instant::now() >= until {
                return Ok(None);
            }
            match self.stream.read(&mut buffer) {
                Ok(0) => return Err(Gone),
                Ok(n) => self.frames.push(&buffer[..n]),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
                Err(_) => return Err(Gone),
            }
        }
    }

    /// The next message of the client that is no heartbeat and no key to type.
    pub fn hear(&mut self) -> ClientMessage {
        self.hear_within(PATIENCE).expect("the client is still there").expect("the client says something")
    }

    /// Serve the heartbeats and the keys to type for a while; anything else
    /// the client says meanwhile is a failure of the test.
    pub fn idle(&mut self, during: Duration) {
        let heard = self.hear_within(during).expect("the client is still there");
        assert_eq!(heard, None, "the client said something that was not expected");
    }

    /// Wait until the client has ended the connection.
    pub fn until_gone(&mut self) {
        let until = Instant::now() + PATIENCE;
        while Instant::now() < until {
            if self.hear_within(Duration::from_millis(50)).is_err() {
                return;
            }
        }
        panic!("the client did not end the connection");
    }

    /// Hear the greeting and admit the client, with these times in milliseconds.
    pub fn admit_with(&mut self, heartbeat_ms: u16, silence_ms: u16) {
        assert_eq!(self.hear(), hello(), "the first thing said is the greeting");
        let features = self.features;
        self.say(HelperMessage::Welcome { version: PROTOCOL_VERSION, verdict_ms: 100, heartbeat_ms, silence_ms, features });
    }

    /// Admit the client as the helper does, and hear it ask for the keys.
    pub fn admit(&mut self) {
        self.admit_with(500, 2000);
        assert_eq!(self.hear(), ClientMessage::Start);
        self.say(HelperMessage::Device { id: 1, state: auri_inputd_proto::DeviceState::Held, name: "A keyboard".into() });
        self.say(HelperMessage::Locks { num: false, caps: false, scroll: false });
    }

    fn key(&mut self, code: u16, value: KeyValue) {
        self.seq += 1;
        self.say(HelperMessage::Key { seq: self.seq, device: 1, code, value, asks: value == KeyValue::Press });
    }

    /// A key goes down: the verdict the client gives, true when it keeps the key.
    pub fn press(&mut self, code: u16) -> bool {
        self.key(code, KeyValue::Press);
        match self.hear() {
            ClientMessage::Verdict { seq, keep } => {
                assert_eq!(seq, self.seq, "the verdict is that of the press that asked");
                keep
            }
            other => panic!("a verdict was expected, not {other:?}"),
        }
    }

    pub fn release(&mut self, code: u16) {
        self.key(code, KeyValue::Release);
    }

    pub fn repeat(&mut self, code: u16) {
        self.key(code, KeyValue::Repeat);
    }

    /// Press and let go: the verdict of the press.
    pub fn tap(&mut self, code: u16) -> bool {
        let kept = self.press(code);
        self.release(code);
        kept
    }
}

fn keymap(bindings: &[(&str, &str)]) -> Keymap {
    let mut keymap = Keymap::empty();
    for (key, command) in bindings {
        keymap.bind(Gesture::parse(key).unwrap(), *command);
    }
    keymap
}

/// What the backend under test is started with, for the helper at `socket`.
pub fn config(socket: PathBuf, layout: &str) -> HelperConfig {
    let moving = KeyLayer {
        keymap: keymap(&[("h", "nav.heading.next"), ("shift+h", "nav.heading.previous"), ("tab", "browse.tab-next")]),
        ..KeyLayer::default()
    };
    let prompt = KeyLayer { keymap: keymap(&[("escape", "modal.cancel")]), characters: true, exclusive: true, ..KeyLayer::default() };
    let open = KeyLayer { keymap: keymap(&[("alt+down", "focus.open-or-close")]), ..KeyLayer::default() };
    HelperConfig {
        socket: Some(socket),
        auri_keys: vec![AuriKey::Insert, AuriKey::KeypadInsert],
        keymap: keymap(&[("auri+t", "read.window-title")]),
        layers: vec![moving, prompt, open],
        double_press: Duration::from_millis(400),
        layout: XkbNames { layout: layout.into(), ..XkbNames::default() },
    }
}

/// Start the backend against `fake` while the fake admits it: the backend
/// (or why it did not start), the helper's side, and what is reported.
pub fn start_with(
    fake: &Fake,
    cfg: HelperConfig,
    serve: impl FnOnce(&mut Served),
) -> (Result<HelperBackend, InputError>, Served, Receiver<InputEvent>) {
    let (tx, rx) = channel();
    let starting = std::thread::spawn(move || {
        HelperBackend::start(cfg, move |e| {
            let _ = tx.send(e);
        })
    });
    let mut served = fake.accept();
    serve(&mut served);
    (starting.join().expect("starting does not panic"), served, rx)
}

/// A backend that was admitted and asked for the keys, on the American layout.
pub fn started(fake: &Fake) -> (HelperBackend, Served, Receiver<InputEvent>) {
    let (backend, served, rx) = start_with(fake, config(fake.place.socket.clone(), "us"), Served::admit);
    (backend.expect("the backend starts"), served, rx)
}

/// What is reported, but a command key's name (see `named`).
fn said(event: InputEvent) -> Option<String> {
    Some(match event {
        InputEvent::CommandKey { .. } => return None,
        InputEvent::KeyPressed { cancels, class, .. } => format!("key {class:?} cancels={cancels}"),
        InputEvent::KeyReleased { .. } => "released".into(),
        InputEvent::Command { id, repeat, .. } => format!("command {id} x{repeat}"),
        InputEvent::Typed { character, .. } => format!("typed {character}"),
        InputEvent::TypedThrough { character, .. } => format!("typed through {character}"),
        InputEvent::CapsLock { on } => format!("capslock on={on}"),
        InputEvent::NumLock { on } => format!("numlock on={on}"),
        InputEvent::ScrollLock { on } => format!("scrolllock on={on}"),
        InputEvent::Unbound => "unbound".into(),
        InputEvent::Panic => "panic".into(),
        InputEvent::Lost(why) => format!("lost: {why}"),
        InputEvent::Modifier { held, .. } => format!("modifier held={held}"),
        InputEvent::RemoteKey { code, pressed, .. } => format!("remote key {code} pressed={pressed}"),
    })
}

/// The next `count` things reported, with everything they say except the time.
pub fn told(rx: &Receiver<InputEvent>, count: usize) -> Vec<String> {
    let mut told = Vec::new();
    while told.len() < count {
        told.extend(said(rx.recv_timeout(PATIENCE).expect("something is reported")));
    }
    told
}

/// The next thing reported, as it came.
pub fn next(rx: &Receiver<InputEvent>) -> InputEvent {
    rx.recv_timeout(PATIENCE).expect("something is reported")
}

/// What is reported within a short while: for what must not be reported.
pub fn told_meanwhile(rx: &Receiver<InputEvent>) -> Vec<String> {
    std::thread::sleep(Duration::from_millis(80));
    rx.try_iter().filter_map(said).collect()
}
