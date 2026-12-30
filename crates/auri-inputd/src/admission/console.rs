//! Which of the kernel's consoles is in front. The kernel says so the moment
//! the user switches, and the login manager a little later, when it has
//! looked itself. What is typed in between is typed on the other console.
//!
//! The kernel's file is one that has to be waited on in a way of its own
//! (`poll` for something urgent), which is done in a thread: it sleeps from
//! one switch to the next, and lives as long as the helper.

use rustix::event::{poll, PollFd, PollFlags};
use std::fs::File;
use std::io::{Read, Seek};
use tokio::sync::watch;
use tracing::warn;

/// Where the kernel says it: "tty2".
const ACTIVE: &str = "/sys/class/tty/tty0/active";

/// The number of the console in front, followed. Where the kernel has no
/// consoles nothing is ever known, and the login manager alone counts.
#[derive(Clone, Debug)]
pub(super) struct Console(watch::Receiver<Option<u32>>);

impl Console {
    /// Whether another console than `own` is in front. A session that is on
    /// none (0) is never elsewhere, as far as this can tell.
    pub(super) fn is_elsewhere(&mut self, own: u32) -> bool {
        own != 0 && self.0.borrow_and_update().is_some_and(|front| front != own)
    }

    /// Waits until another console is in front than when it was last asked.
    pub(super) async fn changed(&mut self) {
        if self.0.changed().await.is_err() {
            // Nobody watches any more: nothing changes either.
            std::future::pending::<()>().await;
        }
    }
}

/// Follows the console in front from now on.
pub(super) fn watch() -> Console {
    let (tell, console) = watch::channel(None);
    let Ok(mut file) = File::open(ACTIVE) else { return Console(console) };
    let followed = std::thread::Builder::new().name("console".into()).spawn(move || loop {
        // Read before it is waited on: the kernel tells of what changed
        // since the last time.
        let front = read(&mut file);
        tell.send_if_modified(|known| std::mem::replace(known, front) != front);
        if front.is_none() || poll(&mut [PollFd::new(&file, PollFlags::PRI | PollFlags::ERR)], None).is_err_and(|e| e != rustix::io::Errno::INTR) {
            warn!("the console in front is not followed any more: the login manager says when the session is not in front");
            tell.send_replace(None);
            return;
        }
    });
    if let Err(e) = followed {
        warn!("the console in front is not followed: {e}");
    }
    Console(console)
}

fn read(file: &mut File) -> Option<u32> {
    let mut text = String::new();
    file.rewind().ok()?;
    file.read_to_string(&mut text).ok()?;
    number_of(&text)
}

/// The number of a console, from its name.
fn number_of(name: &str) -> Option<u32> {
    name.trim().strip_prefix("tty")?.parse().ok()
}

#[cfg(test)]
impl Console {
    /// One that a test switches.
    pub(super) fn of_a_test(front: u32) -> (watch::Sender<Option<u32>>, Console) {
        let (tell, console) = watch::channel(Some(front));
        (tell, Console(console))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_number_of_a_console_is_read_from_its_name() {
        assert_eq!(number_of("tty2\n"), Some(2));
        assert_eq!(number_of("tty63"), Some(63));
        assert_eq!([number_of(""), number_of("ttyS0\n"), number_of("tty")], [None, None, None]);
    }

    #[test]
    fn a_session_is_elsewhere_only_when_another_console_is_known_to_be_in_front() {
        let (tell, mut console) = Console::of_a_test(3);
        assert!(console.is_elsewhere(2) && !console.is_elsewhere(3));
        assert!(!console.is_elsewhere(0), "a session on no console");
        tell.send_replace(None);
        assert!(!console.is_elsewhere(2), "nobody knows");
    }

    #[test]
    fn a_kernel_without_consoles_is_no_trouble() {
        // Whatever this machine has: nothing waits, and nothing is wrongly elsewhere.
        assert!(!watch().is_elsewhere(0));
    }
}
