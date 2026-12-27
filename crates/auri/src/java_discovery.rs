//! The Java programs that run, found and given Auri's agent.
//!
//! Every little while the Java virtual machines of the user are looked for
//! (`java_attach::running`), and the X server says which process the window
//! that came to the front is of (`x11_windows.rs`), which finds at once a
//! program the user has just gone to. Each is looked at once it shows
//! windows; one that shows none yet is looked at again, less and less often.
//! A program that was given the agent is not given it twice: the agent
//! itself comes back to Auri when the connection is lost.

use crate::java_access::JavaAccess;
use crate::java_attach::{self as attach, Refusal};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// How often the virtual machines that run are looked for.
const LOOK: Duration = Duration::from_secs(2);
/// A program without windows is looked at again after this long at first, and at most.
const FIRST_WAIT: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_secs(30);
/// How often a program that did not take the agent is asked again.
const MOST_TRIES: u8 = 3;
/// How long a program that took the agent is expected to link.
const LINKS_WITHIN: Duration = Duration::from_secs(10);
/// How long giving one program the agent may take, all told: asking it takes 15 seconds at most when it answers.
const ATTACH_WITHIN: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Not fit yet (no windows), or it failed and is asked again: looked at when `next` has come.
    Waiting,
    /// Being given the agent now.
    Asking,
    /// It took the agent, at this time.
    Given(Instant),
    /// Left alone for good.
    Left,
}

struct Known {
    started: u64,
    stage: Stage,
    next: Instant,
    wait: Duration,
    tries: u8,
}

/// Who finds the Java programs.
pub struct Finder {
    access: Arc<JavaAccess>,
    library: PathBuf,
    port: u16,
    token: String,
    known: Mutex<BTreeMap<u32, Known>>,
    noticed: mpsc::UnboundedSender<u32>,
}

impl Finder {
    /// A window of process `pid` came to the front: it is looked at now.
    pub fn noticed(&self, pid: u32) {
        let _ = self.noticed.send(pid);
    }

    /// The processes that are being given the agent, or took it a moment ago: their windows will be read.
    pub fn expected(&self) -> Vec<u32> {
        let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known
            .iter()
            .filter(|(_, k)| match k.stage {
                Stage::Asking => true,
                Stage::Given(at) => at.elapsed() < LINKS_WITHIN,
                Stage::Waiting | Stage::Left => false,
            })
            .map(|(pid, _)| *pid)
            .collect()
    }

    /// Whether `pid` is to be looked at now; marks it as being asked.
    fn due(&self, pid: u32, at_once: bool) -> bool {
        let Some(started) = attach::started(pid) else { return false };
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        let entry = known.entry(pid).or_insert(Known { started, stage: Stage::Waiting, next: now, wait: FIRST_WAIT, tries: 0 });
        // Another process got the number.
        if entry.started != started {
            *entry = Known { started, stage: Stage::Waiting, next: now, wait: FIRST_WAIT, tries: 0 };
        }
        if entry.stage != Stage::Waiting || (!at_once && now < entry.next) || self.access.serves(pid) {
            return false;
        }
        entry.stage = Stage::Asking;
        true
    }

    fn looked(&self, pid: u32, outcome: Result<(), Refusal>) {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(entry) = known.get_mut(&pid) else { return };
        let now = Instant::now();
        match outcome {
            Ok(()) => {
                tracing::info!(pid, "a Java program was given Auri's agent");
                entry.stage = Stage::Given(now);
            }
            // It may show windows later.
            Err(Refusal::NoWindows) => {
                entry.stage = Stage::Waiting;
                entry.next = now + entry.wait;
                entry.wait = (entry.wait * 2).min(LONGEST_WAIT);
            }
            Err(Refusal::Failed(why)) if entry.tries + 1 < MOST_TRIES => {
                tracing::debug!(pid, %why, "a Java program did not take Auri's agent; it is asked again");
                entry.tries += 1;
                entry.stage = Stage::Waiting;
                entry.next = now + FIRST_WAIT * u32::from(entry.tries) * 2;
            }
            Err(why) => {
                if !matches!(why, Refusal::NotHotSpot | Refusal::Gone | Refusal::OtherSession) {
                    tracing::info!(pid, %why, "a Java program is not given Auri's agent");
                }
                entry.stage = Stage::Left;
            }
        }
    }

    async fn look(self: &Arc<Self>, pid: u32, at_once: bool) {
        if !self.due(pid, at_once) {
            return;
        }
        let finder = self.clone();
        // Looking at a process and asking it blocks: on a thread for that, one process after the other.
        let asking = tokio::task::spawn_blocking(move || {
            let target = attach::target(pid, false)?;
            attach::attach(&target, &finder.library, finder.port, &finder.token)
        });
        // One that keeps the asking waiting keeps no other program from being found: it is left, and not asked again.
        let outcome = match tokio::time::timeout(ATTACH_WITHIN, asking).await {
            Ok(done) => done.unwrap_or(Err(Refusal::Gone)),
            Err(_) => Err(Refusal::Deaf),
        };
        self.looked(pid, outcome);
    }

    fn forget_gone(&self) {
        self.known.lock().unwrap_or_else(PoisonError::into_inner).retain(|pid, k| attach::started(*pid) == Some(k.started));
    }
}

/// Find the Java programs from now on, and give each Auri's agent with where the bridge listens.
pub fn watch(access: Arc<JavaAccess>, library: PathBuf, port: u16, token: String) -> Arc<Finder> {
    let (noticed, mut noticing) = mpsc::unbounded_channel();
    let finder = Arc::new(Finder { access, library, port, token, known: Mutex::new(BTreeMap::new()), noticed });
    let looking = finder.clone();
    tokio::spawn(async move {
        let mut every = tokio::time::interval(LOOK);
        every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut rounds: u32 = 0;
        loop {
            tokio::select! {
                _ = every.tick() => {
                    let running = tokio::task::spawn_blocking(attach::running).await.unwrap_or_default();
                    for pid in running {
                        looking.look(pid, false).await;
                    }
                    rounds = rounds.wrapping_add(1);
                    if rounds.is_multiple_of(30) {
                        looking.forget_gone();
                    }
                }
                pid = noticing.recv() => {
                    let Some(pid) = pid else { return };
                    looking.look(pid, true).await;
                }
            }
        }
    });
    finder
}
