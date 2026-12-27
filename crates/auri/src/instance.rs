//! Single-instance ownership and detection of another screen reader.

use zbus::fdo::{DBusProxy, RequestNameFlags, RequestNameReply};
use zbus::names::{BusName, WellKnownName};
use zbus::Connection;

/// Auri's instance name on the session bus.
pub const INSTANCE_NAME: &str = "org.auri.Auri";

/// Session-bus names of other screen readers Auri knows how to detect.
const OTHER_SCREEN_READERS: &[(&str, &str)] = &[("org.gnome.Orca1.Service", "Orca")];

pub enum Claim {
    /// This process is now the Auri instance of the session. Keep the connection alive.
    Owned(Connection),
    /// Another Auri has the name: the connection to the bus it is on.
    AlreadyRunning(Connection),
    Failed(String),
}

/// Claim the instance name. The bus releases it when this process exits,
/// however it exits, so no stale lock can remain.
pub async fn claim() -> Claim {
    let conn = match Connection::session().await {
        Ok(c) => c,
        Err(e) => return Claim::Failed(format!("no session bus: {e}")),
    };
    match request(&conn).await {
        Ok(true) => Claim::Owned(conn),
        Ok(false) => Claim::AlreadyRunning(conn),
        Err(e) => Claim::Failed(e),
    }
}

