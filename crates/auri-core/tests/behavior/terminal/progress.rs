//! Lines a command writes over and over in a terminal: bars, percentages,
//! marks that turn, and what is said beside them.
use crate::support::terminal;
use terminal::*;

/// A command that is running: it takes whole lines.
fn command(name: &str) -> Front {
    Front { name: name.into(), shell: false, raw: false, echo: true }
}

/// The shell ran a command; what was said of each thing it wrote.
async fn wrote(output: ProgressOutput, name: &str, pieces: &[&str]) -> Vec<String> {
    let mut h = start_with(80, 12, CoreConfig { announce_lifecycle: false, progress_bars: output, ..Default::default() }).await;
    h.key(KeyCause::Paste);
    h.draws(name.as_bytes(), shell()).await;
    h.key(KeyCause::Enter);
    let mut said = Vec::new();
    for piece in pieces {
        let before = h.heard().len();
        let front = if piece.ends_with("$ ") { shell() } else { command(name) };
        h.draws(piece.as_bytes(), front).await;
        said.push(h.heard()[before..].join(" | "));
    }
    said
}

#[tokio::test(start_paused = true)]
async fn a_bar_is_reported_as_the_setting_says_and_its_scraps_are_not_said() {
    let bar = ["\r\n[###-------] 30%", "\r[#####-----] 50%", "\r[##########] 100%", "\r\ndone\r\n$ "];
    let said = wrote(ProgressOutput::Speak, "copy", &bar).await;
    assert_eq!(said, ["30 percent", "", "100 percent", "done $"]);
    let said = wrote(ProgressOutput::Beep, "copy", &bar).await;
    assert_eq!(said, ["beep", "beep", "beep", "done $"]);
    let said = wrote(ProgressOutput::Off, "copy", &bar).await;
    assert_eq!(said, ["", "", "", "done $"]);
}

#[tokio::test(start_paused = true)]
async fn what_is_written_above_a_bar_is_said() {
    let said = wrote(
        ProgressOutput::Speak,
        "cargo",
        &[
            "\r\n   Compiling one v1.0\r\n    Building [=>        ] 2/10: one",
            "\r\x1b[K   Compiling two v2.0\r\n    Building [==>       ] 3/10: two",
            "\r\x1b[K    Finished in 3s\r\n$ ",
        ],
    )
    .await;
    assert_eq!(said, ["   Compiling one v1.0 | Building, 20 percent", "   Compiling two v2.0", "    Finished in 3s $"]);
}

#[tokio::test(start_paused = true)]
async fn a_mark_that_turns_is_silent_and_a_line_with_other_words_is_said_once_it_stands() {
    let mut h = start(80, 12).await;
    h.key(KeyCause::Enter);
    h.draws("get\r\n⠙ Fetching index".as_bytes(), command("get")).await;
    let before = h.said().len();
    for mark in ["⠹", "⠸", "⠼"] {
        h.draws(format!("\r{mark} Fetching index").as_bytes(), command("get")).await;
    }
    assert_eq!(h.said().len(), before);
    h.draws("\r\x1b[K⠙ Fetching one".as_bytes(), command("get")).await;
    h.draws("\r\x1b[K⠙ Fetching two".as_bytes(), command("get")).await;
    assert_eq!(h.said().len(), before);
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert_eq!(h.said()[before..], ["Fetching two"]);
}

#[tokio::test(start_paused = true)]
async fn what_the_user_types_at_the_prompt_is_no_progress() {
    let mut h = start(80, 12).await;
    h.key(KeyCause::Typing);
    h.draws(b"5", shell()).await;
    h.key(KeyCause::Typing);
    h.draws(b"%", shell()).await;
    let said = h.said();
    assert!(said.ends_with(&["5".to_string(), "percent".to_string()]), "{said:?}");
}

#[tokio::test(start_paused = true)]
async fn a_line_that_was_written_over_before_it_stood_is_not_said_later() {
    let mut h = start(80, 12).await;
    h.key(KeyCause::Enter);
    h.draws("\r\n⠋ Fetching index".as_bytes(), command("make")).await;
    h.draws("\r⠙ Fetching packages".as_bytes(), command("make")).await;
    let before = h.said().len();
    h.draws(b"\r\x1b[KFetched\r\n$ ", shell()).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(h.said()[before..], ["Fetched $"]);
}

#[tokio::test(start_paused = true)]
async fn with_dynamic_content_off_no_bar_is_reported() {
    let off = CoreConfig { announce_lifecycle: false, dynamic_content: false, progress_bars: ProgressOutput::Both, ..Default::default() };
    let mut h = start_with(80, 12, off).await;
    h.key(KeyCause::Enter);
    let before = h.heard().len();
    h.draws(b"\r\n[##--------] 20%", command("make")).await;
    h.draws(b"\r[#####-----] 50%", command("make")).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(h.heard()[before..].join(" | "), "");
}
