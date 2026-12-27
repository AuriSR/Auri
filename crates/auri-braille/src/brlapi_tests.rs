//! The client against a stand-in for BRLTTY's server on an in-memory
//! stream, which answers as `brlapi_server.c` does and records what it was
//! sent; and, where `AURI_BRLAPI_TEST_HOST` names one (a BRLTTY started for
//! the test in the isolated session), against BRLTTY itself.
use super::*;
use crate::keys;
use tokio::io::DuplexStream;

/// The keys NVDA's BRLTTY driver binds.
fn taken() -> Vec<(u64, u64)> {
    let names: Vec<&str> = keys::BUILT_IN.iter().map(|(name, _)| *name).collect();
    keys::accepted(&names, false)
}

/// What the stand-in offers and what it was sent.
struct Server {
    stream: DuplexStream,
}

impl Server {
    async fn send(&mut self, kind: u32, body: &[u8]) {
        self.stream.write_all(&encode(kind, body)).await.unwrap();
    }
    async fn receive(&mut self) -> (u32, Vec<u8>) {
        read_packet(&mut self.stream).await.unwrap()
    }
    async fn ack(&mut self) {
        self.send(packet::ACK, &[]).await;
    }
    /// Greet, take the authentication `offered`, accepting `key`; answer the
    /// size and the driver; take the display and the key ranges. Returns the
    /// terminal path and the accepted ranges it was sent.
    async fn accept(&mut self, offered: &[u32], key: Option<&[u8]>, size: (u32, u32)) -> Option<(Vec<u32>, Vec<u8>)> {
        self.send(packet::VERSION, &PROTOCOL_VERSION.to_be_bytes()).await;
        assert_eq!(self.receive().await, (packet::VERSION, PROTOCOL_VERSION.to_be_bytes().to_vec()));
        let offer: Vec<u8> = offered.iter().flat_map(|k| k.to_be_bytes()).collect();
        self.send(packet::AUTH, &offer).await;
        if !offered.contains(&AUTH_NONE) {
            loop {
                let (kind, body) = self.receive().await;
                assert_eq!(kind, packet::AUTH);
                let good = match word(&body, 0) {
                    Some(AUTH_KEY) => Some(&body[4..]) == key,
                    Some(AUTH_CREDENTIALS) => true,
                    _ => false,
                };
                if good {
                    self.ack().await;
                    break;
                }
                self.send(packet::ERROR, &[0, 0, 0, 7, 0, 0, 0, b'a']).await;
                if word(&body, 0) == offered.last().copied() {
                    return None;
                }
            }
        }
        assert_eq!(self.receive().await, (packet::DISPLAY_SIZE, vec![]));
        let mut answer = size.0.to_be_bytes().to_vec();
        answer.extend_from_slice(&size.1.to_be_bytes());
        self.send(packet::DISPLAY_SIZE, &answer).await;
        if size.0 == 0 || size.0 > MAX_COLUMNS || size.1 > MAX_ROWS {
            return None;
        }
        assert_eq!(self.receive().await, (packet::DRIVER_NAME, vec![]));
        self.send(packet::DRIVER_NAME, b"vo\0").await;
        let (kind, tty) = self.receive().await;
        assert_eq!(kind, packet::ENTER_TTY_MODE);
        self.ack().await;
        let count = word(&tty, 0).unwrap() as usize;
        let path = (0..count).map(|i| word(&tty, 4 + 4 * i).unwrap()).collect();
        assert_eq!(tty[4 + 4 * count..], [0], "no driver of the display's own");
        assert_eq!(self.receive().await, (packet::IGNORE_KEY_RANGES, ranges(&[(0, u64::MAX)])));
        self.ack().await;
        let (kind, accepted) = self.receive().await;
        assert_eq!(kind, packet::ACCEPT_KEY_RANGES);
        self.ack().await;
        Some((path, accepted))
    }
}

fn pair() -> (DuplexStream, Server) {
    let (client, server) = tokio::io::duplex(8192);
    (client, Server { stream: server })
}

