//! A lock screen, as NVDA knows the one of Windows (`isLockScreenModeActive`):
//! while one is up, what every process but those that draw it shows is
//! below it, and is not read (NVDA's `isBelowLockScreen`). Which processes
//! draw it is told by whoever watches the session; a process whose own
//! program is a child of one of them, with a name that says it draws the
//! prompt to unlock (MATE's `mate-screensaver-dialog`), draws it too. An
//! application whose process cannot be told is below it.
//!
//! Every call to an application below the lock screen fails as if the
//! application were gone (see `calls`), so nothing of it is read while the
//! lock is up, whatever asks.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError, RwLock};

/// Words in the program name of a child of a locker that draws its prompt.
const LOCKER_CHILD_WORDS: [&str; 3] = ["screensaver", "locker", "greet"];

/// At most this many processes are remembered as drawing it or not.
const MAX_KNOWN: usize = 1024;

#[derive(Default)]
pub struct LockScreen {
    /// The processes that draw the lock screen, while one is up.
    lockers: RwLock<Option<HashSet<u32>>>,
    /// Whether each process asked about since the lockers were told draws
    /// it, with when it started: a number used again is another process.
    known: Mutex<HashMap<u32, (Option<u64>, bool)>>,
}

impl LockScreen {
    /// A lock screen is up, drawn by `lockers`; or (`None`) none is.
    pub fn set(&self, lockers: Option<HashSet<u32>>) {
        let mut held = self.lockers.write().unwrap_or_else(PoisonError::into_inner);
        *held = lockers;
        self.known.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }

    pub fn is_up(&self) -> bool {
        self.lockers.read().unwrap_or_else(PoisonError::into_inner).is_some()
    }

    /// Whether what process `pid` shows is below the lock screen: never
    /// while none is up; always when the process is not known.
    pub fn withholds(&self, pid: Option<u32>) -> bool {
        let held = self.lockers.read().unwrap_or_else(PoisonError::into_inner);
        let Some(lockers) = held.as_ref() else { return false };
        let Some(pid) = pid else { return true };
        let started = started(pid);
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, draws)) = known.get(&pid).filter(|(at, _)| *at == started) {
            return !draws;
        }
        let of_locker = !lockers.contains(&pid) && parent_of(pid).is_some_and(|p| lockers.contains(&p));
        let program = if of_locker { program_name(pid) } else { String::new() };
        if of_locker && program.is_empty() {
            // Being started: its program is not known yet, and is asked again.
            return true;
        }
        let draws = lockers.contains(&pid) || draws_prompt(&program);
        if known.len() >= MAX_KNOWN {
            known.clear();
        }
        known.insert(pid, (started, draws));
        !draws
    }
}

/// When process `pid` started, in clock ticks since the computer did (`/proc/<pid>/stat`, field 22).
fn started(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // After the program's name in parentheses, which may hold spaces, come the fields from the third.
    stat.rsplit_once(')')?.1.split_whitespace().nth(19)?.parse().ok()
}

/// Whether a child of a locker named `program` draws its prompt.
fn draws_prompt(program: &str) -> bool {
    let program = program.to_lowercase();
    LOCKER_CHILD_WORDS.iter().any(|w| program.contains(w))
}

/// The name of the program process `pid` runs, as it started it: the last
/// part of its first argument. Empty when it cannot be read.
pub fn program_name(pid: u32) -> String {
    let Ok(cmdline) = std::fs::read(format!("/proc/{pid}/cmdline")) else { return String::new() };
    let first = cmdline.split(|b| *b == 0).next().unwrap_or_default();
    let first = String::from_utf8_lossy(first);
    first.rsplit('/').next().unwrap_or_default().to_string()
}

/// The parent of process `pid`.
pub fn parent_of(pid: u32) -> Option<u32> {
    let stat = std::fs::read(format!("/proc/{pid}/stat")).ok()?;
    // The program's name, in parentheses, may itself hold spaces and parentheses.
    let after = stat.iter().rposition(|b| *b == b')')?;
    let fields = String::from_utf8_lossy(stat.get(after + 2..)?).into_owned();
    fields.split_whitespace().nth(1)?.parse().ok()
}

/// The children of process `pid`, from what each of its threads started; on a
/// kernel that does not tell, from every process's parent.
pub fn children_of(pid: u32) -> Vec<u32> {
    let Ok(threads) = std::fs::read_dir(format!("/proc/{pid}/task")) else { return Vec::new() };
    let mut children = Vec::new();
    for thread in threads.flatten() {
        match std::fs::read_to_string(thread.path().join("children")) {
            Ok(listed) => children.extend(listed.split_whitespace().filter_map(|c| c.parse::<u32>().ok())),
            Err(_) => return children_by_parent(pid),
        }
    }
    children
}

fn children_by_parent(pid: u32) -> Vec<u32> {
    let Ok(entries) = std::fs::read_dir("/proc") else { return Vec::new() };
    entries.flatten().filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok()).filter(|p| parent_of(*p) == Some(pid)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command};

    /// A child running `sleep` under `name`, once its arguments can be read
    /// (the kernel sets them up after the exec has been reported done).
    fn child(name: &str) -> Child {
        let c = Command::new("sleep").arg0(name).arg("30").spawn().expect("sleep starts");
        // Until it has started the program: before, it is a copy of the test, named as the test is.
        let program = name.rsplit('/').next().unwrap_or_default();
        for _ in 0..200 {
            if program_name(c.id()) == program {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        c
    }

    #[test]
    fn only_the_lockers_and_their_prompts_are_read_while_a_lock_screen_is_up() {
        let me = std::process::id();
        let (mut prompt, mut other) = (child("mate-screensaver-dialog"), child("sleep"));
        let lock = LockScreen::default();
        // No lock screen: nothing is withheld, not even what cannot be told.
        assert!(!lock.is_up());
        assert!(!lock.withholds(None));
        assert!(!lock.withholds(Some(other.id())));
        lock.set(Some(HashSet::from([me])));
        assert!(lock.is_up());
        assert!(!lock.withholds(Some(me)));
        assert!(!lock.withholds(Some(prompt.id())), "a child of a locker that draws its prompt");
        assert!(lock.withholds(Some(other.id())), "a child of a locker with another name");
        assert!(lock.withholds(None), "a process that cannot be told");
        assert!(lock.withholds(Some(1)));
        // Told again, what was known of each is asked again.
        lock.set(Some(HashSet::from([other.id()])));
        assert!(!lock.withholds(Some(other.id())));
        assert!(lock.withholds(Some(me)));
        lock.set(None);
        assert!(!lock.withholds(Some(me)));
        for c in [&mut prompt, &mut other] {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    #[test]
    fn processes_are_told_by_their_program_and_parent() {
        let mut c = child("/usr/bin/auri-greeter");
        assert_eq!(program_name(c.id()), "auri-greeter");
        assert_eq!(parent_of(c.id()), Some(std::process::id()));
        assert!(children_of(std::process::id()).contains(&c.id()));
        assert!(children_by_parent(std::process::id()).contains(&c.id()));
        assert!(draws_prompt("auri-greeter") && draws_prompt("Light-Locker") && !draws_prompt("sleep"));
        let _ = c.kill();
        let _ = c.wait();
        assert_eq!(program_name(u32::MAX), "");
        // When a process started tells it from another given its number later.
        assert!(started(std::process::id()).is_some_and(|t| t > 0));
        assert_eq!(started(std::process::id()), started(std::process::id()));
        assert_eq!(started(u32::MAX), None);
    }
}
