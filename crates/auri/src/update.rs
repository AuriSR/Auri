//! Updates while Auri runs, as NVDA's `AutoUpdateChecker`: once a day it is
//! looked whether there is a newer version, and a window tells of one.
//!
//! The looking is `auri update check` in a process of its own, as is
//! everything else of an update: what the network does never touches the
//! Auri that reads the screen. This keeps the time and opens the window.

use crate::interface::Interface;
use auri_config::Settings;
use auri_protocol::UpdateStatus;
use auri_update::{now, Updater};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::watch;

/// The time between checks, and before one that failed is tried again, in seconds (NVDA's).
const CHECK_INTERVAL: u64 = 86_400;
const RETRY_INTERVAL: u64 = 600;
/// Auri says its first words, and the network comes up, before the first check.
const SETTLE: u64 = 10;
/// How often it is looked whether a check is due: the clock that runs while the computer sleeps says so.
const LOOK: Duration = Duration::from_secs(300);
/// How long a check may take before it counts as failed.
const CHECK_LIMIT: Duration = Duration::from_secs(60);

/// What the settings ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Wanted {
    auto_check: bool,
    startup_notification: bool,
}

impl Wanted {
    fn of(settings: &Settings) -> Wanted {
        Wanted { auto_check: settings.update_auto_check, startup_notification: settings.update_startup_notification }
    }
}

/// The updates of this Auri.
#[derive(Clone)]
pub struct Updates {
    updater: Arc<Updater>,
    wanted: watch::Sender<Wanted>,
}

impl Updates {
    /// `None`: this Auri is not updated from its releases.
    pub fn open(settings: &Settings) -> Option<Updates> {
        let updater = Updater::open(env!("CARGO_PKG_VERSION"))?;
        Some(Updates { updater: Arc::new(updater), wanted: watch::Sender::new(Wanted::of(settings)) })
    }

    /// The settings changed.
    pub fn settings(&self, settings: &Settings) {
        self.wanted.send_replace(Wanted::of(settings));
    }

    pub fn describe(&self) -> auri_protocol::Updates {
        auri_protocol::Updates { pending: self.updater.pending().map(|v| v.to_string()) }
    }

    /// Look for newer versions from now on, and have `interface` tell of them.
    pub fn follow(self, interface: Interface) {
        tokio::spawn(async move {
            let updater = self.updater.clone();
            // The disk is asked off the tasks that answer requests.
            let (last, pending) = tokio::task::spawn_blocking(move || {
                updater.tidy();
                (updater.last_check(), updater.pending().is_some())
            })
            .await
            .unwrap_or_default();
            watch_for_updates(self.wanted.subscribe(), last, pending, now, check, |what| interface.open(what)).await;
        });
    }
}

/// When the first check is due: at once where an update waits that the user is to be told of, else a day after the
/// last one. A last check in the future counts as one of now, as NVDA has it.
fn first_check(last: u64, tell_of_pending: bool, now: u64) -> u64 {
    let due = if tell_of_pending { now } else { last.min(now) + CHECK_INTERVAL };
    due.max(now + SETTLE)
}

/// Check whenever a check is due, and open the window when it found something to tell. `pending`: an update waits as
/// Auri starts, of which the user is told even when nothing else is looked for.
async fn watch_for_updates<C: std::future::Future<Output = Option<UpdateStatus>>>(
    mut wanted: watch::Receiver<Wanted>,
    last: u64,
    pending: bool,
    clock: impl Fn() -> u64,
    check: impl Fn() -> C,
    open: impl Fn(&str) -> bool,
) {
    let mut tell_of_pending = pending && wanted.borrow().startup_notification;
    let mut due = first_check(last, tell_of_pending, clock());
    loop {
        let looks = tell_of_pending || wanted.borrow_and_update().auto_check;
        let wait = Duration::from_secs(due.saturating_sub(clock())).min(LOOK);
        tokio::select! {
            () = tokio::time::sleep(wait), if looks => {}
            changed = wanted.changed() => match changed {
                Ok(()) => continue,
                Err(_) => return,
            },
        }
        if clock() < due {
            continue;
        }
        due = clock()
            + match check().await {
                Some(found) => {
                    // One that waits is told of at each start, also when the user knows of its version.
                    let waits = std::mem::take(&mut tell_of_pending) && found.pending.is_some() && found.pending == found.version;
                    if (found.tell || waits) && !open("update-found") {
                        tracing::warn!("there is a newer version of Auri, and no window could tell of it");
                    }
                    CHECK_INTERVAL
                }
                None => RETRY_INTERVAL,
            };
    }
}

