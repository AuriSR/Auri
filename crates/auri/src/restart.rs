//! Auri started again as it was started: when the user restarts it, and
//! after an update, when the program is a newer one.
//!
//! Where systemd started Auri, systemd does it. Elsewhere a new Auri is
//! started, which takes the place of this one by itself, as every Auri
//! started beside another does (`instance_replace.rs`). So an Auri that
//! cannot be started leaves this one reading.

use auri_control::{CoreLink, CoreRequest};
use std::future::Future;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::process::{Child, Command};
use tokio::sync::oneshot;

/// How long the new Auri has to take this one's place.
const COMES_WITHIN: Duration = Duration::from_secs(20);
/// How long systemd has to take the request.
const TAKEN_WITHIN: Duration = Duration::from_secs(10);
/// How long the state owner has to answer, and a new Auri that is ended to be gone.
const ANSWERS_WITHIN: Duration = Duration::from_secs(3);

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

/// Start the Auri that is installed now, as this one was started: the new one, unless systemd starts it.
pub async fn start_again() -> Result<Option<Child>, String> {
    if is_service(std::env::var("SYSTEMD_EXEC_PID").ok().as_deref(), std::process::id()) {
        // What this process starts would end with its unit.
        let cgroup = std::fs::read_to_string("/proc/self/cgroup").map_err(|e| e.to_string())?;
        let unit = unit_of(&cgroup).ok_or("the unit Auri runs in was not found")?;
        let mut systemctl = Command::new("systemctl");
        systemctl.args(["--user", "--no-block", "restart", unit]);
        return taken(systemctl).await.map(|()| None).map_err(|e| format!("systemctl: {e}"));
    }
    let program = program().ok_or("Auri's program was not found")?;
    // A process group of its own: an interrupt typed where this Auri was started is not for it.
    let started = Command::new(program).args(std::env::args_os().skip(1)).stdin(Stdio::null()).process_group(0).spawn();
    started.map(Some).map_err(|e| e.to_string())
}

/// Run a program that hands a request over, and end it when it does not get rid of it.
async fn taken(mut program: Command) -> Result<(), String> {
    match tokio::time::timeout(TAKEN_WITHIN, program.stdin(Stdio::null()).kill_on_drop(true).status()).await {
        Ok(Ok(status)) if status.success() => Ok(()),
        Ok(Ok(status)) => Err(status.to_string()),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err(format!("no answer within {} seconds", TAKEN_WITHIN.as_secs())),
    }
}

/// Start Auri again, and wait for the new one to end this process. It returns when that did not happen, with the
/// reason; `None` when this Auri no longer `reads_on`, and there is nobody to tell.
async fn replaced(start: impl Future<Output = Result<Option<Child>, String>>, reads_on: impl Future<Output = bool>) -> Option<String> {
    let late = format!("no new Auri took the place of this one within {} seconds", COMES_WITHIN.as_secs());
    match start.await {
        Err(why) => Some(why),
        Ok(None) => {
            tokio::time::sleep(COMES_WITHIN).await;
            Some(late)
        }
        Ok(Some(mut new)) => match tokio::time::timeout(COMES_WITHIN, new.wait()).await {
            Ok(Ok(status)) => Some(format!("the new Auri ended: {status}")),
            Ok(Err(e)) => Some(e.to_string()),
            // It may be ending this one right now, or be needed because this one hangs: then it is the one that reads.
            Err(_) if !reads_on.await => None,
            // Left alone it could still come, long after the user was told that it did not.
            Err(_) => {
                let _ = tokio::time::timeout(ANSWERS_WITHIN, new.kill()).await;
                Some(late)
            }
        },
    }
}

/// Whether the state owner still takes requests. One that is ending, or hangs, does not.
async fn reads_on(core: CoreLink) -> bool {
    let (reply, answer) = oneshot::channel();
    core.try_send(CoreRequest::Status(reply)) && matches!(tokio::time::timeout(ANSWERS_WITHIN, answer).await, Ok(Ok(_)))
}

