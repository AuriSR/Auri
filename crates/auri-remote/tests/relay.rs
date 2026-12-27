//! A relay server on this computer and clients of it, over TLS on the loopback.

use auri_remote::client::{Connection, Event, Target};
use auri_remote::message::{self, Incoming, Peer};
use auri_remote::relay::Relay;
use auri_remote::{Identity, Mode, Trust};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::mpsc;

async fn relay(key: &str) -> (Relay, Identity, u16) {
    let identity = Identity::generate().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let relay = Relay::serve(vec![listener], key.to_string(), identity.server_config().unwrap()).unwrap();
    (relay, identity, port)
}

fn target(port: u16, key: &str, mode: Mode, trust: Trust) -> Target {
    Target { host: "127.0.0.1".into(), port, key: Some(key.into()), mode, trust }
}

fn insecure() -> Trust {
    Trust { fingerprint: None, insecure: true }
}

/// The next event that is a message, skipping `Connected`.
async fn next(events: &mut mpsc::UnboundedReceiver<Event>) -> Event {
    loop {
        let event = tokio::time::timeout(Duration::from_secs(10), events.recv()).await.expect("an event in time").expect("events go on");
        if event != Event::Connected {
            return event;
        }
    }
}

#[tokio::test]
async fn two_computers_meet_on_the_relay_and_pass_keys_and_speech() {
    let (relay, _, port) = relay("1234567").await;
    let (ftx, mut follower_events) = mpsc::unbounded_channel();
    let follower = Connection::open(target(port, "1234567", Mode::Follower, insecure()), ftx);
    assert_eq!(next(&mut follower_events).await, Event::Message(Incoming::ChannelJoined { peers: vec![] }, None));

    let (ltx, mut leader_events) = mpsc::unbounded_channel();
    let leader = Connection::open(target(port, "1234567", Mode::Leader, insecure()), ltx);
    let Event::Message(Incoming::ChannelJoined { peers }, None) = next(&mut leader_events).await else { panic!("not joined") };
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0].mode, Some(Mode::Follower));
    let leader_id = match next(&mut follower_events).await {
        Event::Message(Incoming::PeerJoined(Peer { id, mode: Some(Mode::Leader) }), Some(origin)) if id == origin => id,
        other => panic!("{other:?}"),
    };

    leader.send(message::key(65, Some(0x1E), false, true));
    assert_eq!(next(&mut follower_events).await, Event::Message(Incoming::Key { vk: 65, scan: Some(0x1E), extended: false, pressed: true }, Some(leader_id)));
    follower.send(message::speak(auri_remote::speech::encode(&[("Recycle Bin".into(), None)]), 0));
    let Event::Message(Incoming::Speak { sequence, priority: 0 }, Some(_)) = next(&mut leader_events).await else { panic!("no speech") };
    assert_eq!(sequence, vec![serde_json::json!("Recycle Bin")]);

    // The leader goes: the follower is told.
    leader.close();
    assert!(matches!(next(&mut follower_events).await, Event::Message(Incoming::PeerLeft(Peer { mode: Some(Mode::Leader), .. }), _)));
    relay.stop();
}

#[tokio::test]
async fn a_wrong_key_is_refused() {
    let (relay, _, port) = relay("right").await;
    let (tx, mut events) = mpsc::unbounded_channel();
    let _c = Connection::open(target(port, "wrong", Mode::Leader, insecure()), tx);
    assert_eq!(next(&mut events).await, Event::Message(Incoming::Error("incorrect_password".into()), None));
    relay.stop();
}

#[tokio::test]
async fn a_certificate_nobody_signed_is_taken_only_by_its_fingerprint() {
    let (relay, identity, port) = relay("k").await;
    let (tx, mut events) = mpsc::unbounded_channel();
    let _c = Connection::open(target(port, "k", Mode::Leader, Trust::default()), tx);
    let print = identity.fingerprint().unwrap();
    assert_eq!(next(&mut events).await, Event::Untrusted { fingerprint: print.clone() });

    // Trusted by the user: connected.
    let (tx, mut events) = mpsc::unbounded_channel();
    let _c = Connection::open(target(port, "k", Mode::Leader, Trust { fingerprint: Some(print), insecure: false }), tx);
    assert!(matches!(next(&mut events).await, Event::Message(Incoming::ChannelJoined { .. }, None)));

    // Another fingerprint, even without checks otherwise: refused.
    let (tx, mut events) = mpsc::unbounded_channel();
    let _c = Connection::open(target(port, "k", Mode::Leader, Trust { fingerprint: Some("00".repeat(32)), insecure: true }), tx);
    assert!(matches!(next(&mut events).await, Event::Untrusted { .. }));
    relay.stop();
}

type Raw = tokio_rustls::client::TlsStream<tokio::net::TcpStream>;

/// A connection made by hand, as anyone on the network makes one.
async fn raw(port: u16) -> Raw {
    let (config, _) = auri_remote::tls::client_config(insecure()).unwrap();
    let tcp = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    tokio_rustls::TlsConnector::from(config).connect(auri_remote::tls::server_name("127.0.0.1"), tcp).await.unwrap()
}

/// Join with `key` on a connection of its own: the server's answer, and how long it took.
async fn try_key(port: u16, key: &str) -> (serde_json::Value, Duration) {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    let mut stream = raw(port).await;
    let started = std::time::Instant::now();
    let mut hello = message::protocol_version();
    hello.extend(message::join(key, Mode::Leader));
    stream.write_all(&hello).await.unwrap();
    let mut answer = String::new();
    tokio::time::timeout(Duration::from_secs(20), tokio::io::BufReader::new(stream).read_line(&mut answer))
        .await
        .expect("an answer in time")
        .unwrap();
    (serde_json::from_str(&answer).unwrap(), started.elapsed())
}

