//! What a terminal does not say because the user asked it not to: silence
//! until the prompt, and quiet regions.
use crate::support::terminal;
use terminal::*;

/// A command that is running: it takes whole lines.
fn command(name: &str) -> Front {
    Front { name: name.into(), shell: false, raw: false, echo: true }
}

const QUIET: &str = "terminal.quiet-until-prompt";

/// A terminal in which "make" runs and has written a line.
async fn making() -> Harness {
    let mut h = start(80, 12).await;
    h.key(KeyCause::Paste);
    h.draws(b"make", shell()).await;
    h.key(KeyCause::Enter);
    h.draws(b"\r\nfirst part\r\n", command("make")).await;
    assert_eq!(h.said().last().map(String::as_str), Some("first part"));
    h
}

/// What is said while the program in front writes `bytes`, and a moment after.
async fn hears(h: &mut Harness, bytes: &[u8], front: Front) -> String {
    let before = h.said().len();
    h.draws(bytes, front).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    h.said()[before..].join(" | ")
}

#[tokio::test(start_paused = true)]
async fn the_rest_of_an_output_is_silent_and_its_end_is_said() {
    let mut h = making().await;
    assert_eq!(h.command(QUIET, 1).await, "Quiet until the prompt");
    assert_eq!(hears(&mut h, b"second part\r\nthird part\r\n", command("make")).await, "");
    assert_eq!(hears(&mut h, b"[#####-----] 50%", command("make")).await, "");
    assert_eq!(hears(&mut h, b"\r\x1b[Kall done\r\n\r\n$ ", shell()).await, "all done $");
    // It is over: the next command is heard.
    h.key(KeyCause::Enter);
    assert_eq!(hears(&mut h, b"ls\r\nfiles\r\n$ ", shell()).await, "ls files $");
}

#[tokio::test(start_paused = true)]
async fn pressed_again_it_is_over_at_once() {
    let mut h = making().await;
    h.command(QUIET, 1).await;
    assert_eq!(h.command(QUIET, 1).await, "No longer quiet");
    assert_eq!(hears(&mut h, b"second part\r\n", command("make")).await, "second part");
}

#[tokio::test(start_paused = true)]
async fn what_is_asked_is_said() {
    let mut h = making().await;
    h.command(QUIET, 1).await;
    assert_eq!(hears(&mut h, b"packages (3)\r\nProceed? [Y/n] ", command("pacman")).await, "Proceed? [Y/n]");
    assert_eq!(hears(&mut h, b"y\r\ngoing on\r\n", command("pacman")).await, "y going on");
    // A password: the terminal shows nothing of what is typed.
    h.command(QUIET, 1).await;
    let secret = Front { echo: false, ..command("login") };
    assert_eq!(hears(&mut h, b"working\r\nSecret for tester ", secret).await, "Secret for tester");
    // A line that ends as a question does, once it stands.
    h.command(QUIET, 1).await;
    assert_eq!(hears(&mut h, b"\r\nworking\r\nYour name: ", command("setup")).await, "Your name:");
}

#[tokio::test(start_paused = true)]
async fn set_at_the_prompt_the_next_command_is_silent_and_typing_is_not() {
    let mut h = start(80, 12).await;
    assert_eq!(h.command(QUIET, 1).await, "Quiet until the prompt");
    h.key(KeyCause::Typing);
    assert_eq!(hears(&mut h, b"m", shell()).await, "m");
    h.key(KeyCause::Enter);
    // The shell is still in front for a moment, its line as it was.
    assert_eq!(hears(&mut h, b"", shell()).await, "");
    assert_eq!(hears(&mut h, b"\r\none\r\ntwo\r\n", command("m")).await, "");
    assert_eq!(hears(&mut h, b"three\r\n$ ", shell()).await, "three $");
}

