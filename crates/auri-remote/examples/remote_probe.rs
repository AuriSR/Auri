//! Try Auri's side of Remote Access against another program: connect to a
//! server, print every event, send what is given. Or host a relay.
//!
//!   remote_probe connect HOST PORT KEY leader|follower [insecure] [send JSON-line…]
//!   remote_probe relay PORT KEY
//!
//! A line to send is a message without its `type` wrapping undone: written
//! as the wire has it, e.g. '{"type":"key","vk_code":65,…}'. A "speak" line
//! may instead be `say:TEXT` or `say:LANG:TEXT`.

use auri_remote::client::{Connection, Event, Target};
use auri_remote::relay::Relay;
use auri_remote::{message, speech, Identity, Mode, Trust};
use std::time::Duration;
use tokio::sync::mpsc;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("relay") => {
            let port: u16 = args[1].parse().expect("a port");
            let identity = Identity::generate().expect("a certificate");
            println!("fingerprint {}", identity.fingerprint().unwrap_or_default());
            let relay = Relay::start(port, args[2].clone(), identity.server_config().expect("TLS")).await.expect("listening");
            println!("listening on {:?}", relay.addresses);
            tokio::signal::ctrl_c().await.ok();
            relay.stop();
        }
        Some("connect") => {
            let mode = if args[4] == "leader" { Mode::Leader } else { Mode::Follower };
            let insecure = args.get(5).is_some_and(|a| a == "insecure");
            let sends: Vec<String> = args.iter().skip(if insecure { 6 } else { 5 }).cloned().collect();
            let target = Target {
                host: args[1].clone(),
                port: args[2].parse().expect("a port"),
                key: Some(args[3].clone()),
                mode,
                trust: Trust { fingerprint: None, insecure },
            };
            let (tx, mut events) = mpsc::unbounded_channel();
            let connection = Connection::open(target, tx);
            let wait = std::env::var("WAIT").ok().and_then(|w| w.parse().ok()).unwrap_or(6u64);
            let deadline = tokio::time::sleep(Duration::from_secs(wait));
            tokio::pin!(deadline);
            let mut sent = false;
            loop {
                tokio::select! {
                    _ = &mut deadline => break,
                    event = events.recv() => {
                        let Some(event) = event else { break };
                        println!("{event:?}");
                        // Sent once someone else is there to get it.
                        let joined = match &event {
                            Event::Message(auri_remote::Incoming::ChannelJoined { peers }, _) => !peers.is_empty(),
                            Event::Message(auri_remote::Incoming::PeerJoined(_), _) => true,
                            _ => false,
                        };
                        if joined && !sent {
                            tokio::time::sleep(Duration::from_millis(500)).await;
                            for line in &sends {
                                connection.send(to_line(line));
                            }
                            sent = true;
                        }
                    }
                }
            }
            connection.close();
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        _ => eprintln!("usage: remote_probe connect HOST PORT KEY leader|follower [insecure] [lines…] | relay PORT KEY"),
    }
}

fn to_line(text: &str) -> Vec<u8> {
    if let Some(rest) = text.strip_prefix("say:") {
        let parts = match rest.split_once(':') {
            Some((lang, words)) if lang.len() <= 5 => vec![(words.to_string(), Some(lang.to_string()))],
            _ => vec![(rest.to_string(), None)],
        };
        return message::speak(speech::encode(&parts), 0);
    }
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(b'\n');
    bytes
}
