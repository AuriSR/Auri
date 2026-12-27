//! Auri's agent, loaded into Java programs that run.
//!
//! A Java virtual machine of HotSpot's (OpenJDK and what is built from it:
//! the JetBrains Runtime, Temurin, Corretto, Zulu, …) takes an agent while
//! it runs, by its attach mechanism: a file named for the process says that
//! the next SIGQUIT asks for it, the virtual machine then listens on a Unix
//! socket in its temporary directory, and there it is told to load the
//! agent. That is what `jcmd` and `jattach` do; it is done here without a
//! JDK, and for a process in a container by the names the process has there.
//!
//! SIGQUIT ends a process that does not catch it, so a process is sent one
//! only when all of this is so: it is the user's own, it is HotSpot's
//! virtual machine, it catches SIGQUIT (one started with `-Xrs` does not),
//! it was not told to refuse (`-XX:+DisableAttachMechanism`), and it shows
//! windows with a toolkit the agent reads. Everything else is left alone:
//! a program whose virtual machine is another's (OpenJ9) is read when it is
//! started with the agent (`auri java run`).

use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long the virtual machine may take to listen once it was asked to.
const LISTENS_WITHIN: Duration = Duration::from_secs(5);
/// How long it may take to answer that it loaded the agent.
const ANSWERS_WITHIN: Duration = Duration::from_secs(10);
/// The most of its answer that is read.
const MOST_ANSWER: usize = 8 * 1024;
/// The most of a file of /proc that is read.
const MOST_READ: u64 = 8 * 1024 * 1024;
/// Auri's library of machine code for Java virtual machines, beside its archive.
const NATIVE: &str = "libauri-java.so";

/// Why a process is not given the agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It is gone, or cannot be looked at.
    Gone,
    /// It is another user's.
    NotOurs,
    /// It is no Java virtual machine of HotSpot's.
    NotHotSpot,
    /// It shows no windows with a toolkit the agent reads (so far).
    NoWindows,
    /// It would not survive being asked: it does not catch SIGQUIT.
    Unsafe,
    /// It was started not to take agents.
    Refuses,
    /// It runs in another session than Auri: another login of the user, whose programs another Auri reads.
    OtherSession,
    /// The agent's library cannot be put where the process sees it.
    NoLibrary(String),
    /// The virtual machine did not take it.
    Failed(String),
    /// It was asked for its mechanism and did not open it: it is not asked again, each asking makes it write
    /// what its threads do.
    Deaf,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Gone => write!(f, "the process is gone"),
            Refusal::Deaf => write!(f, "the process did not begin to listen for an agent"),
            Refusal::NotOurs => write!(f, "the process is another user's"),
            Refusal::NotHotSpot => write!(f, "the process is no Java virtual machine that takes an agent while it runs"),
            Refusal::NoWindows => write!(f, "the program shows no windows with Swing, AWT or JavaFX"),
            Refusal::Unsafe => write!(f, "the program was started so that it cannot be asked (-Xrs)"),
            Refusal::Refuses => write!(f, "the program was started not to take agents (-XX:+DisableAttachMechanism)"),
            Refusal::OtherSession => write!(f, "the program runs in another session than Auri"),
            Refusal::NoLibrary(why) => write!(f, "Auri's library for Java cannot be given to the program: {why}"),
            Refusal::Failed(why) => write!(f, "the Java virtual machine did not load Auri's library: {why}"),
        }
    }
}

/// Where Auri's library for Java programs is: `AURI_JAVA_AGENT` (empty: nowhere), else beside Auri's program in a
/// build (`target/java`) or an installation (`lib/auri/java`).
pub fn library() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os("AURI_JAVA_AGENT") {
        return Some(PathBuf::from(named)).filter(|p| p.is_file());
    }
    let exe = std::env::current_exe().ok()?;
    let here = exe.parent()?;
    [here.join("../java/auri-java.jar"), here.join("../lib/auri/java/auri-java.jar"), PathBuf::from("/usr/lib/auri/java/auri-java.jar")]
        .into_iter()
        .find(|p| p.is_file())
        .and_then(|p| p.canonicalize().ok())
}

fn read_proc(pid: u32, file: &str) -> Option<Vec<u8>> {
    let mut read = Vec::new();
    std::fs::File::open(format!("/proc/{pid}/{file}")).ok()?.take(MOST_READ).read_to_end(&mut read).ok()?;
    Some(read)
}