#[tokio::test(start_paused = true)]
async fn the_prompt_of_another_computer_is_told_by_its_shape() {
    let mut h = making().await;
    h.command(QUIET, 1).await;
    let ssh = Front { raw: true, echo: false, ..command("ssh") };
    assert_eq!(hears(&mut h, b"loading 50%\r\n", ssh.clone()).await, "");
    assert_eq!(hears(&mut h, b"loaded\r\ntester@server:~$ ", ssh).await, "loaded tester@server:~$");
}

#[tokio::test(start_paused = true)]
async fn outside_a_terminal_that_is_said() {
    let h = start(80, 12).await;
    h.focus(20).await;
    for id in [QUIET, "terminal.quiet-region", "terminal.read-region"] {
        assert_eq!(h.command(id, 1).await, "Not in a terminal");
    }
}

#[tokio::test(start_paused = true)]
async fn a_quiet_region_changes_without_a_word_and_is_read_by_a_key() {
    let mut h = start(80, 12).await;
    h.key(KeyCause::Enter);
    h.draws(b"clock\r\n\r\n12:00 cpu low\r\nlast\r\n", command("clock")).await;
    assert_eq!(h.command("terminal.read-region", 1).await, "No quiet region");
    // The Auri Cursor on the line of the clock.
    h.command("review.end", 1).await;
    while h.command("review.previous-line", 1).await != "12:00 cpu low" {}
    let said = h.command("terminal.quiet-region", 1).await;
    assert!(said.starts_with("Quiet region, line "), "{said}");
    tokio::time::sleep(Duration::from_secs(6)).await;
    h.key(KeyCause::Enter);
    // It is written over, and longer; another line with it.
    assert_eq!(hears(&mut h, b"\x1b[s\x1b[2A12:01 cpu rather high\x1b[u", command("clock")).await, "");
    assert_eq!(hears(&mut h, b"\x1b[s\x1b[2A12:02 cpu high       \x1b[uheard\r\n", command("clock")).await, "heard");
    assert_eq!(h.command("terminal.read-region", 1).await, "12:02 cpu high");
    h.command("review.home", 1).await;
    while h.command("review.next-line", 1).await != "12:02 cpu high" {}
    let said = h.command("terminal.quiet-region", 1).await;
    assert!(said.starts_with("No longer quiet, line "), "{said}");
    assert_eq!(h.command("terminal.read-region", 1).await, "No quiet region");
}

#[tokio::test(start_paused = true)]
async fn a_region_goes_from_the_marked_line_to_the_auri_cursor() {
    let mut h = start(80, 12).await;
    h.key(KeyCause::Enter);
    h.draws(b"x\r\none\r\ntwo\r\nthree\r\n$ ", shell()).await;
    while h.command("review.previous-line", 1).await != "one" {}
    h.command("review.mark-start", 1).await;
    h.command("review.next-line", 1).await;
    h.command("review.next-line", 1).await;
    assert_eq!(h.command("terminal.quiet-region", 1).await, "Quiet region, lines 3 to 5");
    assert_eq!(h.command("terminal.read-region", 1).await, "one two three");
    assert_eq!(h.command("review.move-to-mark", 1).await, "No start marker set");
}

#[tokio::test(start_paused = true)]
async fn lines_a_command_goes_on_writing_are_said_after_any_command_of_auri() {
    let mut h = making().await;
    h.command("terminal.read-region", 1).await;
    assert_eq!(hears(&mut h, b"second part\r\n", command("make")).await, "second part");
}

#[tokio::test(start_paused = true)]
async fn an_empty_line_at_the_prompt_runs_nothing_and_the_silence_waits() {
    let mut h = start(80, 12).await;
    h.key(KeyCause::Enter);
    h.draws(b"x\r\n$ ", shell()).await;
    h.command(QUIET, 1).await;
    h.key(KeyCause::Enter);
    hears(&mut h, b"\r\n$ ", shell()).await;
    h.key(KeyCause::Typing);
    h.draws(b"m", shell()).await;
    h.key(KeyCause::Enter);
    assert_eq!(hears(&mut h, b"\r\none\r\n", command("m")).await, "");
    assert_eq!(hears(&mut h, b"two\r\n$ ", shell()).await, "two $");
}

