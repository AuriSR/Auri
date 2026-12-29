use super::*;
use std::io::Write;
use std::process::{Child, Command, Stdio};

#[test]
fn a_session_is_read_from_its_line() {
    let line = "4321 (a (b) c) S 4000 4321 4321 34817 5000 4194304 1 2 3";
    assert_eq!(session(line, 4321), Some(Session { leader: 4321, pts: 1, front: 5000 }));
    // No leader of its session; no terminal.
    assert_eq!(session(line, 4322), None);
    assert_eq!(session("1 (x) S 0 1 1 0 -1 0", 1), None);
}

#[test]
fn the_device_read_since_the_focus_came_is_the_one() {
    let devices = [(1, Some(80)), (2, Some(161)), (3, None)];
    assert_eq!(read_after(&devices, 160), Some(2));
    // Both were read, or none, or in the second the focus came in, perhaps before it.
    assert_eq!(read_after(&[(1, Some(162)), (2, Some(161))], 160), None);
    assert_eq!(read_after(&devices, 161), None);
}

#[test]
fn each_tab_keeps_its_device() {
    let sessions: Vec<Session> = (1..=4).map(|pts| Session { leader: 10 + pts, pts, front: 10 + pts }).collect();
    let mut terminals = Terminals::default();
    let mut device = |node: &NodeId, sessions: &[Session], read| terminals.shown(node, sessions, read).map(|s| s.pts);
    let (a, b, c) = (node("/a"), node("/b"), node("/c"));
    // One tab; a second, whose shell is not there yet, and then is.
    assert_eq!(device(&a, &sessions[..1], None), Some(1));
    assert_eq!(device(&b, &sessions[..1], None), None);
    assert_eq!(device(&b, &sessions[..2], None), Some(2));
    assert_eq!(device(&a, &sessions[..2], None), Some(1));
    // Two more at once: which is which is known once one was typed in.
    assert_eq!(device(&c, &sessions, None), None);
    assert_eq!(device(&c, &sessions, Some(4)), Some(4));
    assert_eq!(device(&c, &sessions, None), Some(4));
    // One that was taken for another's.
    assert_eq!(device(&b, &sessions, Some(1)), Some(1));
    assert_eq!(terminals.known.get(&a), None);
}

#[test]
fn a_terminal_opened_after_another_was_closed_has_the_same_device_and_is_told_apart() {
    let shell = |leader| [Session { leader, pts: 0, front: leader }];
    let another = NodeId { app: ":1.2".into(), ..node("/a") };
    let mut terminals = Terminals::default();
    // The emulator ended and was started again; then only its window was closed and opened again.
    for (node, leader) in [(node("/a"), 100), (another.clone(), 200), (NodeId { path: "/b".into(), ..another }, 300)] {
        assert_eq!(terminals.shown(&node, &shell(leader), None).map(|s| s.leader), Some(leader));
    }
}

fn node(path: &str) -> NodeId {
    NodeId { app: ":1.1".into(), path: path.into(), generation: 0 }
}

/// A shell in a terminal of its own, as an emulator starts it. `None` where `script` is not there.
fn terminal(command: &str) -> Option<Child> {
    let mut child = Command::new("script")
        .args(["-qfc", command, "/dev/null"])
        .env("TERM", "xterm")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    // Until its shell waits.
    for _ in 0..200 {
        if sessions(child.id()).first().copied().and_then(front_of).is_some_and(|f| f.front.shell) {
            return Some(child);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    None
}

fn until(terminals: &mut Terminals, ask: &TerminalAsk, wanted: impl Fn(&Front) -> bool) -> Option<TerminalFront> {
    for _ in 0..200 {
        if let Some(found) = terminals.front(ask).filter(|f| wanted(&f.front)) {
            return Some(found);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

#[test]
fn the_program_in_front_is_told() {
    let Some(mut child) = terminal("bash --noprofile --norc") else { return };
    let mut terminals = Terminals::default();
    let ask = TerminalAsk { node: node("/a"), process: child.id(), typed_in: None };
    // It takes a moment until it waits for a command, reading key by key.
    let shell = until(&mut terminals, &ask, |f| f.shell && f.raw).expect("a shell that waits for a command");
    assert_eq!(shell.front.name, "bash", "{shell:?}");
    let mut keys = child.stdin.take().expect("its keys");
    writeln!(keys, "sleep 30").unwrap();
    let busy = until(&mut terminals, &ask, |f| f.name == "sleep").expect("sleep is in front");
    assert!(!busy.front.shell && !busy.front.raw && busy.front.echo, "{busy:?}");
    write!(keys, "\x03").unwrap();
    assert!(until(&mut terminals, &ask, |f| f.shell).is_some(), "the shell waits again");
    // A password is typed: nothing is shown.
    writeln!(keys, "read -s secret").unwrap();
    assert!(until(&mut terminals, &ask, |f| !f.echo && !f.raw).is_some(), "typed and not shown");
    let _ = child.kill();
    let _ = child.wait();
}