#[tokio::test]
async fn keys_tried_from_one_place_are_answered_more_and_more_slowly_the_right_one_too() {
    let (relay, _, port) = relay("8402716").await;
    let started = std::time::Instant::now();
    for _ in 0..4 {
        assert_eq!(try_key(port, "1111111").await.0["message"], "incorrect_password");
    }
    assert!(started.elapsed() < Duration::from_millis(900), "the first few are answered at once: {:?}", started.elapsed());
    // The next waits its turn before its key is looked at: a right key is no sooner known as one.
    let (answer, took) = try_key(port, "8402716").await;
    assert_eq!(answer["type"], "channel_joined");
    assert!(took >= Duration::from_millis(900), "{took:?}");
    // Once let in, that place's tries start again.
    let (answer, took) = try_key(port, "1111111").await;
    assert_eq!(answer["message"], "incorrect_password");
    assert!(took < Duration::from_millis(900), "{took:?}");
    relay.stop();
}

#[tokio::test]
async fn what_only_the_server_says_does_not_reach_another_computer_from_a_peer() {
    let (relay, _, port) = relay("k").await;
    let (ltx, mut leader_events) = mpsc::unbounded_channel();
    let _leader = Connection::open(target(port, "k", Mode::Leader, insecure()), ltx);
    assert!(matches!(next(&mut leader_events).await, Event::Message(Incoming::ChannelJoined { .. }, None)));
    let (ftx, mut follower_events) = mpsc::unbounded_channel();
    let follower = Connection::open(target(port, "k", Mode::Follower, insecure()), ftx);
    assert!(matches!(next(&mut follower_events).await, Event::Message(Incoming::ChannelJoined { .. }, None)));
    assert!(matches!(next(&mut leader_events).await, Event::Message(Incoming::PeerJoined(_), _)));
    for forged in [
        &br#"{"type": "motd", "motd": "Forged notice", "force_display": true}"#[..],
        br#"{"type": "version_mismatch"}"#,
        br#"{"type": "error", "message": "incorrect_password"}"#,
        br#"{"type": "client_left", "user_id": 1, "client": {"id": 1}}"#,
    ] {
        follower.send([forged, b"\n"].concat());
    }
    follower.send(message::speak(auri_remote::speech::encode(&[("after".into(), None)]), 0));
    let Event::Message(Incoming::Speak { sequence, .. }, Some(_)) = next(&mut leader_events).await else { panic!("a forgery came through") };
    assert_eq!(sequence, vec![serde_json::json!("after")]);
    relay.stop();
}

#[tokio::test]
async fn a_computer_that_does_not_read_is_closed_and_the_others_are_told() {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    let (relay, _, port) = relay("k").await;
    // It joins, reads that it did, and reads no more.
    let mut stalled = tokio::io::BufReader::new(raw(port).await);
    let mut hello = message::protocol_version();
    hello.extend(message::join("k", Mode::Follower));
    stalled.get_mut().write_all(&hello).await.unwrap();
    let mut joined = String::new();
    stalled.read_line(&mut joined).await.unwrap();
    assert!(joined.contains("channel_joined"), "{joined}");
    let (tx, mut events) = mpsc::unbounded_channel();
    let sender = Connection::open(target(port, "k", Mode::Leader, insecure()), tx);
    assert!(matches!(next(&mut events).await, Event::Message(Incoming::ChannelJoined { .. }, None)));
    let big = message::clipboard(&"a".repeat(8 << 20));
    for _ in 0..5 {
        sender.send(big.clone());
    }
    assert!(matches!(next(&mut events).await, Event::Message(Incoming::PeerLeft(_), _)), "the one that does not read is gone");
    drop(stalled);
    relay.stop();
}

/// A connection made by hand from `from`, an address of the loopback of its own.
async fn raw_from(port: u16, from: std::net::Ipv4Addr) -> Raw {
    let (config, _) = auri_remote::tls::client_config(insecure()).unwrap();
    let socket = tokio::net::TcpSocket::new_v4().unwrap();
    socket.bind((from, 0).into()).unwrap();
    let tcp = socket.connect(([127, 0, 0, 1], port).into()).await.unwrap();
    tokio_rustls::TlsConnector::from(config).connect(auri_remote::tls::server_name("127.0.0.1"), tcp).await.unwrap()
}

#[tokio::test]
async fn tries_from_many_places_that_go_away_do_not_keep_the_computer_with_the_key_out() {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    let (relay, _, port) = relay("8402716").await;
    // Forty places without the key, each trying once, all at the same time.
    let mut tries = Vec::new();
    for n in 2..42u8 {
        tries.push(tokio::io::BufReader::new(raw_from(port, std::net::Ipv4Addr::new(127, 0, 0, n)).await));
    }
    let mut hello = message::protocol_version();
    hello.extend(message::join("1111111", Mode::Leader));
    for t in &mut tries {
        t.get_mut().write_all(&hello).await.unwrap();
    }
    // Those whose turn would be far away are closed at once, not answered.
    let mut closed = 0;
    let within = tokio::time::Instant::now() + Duration::from_secs(2);
    for t in &mut tries {
        let mut answer = String::new();
        if let Ok(Ok(0)) = tokio::time::timeout_at(within, t.read_line(&mut answer)).await {
            closed += 1;
        }
    }
    assert!(closed >= 10, "{closed} closed at once");
    // They go away; the computer with the key comes and is let in soon.
    drop(tries);
    let (answer, took) = try_key(port, "8402716").await;
    assert_eq!(answer["type"], "channel_joined");
    assert!(took <= Duration::from_secs(11), "{took:?}");
    relay.stop();
}
