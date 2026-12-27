//! Programs that speak badly, played by the shell: nothing here is heard.

use super::*;

fn shell(script: &str) -> Child {
    let mut command = Command::new("sh");
    command.args(["-c", script]);
    started(command, &AtomicBool::new(false), "the shell").unwrap()
}

/// The rate, two samples and a mark, as Auri's programs write them.
const SOUND: &str = r"printf 'R\021\053\0\0A\002\0\0\0\001\0\002\0M\007\0\0\0'";

/// What came of a message spoken by `script`, and how the synthesizer was doing after it.
fn said(script: &str, health: &Arc<Health>) -> Option<(u32, Vec<Made>)> {
    spoken("the shell", shell(script), &Stopped::never(), health).map(|s| (s.rate, s.samples.collect()))
}

#[test]
fn what_a_program_writes_is_read_whole() {
    let health = Arc::default();
    assert_eq!(said(SOUND, &health), Some((11025, vec![Made::Sample(1), Made::Sample(2), Made::Mark(7)])));
    assert_eq!(health.failures(), 0);
}

#[test]
fn a_program_that_fails_is_counted_until_one_speaks() {
    let health = Arc::default();
    assert_eq!(said("exit 3", &health), None);
    assert_eq!(said("exit 0", &health), None, "it wrote no sound");
    assert!(!health.broken());
    // Some of the sound came, and then it crashed.
    assert!(said(&format!("{SOUND}; kill -KILL $$"), &health).is_some());
    assert!(health.broken());
    said(SOUND, &health);
    assert_eq!(health.failures(), 0);
}

#[test]
fn a_program_that_hangs_is_let_go_when_its_message_is_stopped() {
    let (stopped, stop) = Stopped::by_hand();
    let health = Arc::default();
    let hangs = spoken("the shell", shell(&format!("{SOUND}; exec sleep 60")), &stopped, &health).unwrap();
    let since = Instant::now();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        stop();
    });
    assert_eq!(hangs.samples.count(), 3);
    assert!(since.elapsed() < Duration::from_secs(3), "{:?}", since.elapsed());
    assert_eq!(health.failures(), 0, "it may have been about to go on");
}

#[test]
fn a_program_that_hangs_is_stopped_after_a_while() {
    let health = Arc::default();
    let since = Instant::now();
    assert_eq!(said("exec sleep 60", &health), None);
    assert!((HANGS_AFTER..Duration::from_secs(30)).contains(&since.elapsed()), "{:?}", since.elapsed());
    assert_eq!(health.failures(), 1, "once for the message");
}

#[test]
fn a_program_that_reads_nothing_holds_nothing_up() {
    let mut child = shell("exec sleep 60");
    let since = Instant::now();
    assert!(hand(child.stdin.take().unwrap(), vec![b' '; 1024 * 1024]));
    assert!(since.elapsed() < Duration::from_secs(3));
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn a_list_is_waited_for_no_longer_than_it_may_take() {
    let listed = |script: &str, within| output(Command::new("sh").args(["-c", script]), within);
    let done = listed("echo one; echo two >&2; exit 4", Duration::from_secs(30)).unwrap();
    assert_eq!((done.status.code(), &done.stdout[..], &done.stderr[..]), (Some(4), &b"one\n"[..], &b"two\n"[..]));
    let since = Instant::now();
    assert!(listed("exec sleep 60", Duration::from_millis(200)).is_err());
    assert!(since.elapsed() < Duration::from_secs(3));
}
