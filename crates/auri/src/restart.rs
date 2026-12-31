//! Auri started again as it was started: when the user restarts it, and
//! after an update, when the program is a newer one.
//!
//! Where systemd started Auri, systemd does it. Elsewhere a new Auri is
//! started, which takes the place of this one by itself, as every Auri
//! started beside another does (`instance_replace.rs`). So an Auri that
//! cannot be started leaves this one reading.
//!
//! The new one is told until when it may do so. One that hangs is killed when
//! this one is still there some time after that: only then is it certain that
//! it was not just taking the place. Whoever is told that Auri was not
//! restarted does not find it restarted later.

use crate::instance_replace::{KILL, QUIT};
use auri_control::{CoreLink, CoreRequest};
use std::future::Future;
use std::ffi::OsString;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::process::{Child, Command};

/// How long the new Auri has to take this one's place.
const COMES_WITHIN: Duration = Duration::from_secs(20);
/// How long systemd has to take the request.
const TAKEN_WITHIN: Duration = Duration::from_secs(10);
/// How much longer this one waits: a new one that came at the last moment has ended it by then, or killed it.
const ENDED_WITHIN: Duration = Duration::from_secs(QUIT.as_secs() + KILL.as_secs());
/// Tells the new Auri until when it may take the place of this one: [`now`], as milliseconds.
const BEFORE_ENV: &str = "AURI_TAKES_PLACE_BEFORE";
static BEFORE: OnceLock<Option<u64>> = OnceLock::new();

/// The clock that every process of this computer reads the same, in milliseconds.
fn now() -> u64 {
    let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    u64::try_from(now.tv_sec).unwrap_or(0) * 1000 + u64::try_from(now.tv_nsec).unwrap_or(0) / 1_000_000
}

/// Take what the Auri that started this one left in the environment. Called before there are other threads.
pub fn take_environment() {
    let before = std::env::var(BEFORE_ENV).ok().and_then(|before| before.parse().ok());
    std::env::remove_var(BEFORE_ENV);
    let _ = BEFORE.set(before);
}

/// Whether this Auri was to restart another, and comes too late for that.
pub fn too_late() -> bool {
    BEFORE.get().is_some_and(|before| is_past(*before, now()))
}

fn is_past(before: Option<u64>, now: u64) -> bool {
    before.is_some_and(|before| now > before)
}

/// Auri's program, also once an update has put another file in its place.
pub fn program() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("auri"))
}

/// The unit of systemd this process is the service of, from the line of its control group.
fn unit_of(cgroup: &str) -> Option<&str> {
    cgroup.lines().find_map(|line| line.strip_prefix("0::"))?.rsplit('/').next().filter(|unit| unit.ends_with(".service"))
}

/// Whether systemd started this very process as a service: `exec_pid` is what it says so with. A program that is
/// itself a service hands the variable on to whatever it starts, with the number of its own process.
fn is_service(exec_pid: Option<&str>, own: u32) -> bool {
    exec_pid.is_some_and(|pid| pid.parse() == Ok(own))
}

/// The option that starts Auri in debug mode.
const DEBUG: &str = "--debug-logging";
/// Asks an Auri that systemd starts, which takes no option, to be in debug mode: until when, as [`now`].
const DEBUG_FILE: &str = "start-in-debug-mode";

fn debug_file() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|dir| dir.is_absolute())?;
    Some(dir.join("auri").join(DEBUG_FILE))
}

/// Whether the Auri before this one asked for debug mode. Asked for once, so an Auri that systemd starts again after
/// a fault is not in it.
pub fn debug_asked_for() -> bool {
    debug_file().is_some_and(|file| taken_from(&file, now()))
}

fn taken_from(file: &Path, now: u64) -> bool {
    let until = std::fs::read_to_string(file).ok();
    until.is_some_and(|until| std::fs::remove_file(file).is_ok() && until.trim().parse().is_ok_and(|until| now <= until))
}

/// The options this Auri was started with, for the next one, in debug mode or not.
fn options(own: impl Iterator<Item = OsString>, debug: bool) -> Vec<OsString> {
    own.filter(|option| option != DEBUG).chain(debug.then(|| DEBUG.into())).collect()
}

