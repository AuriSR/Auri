//! The `auri` program as a user or a script runs it, for what needs neither a
//! running Auri nor a display.
use std::process::{Command, Stdio};

fn auri() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_auri"));
    // Nothing of the user's session: no display, no runtime directory, and a
    // bus address nothing listens on, so that a mistake in the program under
    // test can never start a screen reader in the session of whoever runs the tests.
    c.env_clear();
    c.env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent/auri-test-bus");
    c.env("XDG_RUNTIME_DIR", "/nonexistent/auri-test-runtime");
    c
}

#[test]
fn options_written_before_a_subcommand_are_refused_not_dropped() {
    // `auri --no-keyboard run` used to start with key capture on: the option was lost.
    let out = auri().args(["--no-keyboard", "run"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--no-keyboard"), "{}", String::from_utf8_lossy(&out.stderr));
    let out = auri().args(["--automation", "control", "status"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn a_reader_that_goes_away_ends_the_command_quietly() {
    // `auri version | head -n 0`: the pipe is closed before anything is written.
    for _ in 0..20 {
        let mut child = auri().arg("version").stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        drop(child.stdout.take());
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
        assert!(!String::from_utf8_lossy(&out.stderr).contains("panicked"), "{}", String::from_utf8_lossy(&out.stderr));
    }
}