#[tokio::test(start_paused = true)]
async fn what_a_command_said_it_was_doing_is_not_said_after_its_end() {
    let mut h = making().await;
    h.command(QUIET, 1).await;
    h.draws("⠋ Fetching index".as_bytes(), command("make")).await;
    h.draws("\r⠙ Fetching packages".as_bytes(), command("make")).await;
    assert_eq!(hears(&mut h, b"\r\x1b[KFetched\r\n$ ", shell()).await, "Fetched $");
}

#[tokio::test(start_paused = true)]
async fn lines_of_a_command_another_program_runs_are_said_after_a_command_of_auri() {
    let mut h = start(80, 12).await;
    h.key(KeyCause::Enter);
    // sudo gives the command a terminal of its own, and takes single keys itself.
    h.draws(b"\r\nfirst part\r\n", program("sudo")).await;
    h.command("terminal.read-region", 1).await;
    assert_eq!(hears(&mut h, b"second part\r\n", program("sudo")).await, "second part");
}

#[tokio::test(start_paused = true)]
async fn a_mark_set_for_something_else_stays_when_a_region_is_removed() {
    let mut h = start(80, 12).await;
    h.key(KeyCause::Enter);
    h.draws(b"x\r\none\r\ntwo\r\n$ ", shell()).await;
    while h.command("review.previous-line", 1).await != "one" {}
    h.command("terminal.quiet-region", 1).await;
    h.command("review.mark-start", 1).await;
    h.command("terminal.quiet-region", 1).await;
    assert_ne!(h.command("review.move-to-mark", 1).await, "No start marker set");
}

#[tokio::test(start_paused = true)]
async fn the_silence_ends_though_the_command_was_typed_faster_than_it_was_seen() {
    let mut h = start(80, 12).await;
    h.key(KeyCause::Enter);
    h.draws(b"x\r\n$ ", shell()).await;
    h.command(QUIET, 1).await;
    h.key(KeyCause::Typing);
    h.key(KeyCause::Enter);
    assert_eq!(hears(&mut h, b"make", shell()).await, "");
    assert_eq!(hears(&mut h, b"\r\none\r\n", command("make")).await, "");
    assert_eq!(hears(&mut h, b"two\r\n$ ", shell()).await, "two $");
}

#[tokio::test(start_paused = true)]
async fn the_caret_on_another_computer_has_longer_to_move() {
    let mut h = start(80, 12).await;
    h.key(KeyCause::Enter);
    let left = KeyCause::Move { unit: auri_core::MoveUnit::Character, select: false };
    // What is said when the answer to Left comes 200 ms after the key.
    let late = async |h: &mut Harness, front: Front| {
        h.draws(b"\r\ntester@server:~$ abc", front.clone()).await;
        tokio::time::sleep(Duration::from_millis(1500)).await;
        let before = h.said().len();
        h.key(left);
        tokio::time::sleep(Duration::from_millis(200)).await;
        h.draws(b"\x08", front).await;
        tokio::time::sleep(Duration::from_millis(600)).await;
        h.said()[before..].join(" | ")
    };
    assert_eq!(late(&mut h, program("ssh")).await, "c");
    // Here a caret that did not move by then stays: what is at it is said.
    assert_eq!(late(&mut h, shell()).await, "blank | c");
}

#[tokio::test(start_paused = true)]
async fn silence_from_the_prompt_of_another_computer_is_of_the_next_command() {
    let mut h = start(80, 12).await;
    h.key(KeyCause::Enter);
    h.draws(b"ssh server\r\ntester@server:~$ ", program("ssh")).await;
    h.command(QUIET, 1).await;
    h.key(KeyCause::Typing);
    h.draws(b"ls", program("ssh")).await;
    h.key(KeyCause::Enter);
    assert_eq!(hears(&mut h, b"\r\none\r\n", program("ssh")).await, "");
    assert_eq!(hears(&mut h, b"two\r\ntester@server:~$ ", program("ssh")).await, "two tester@server:~$");
}