#[tokio::test]
async fn the_display_is_taken_for_the_terminal_its_cells_written_as_dots_and_its_keys_come() {
    let (client, mut server) = pair();
    let serving = tokio::spawn(async move {
        let (path, accepted) = server.accept(&[AUTH_NONE], None, (40, 1)).await.unwrap();
        assert_eq!(path, [7]);
        assert_eq!(accepted, ranges(&taken()));
        // A write: region 1 to 40, blank text, all dots taken away, the cells' put on, no cursor.
        let (kind, body) = server.receive().await;
        assert_eq!(kind, packet::WRITE);
        assert_eq!(word(&body, 0), Some(WRITE_REGION | WRITE_TEXT | WRITE_AND | WRITE_OR | WRITE_CURSOR));
        assert_eq!((word(&body, 4), word(&body, 8), word(&body, 12)), (Some(1), Some(40), Some(40)));
        assert_eq!(&body[16..56], &[b' '; 40]);
        assert_eq!(&body[56..96], &[0; 40]);
        assert_eq!(&body[96..99], &[0x01, 0x03, 0xC0]);
        assert_eq!(&body[99..136], &[0; 37]);
        assert_eq!(word(&body, 136), Some(0));
        assert_eq!(body.len(), 140);
        server.ack().await;
        // Keys: a routing key, then panning forward with a modifier.
        server.send(packet::KEY, &[0, 0, 0, 0, 0x20, 0x01, 0x00, 0x05]).await;
        server.send(packet::KEY, &[0, 0, 0, 4, 0x20, 0x00, 0x00, 0x18]).await;
        let (kind, _) = server.receive().await;
        assert_eq!(kind, packet::LEAVE_TTY_MODE);
    });
    let (mut link, display, mut keys) = open(client, &Auth::default(), &[7], &taken()).await.unwrap();
    assert_eq!(display, Display { driver: "vo".into(), columns: 40, rows: 1 });
    link.write(&[0x01, 0x03, 0xC0]).await.unwrap();
    assert_eq!(keys.recv().await.and_then(keys::decode), Some(keys::Key::Route(5)));
    assert_eq!(keys.recv().await.and_then(keys::decode), Some(keys::Key::PanForward));
    link.close().await;
    serving.await.unwrap();
}

#[tokio::test]
async fn the_key_is_offered_where_the_server_asks_for_one_and_credentials_after_it() {
    let (client, mut server) = pair();
    let serving = tokio::spawn(async move { server.accept(&[AUTH_KEY], Some(b"secret"), (20, 1)).await.is_some() });
    let auth = Auth { key: Some(b"secret".to_vec()), credentials: false };
    assert!(open(client, &auth, &[], &taken()).await.is_ok());
    assert!(serving.await.unwrap());
    // A wrong key, then the credentials the server takes.
    let (client, mut server) = pair();
    let serving = tokio::spawn(async move { server.accept(&[AUTH_KEY, AUTH_CREDENTIALS], Some(b"secret"), (20, 1)).await.is_some() });
    let auth = Auth { key: Some(b"wrong".to_vec()), credentials: true };
    assert!(open(client, &auth, &[], &taken()).await.is_ok());
    assert!(serving.await.unwrap());
}