/// Start the Auri that is installed now, as this one was started, in debug mode or not: the new one, unless systemd
/// starts it.
pub async fn start_again(debug: bool) -> Result<Option<Child>, String> {
    if is_service(std::env::var("SYSTEMD_EXEC_PID").ok().as_deref(), std::process::id()) {
        // What this process starts would end with its unit.
        let cgroup = std::fs::read_to_string("/proc/self/cgroup").map_err(|e| e.to_string())?;
        let unit = unit_of(&cgroup).ok_or("the unit Auri runs in was not found")?;
        let mut systemctl = Command::new("systemctl");
        systemctl.args(["--user", "--no-block", "restart", unit]);
        let asks = if debug { Some(debug_file().ok_or("XDG_RUNTIME_DIR is not set")?) } else { None };
        if let Some(file) = &asks {
            let until = (now() + COMES_WITHIN.as_millis() as u64).to_string();
            std::fs::write(file, until).map_err(|e| format!("{}: {e}", file.display()))?;
        }
        return taken(systemctl).await.map(|()| None).map_err(|e| {
            if let Some(file) = &asks {
                let _ = std::fs::remove_file(file);
            }
            format!("systemctl: {e}")
        });
    }
    let program = program().ok_or("Auri's program was not found")?;
    // A process group of its own: an interrupt typed where this Auri was started is not for it.
    let mut new = Command::new(program);
    new.args(options(std::env::args_os().skip(1), debug)).env(BEFORE_ENV, (now() + COMES_WITHIN.as_millis() as u64).to_string());
    let started = new.stdin(Stdio::null()).process_group(0).spawn();
    started.map(Some).map_err(|e| e.to_string())
}

/// Run a program that hands a request over, and end it when it does not get rid of it. One that is ended has had its
/// request taken: systemd stops this Auri with all it started, before `systemctl` is through.
async fn taken(mut program: Command) -> Result<(), String> {
    match tokio::time::timeout(TAKEN_WITHIN, program.stdin(Stdio::null()).kill_on_drop(true).status()).await {
        Ok(Ok(status)) if status.success() || status.signal() == Some(rustix::process::Signal::TERM.as_raw()) => Ok(()),
        Ok(Ok(status)) => Err(status.to_string()),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err(format!("no answer within {} seconds", TAKEN_WITHIN.as_secs())),
    }
}

/// Start Auri again, and wait for the new one to end this process. It returns when that did not happen, with the reason.
async fn replaced(start: impl Future<Output = Result<Option<Child>, String>>) -> String {
    let late = format!("no new Auri took the place of this one within {} seconds", COMES_WITHIN.as_secs());
    match start.await {
        Err(why) => why,
        Ok(None) => {
            tokio::time::sleep(COMES_WITHIN + ENDED_WITHIN).await;
            late
        }
        Ok(Some(mut new)) => match tokio::time::timeout(COMES_WITHIN + ENDED_WITHIN, new.wait()).await {
            Ok(Ok(status)) => format!("the new Auri ended: {status}"),
            Ok(Err(e)) => e.to_string(),
            Err(_) => {
                let _ = tokio::time::timeout(KILL, new.kill()).await;
                late
            }
        },
    }
}

/// What restarts Auri for the state owner, in debug mode or not, which does not wait for it. Asked again meanwhile it does nothing; when no
/// new Auri comes, the state owner is told.
pub fn restarter(core: CoreLink) -> impl Fn(bool) + Send + Sync + 'static {
    restarter_by(core, start_again)
}

