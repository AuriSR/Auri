//! The bench itself: its scripts and its lines.

use super::*;
use crate::axes::Axis;
use auri_inputd_proto::{Button, Direction};
use std::path::PathBuf;
use std::time::Duration;
use tokio::io::Lines;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};

const PATIENCE: Duration = Duration::from_secs(10);

/// A bench on a socket of its own, with the keyboard watched.
struct Rig {
    bench: Bench,
    path: PathBuf,
}

impl Rig {
    fn new(name: &str) -> Rig {
        let path = std::env::temp_dir().join(format!("aib-{}-{name}", std::process::id()));
        let mut bench = Bench::bind(&path).unwrap();
        bench.watch();
        bench.make_virtual().unwrap();
        Rig { bench, path }
    }

    /// A script that has connected, and not yet read anything.
    async fn script(&self) -> (Lines<BufReader<OwnedReadHalf>>, OwnedWriteHalf) {
        let (read, write) = UnixStream::connect(&self.path).await.unwrap().into_split();
        (BufReader::new(read).lines(), write)
    }

    /// The next key that the bench says was typed on its keyboard.
    async fn key(&mut self) -> (u16, KeyValue) {
        let next = async {
            loop {
                if let DeviceEvent::Key { code, value, .. } = std::future::poll_fn(|cx| self.bench.poll_event(cx)).await {
                    return (code, value);
                }
            }
        };
        tokio::time::timeout(PATIENCE, next).await.expect("a key is typed")
    }