/// Ask for the instance name; false while another has it.
async fn request(conn: &Connection) -> Result<bool, String> {
    let proxy = DBusProxy::new(conn).await.map_err(|e| e.to_string())?;
    let name = WellKnownName::from_static_str_unchecked(INSTANCE_NAME);
    match proxy.request_name(name, RequestNameFlags::DO_NOT_QUEUE).await {
        Ok(RequestNameReply::PrimaryOwner) | Ok(RequestNameReply::AlreadyOwner) => Ok(true),
        Ok(_) => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

/// Take the place of the Auri running, as a new NVDA takes the place of
/// the one running: it is ended (killed, when it does not end), and the
/// name is claimed once the bus has let it go.
pub async fn replace(conn: Connection) -> Result<Connection, String> {
    let ended = crate::instance_replace::end_running(&conn, INSTANCE_NAME).await?;
    tracing::info!(?ended, "the Auri that was running ended");
    let until = std::time::Instant::now() + crate::instance_replace::KILL;
    loop {
        if request(&conn).await? {
            return Ok(conn);
        }
        if std::time::Instant::now() >= until {
            return Err("its name on the session bus did not come free".into());
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

/// Other screen readers by the name the kernel knows their process under.
/// Orca owns its bus name only from version 49 on, and only with its
/// remote-control service installed: every other Orca is found this way.
const SCREEN_READER_PROCESSES: &[(&str, &str)] = &[("orca", "Orca")];

/// The name of another screen reader running in this session, if any.
pub async fn other_screen_reader(conn: &Connection) -> Option<&'static str> {
    if let Ok(proxy) = DBusProxy::new(conn).await {
        // An Auri that runs has Orca's name itself, for the programs that look for it: it is no other screen reader.
        let auri = process_of(&proxy, INSTANCE_NAME).await;
        for (bus_name, label) in OTHER_SCREEN_READERS {
            let owner = process_of(&proxy, bus_name).await;
            if owner.is_some() && owner != auri {
                return Some(label);
            }
        }
    }
    let uid = uid_of(std::path::Path::new("/proc/self"))?;
    let session = std::env::var(SESSION_VARIABLE).ok();
    screen_reader_process(std::path::Path::new("/proc"), uid, std::process::id(), session.as_deref())
}

/// The process that has a name on the bus.
async fn process_of(proxy: &DBusProxy<'_>, name: &str) -> Option<u32> {
    proxy.get_connection_unix_process_id(BusName::try_from(name).ok()?).await.ok()
}

/// What tells the sessions of one user apart: the session bus a process uses.
const SESSION_VARIABLE: &str = "DBUS_SESSION_BUS_ADDRESS";

/// The session bus a process was started with, from its environment.
fn session_of(process: &std::path::Path) -> Option<String> {
    let environ = std::fs::read(process.join("environ")).ok()?;
    let prefix = format!("{SESSION_VARIABLE}=");
    environ.split(|b| *b == 0).find_map(|v| std::str::from_utf8(v).ok()?.strip_prefix(&prefix).map(str::to_string))
}

/// The user a process runs as, from the status the kernel publishes for it.
fn uid_of(process: &std::path::Path) -> Option<u32> {
    let status = std::fs::read_to_string(process.join("status")).ok()?;
    status.lines().find(|l| l.starts_with("Uid:"))?.split_whitespace().nth(1)?.parse().ok()
}

/// A screen reader among the processes of user `uid` listed in `proc`, other
/// than process `own`, that uses the session bus `session`. One in another
/// session of the same user (a second login, an isolated test session) speaks
/// somewhere else, or is the very reason this session exists.
fn screen_reader_process(proc: &std::path::Path, uid: u32, own: u32, session: Option<&str>) -> Option<&'static str> {
    for entry in std::fs::read_dir(proc).ok()?.flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        if pid == own {
            continue;
        }
        let Ok(comm) = std::fs::read_to_string(entry.path().join("comm")) else { continue };
        let Some((_, label)) = SCREEN_READER_PROCESSES.iter().find(|(name, _)| *name == comm.trim()) else { continue };
        if uid_of(&entry.path()) == Some(uid) && session.is_some() && session_of(&entry.path()).as_deref() == session {
            return Some(label);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A stand-in for /proc with the processes a test names.
    struct Proc(PathBuf);
    impl Proc {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("auri-proc-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Proc(dir)
        }
        fn process(&self, pid: &str, comm: &str, uid: u32) -> &Self {
            let dir = self.0.join(pid);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("comm"), format!("{comm}\n")).unwrap();
            std::fs::write(dir.join("status"), format!("Name:\t{comm}\nUid:\t{uid}\t{uid}\t{uid}\t{uid}\n")).unwrap();
            std::fs::write(dir.join("environ"), format!("HOME=/home/x\0{SESSION_VARIABLE}={BUS}\0")).unwrap();
            self
        }
        /// The process belongs to another session bus.
        fn elsewhere(&self, pid: &str) -> &Self {
            std::fs::write(self.0.join(pid).join("environ"), format!("{SESSION_VARIABLE}=unix:path=/run/other\0")).unwrap();
            self
        }
    }
    impl Drop for Proc {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const BUS: &str = "unix:path=/run/user/1000/bus";

    #[test]
    fn a_screen_reader_of_another_session_of_the_same_user_does_not_count() {
        // The user's desktop runs Orca; Auri runs in a session of its own (a
        // test session, a second login): they do not speak over each other.
        let proc = Proc::new("elsewhere");
        proc.process("200", "orca", 1000).elsewhere("200");
        assert_eq!(screen_reader_process(&proc.0, 1000, 1, Some(BUS)), None);
        assert_eq!(screen_reader_process(&proc.0, 1000, 1, None), None);
    }

    #[test]
    fn a_screen_reader_without_a_bus_name_is_found_among_the_processes() {
        let proc = Proc::new("found");
        proc.process("100", "bash", 1000).process("200", "orca", 1000);
        assert_eq!(screen_reader_process(&proc.0, 1000, 1, Some(BUS)), Some("Orca"));
    }

    #[test]
    fn processes_of_other_users_and_other_programs_do_not_count() {
        let proc = Proc::new("others");
        // Another user's Orca, a program whose name only starts the same, this process itself, and a non-process entry.
        proc.process("100", "orca", 1001).process("200", "orcania", 1000).process("300", "orca", 1000).process("self", "orca", 1000);
        assert_eq!(screen_reader_process(&proc.0, 1000, 300, Some(BUS)), None);
        assert_eq!(screen_reader_process(&proc.0.join("missing"), 1000, 1, Some(BUS)), None);
    }

    #[test]
    fn the_own_user_is_read_from_the_kernel() {
        assert!(uid_of(std::path::Path::new("/proc/self")).is_some());
    }
}