/// One automatic check; `None`: it failed.
async fn check() -> Option<UpdateStatus> {
    let mut command = Command::new(crate::restart::program()?);
    command.args(["update", "check", "--automatic", "--json"]).stdin(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true);
    let output = tokio::time::timeout(CHECK_LIMIT, command.output()).await.ok()?.ok()?;
    let found = output.status.success().then(|| serde_json::from_slice(&output.stdout).ok()).flatten();
    if found.is_none() {
        tracing::info!("the automatic check for updates failed; it is tried again later");
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    const START: u64 = 1_000_000_000;

    /// What happens within `hours`, on a paused clock: the times of the checks since the start, and of the windows.
    async fn checks(settings: Wanted, last: u64, pending: bool, answers: &[Option<bool>], hours: u64) -> (Vec<u64>, Vec<u64>) {
        let began = tokio::time::Instant::now();
        let clock = move || START + began.elapsed().as_secs();
        let (checked, opened) = (Mutex::new(Vec::new()), Mutex::new(Vec::new()));
        let check = || {
            let mut checked = checked.lock().unwrap();
            let answer = answers.get(checked.len()).copied().unwrap_or(Some(false));
            checked.push(clock() - START);
            let version = pending.then(|| "9.9.9".to_string());
            std::future::ready(answer.map(|tell| UpdateStatus { tell, version: version.clone(), pending: version, ..UpdateStatus::default() }))
        };
        let open = |what: &str| {
            assert_eq!(what, "update-found");
            opened.lock().unwrap().push(clock() - START);
            true
        };
        let sender = watch::Sender::new(settings);
        let watching = watch_for_updates(sender.subscribe(), last, pending, clock, check, open);
        assert!(tokio::time::timeout(Duration::from_secs(hours * 3600), watching).await.is_err());
        (checked.into_inner().unwrap(), opened.into_inner().unwrap())
    }

    const BOTH: Wanted = Wanted { auto_check: true, startup_notification: true };
    const DAY: u64 = CHECK_INTERVAL;

    #[tokio::test(start_paused = true)]
    async fn a_check_is_made_a_day_after_the_last_one_and_tells_of_a_newer_version() {
        assert_eq!(checks(BOTH, 0, false, &[Some(true)], 30).await, (vec![SETTLE, SETTLE + DAY], vec![SETTLE]), "never checked");
        assert_eq!(checks(BOTH, START - DAY + 3600, false, &[Some(false)], 20).await, (vec![3600], vec![]));
        assert_eq!(checks(BOTH, START + 9 * DAY, false, &[], 30).await.0, [DAY], "the clock was put back since");
    }

    #[tokio::test(start_paused = true)]
    async fn a_check_that_failed_is_made_again_soon() {
        assert_eq!(checks(BOTH, 0, false, &[None, None, Some(true)], 12).await, (vec![10, 610, 1210], vec![1210]));
    }

    #[tokio::test(start_paused = true)]
    async fn an_update_that_waits_is_told_of_as_auri_starts() {
        assert_eq!(checks(BOTH, START - 60, true, &[Some(true)], 12).await, (vec![SETTLE], vec![SETTLE]));
        // Also of one the user was told of before, but not each day.
        assert_eq!(checks(BOTH, START - 60, true, &[], 30).await, (vec![SETTLE, SETTLE + DAY], vec![SETTLE]));
        let only_pending = Wanted { auto_check: false, ..BOTH };
        assert_eq!(
            checks(only_pending, START - 60, true, &[None, Some(true)], 72).await,
            (vec![10, 610], vec![610]),
            "and nothing else is looked for"
        );
        let not_at_start = Wanted { startup_notification: false, ..BOTH };
        assert_eq!(checks(not_at_start, START - 60, true, &[], 12).await, (vec![], vec![]));
        assert_eq!(checks(Wanted { auto_check: false, startup_notification: false }, 0, true, &[], 72).await, (vec![], vec![]));
    }

    #[tokio::test(start_paused = true)]
    async fn turned_on_while_auri_runs_it_looks_from_then_on() {
        let sender = watch::Sender::new(Wanted { auto_check: false, ..BOTH });
        let count = Mutex::new(0);
        let began = tokio::time::Instant::now();
        let check = || {
            *count.lock().unwrap() += 1;
            std::future::ready(Some(UpdateStatus::default()))
        };
        let watching = watch_for_updates(sender.subscribe(), 0, false, move || START + began.elapsed().as_secs(), check, |_| true);
        let user = async {
            tokio::time::sleep(Duration::from_secs(7200)).await;
            assert_eq!(*count.lock().unwrap(), 0);
            sender.send_replace(BOTH);
            tokio::time::sleep(Duration::from_secs(1)).await;
            assert_eq!(*count.lock().unwrap(), 1);
        };
        tokio::select! { () = watching => unreachable!(), () = user => {} }
    }
}