/// When the process started, as the system counts: tells one process from another that got its number later.
pub fn started(pid: u32) -> Option<u64> {
    let stat = String::from_utf8_lossy(&read_proc(pid, "stat")?).into_owned();
    // After the name, which may hold anything: the fields from the third on.
    stat.rsplit_once(')')?.1.split_whitespace().nth(19)?.parse().ok()
}

/// What of a process's `status` says whether it may be asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Status {
    /// The process's number where it runs: in its container, when it is in one.
    pub inner_pid: u32,
    pub catches_quit: bool,
}

pub(crate) fn status_of(status: &str, pid: u32) -> Status {
    let field = |name: &str| status.lines().find_map(|l| l.strip_prefix(name)).map(str::trim);
    let inner_pid = field("NSpid:").and_then(|f| f.split_whitespace().last()).and_then(|p| p.parse().ok()).unwrap_or(pid);
    // SIGQUIT is signal 3: the third bit of the signals caught.
    let catches_quit = field("SigCgt:").and_then(|f| u64::from_str_radix(f, 16).ok()).is_some_and(|caught| caught & (1 << 2) != 0);
    Status { inner_pid, catches_quit }
}

/// What the libraries a process has loaded say of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Loaded {
    pub hotspot: bool,
    pub windows: bool,
}

pub(crate) fn loaded_of(maps: &str) -> Loaded {
    let has = |library: &str| maps.lines().any(|l| l.rsplit('/').next().is_some_and(|file| file.starts_with(library)));
    Loaded {
        // OpenJ9 brings a libjvm.so too, which only passes on to its own.
        hotspot: has("libjvm.so") && !has("libj9vm"),
        windows: has("libawt_xawt.so") || has("libawt_wlawt.so") || has("libglass"),
    }
}

/// Whether what a process was started with says it takes no agent, or cannot be asked.
pub(crate) fn refuses(arguments: &[u8]) -> Option<Refusal> {
    let has = |wanted: &str| arguments.split(|b| *b == 0 || *b == b' ' || *b == b'\n').any(|a| a == wanted.as_bytes());
    if has("-XX:+DisableAttachMechanism") {
        return Some(Refusal::Refuses);
    }
    has("-Xrs").then_some(Refusal::Unsafe)
}

/// A process that may be given the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub pid: u32,
    inner_pid: u32,
    /// When it started: a process of the same number that started at another time is another.
    started: u64,
}

/// The directory of the session a process was started in, as its environment names it.
pub(crate) fn session_of(environment: &[u8]) -> Option<&[u8]> {
    environment.split(|b| *b == 0).find_map(|line| line.strip_prefix(b"XDG_RUNTIME_DIR=")).filter(|dir| !dir.is_empty())
}

/// Look at a process: may it be given the agent? One of another session of the user's only with `any_session`
/// (the user asked for that process by its number).
pub fn target(pid: u32, any_session: bool) -> Result<Target, Refusal> {
    let ours = std::fs::metadata("/proc/self").map_err(|_| Refusal::Gone)?.uid();
    if std::fs::metadata(format!("/proc/{pid}")).map_err(|_| Refusal::Gone)?.uid() != ours {
        return Err(Refusal::NotOurs);
    }
    let maps = read_proc(pid, "maps").ok_or(Refusal::Gone)?;
    let loaded = loaded_of(&String::from_utf8_lossy(&maps));
    if !loaded.hotspot {
        return Err(Refusal::NotHotSpot);
    }
    if !loaded.windows {
        return Err(Refusal::NoWindows);
    }
    let mut started_with = read_proc(pid, "cmdline").ok_or(Refusal::Gone)?;
    let environment = read_proc(pid, "environ").unwrap_or_default();
    // Auri reads the programs of the session it runs in: those of another (a second login, a session made for
    // a test) are another Auri's.
    let ours_session = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty());
    if let (false, Some(ours), Some(theirs)) = (any_session, &ours_session, session_of(&environment)) {
        if std::os::unix::ffi::OsStrExt::as_bytes(ours.as_os_str()) != theirs {
            return Err(Refusal::OtherSession);
        }
    }
    // What the virtual machine takes from its environment counts as given to it.
    for line in environment.split(|b| *b == 0) {
        if line.starts_with(b"JAVA_TOOL_OPTIONS=") || line.starts_with(b"JDK_JAVA_OPTIONS=") || line.starts_with(b"_JAVA_OPTIONS=") {
            started_with.push(0);
            started_with.extend_from_slice(line.splitn(2, |b| *b == b'=').nth(1).unwrap_or_default());
        }
    }
    if let Some(refusal) = refuses(&started_with) {
        return Err(refusal);
    }
    let status = status_of(&String::from_utf8_lossy(&read_proc(pid, "status").ok_or(Refusal::Gone)?), pid);
    if !status.catches_quit {
        return Err(Refusal::Unsafe);
    }
    let started = started(pid).ok_or(Refusal::Gone)?;
    Ok(Target { pid, inner_pid: status.inner_pid, started })
}

