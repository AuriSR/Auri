//! What the user hears when the keyboard is taken from Auri, and comes back.

use crate::support::page as support;
use support::*;

/// Tell Auri this of the keyboard, and let it speak.
async fn told(h: &Harness, news: &[fn() -> UserInput]) {
    for one in news {
        h.input.send(one()).unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_keyboard_lost_again_and_again_is_said_once_until_the_commands_were_back() {
    let h = start();
    let lost: fn() -> UserInput = || UserInput::KeyboardLost;
    told(&h, &[lost, lost, lost]).await;
    assert_eq!(h.said(), ["Auri lost the keyboard. Auri commands are off"]);
    told(&h, &[|| UserInput::KeyboardCaptured, lost]).await;
    assert_eq!(h.said()[1..], ["Auri commands are on", "Auri lost the keyboard. Auri commands are off"]);
}

#[tokio::test(start_paused = true)]
async fn who_took_the_keyboard_back_hears_how_the_commands_come_back() {
    let h = start();
    told(&h, &[|| UserInput::KeyboardReleased]).await;
    assert_eq!(h.last(), "Keyboard released. Auri commands are off until Auri is restarted");
    // In a Wayland session there is one way everywhere.
    let h = start_as(CoreConfig { announce_lifecycle: false, wayland: true, ..Default::default() });
    told(&h, &[|| UserInput::KeyboardReleased]).await;
    assert_eq!(h.last(), "Keyboard released. Auri commands are off. To switch them on again, press Alt+F2, type auri and press Enter");
}
