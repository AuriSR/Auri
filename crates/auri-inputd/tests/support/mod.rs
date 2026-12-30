//! A helper on the test bench, a client that speaks the protocol crate, and
//! a script that plays the keyboard and reads the virtual keyboard.

use auri_inputd::admission::Everyone;
use auri_inputd::bench::Bench;
use auri_inputd::core::Timing;
use auri_inputd::server::{Options, Server};
use auri_inputd::service::Notifier;
use auri_inputd_proto::{ClientMessage, DeviceState, Features, Frames, HelperMessage, PROTOCOL_VERSION};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::UnixStream;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

/// The time anything expected may take before the test fails.
pub const PATIENCE: Duration = Duration::from_secs(10);
/// The time the bench gives the "desktop": short, so that the tests are.
pub const SETTLE: Duration = Duration::from_millis(30);

static COUNT: AtomicU32 = AtomicU32::new(0);

/// A helper that runs on the bench, on sockets of its own.
pub struct Helper {
    dir: PathBuf,
    stop: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<()>>,
}

impl Helper {
    pub async fn start() -> Helper {
        // Short names: the path of a socket has little room.
        let dir = std::env::temp_dir().join(format!("aid-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).unwrap();
        let devices = Bench::bind(&dir.join("b")).unwrap();
        let options = Options { timing: Timing { settle: SETTLE, ..Timing::default() }, notifier: Notifier::silent(), pulse: None };
        let server = Server::bind(&dir.join("s"), devices, Everyone::default(), options).unwrap();
        let (stop, stopped) = oneshot::channel::<()>();
        let task = tokio::spawn(server.run(async {
            let _ = stopped.await;
        }));
        Helper { dir, stop: Some(stop), task: Some(task) }
    }

    pub fn socket(&self) -> PathBuf {
        self.dir.join("s")
    }

    /// Stops the helper, as a signal would.
    pub async fn stop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(task) = self.task.take() {
            tokio::time::timeout(PATIENCE, task).await.expect("the helper stops").unwrap();
        }
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A client, as Auri is one.
pub struct Client {
    stream: UnixStream,
    frames: Frames,
}

impl Client {
    pub async fn connect(helper: &Helper) -> Client {
        Client { stream: UnixStream::connect(helper.socket()).await.unwrap(), frames: Frames::default() }
    }

    /// Connects, says hello, and is welcome.
    pub async fn welcome(helper: &Helper) -> Client {
        Client::welcome_with(helper, Features::NONE).await
    }

    /// The same, asking for `features`.
    pub async fn welcome_with(helper: &Helper, features: Features) -> Client {
        let mut client = Client::connect(helper).await;
        client.say(ClientMessage::Hello { version: PROTOCOL_VERSION, features }).await;
        assert!(matches!(client.hear().await, HelperMessage::Welcome { .. }));
        client
    }

    /// Connects, is welcome, and has the bench keyboard held: its number.
    pub async fn capturing(helper: &Helper) -> (Client, u32) {
        Client::capturing_with(helper, Features::NONE).await
    }

    /// The same, asking for `features`.
    pub async fn capturing_with(helper: &Helper, features: Features) -> (Client, u32) {
        let mut client = Client::welcome_with(helper, features).await;
        client.say(ClientMessage::Start).await;
        assert_eq!(client.hear().await, HelperMessage::Locks { num: false, caps: false, scroll: false });
        match client.hear().await {
            HelperMessage::Device { id, state: DeviceState::Held, name } => {
                assert_eq!(name, auri_inputd::bench::KEYBOARD_NAME);
                (client, id)
            }
            other => panic!("the keyboard is held: {other:?}"),
        }
    }

    pub async fn say(&mut self, message: ClientMessage) {
        self.stream.write_all(&message.encode()).await.unwrap();
    }

    /// Says something, if the connection still takes it.
    pub async fn try_say(&mut self, message: ClientMessage) -> std::io::Result<()> {
        self.stream.write_all(&message.encode()).await
    }

    /// Writes bytes as they are.
    pub async fn say_raw(&mut self, bytes: &[u8]) {
        self.stream.write_all(bytes).await.unwrap();
    }

    /// The next message, or `None` when the helper has closed the connection.
    pub async fn hear_or_end(&mut self) -> Option<HelperMessage> {
        let next = async {
            loop {
                if let Some(frame) = self.frames.next_frame() {
                    return Some(HelperMessage::decode(&frame.expect("a frame")).expect("a message of the helper"));
                }
                let mut buffer = [0u8; 512];
                match self.stream.read(&mut buffer).await {
                    Ok(0) | Err(_) => return None,
                    Ok(n) => self.frames.push(&buffer[..n]),
                }
            }
        };
        tokio::time::timeout(PATIENCE, next).await.expect("the helper says something, or closes")
    }

    pub async fn hear(&mut self) -> HelperMessage {
        self.hear_or_end().await.expect("the connection is open")
    }

    /// The helper has closed the connection, and said nothing more.
    pub async fn ended(&mut self) {
        assert_eq!(self.hear_or_end().await, None);
    }

    /// Nothing is said for a while.
    pub async fn hears_nothing(&mut self, time: Duration) {
        let mut buffer = [0u8; 64];
        let read = tokio::time::timeout(time, self.stream.read(&mut buffer)).await;
        assert!(read.is_err(), "nothing was expected, and something came: {read:?} {:?}", &buffer[..8]);
    }
}

/// The test script at the bench socket.
pub struct Script {
    lines: Lines<BufReader<OwnedReadHalf>>,
    write: OwnedWriteHalf,
}

impl Script {
    /// Connects, and is told that the keyboard is not held.
    pub async fn connect(helper: &Helper) -> Script {
        let mut script = Script::connect_any(helper).await;
        assert_eq!(script.line().await, "ungrabbed");
        script
    }

    /// Connects, whatever state the bench is in: its first line says which.
    pub async fn connect_any(helper: &Helper) -> Script {
        let (read, write) = UnixStream::connect(helper.dir.join("b")).await.unwrap().into_split();
        Script { lines: BufReader::new(read).lines(), write }
    }

    pub async fn write(&mut self, line: &str) {
        self.write.write_all(format!("{line}\n").as_bytes()).await.unwrap();
    }

    pub async fn key(&mut self, code: u16, value: u8) {
        self.write(&format!("key {code} {value}")).await;
    }

    pub async fn line(&mut self) -> String {
        tokio::time::timeout(PATIENCE, self.lines.next_line()).await.expect("the bench writes a line").unwrap().expect("the bench is there")
    }

    /// The next lines are these.
    pub async fn reads(&mut self, lines: &[&str]) {
        for line in lines {
            assert_eq!(self.line().await, *line);
        }
    }

    /// No line comes for a while.
    pub async fn reads_nothing(&mut self, time: Duration) {
        let line = tokio::time::timeout(time, self.lines.next_line()).await;
        assert!(line.is_err(), "no line was expected: {line:?}");
    }
}