/// A file of Auri's where the process sees it: as it is when the process sees Auri's files, else a copy in the
/// process's own temporary directory, in a directory only the user can use. The path as the process names it.
fn seen_by(target: &Target, file: &Path) -> Result<PathBuf, Refusal> {
    let root = PathBuf::from(format!("/proc/{}/root", target.pid));
    let seen = root.join(file.strip_prefix("/").unwrap_or(file));
    let same = |a: &Path, b: &Path| match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    };
    if same(&seen, file) {
        return Ok(file.to_path_buf());
    }
    let ours = std::fs::metadata("/proc/self").map_err(|e| Refusal::NoLibrary(e.to_string()))?.uid();
    copied(&root, file, ours)
}

/// A copy of `file` in the temporary directory under `root` (what a process sees as `/`), in a directory only
/// the user can use; the path as the process names it. No link the process laid there is followed out of
/// what it sees: its directory is the process's to fill, and Auri writes nowhere else for it.
pub(crate) fn copied(root: &Path, file: &Path, ours: u32) -> Result<PathBuf, Refusal> {
    use rustix::fs::{fstat, mkdirat, openat, openat2, renameat, unlinkat, AtFlags, Mode, OFlags, ResolveFlags, CWD};
    let failed = |e: std::io::Error| Refusal::NoLibrary(e.to_string());
    let refused = |e: rustix::io::Errno| Refusal::NoLibrary(std::io::Error::from(e).to_string());
    let name = file.file_name().ok_or_else(|| Refusal::NoLibrary("it has no name".into()))?.to_string_lossy().into_owned();
    let folder = format!(".auri-java-{ours}");
    let directory = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
    let root = openat(CWD, root, OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty()).map_err(refused)?;
    let tmp = openat2(&root, "tmp", directory, Mode::empty(), ResolveFlags::IN_ROOT).map_err(refused)?;
    match mkdirat(&tmp, &folder, Mode::from_raw_mode(0o700)) {
        Ok(()) | Err(rustix::io::Errno::EXIST) => {}
        Err(e) => return Err(refused(e)),
    }
    // Another user may have made a directory of that name, or a link: only the user's own directory is used.
    let dir = openat(&tmp, &folder, directory | OFlags::NOFOLLOW, Mode::empty()).map_err(refused)?;
    let made = fstat(&dir).map_err(refused)?;
    if made.st_uid != ours || made.st_mode & 0o077 != 0 {
        return Err(Refusal::NoLibrary("its directory is not the user's own".into()));
    }
    let inside = PathBuf::from("/tmp").join(&folder).join(&name);
    let bytes = std::fs::read(file).map_err(failed)?;
    let plain = OFlags::NOFOLLOW | OFlags::CLOEXEC;
    // What is there is the process's: opened without waiting (a pipe would wait for a writer for ever), and
    // read only when it is a file; anything else is put in the place of.
    if let Ok(there) = openat(&dir, &name, OFlags::RDONLY | OFlags::NONBLOCK | plain, Mode::empty()) {
        let file = fstat(&there).is_ok_and(|s| rustix::fs::FileType::from_raw_mode(s.st_mode) == rustix::fs::FileType::RegularFile);
        let mut held = Vec::new();
        if file && std::fs::File::from(there).take(bytes.len() as u64 + 1).read_to_end(&mut held).is_ok() && held == bytes {
            return Ok(inside);
        }
    }
    // A library of machine code is one the process may run.
    let mode = Mode::from_raw_mode(if name.ends_with(".so") { 0o700 } else { 0o600 });
    let temporary = format!(".{name}.{}", std::process::id());
    let _ = unlinkat(&dir, &temporary, AtFlags::empty());
    let made = openat(&dir, &temporary, OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | plain, mode).map_err(refused)?;
    let mut made = std::fs::File::from(made);
    made.write_all(&bytes)
        .and_then(|()| made.sync_all())
        .and_then(|()| renameat(&dir, &temporary, &dir, &name).map_err(std::io::Error::from))
        .map_err(|e| {
            let _ = unlinkat(&dir, &temporary, AtFlags::empty());
            failed(e)
        })?;
    Ok(inside)
}

