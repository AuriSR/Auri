//! `auri-inputd`, Auri's key helper (docs/developer/keyboard-input.md).
//!
//! A small system service that is not root. In a session where nothing
//! else lets a screen reader see or take keys, it takes the keyboards of
//! the seat for the one client the system admits, asks that client about
//! every key that is pressed, and types what is not the client's on a
//! virtual keyboard of its own. What it speaks is in `auri-inputd-proto`;
//! what it does is in the library of this crate.
//!
//! It needs to read the input devices (the `input` group) and to write
//! `/dev/uinput`, and nothing else: no network, no files, no other user's
//! rights. It keeps nothing that is typed, and no log of it names a key.

use auri_inputd::admission::Login;
use auri_inputd::cli;
use auri_inputd::core::Timing;
use auri_inputd::devices::Seat;
use auri_inputd::server::{Options, Server};
use auri_inputd::service::{Notifier, Pulse, STALL_LIMIT};
use std::path::PathBuf;
use std::process::ExitCode;
use tokio::signal::unix::{signal, SignalKind};
use tracing::{error, Level};

const USAGE: &str = "\
auri-inputd: Auri's key helper. Takes the keyboards of the seat for Auri in a
session where nothing else can, and types the keys that are not Auri's on a
virtual keyboard. Run by the service manager, as a user of its own: never as root.

Options:
  --socket PATH       where to listen (default: /run/auri-inputd/socket, or $AURI_INPUTD_SOCKET)
  --log-level LEVEL   error, warn, info (default), debug, trace
  --help              this text
  --version           the version";

/// The exit status of a helper whose loop stood still while it held the
/// keyboards (the "internal software error" of `sysexits.h`).
const EXIT_STALLED: i32 = 70;
/// The exit status of a helper that ran into a fault of its own.
const EXIT_FAULT: i32 = 101;

fn main() -> ExitCode {
    let mut socket: PathBuf = auri_inputd_proto::socket_path();
    let mut level = Level::INFO;
    let options = cli::options(std::env::args().skip(1), &["--socket", "--log-level"], &["--help", "--version"]);
    for (name, value) in options.unwrap_or_else(|why| usage_error(&why)) {
        match name.as_str() {
            "--socket" => socket = value.into(),
            "--log-level" => level = cli::level(&value).unwrap_or_else(|why| usage_error(&why)),
            "--version" => {
                println!("auri-inputd {} (protocol {})", env!("CARGO_PKG_VERSION"), auri_inputd_proto::PROTOCOL_VERSION);
                return ExitCode::SUCCESS;
            }
            _ => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
        }
    }
    cli::log_to_stderr(level);
    if cli::runs_as_root() {
        error!("the key helper does not run as root: give it a user of its own, in the group that may read the input devices");
        return ExitCode::FAILURE;
    }
    // A fault anywhere ends the process, and with the process the kernel
    // takes the keyboards back: a helper that limps on with a dead task
    // could hold them and do nothing with them. Only the place of the fault
    // is said: its message could, one day, hold something that was typed.
    std::panic::set_hook(Box::new(|fault| {
        let place = fault.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        eprintln!("auri-inputd: a fault at {place}: stopping");
        std::process::exit(EXIT_FAULT);
    }));
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(e) => {
            error!("cannot start: {e}");
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(serve(socket))
}

async fn serve(socket: PathBuf) -> ExitCode {
    let pulse = Pulse::new();
    let watched = pulse.watch(STALL_LIMIT, || {
        // The loop may stand still in the middle of a line of the log, with
        // the log locked: saying why the process ends is left to a thread
        // that may be left behind, so that it cannot keep it from ending.
        std::thread::spawn(|| eprintln!("auri-inputd: the loop stood still while keyboards were held: ending, so that the kernel gives them back"));
        std::thread::sleep(std::time::Duration::from_millis(50));
        std::process::exit(EXIT_STALLED);
    });
    if let Err(e) = watched {
        error!("cannot watch the loop: {e}");
        return ExitCode::FAILURE;
    }
    let (mut terminate, mut interrupt) = match (signal(SignalKind::terminate()), signal(SignalKind::interrupt())) {
        (Ok(terminate), Ok(interrupt)) => (terminate, interrupt),
        (Err(e), _) | (_, Err(e)) => {
            error!("cannot wait for signals: {e}");
            return ExitCode::FAILURE;
        }
    };
    let options = Options { timing: Timing::default(), notifier: Notifier::from_env(), pulse: Some(pulse) };
    let server = match Server::bind(&socket, Seat::new(), Login::new(), options) {
        Ok(server) => server,
        Err(e) => {
            error!("cannot listen at {}: {e}", socket.display());
            return ExitCode::FAILURE;
        }
    };
    server
        .run(async {
            tokio::select! {
                _ = terminate.recv() => {}
                _ = interrupt.recv() => {}
            }
        })
        .await;
    ExitCode::SUCCESS
}

fn usage_error(why: &str) -> ! {
    eprintln!("auri-inputd: {why}\n\n{USAGE}");
    std::process::exit(2);
}