fn restarter_by<S>(core: CoreLink, start: impl Fn(bool) -> S + Send + Sync + 'static) -> impl Fn(bool) + Send + Sync + 'static
where
    S: Future<Output = Result<Option<Child>, String>> + Send + 'static,
{
    let underway = Arc::new(AtomicBool::new(false));
    move |debug| {
        if underway.swap(true, Ordering::Relaxed) {
            return;
        }
        let (underway, core, start) = (underway.clone(), core.clone(), start(debug));
        tokio::spawn(async move {
            let why = replaced(start).await;
            underway.store(false, Ordering::Relaxed);
            tracing::warn!(%why, "Auri was not restarted");
            if !core.try_send(CoreRequest::NotRestarted) {
                tracing::warn!("the state owner had no room to say that Auri was not restarted");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    #[test]
    fn a_service_is_the_process_systemd_started_and_none_that_it_started_in_turn() {
        assert!(is_service(Some("42"), 42));
        for no in [None, Some("41"), Some(""), Some("x")] {
            assert!(!is_service(no, 42), "{no:?}");
        }
    }

    #[test]
    fn the_unit_auri_runs_in_is_the_last_of_its_control_group() {
        assert_eq!(unit_of("0::/user.slice/user-1000.slice/user@1000.service/session.slice/auri.service\n"), Some("auri.service"));
        assert_eq!(unit_of("0::/user.slice/user-1000.slice/session-2.scope\n"), None);
        assert_eq!(unit_of(""), None);
    }

    #[tokio::test(start_paused = true)]
    async fn asked_again_while_the_new_auri_starts_nothing_more_is_started_and_one_that_never_comes_is_told_of() {
        let (link, mut told) = auri_control::link(4);
        let started = Arc::new(AtomicU32::new(0));
        let count = started.clone();
        let restart = restarter_by(link, move |_| {
            count.fetch_add(1, Ordering::Relaxed);
            std::future::ready(Ok(None))
        });
        restart(false);
        restart(true);
        tokio::time::sleep(COMES_WITHIN / 2).await;
        restart(false);
        assert_eq!(started.load(Ordering::Relaxed), 1);
        assert!(told.try_recv().is_err(), "it may still come");
        tokio::time::sleep(COMES_WITHIN + ENDED_WITHIN).await;
        assert!(matches!(told.try_recv(), Ok(CoreRequest::NotRestarted)));
        // From then on it can be tried again.
        restart(false);
        assert_eq!(started.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn a_restart_keeps_the_options_and_debug_mode_only_when_it_is_asked_for_again() {
        let own = || ["--secure", DEBUG].map(OsString::from).into_iter();
        assert_eq!(options(own(), false), ["--secure"]);
        assert_eq!(options(own(), true), ["--secure", DEBUG]);
    }

    #[test]
    fn debug_mode_is_asked_of_the_next_auri_only_and_not_for_ever() {
        let file = std::env::temp_dir().join(format!("auri-{DEBUG_FILE}-{}", std::process::id()));
        assert!(!taken_from(&file, 5), "nobody asked");
        std::fs::write(&file, "10").unwrap();
        assert!(taken_from(&file, 10));
        assert!(!taken_from(&file, 10), "once");
        std::fs::write(&file, "10").unwrap();
        assert!(!taken_from(&file, 11), "the Auri asked did not come in time");
        assert!(!file.exists());
    }

    #[tokio::test]
    async fn an_auri_that_cannot_start_or_ends_at_once_is_told_of_at_once() {
        let began = std::time::Instant::now();
        assert_eq!(replaced(std::future::ready(Err("no program".into()))).await, "no program");
        let ends = Command::new("false").spawn().expect("false starts");
        assert!(replaced(std::future::ready(Ok(Some(ends)))).await.starts_with("the new Auri ended"));
        assert!(began.elapsed() < COMES_WITHIN);
    }

    #[test]
    fn a_new_auri_may_take_the_place_of_the_one_that_started_it_until_that_one_says_it_did_not_come() {
        assert!(!is_past(Some(20_000), 20_000));
        assert!(is_past(Some(20_000), 20_001));
        assert!(!is_past(None, u64::MAX), "one the user started may at any time");
        let first = now();
        assert!(first > 0 && now() >= first);
    }

    #[tokio::test(start_paused = true)]
    async fn a_new_auri_that_hangs_is_ended_before_the_user_is_told_that_it_did_not_come() {
        let at = tokio::time::Instant::now();
        let hangs = Command::new("sleep").arg("600").spawn().expect("sleep starts");
        let pid = hangs.id().expect("it runs");
        assert!(replaced(std::future::ready(Ok(Some(hangs)))).await.starts_with("no new Auri"));
        assert!(at.elapsed() >= COMES_WITHIN + QUIT + KILL, "it might have been ending this one");
        // The kernel does not follow the paused clock.
        let ended = || std::fs::read_to_string(format!("/proc/{pid}/stat")).map_or(true, |stat| stat.contains(") Z "));
        let until = std::time::Instant::now() + Duration::from_secs(10);
        while !ended() && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(ended(), "it cannot come later");
    }

    #[tokio::test(start_paused = true)]
    async fn a_program_that_hands_a_request_over_is_not_waited_for_without_end() {
        let shell = |script: &str| {
            let mut shell = Command::new("sh");
            shell.args(["-c", script]);
            shell
        };
        assert!(taken(shell("exec sleep 60")).await.is_err_and(|why| why.starts_with("no answer")));
    }

    #[tokio::test]
    async fn what_a_program_that_hands_a_request_over_ends_with_says_whether_it_was_taken() {
        assert_eq!(taken(Command::new("true")).await, Ok(()));
        assert!(taken(Command::new("false")).await.is_err());
        let mut ended_with_its_unit = Command::new("sh");
        ended_with_its_unit.args(["-c", "kill -TERM $$"]);
        assert_eq!(taken(ended_with_its_unit).await, Ok(()));
    }
}