/// Auri's library of machine code beside its archive: what gets the archive into a virtual machine that has no
/// part for Java agents (`java/native`). None where Auri was built without it.
pub(crate) fn native_beside(library: &Path) -> Option<PathBuf> {
    Some(library.with_file_name(NATIVE)).filter(|native| native.is_file())
}

/// What the agent is told: where Auri listens, the secret, the process as Auri numbers it, and the library.
fn options(port: u16, token: &str, pid: u32, library: &Path) -> String {
    format!("port={port};token={token};pid={pid};jar={}", library.display())
}

/// True for a socket of the user's own at `path`: another user's of that name, or a link, is not the virtual
/// machine's, and would be told the secret.
fn listens(path: &Path) -> bool {
    use std::os::unix::fs::FileTypeExt;
    let ours = std::fs::metadata("/proc/self").map(|m| m.uid()).ok();
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_socket() && Some(m.uid()) == ours)
}

/// Make the file that asks a virtual machine for its mechanism. Never through a link, and nothing that is
/// there is emptied: a file of that name that is there counts only when it is a plain one of the user's own.
fn asks(path: &Path) -> bool {
    match std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path) {
        Ok(_) => true,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let ours = std::fs::metadata("/proc/self").map(|m| m.uid()).ok();
            std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file() && Some(m.uid()) == ours)
        }
        Err(_) => false,
    }
}

/// The virtual machine's socket, once it listens; asked to listen when it does not yet.
fn socket_of(target: &Target) -> Result<PathBuf, Refusal> {
    let tmp = PathBuf::from(format!("/proc/{}/root/tmp", target.pid));
    let socket = tmp.join(format!(".java_pid{}", target.inner_pid));
    if listens(&socket) {
        return Ok(socket);
    }
    // The file that says the next SIGQUIT asks for the mechanism: in the process's directory, else its temporary one.
    let name = format!(".attach_pid{}", target.inner_pid);
    let asked = [PathBuf::from(format!("/proc/{}/cwd", target.pid)).join(&name), tmp.join(&name)]
        .into_iter()
        .find(|path| asks(path))
        .ok_or_else(|| Refusal::Failed("the file that asks for it could not be written".into()))?;
    // The process is the one that was looked at, and still takes the signal: another that got its number
    // meanwhile would be ended by it.
    let still = started(target.pid) == Some(target.started)
        && read_proc(target.pid, "status").is_some_and(|status| status_of(&String::from_utf8_lossy(&status), target.pid).catches_quit);
    if !still {
        let _ = std::fs::remove_file(&asked);
        return Err(Refusal::Gone);
    }
    let signalled = rustix::process::Pid::from_raw(target.pid as i32)
        .ok_or(Refusal::Gone)
        .and_then(|pid| rustix::process::kill_process(pid, rustix::process::Signal::QUIT).map_err(|e| Refusal::Failed(e.to_string())));
    let listening = signalled.and_then(|()| {
        let asked_at = Instant::now();
        let mut wait = Duration::from_millis(10);
        while asked_at.elapsed() < LISTENS_WITHIN {
            if listens(&socket) {
                return Ok(());
            }
            std::thread::sleep(wait);
            wait = (wait * 2).min(Duration::from_millis(200));
        }
        Err(Refusal::Deaf)
    });
    let _ = std::fs::remove_file(&asked);
    listening.map(|()| socket)
}

