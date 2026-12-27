use super::*;
use crate::java_wire::{app, application};
use auri_core::EventQueue;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const TOKEN: &str = "5ec2e7";

fn text(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as i32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn hello(pid: i32) -> Vec<u8> {
    let mut said = vec![1];
    said.extend_from_slice(&pid.to_le_bytes());
    said.push(1);
    text(&mut said, "21.0.2");
    text(&mut said, "Demo");
    said
}

fn frame(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut frame = vec![kind];
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(body);
    frame
}

/// An event about component `component`: its kind, the object, and what follows.
fn event(kind: u8, component: i32, rest: &[u8]) -> Vec<u8> {
    let mut body = vec![kind];
    body.extend_from_slice(&component.to_le_bytes());
    body.push(0);
    body.extend_from_slice(rest);
    frame(b'E', &body)
}

#[test]
fn a_program_says_what_it_is() {
    let program = Program::read(&hello(4242)).expect("a program");
    assert_eq!(program, Program { pid: 4242, toolkits: 1, java: "21.0.2".into(), name: "Demo".into() });
    // Another version of the agent's words, no process, or less than all of it.
    let mut other = hello(4242);
    other[0] = 2;
    assert_eq!(Program::read(&other), None);
    assert_eq!(Program::read(&hello(0)), None);
    assert_eq!(Program::read(&hello(-5)), None);
    assert_eq!(Program::read(&hello(4242)[..8]), None);
}

#[tokio::test]
async fn an_agent_that_knows_the_secret_is_greeted() {
    let (mut agent, auri) = tokio::io::duplex(4096);
    let (mut read, mut write) = tokio::io::split(auri);
    let greeting = tokio::spawn(async move { crate::java::greet(&mut read, &mut write, TOKEN).await });
    let nonce = "a".repeat(64);
    agent.write_all(&frame(b'H', format!("auri-java 1 {nonce}").as_bytes())).await.unwrap();
    let mut head = [0u8; 5];
    agent.read_exact(&mut head).await.unwrap();
    let mut answer = vec![0u8; 128];
    agent.read_exact(&mut answer).await.unwrap();
    assert_eq!(head[0], b'O');
    let (theirs, proved) = answer.split_at(64);
    assert_eq!(proved, crate::wine::proof("auri", TOKEN, nonce.as_bytes()).as_bytes());
    agent.write_all(&frame(b'A', crate::wine::proof("agent", TOKEN, theirs).as_bytes())).await.unwrap();
    agent.read_exact(&mut head).await.unwrap();
    assert_eq!(head, [b'A', 0, 0, 0, 0]);
    agent.write_all(&frame(b'J', &hello(77))).await.unwrap();
    assert_eq!(greeting.await.unwrap().unwrap().pid, 77);
}

#[tokio::test]
async fn an_agent_that_does_not_know_the_secret_is_not() {
    let (mut agent, auri) = tokio::io::duplex(4096);
    let (mut read, mut write) = tokio::io::split(auri);
    let greeting = tokio::spawn(async move { crate::java::greet(&mut read, &mut write, TOKEN).await });
    agent.write_all(&frame(b'H', format!("auri-java 1 {}", "b".repeat(64)).as_bytes())).await.unwrap();
    let mut answer = vec![0u8; 5 + 128];
    agent.read_exact(&mut answer).await.unwrap();
    agent.write_all(&frame(b'A', crate::wine::proof("agent", "another", &answer[5..69]).as_bytes())).await.unwrap();
    assert!(greeting.await.unwrap().is_err());
    // Nor one that greets with the words of Wine's hosts.
    let (mut agent, auri) = tokio::io::duplex(4096);
    let (mut read, mut write) = tokio::io::split(auri);
    let greeting = tokio::spawn(async move { crate::java::greet(&mut read, &mut write, TOKEN).await });
    agent.write_all(&frame(b'H', format!("auri-wine 2 {}", "b".repeat(64)).as_bytes())).await.unwrap();
    assert!(greeting.await.unwrap().is_err());
}

#[tokio::test]
async fn what_an_agent_tells_reaches_the_queue_and_its_end_ends_its_program() {
    let queue = Arc::new(EventQueue::new(64));
    let access = JavaAccess::new(queue.clone());
    let (mut agent, auri) = tokio::io::duplex(1 << 16);
    let serving = access.clone();
    let served = tokio::spawn(async move {
        let (mut read, mut write) = tokio::io::split(auri);
        serving.serve(&mut read, &mut write, Program::read(&hello(4242)).unwrap()).await
    });
    // A window in front, the focus, a caret, a text put in and one taken out, an item, and something unknown.
    agent.write_all(&event(2, 5, &[])).await.unwrap();
    agent.write_all(&event(1, 9, &[])).await.unwrap();
    agent.write_all(&event(4, 9, &3i32.to_le_bytes())).await.unwrap();
    let mut put = [2i32.to_le_bytes(), 1i32.to_le_bytes()].concat();
    text(&mut put, "x");
    agent.write_all(&event(5, 9, &put)).await.unwrap();
    agent.write_all(&event(6, 9, &put)).await.unwrap();
    let mut item = 9i32.to_le_bytes().to_vec();
    item.extend_from_slice(&[1, 4, 0, 0, 0]);
    agent.write_all(&event(9, 9, &item)).await.unwrap();
    agent.write_all(&event(200, 9, &[])).await.unwrap();
    agent.write_all(&event(4, 9, &[1, 2])).await.unwrap();
    let node = |path: &str| NodeId::new(app(1), path, 0);
    let mut told = Vec::new();
    for _ in 0..6 {
        told.push(tokio::time::timeout(Duration::from_secs(5), queue.pop()).await.expect("an event").kind);
    }
    assert_eq!(told[0], EventKind::WindowActivated(node("5")));
    assert_eq!(told[1], EventKind::FocusGained(node("9")));
    assert_eq!(told[2], EventKind::CaretMoved { node: node("9"), offset: 3 });
    assert_eq!(told[3], EventKind::TextInserted { node: node("9"), start: 2, length: 1, inserted: ChangedText::new("x", 1) });
    assert_eq!(told[4], EventKind::TextDeleted { node: node("9"), start: 2, length: 1, removed: ChangedText::new("x", 1) });
    assert_eq!(told[5], EventKind::ActiveDescendantChanged { node: node("9"), child: node("9/4") });
    // While it is linked its process is served, and its window is the one in front.
    assert!(access.serves(4242) && !access.serves(4243));
    assert_eq!(access.link_serving(4242), Some(1));
    assert_eq!(access.front(), Some(node("5")));
    access.other_in_front();
    assert_eq!(access.front(), None);
    assert_eq!(access.program(1).map(|p| p.name), Some("Demo".into()));
    assert!(wire::is_java(&application(1)));
    drop(agent);
    served.await.unwrap().unwrap();
    assert_eq!(tokio::time::timeout(Duration::from_secs(5), queue.pop()).await.expect("an event").kind, EventKind::ApplicationGone(app(1).into()));
    assert!(!access.serves(4242));
}

#[tokio::test]
async fn a_question_is_answered_by_the_agent_or_fails_as_it_says() {
    let access = JavaAccess::new(Arc::new(EventQueue::new(8)));
    let (agent, auri) = tokio::io::duplex(1 << 16);
    let serving = access.clone();
    tokio::spawn(async move {
        let (mut read, mut write) = tokio::io::split(auri);
        serving.serve(&mut read, &mut write, Program::read(&hello(9)).unwrap()).await
    });
    // An agent that answers each question with the status its first argument asks for.
    tokio::spawn(async move {
        let (mut read, mut write) = tokio::io::split(agent);
        loop {
            let mut head = [0u8; 5];
            if read.read_exact(&mut head).await.is_err() {
                return;
            }
            let mut body = vec![0u8; u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize];
            read.read_exact(&mut body).await.unwrap();
            // The question's number, what is asked, the object (a component, no place), then the argument.
            assert_eq!((head[0], body[4]), (b'R', Ask::TextRange as u8));
            let status = body[10];
            let mut answer = body[..4].to_vec();
            answer.push(status);
            text(&mut answer, if status == 0 { "read" } else { "why" });
            write.write_all(&frame(b'r', &answer)).await.unwrap();
        }
    });
    while !access.serves(9) {
        tokio::task::yield_now().await;
    }
    let node = NodeId::new(app(1), "12", 0);
    let ask = |status: u8| access.ask(&node, Ask::TextRange, vec![status]);
    let mut read = Vec::new();
    text(&mut read, "read");
    assert_eq!(ask(0).await, Ok(read));
    assert_eq!(ask(1).await, Err(AxError::Gone));
    assert_eq!(ask(2).await, Err(AxError::NotSupported));
    assert_eq!(ask(3).await, Err(AxError::Unresponsive));
    assert_eq!(ask(4).await, Err(AxError::Application("why".into())));
    assert_eq!(ask(9).await, Err(AxError::Gone));
    // Of a link that is not there, and of a node that is no Java program's.
    assert_eq!(access.ask(&NodeId::new(app(7), "12", 0), Ask::Snapshot, Vec::new()).await, Err(AxError::Gone));
    assert_eq!(access.ask(&NodeId::new(":1.2", "/a", 0), Ask::Snapshot, Vec::new()).await, Err(AxError::Gone));
}

#[tokio::test]
async fn a_program_has_a_few_links_at_most() {
    let access = JavaAccess::new(Arc::new(EventQueue::new(64)));
    let mut agents = Vec::new();
    for _ in 0..LINKS_OF_ONE {
        let (agent, auri) = tokio::io::duplex(4096);
        let serving = access.clone();
        tokio::spawn(async move {
            let (mut read, mut write) = tokio::io::split(auri);
            serving.serve(&mut read, &mut write, Program::read(&hello(77)).unwrap()).await
        });
        agents.push(agent);
    }
    while access.links().values().filter(|l| l.program.pid == 77).count() < LINKS_OF_ONE {
        tokio::task::yield_now().await;
    }
    // One more is refused at once, and holds nothing.
    let (_agent, auri) = tokio::io::duplex(4096);
    let (mut read, mut write) = tokio::io::split(auri);
    let refused = tokio::time::timeout(Duration::from_secs(5), access.serve(&mut read, &mut write, Program::read(&hello(77)).unwrap())).await;
    assert!(matches!(refused, Ok(Err(_))), "{refused:?}");
    assert_eq!(access.links().len(), LINKS_OF_ONE);
    // Another program is linked as ever.
    let (_other, auri) = tokio::io::duplex(4096);
    let serving = access.clone();
    tokio::spawn(async move {
        let (mut read, mut write) = tokio::io::split(auri);
        serving.serve(&mut read, &mut write, Program::read(&hello(78)).unwrap()).await
    });
    while !access.serves(78) {
        tokio::task::yield_now().await;
    }
}

/// Connections that say nothing cost Auri no more files than the bridge
/// keeps open at once: the one after them is closed as it comes.
#[tokio::test]
async fn the_bridge_keeps_so_many_connections_open_at_most() {
    let dir = std::env::temp_dir().join(format!("auri-java-bridge-{}", std::process::id()));
    let bridge = crate::java::serve(dir.join("java.json"), JavaAccess::new(Arc::new(EventQueue::new(8)))).await.unwrap();
    let mut silent = Vec::new();
    for _ in 0..crate::java::CONNECTIONS_AT_ONCE {
        silent.push(tokio::net::TcpStream::connect(("127.0.0.1", bridge.port)).await.unwrap());
    }
    let mut one_more = tokio::net::TcpStream::connect(("127.0.0.1", bridge.port)).await.unwrap();
    let mut byte = [0u8; 1];
    let read = tokio::time::timeout(Duration::from_secs(2), one_more.read(&mut byte)).await;
    assert!(matches!(read, Ok(Ok(0)) | Ok(Err(_))), "closed at once: {read:?}");
    drop(silent);
    drop(bridge);
    let _ = std::fs::remove_dir_all(&dir);
}
