//! An X server of a test's own, for the tests that need windows and a
//! pointer: never the user's. Needs `Xvfb`; without it such a test says so and
//! passes.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::time::Duration;

/// How long the server may take to start.
const STARTED: Duration = Duration::from_secs(20);

pub(crate) struct OwnDisplay {
    server: Child,
    pub(crate) name: String,
}

impl OwnDisplay {
    pub(crate) fn start() -> Option<OwnDisplay> {
        let mut command = Command::new("Xvfb");
        command.args(["-displayfd", "1", "-nolisten", "tcp", "-screen", "0", "640x480x24"]);
        let Ok(mut server) = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
            eprintln!("no Xvfb: not tested");
            return None;
        };
        let out = server.stdout.take();
        // Ended from here on, whatever happens.
        let mut own = OwnDisplay { server, name: String::new() };
        // The server names the display it took. The thread that waits for it ends with the server.
        let (tell, told) = channel();
        std::thread::spawn(move || {
            let mut number = String::new();
            let read = out.map(|out| BufReader::new(out).read_line(&mut number));
            let _ = tell.send(matches!(read, Some(Ok(_))).then_some(number));
        });
        let number = told.recv_timeout(STARTED).expect("Xvfb names its display in time")?;
        own.name = format!(":{}", number.trim());
        (own.name.len() > 1).then_some(own)
    }
}

impl Drop for OwnDisplay {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}
