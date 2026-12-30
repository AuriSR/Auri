//! `auri-inputd-bench`: the key helper on a test bench. NOT the helper.
//!
//! The same server and the same rules as `auri-inputd`, with two parts
//! replaced so that it can be run by anybody, on a machine whose keyboards
//! may not be touched:
//!
//! * it admits every client, and takes every session to be in front;
//! * it has no keyboard and no virtual keyboard: a test script plays both
//!   over a second socket (see `auri_inputd::bench` for its lines).
//!
//! It reads no key that anybody types and types nothing anywhere.

use auri_inputd::admission::Everyone;
use auri_inputd::bench::Bench;
use auri_inputd::cli;
use auri_inputd::core::Timing;
use auri_inputd::server::{Options, Server};
use auri_inputd::service::Notifier;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;
use tokio::signal::unix::{signal, SignalKind};
use tracing::{error, warn, Level};

const USAGE: &str = "\
auri-inputd-bench: Auri's key helper ON A TEST BENCH. This is not the helper:
it holds no keyboard and types nowhere. It serves every client that connects,
and a test script plays the keyboard and reads the virtual keyboard over the
bench socket. For tests only.

Options:
  --socket PATH       where clients connect (default: $AURI_INPUTD_SOCKET, else required)
  --bench PATH        where the test script connects (required)
  --settle-ms N       the time given to the desktop before the bench keyboard
                      is taken, in milliseconds (default: 1000, as the helper)
  --log-level LEVEL   error, warn, info (default), debug, trace
  --help              this text

The script writes lines and reads lines:
  key CODE 1|0|2      (in)  the key was pressed, released, repeated on the bench keyboard
  leds N              (in)  the lock lights: 1 Num, 2 Caps, 4 Scroll, added up
  turn AXIS N         (in)  a wheel or the volume was turned on the bench keyboard:
                            wheel, wheel-fine, side-wheel, side-wheel-fine, dial, volume
  out CODE 1|0        (out) the helper pressed, released the key on its virtual keyboard
  turn AXIS N         (out) the helper turned the axis on its virtual keyboard
  point X Y           (out) the helper put the pointer at this place, 0 to 65535 each
  button NAME 1|0     (out) it pressed, released the left, right or middle button
  wheel WHERE         (out) it turned the pointer's wheel up, down, left or right
  grabbed, ungrabbed  (out) the helper took the bench keyboard, gave it back;
                            also said to a script when it connects

Up to 8 scripts may be connected at once. Each reads every line written from
the moment it connects; the keys of all of them are one keyboard, and a key
that a script leaves down when it goes stays down until a script releases it.
A script that does not read is dropped.";

fn main() -> ExitCode {
    let mut socket: Option<PathBuf> = std::env::var_os(auri_inputd_proto::SOCKET_ENV).filter(|p| !p.is_empty()).map(Into::into);
    let mut bench: Option<PathBuf> = None;
    let mut timing = Timing::default();
    let mut level = Level::INFO;
    let options = cli::options(std::env::args().skip(1), &["--socket", "--bench", "--settle-ms", "--log-level"], &["--help"]);
    for (name, value) in options.unwrap_or_else(|why| usage_error(&why)) {
        match name.as_str() {
            "--socket" => socket = Some(value.into()),
            "--bench" => bench = Some(value.into()),
            "--settle-ms" => match value.parse() {
                Ok(millis) => timing.settle = Duration::from_millis(millis),
                Err(_) => usage_error("--settle-ms takes a number of milliseconds"),
            },
            "--log-level" => level = cli::level(&value).unwrap_or_else(|why| usage_error(&why)),
            _ => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
        }
    }
    // The bench never listens where the helper does: a client that finds it
    // there would take it for the helper.
    let Some(socket) = socket.filter(|path| path.as_path() != std::path::Path::new(auri_inputd_proto::SOCKET_PATH)) else {
        usage_error("--socket is needed, and it is not the helper's own");
    };
    let Some(bench) = bench else { usage_error("--bench is needed") };
    cli::log_to_stderr(level);
    warn!("this is the test bench, not the key helper: no keyboard is held, nothing is typed");
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(e) => {
            error!("cannot start: {e}");
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(async {
        let (mut terminate, mut interrupt) = match (signal(SignalKind::terminate()), signal(SignalKind::interrupt())) {
            (Ok(terminate), Ok(interrupt)) => (terminate, interrupt),
            (Err(e), _) | (_, Err(e)) => {
                error!("cannot wait for signals: {e}");
                return ExitCode::FAILURE;
            }
        };
        let devices = match Bench::bind(&bench) {
            Ok(devices) => devices,
            Err(e) => {
                error!("cannot listen at {}: {e}", bench.display());
                return ExitCode::FAILURE;
            }
        };
        let options = Options { timing, notifier: Notifier::silent(), pulse: None };
        let server = match Server::bind(&socket, devices, Everyone::default(), options) {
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
        let _ = std::fs::remove_file(&bench);
        ExitCode::SUCCESS
    })
}

fn usage_error(why: &str) -> ! {
    eprintln!("auri-inputd-bench: {why}\n\n{USAGE}");
    std::process::exit(2);
}