/// One command to the virtual machine over its socket, and what it answered: the mechanism's first protocol,
/// its version, the command, and three arguments, each ended by a zero. One command to a connection.
fn command(target: &Target, socket: &Path, parts: [&str; 4]) -> Result<String, Refusal> {
    let failed = |e: std::io::Error| Refusal::Failed(e.to_string());
    if !listens(socket) {
        return Err(Refusal::Failed("its socket is not the user's own".into()));
    }
    let mut stream = UnixStream::connect(socket).map_err(failed)?;
    // Who listens there is asked of the system: the secret goes to the user's own process only, and to the
    // one that was looked at.
    let peer = rustix::net::sockopt::socket_peercred(&stream).map_err(|e| Refusal::Failed(e.to_string()))?;
    let ours = std::fs::metadata("/proc/self").map(|m| m.uid()).map_err(failed)?;
    let same_process = peer.pid.as_raw_nonzero().get() as u32 == target.pid;
    if peer.uid.as_raw() != ours || !same_process {
        return Err(Refusal::Failed("another process listens on its socket".into()));
    }
    stream.set_read_timeout(Some(ANSWERS_WITHIN)).and_then(|()| stream.set_write_timeout(Some(ANSWERS_WITHIN))).map_err(failed)?;
    let mut request = b"1\0".to_vec();
    for part in parts {
        request.extend_from_slice(part.as_bytes());
        request.push(0);
    }
    stream.write_all(&request).map_err(failed)?;
    // The whole answer within the time, however slowly its bytes come.
    let (mut answer, mut some, until) = (Vec::new(), [0u8; 1024], Instant::now() + ANSWERS_WITHIN);
    while answer.len() < MOST_ANSWER {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() || stream.set_read_timeout(Some(left)).is_err() {
            break;
        }
        match stream.read(&mut some) {
            Ok(0) | Err(_) => break,
            Ok(n) => answer.extend_from_slice(&some[..n]),
        }
    }
    Ok(String::from_utf8_lossy(&answer).into_owned())
}

/// Give the agent to a process that [`target`] found fit. Blocks for as long as the virtual machine takes.
///
/// By Auri's own library of machine code where there is one: every HotSpot loads that, also the small runtimes
/// programs bring, which lack the part for Java agents. Where the virtual machine cannot load it (a C library
/// of another kind, a temporary directory nothing may be run from), the archive is given as a Java agent.
pub fn attach(target: &Target, library: &Path, port: u16, token: &str) -> Result<(), Refusal> {
    let unfit = |path: &Path| path.to_string_lossy().contains(['=', ';']);
    if unfit(library) {
        return Err(Refusal::NoLibrary("its path holds a character an agent's options cannot".into()));
    }
    let archive = seen_by(target, library)?;
    let socket = socket_of(target)?;
    // A secret of its own for each program: one program cannot link as another, nor pass for Auri to the others.
    let options = options(port, &crate::java::secret_of(token, target.pid), target.pid, &archive);
    let native = native_beside(library).filter(|native| !unfit(native)).and_then(|native| seen_by(target, &native).ok());
    if let Some(native) = native {
        if answered(&command(target, &socket, ["load", &native.to_string_lossy(), "true", &options])?).is_ok() {
            return Ok(());
        }
    }
    answered(&command(target, &socket, ["load", "instrument", "false", &format!("{}={options}", archive.display())])?)
}

/// What the virtual machine answered: a line with 0 when the command was taken, then what loading the agent gave
/// (older ones say "return code: 0", newer ones only 0).
pub(crate) fn answered(answer: &str) -> Result<(), Refusal> {
    let mut lines = answer.lines().map(str::trim).filter(|l| !l.is_empty());
    let taken = lines.next().unwrap_or_default();
    let result = lines.next().unwrap_or("0");
    let result = result.strip_prefix("return code:").map(str::trim).unwrap_or(result);
    if taken == "0" && result == "0" {
        return Ok(());
    }
    Err(Refusal::Failed(answer.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect()))
}

/// The Java virtual machines of the user that say they run: each keeps a file named by its process in a
/// directory of the user's in the temporary directory.
pub fn running() -> Vec<u32> {
    let Ok(ours) = std::fs::metadata("/proc/self").map(|m| m.uid()) else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir("/tmp") else { return Vec::new() };
    entries
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with("hsperfdata_"))
        .filter(|e| std::fs::symlink_metadata(e.path()).is_ok_and(|m| m.is_dir() && m.uid() == ours))
        .filter_map(|e| std::fs::read_dir(e.path()).ok())
        .flat_map(|files| files.filter_map(Result::ok).filter_map(|f| f.file_name().to_str()?.parse::<u32>().ok()).collect::<Vec<_>>())
        .filter(|pid| Path::new(&format!("/proc/{pid}")).exists())
        .collect()
}

#[cfg(test)]
#[path = "java_attach_tests.rs"]
mod tests;
