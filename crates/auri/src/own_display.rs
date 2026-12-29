//! An X server of a test's own, for the tests that need windows and a
//! pointer: never the user's. Needs `Xvfb`; without it such a test says so and
//! passes.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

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
        // The server names the display it took.
        let mut number = String::new();
        let read = server.stdout.take().map(|out| BufReader::new(out).read_line(&mut number));
        let name = format!(":{}", number.trim());
        let own = OwnDisplay { server, name };
        (matches!(read, Some(Ok(_))) && own.name.len() > 1).then_some(own)
    }
}

impl Drop for OwnDisplay {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}