/// What restarts Auri for the state owner, which does not wait for it. Asked again meanwhile it does nothing; when no
/// new Auri comes, the state owner is told.
pub fn restarter(core: CoreLink) -> impl Fn() + Send + Sync + 'static {
    restarter_by(core, start_again)
}

fn restarter_by<S>(core: CoreLink, start: impl Fn() -> S + Send + Sync + 'static) -> impl Fn() + Send + Sync + 'static
where
    S: Future<Output = Result<Option<Child>, String>> + Send + 'static,
{
    let underway = Arc::new(AtomicBool::new(false));
    move || {
        if underway.swap(true, Ordering::Relaxed) {
            return;
        }
        let (underway, core, start) = (underway.clone(), core.clone(), start());
        tokio::spawn(async move {
            let why = replaced(start, reads_on(core.clone())).await;
            underway.store(false, Ordering::Relaxed);
            let Some(why) = why else { return };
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
        let restart = restarter_by(link, move || {
            count.fetch_add(1, Ordering::Relaxed);
            std::future::ready(Ok(None))
        });
        restart();
        restart();
        tokio::time::sleep(COMES_WITHIN / 2).await;
        restart();
        assert_eq!(started.load(Ordering::Relaxed), 1);
        assert!(told.try_recv().is_err(), "it may still come");
        tokio::time::sleep(COMES_WITHIN).await;
        assert!(matches!(told.try_recv(), Ok(CoreRequest::NotRestarted)));
        // From then on it can be tried again.
        restart();
        assert_eq!(started.load(Ordering::Relaxed), 2);
    }

    #[tokio::test]
    async fn an_auri_that_cannot_start_or_ends_at_once_is_told_of_at_once() {
        let began = std::time::Instant::now();
        let reads = || std::future::ready(true);
        assert_eq!(replaced(std::future::ready(Err("no program".into())), reads()).await.as_deref(), Some("no program"));
        let ends = Command::new("false").spawn().expect("false starts");
        let why = replaced(std::future::ready(Ok(Some(ends))), reads()).await;
        assert!(why.is_some_and(|why| why.starts_with("the new Auri ended")));
        assert!(began.elapsed() < COMES_WITHIN);
    }

    /// Whether the process still runs; one that ended and was not waited for does not.
    fn runs(pid: u32) -> bool {
        std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| !stat.rsplit(") ").next().is_some_and(|rest| rest.starts_with('Z')))
    }

    #[tokio::test(start_paused = true)]
    async fn a_new_auri_that_is_late_is_ended_but_not_when_this_one_is_ending() {
        let hangs = || Command::new("sleep").arg("60").kill_on_drop(false).spawn().expect("sleep starts");
        let new = hangs();
        let pid = new.id().expect("it runs");
        assert!(replaced(std::future::ready(Ok(Some(new))), std::future::ready(true)).await.is_some());
        assert!(!runs(pid), "it cannot come later");
        let new = hangs();
        let pid = new.id().expect("it runs");
        assert_eq!(replaced(std::future::ready(Ok(Some(new))), std::future::ready(false)).await, None);
        assert!(runs(pid), "the user would have none");
        let pid = rustix::process::Pid::from_raw(i32::try_from(pid).expect("a process number")).expect("not zero");
        rustix::process::kill_process(pid, rustix::process::Signal::KILL).expect("it is ours");
    }

    #[tokio::test(start_paused = true)]
    async fn a_state_owner_that_takes_no_more_requests_does_not_read_on() {
        let (link, mut requests) = auri_control::link(1);
        let asked = tokio::spawn(reads_on(link.clone()));
        let Some(CoreRequest::Status(reply)) = requests.recv().await else { panic!("it is asked for its status") };
        drop(reply);
        assert!(!asked.await.expect("an answer"), "it went away");
        // As while "Auri exiting" is spoken: the request waits for ever.
        assert!(!reads_on(link.clone()).await);
        drop(requests);
        assert!(!reads_on(link).await);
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
    }
}