    fn connected(&self) -> usize {
        self.bench.scripts.lock().unwrap().connected.len()
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

async fn line(script: &mut Lines<BufReader<OwnedReadHalf>>) -> Option<String> {
    tokio::time::timeout(PATIENCE, script.next_line()).await.expect("a line, or the end").unwrap_or(None)
}

#[tokio::test]
async fn every_script_reads_everything_and_the_keys_of_all_are_one_keyboard() {
    let mut rig = Rig::new("many");
    let (mut reader, _reader_writes) = rig.script().await;
    assert_eq!(line(&mut reader).await.as_deref(), Some("ungrabbed"));
    // A second script comes, presses a key and goes, without reading.
    let (_, mut writer) = rig.script().await;
    writer.write_all(b"key 30 1\n").await.unwrap();
    drop(writer);
    assert_eq!(rig.key().await, (30, KeyValue::Press));
    // The key it left down is down: the keyboard cannot be taken.
    let keyboard = rig.bench.id;
    assert_eq!(rig.bench.grab(keyboard), GrabOutcome::KeysDown);
    // A third releases it, and presses another; the reader types too:
    // all of it is one keyboard, in the order it arrives.
    let (mut third, mut third_writes) = rig.script().await;
    assert_eq!(line(&mut third).await.as_deref(), Some("ungrabbed"));
    third_writes.write_all(b"key 30 0\n").await.unwrap();
    assert_eq!(rig.key().await, (30, KeyValue::Release));
    assert_eq!(rig.bench.grab(keyboard), GrabOutcome::Grabbed);
    // What the bench writes, every script reads.
    rig.bench.write_key(30, true).unwrap();
    rig.bench.write_key(30, false).unwrap();
    for script in [&mut reader, &mut third] {
        for expected in ["grabbed", "out 30 1", "out 30 0"] {
            assert_eq!(line(script).await.as_deref(), Some(expected));
        }
    }
    // A script that comes now is told where things stand, and reads on
    // from there. One that goes changes nothing for the others.
    let (mut late, _late_writes) = rig.script().await;
    assert_eq!(line(&mut late).await.as_deref(), Some("grabbed"));
    drop((third, third_writes));
    rig.bench.write_key(31, true).unwrap();
    rig.bench.ungrab(keyboard);
    for script in [&mut reader, &mut late] {
        assert_eq!(line(script).await.as_deref(), Some("out 31 1"));
        assert_eq!(line(script).await.as_deref(), Some("ungrabbed"));
    }
}

#[tokio::test]
async fn only_so_many_scripts_are_served_at_once() {
    let rig = Rig::new("bound");
    let mut scripts = Vec::new();
    for _ in 0..MAX_SCRIPTS {
        let mut script = rig.script().await;
        assert_eq!(line(&mut script.0).await.as_deref(), Some("ungrabbed"));
        scripts.push(script);
    }
    let (mut one_more, _writes) = rig.script().await;
    assert_eq!(line(&mut one_more).await, None, "turned away: the connection is closed");
    // One goes, and there is room again (once the bench has seen it go).
    scripts.pop();
    let begun = std::time::Instant::now();
    loop {
        let (mut next, _writes) = rig.script().await;
        match line(&mut next).await.as_deref() {
            Some("ungrabbed") => break,
            None if begun.elapsed() < PATIENCE => tokio::time::sleep(Duration::from_millis(5)).await,
            other => panic!("{other:?}"),
        }
    }
}

#[tokio::test]
async fn a_script_that_does_not_read_is_dropped_and_holds_nobody_up() {
    let mut rig = Rig::new("deaf");
    let (mut reader, _reader_writes) = rig.script().await;
    let (mut deaf, _deaf_writes) = rig.script().await;
    assert_eq!(line(&mut reader).await.as_deref(), Some("ungrabbed"));
    // Lines without end. The reader reads them all, the other none:
    // its socket fills, then the queue kept for it, and it is dropped.
    let mut written = 0u32;
    while rig.connected() == 2 {
        assert!(written < 2_000_000, "the script that does not read is dropped in the end");
        for _ in 0..100 {
            rig.bench.write_key(30, written.is_multiple_of(2)).unwrap();
            written += 1;
        }
        for nth in written - 100..written {
            assert_eq!(line(&mut reader).await, Some(format!("out 30 {}", u8::from(nth.is_multiple_of(2)))), "the reader misses no line");
        }
    }
    assert_eq!(rig.connected(), 1, "the reader is still served");
    // What the dropped script gets when it reads at last: some of the
    // lines, and then the end of its connection.
    let mut got = 0;
    while line(&mut deaf).await.is_some() {
        got += 1;
    }
    assert!(got > 0 && got < written, "{got} of {written}");
}

#[test]
fn the_lines_of_a_script_are_read_and_what_is_no_line_is_not() {
    assert_eq!(parse("key 30 1"), Some(Said::Key(30, KeyValue::Press)));
    assert_eq!(parse("  key   42   0  "), Some(Said::Key(42, KeyValue::Release)));
    assert_eq!(parse("key 30 2"), Some(Said::Key(30, KeyValue::Repeat)));
    assert_eq!(parse("leds 5"), Some(Said::Leds(5)));
    assert_eq!(parse("turn wheel -2"), Some(Said::Turn(Turn { axis: Axis::Wheel, value: -2 })));
    assert_eq!(parse("turn volume 500"), Some(Said::Turn(Turn { axis: Axis::Volume, value: 500 })));
    for wrong in [
        "",
        "key",
        "key 30",
        "key 30 3",
        "key a 1",
        "key 30 1 1",
        "key 70000 1",
        "leds",
        "leds 8",
        "leds 1 2",
        "out 30 1",
        "grabbed",
        "turn",
        "turn wheel",
        "turn wheel up",
        "turn knob 1",
    ] {
        assert_eq!(parse(wrong), None, "{wrong:?}");
    }
}

#[tokio::test]
async fn what_is_done_with_the_pointer_and_the_wheels_is_written_as_lines() {
    let mut rig = Rig::new("pointer");
    let (mut reader, _reader_writes) = rig.script().await;
    assert_eq!(line(&mut reader).await.as_deref(), Some("ungrabbed"));
    assert!(rig.bench.point(Point::MoveTo { x: 1, y: 2 }).is_err(), "there is no pointing device before it is made");
    rig.bench.make_pointer().unwrap();
    rig.bench.point(Point::MoveTo { x: 1, y: 65535 }).unwrap();
    rig.bench.point(Point::Button { button: Button::Middle, pressed: true }).unwrap();
    rig.bench.point(Point::Wheel { direction: Direction::Left }).unwrap();
    rig.bench.turn(&[Turn { axis: Axis::SideWheel, value: 1 }, Turn { axis: Axis::Volume, value: 9 }]).unwrap();
    for expected in ["point 1 65535", "button middle 1", "wheel left", "turn side-wheel 1", "turn volume 9"] {
        assert_eq!(line(&mut reader).await.as_deref(), Some(expected));
    }
}
