//! A new Auri takes the place of the one running, as a new NVDA does
//! (`terminateRunningNVDA`), so that an Auri that hangs is replaced by
//! starting Auri again: the one running is asked to end (SIGTERM, where
//! NVDA posts WM_QUIT), and is killed when it has not ended within four
//! seconds.
//!
//! Only the process that owns Auri's name on the session bus, and runs as
//! this user, is ever signalled. The signals go through a pidfd, and the
//! owner is asked for again once the pidfd is open, so that a process ID
//! reused since cannot carry them to another process.

use rustix::event::{poll, PollFd, PollFlags, Timespec};
use rustix::io::Errno;
use rustix::process::{pidfd_open, pidfd_send_signal, Pid, PidfdFlags, Signal};
use std::os::fd::OwnedFd;
use std::time::{Duration, Instant};
use zbus::fdo::DBusProxy;
use zbus::names::BusName;
use zbus::Connection;

/// How long the one running has to end (NVDA's four seconds).
pub const QUIT: Duration = Duration::from_secs(4);
/// How long a process killed has to be gone (NVDA's two seconds).
pub const KILL: Duration = Duration::from_secs(2);

/// How the one running ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Ended {
    /// It was asked to, and did.
    Asked,
    /// It did not end when asked, and was killed.
    Killed,
    /// It had ended already.
    Gone,
}

/// End the Auri that owns `name` on the bus of `conn`.
pub async fn end_running(conn: &Connection, name: &str) -> Result<Ended, String> {
    let proxy = DBusProxy::new(conn).await.map_err(|e| e.to_string())?;
    let owner = BusName::try_from(name).map_err(|e| e.to_string())?;
    // An owner gone while it is looked up has ended already: its name is free.
    let pid = match proxy.get_connection_unix_process_id(owner.clone()).await {
        Ok(pid) => pid,
        Err(zbus::fdo::Error::NameHasNoOwner(_)) => return Ok(Ended::Gone),
        Err(e) => return Err(e.to_string()),
    };
    let user = match proxy.get_connection_unix_user(owner.clone()).await {
        Ok(user) => user,
        Err(zbus::fdo::Error::NameHasNoOwner(_)) => return Ok(Ended::Gone),
        Err(e) => return Err(e.to_string()),
    };
    if user != rustix::process::getuid().as_raw() {
        return Err(format!("it runs as user {user}"));
    }
    let raw = i32::try_from(pid).ok().and_then(Pid::from_raw).ok_or_else(|| format!("the bus gave no process for it ({pid})"))?;
    let pidfd = match pidfd_open(raw, PidfdFlags::empty()) {
        Ok(fd) => fd,
        Err(Errno::SRCH) => return Ok(Ended::Gone),
        Err(e) => return Err(format!("process {pid} cannot be reached: {e}")),
    };
    // It ended after it was looked up: whatever has its ID now is not Auri.
    if proxy.get_connection_unix_process_id(owner).await.ok() != Some(pid) {
        return Ok(Ended::Gone);
    }
    // Looked at last, so that nothing before it can make it late.
    if crate::restart::too_late() {
        return Err("it was to be restarted, and has gone on since".into());
    }
    tracing::warn!(pid, "Auri is running already; it is asked to end, so that this one takes its place");
    tokio::task::spawn_blocking(move || end(&pidfd, QUIT, KILL)).await.map_err(|e| e.to_string())?
}

/// Ask the process of `pidfd` to end, and kill it when it has not within `quit`.
pub fn end(pidfd: &OwnedFd, quit: Duration, kill: Duration) -> Result<Ended, String> {
    match pidfd_send_signal(pidfd, Signal::TERM) {
        Ok(()) => {}
        Err(Errno::SRCH) => return Ok(Ended::Gone),
        Err(e) => return Err(format!("it could not be asked to end: {e}")),
    }
    if ended_within(pidfd, quit) {
        return Ok(Ended::Asked);
    }
    tracing::warn!("the Auri running did not end within {} s; it is killed", quit.as_secs());
    match pidfd_send_signal(pidfd, Signal::KILL) {
        Ok(()) => {}
        Err(Errno::SRCH) => return Ok(Ended::Killed),
        Err(e) => return Err(format!("it could not be killed: {e}")),
    }
    if ended_within(pidfd, kill) {
        Ok(Ended::Killed)
    } else {
        Err(format!("it was still there {} s after it was killed", kill.as_secs()))
    }
}

/// Whether the process ended within `time` (a pidfd reads as ready once it has).
fn ended_within(pidfd: &OwnedFd, time: Duration) -> bool {
    let until = Instant::now() + time;
    let step = Timespec { tv_sec: 0, tv_nsec: 50_000_000 };
    loop {
        let mut fds = [PollFd::new(pidfd, PollFlags::IN)];
        match poll(&mut fds, Some(&step)) {
            Ok(n) if n > 0 => return true,
            Ok(_) | Err(Errno::INTR) => {}
            Err(_) => return false,
        }
        if Instant::now() >= until {
            return false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    fn started(script: &str) -> (std::process::Child, OwnedFd) {
        let child = Command::new("sh").arg("-c").arg(script).stdout(Stdio::piped()).spawn().unwrap();
        let pid = Pid::from_raw(child.id() as i32).unwrap();
        let fd = pidfd_open(pid, PidfdFlags::empty()).unwrap();
        (child, fd)
    }

    fn wait_ready(child: &mut std::process::Child) {
        use std::io::Read;
        let mut byte = [0];
        child.stdout.as_mut().unwrap().read_exact(&mut byte).unwrap();
    }

    #[test]
    fn one_that_ends_when_asked_is_not_killed_and_one_that_does_not_is() {
        let (mut polite, fd) = started("trap 'exit 0' TERM; echo r; while :; do sleep 0.05; done");
        wait_ready(&mut polite);
        assert_eq!(end(&fd, Duration::from_secs(2), Duration::from_secs(2)), Ok(Ended::Asked));
        assert_eq!(polite.wait().unwrap().code(), Some(0));
        let (mut hung, fd) = started("trap '' TERM; echo r; while :; do sleep 0.05; done");
        wait_ready(&mut hung);
        let at = Instant::now();
        assert_eq!(end(&fd, Duration::from_millis(300), Duration::from_secs(2)), Ok(Ended::Killed));
        assert!(at.elapsed() >= Duration::from_millis(300), "given its time first");
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(hung.wait().unwrap().signal(), Some(9));
        // One gone already is left alone.
        let (mut gone, fd) = started("exit 0");
        gone.wait().unwrap();
        assert_eq!(end(&fd, Duration::from_millis(100), Duration::from_millis(100)), Ok(Ended::Gone));
    }
}
