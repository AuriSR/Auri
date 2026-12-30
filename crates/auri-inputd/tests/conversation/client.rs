//! Auri's own client, `auri_input::helper`, against the helper on the bench.

use super::support::{Helper, Script};
use auri_input::helper::{Button, Direction, HelperBackend, HelperConfig, PointerAct, PointerRefused, XkbNames};
use auri_input::{AuriKey, Gesture, InputEvent, Keymap};
use std::time::{Duration, Instant};

const INSERT: u16 = 110;
const T: u16 = 20;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn auri_has_its_keys_and_its_pointer_from_the_helper() {
    let helper = Helper::start().await;
    let mut script = Script::connect(&helper).await;
    let mut keymap = Keymap::empty();
    keymap.bind(Gesture::parse("auri+t").unwrap(), "read.window-title");
    let config = HelperConfig {
        socket: Some(helper.socket()),
        auri_keys: vec![AuriKey::Insert],
        keymap,
        layers: Vec::new(),
        double_press: Duration::from_millis(400),
        layout: XkbNames { layout: "us".into(), ..XkbNames::default() },
    };
    let (tell, told) = std::sync::mpsc::channel();
    let started = tokio::task::spawn_blocking(move || {
        HelperBackend::start(config, move |event| {
            if let InputEvent::Command { id, .. } = event {
                let _ = tell.send(id);
            }
        })
    });
    let backend = started.await.unwrap().expect("the helper serves Auri");
    script.reads(&["grabbed"]).await;
    // The desktop needs a moment to take up the pointing device; until then nothing is done.
    let pointer = backend.pointer().expect("the helper has a pointer");
    let act = async |act: PointerAct| {
        let pointer = pointer.clone();
        tokio::task::spawn_blocking(move || pointer.act(act)).await.unwrap()
    };
    let until = Instant::now() + Duration::from_secs(5);
    while act(PointerAct::MoveTo { x: 300, y: 65535 }).await == Err(PointerRefused::NotReady) {
        assert!(Instant::now() < until, "the pointing device is taken up");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(act(PointerAct::Click(Button::Right)).await, Ok(()));
    assert_eq!(act(PointerAct::Wheel(Direction::Left)).await, Ok(()));
    // One that is up already is let go of, and the desktop hears nothing of it.
    assert_eq!(act(PointerAct::Release(Button::Middle)).await, Ok(()));
    script.reads(&["point 300 65535", "button right 1", "button right 0", "wheel left"]).await;
    // The keys work beside it, and a key of Auri's goes nowhere else.
    for (code, value) in [(INSERT, 1), (T, 1), (T, 0), (INSERT, 0)] {
        script.key(code, value).await;
    }
    let command = tokio::task::spawn_blocking(move || told.recv_timeout(Duration::from_secs(5))).await.unwrap();
    assert_eq!(command.as_deref(), Ok("read.window-title"));
    // A button that is held is let go of with the keyboards.
    assert_eq!(act(PointerAct::Press(Button::Left)).await, Ok(()));
    tokio::task::spawn_blocking(move || backend.stop()).await.unwrap();
    script.reads(&["button left 1", "button left 0"]).await;
}