#[test]
fn the_key_file_is_read_as_brlapi_reads_it_and_credentials_are_always_offered() {
    let dir = std::env::temp_dir().join(format!("auri-brlapi-key-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("brlapi.key");
    std::fs::write(&file, b"secret\n").unwrap();
    let path = file.to_str().unwrap();
    let want = Auth { key: Some(b"secret\n".to_vec()), credentials: true };
    assert_eq!(Auth::from_setting(Some(&format!("keyfile:{path}"))), want, "every byte, the line's end too");
    assert_eq!(Auth::from_setting(Some(path)), want, "a path alone names the key file");
    assert_eq!(Auth::from_setting(Some(&format!("none+keyfile:{path}"))), want);
    assert_eq!(Auth::from_setting(Some("polkit")), Auth { key: None, credentials: true });
    assert_eq!(Auth::from_setting(Some("keyfile:/nowhere/brlapi.key")), Auth { key: None, credentials: true });
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_user_not_allowed_and_a_server_without_a_display_are_told_apart() {
    // The key file could not be read (the user is not in its group), and credentials are not offered.
    let (client, mut server) = pair();
    tokio::spawn(async move { server.accept(&[AUTH_KEY], Some(b"secret"), (20, 1)).await });
    assert!(matches!(open(client, &Auth::default(), &[], &taken()).await, Err(Error::NotAllowed)));
    let (client, mut server) = pair();
    tokio::spawn(async move { server.accept(&[AUTH_NONE], None, (0, 0)).await });
    assert!(matches!(open(client, &Auth::default(), &[], &taken()).await, Err(Error::NoDisplay)));
}

#[tokio::test]
async fn a_display_larger_than_any_braille_display_is_no_display() {
    for size in [(2000, 2000), (MAX_COLUMNS + 1, 1), (40, MAX_ROWS + 1), (65535, 65535)] {
        let (client, mut server) = pair();
        tokio::spawn(async move { server.accept(&[AUTH_NONE], None, size).await });
        assert!(matches!(open(client, &Auth::default(), &[], &taken()).await, Err(Error::NoDisplay)), "{size:?}");
    }
    let (client, mut server) = pair();
    tokio::spawn(async move { server.accept(&[AUTH_NONE], None, (MAX_COLUMNS, MAX_ROWS)).await });
    assert!(open(client, &Auth::default(), &[], &taken()).await.is_ok(), "the largest display there may be");
}

#[test]
fn only_root_this_user_and_the_owner_of_brlapis_directory_are_taken_for_brltty() {
    let (own, brltty, stranger) = (Some(1000), Some(977), 1234);
    assert!(server_allowed(0, own, brltty));
    assert!(server_allowed(1000, own, brltty));
    assert!(server_allowed(977, own, brltty));
    assert!(!server_allowed(stranger, own, brltty), "another user who made the socket in the shared directory");
    assert!(!server_allowed(977, own, None), "a directory anybody could have made owns nothing");
    // A directory inside root's own is given to its owner by root; one inside a directory every user
    // may write to (as /tmp) could be anybody's.
    assert_eq!(directory_owner(Path::new("/etc/0")), Some(0));
    let dir = std::env::temp_dir().join(format!("auri-brlapi-dir-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let in_tmp = std::fs::symlink_metadata(std::env::temp_dir()).unwrap();
    use std::os::unix::fs::MetadataExt;
    if in_tmp.uid() != 0 || in_tmp.mode() & 0o022 != 0 {
        assert_eq!(directory_owner(&dir.join("0")), None);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A server on a local socket that runs as this user is BRLTTY started by
/// the user, and is used.
#[tokio::test]
async fn a_server_of_this_user_on_a_local_socket_is_used() {
    let dir = std::env::temp_dir().join(format!("auri-brlapi-socket-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("0");
    let listener = tokio::net::UnixListener::bind(&path).unwrap();
    let (near, mut server) = pair();
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut near = near;
        let _ = tokio::io::copy_bidirectional(&mut socket, &mut near).await;
    });
    tokio::spawn(async move { server.accept(&[AUTH_NONE], None, (40, 1)).await });
    let taken_display = connect(&Address::Local(path), &Auth::default(), &[], &taken()).await.map(|(_, display, _)| display);
    assert_eq!(taken_display.unwrap(), Display { driver: "vo".into(), columns: 40, rows: 1 });
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_server_that_does_not_answer_is_given_up() {
    let (client, _server) = pair();
    assert!(matches!(open(client, &Auth::default(), &[], &taken()).await, Err(Error::Timeout)));
}

#[test]
fn the_host_is_read_as_the_client_library_reads_it() {
    assert_eq!(Address::parse(""), Address::Local("/var/lib/BrlAPI/0".into()));
    assert_eq!(Address::parse(":3"), Address::Local("/var/lib/BrlAPI/3".into()));
    assert_eq!(Address::parse("localhost"), Address::Tcp("localhost".into(), 4101));
    assert_eq!(Address::parse("127.0.0.1:37"), Address::Tcp("127.0.0.1".into(), 4138));
}

/// Against BRLTTY itself, where a test session started one: it takes the
/// display, writes, and lets it go without BRLTTY refusing anything.
#[tokio::test]
async fn brltty_itself_gives_its_display() {
    let Ok(host) = std::env::var("AURI_BRLAPI_TEST_HOST") else { return };
    let (mut link, display, _keys) = connect(&Address::parse(&host), &Auth { key: None, credentials: false }, &tty_path(), &taken()).await.unwrap();
    assert!(display.columns > 0, "{display:?}");
    link.write(&[0x01, 0x03, 0x09]).await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    link.close().await;
}

#[test]
fn a_socket_in_the_run_directory_is_taken_before_the_old_one() {
    let run = std::env::temp_dir().join(format!("auri-brlapi-run-{}", std::process::id()));
    std::fs::create_dir_all(&run).unwrap();
    let old = Path::new("/var/lib/BrlAPI/0");
    assert_eq!(socket_of(old, &run), old);
    std::fs::write(run.join("0"), "").unwrap();
    assert_eq!(socket_of(old, &run), run.join("0"));
    // Another number, and a socket named by its own path, stay what they are.
    assert_eq!(socket_of(Path::new("/var/lib/BrlAPI/1"), &run), Path::new("/var/lib/BrlAPI/1"));
    assert_eq!(socket_of(Path::new("/home/me/0"), &run), Path::new("/home/me/0"));
    std::fs::remove_dir_all(&run).unwrap();
}
