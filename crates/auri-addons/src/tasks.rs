//! What an add-on does once when it was installed, and once before it is
//! removed (NVDA's `installTasks`): its program is run for that alone,
//! outside the conversation an add-on that runs has with Auri, and given
//! a while to end. Only an add-on whose manifest asks for it is run so.

use crate::bundle;
use crate::manifest::Manifest;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long a task may take before its program is ended.
const TASK_WAIT: Duration = Duration::from_secs(20);

/// Run the task `task` (`install`, `uninstall`) of the add-on installed in
/// `dir`, whose own files are kept in `data`. Whether it ran and ended
/// well; an add-on without such tasks is not run, and that is well.
pub(crate) fn run(manifest: &Manifest, dir: &Path, data: &Path, task: &str) -> bool {
    let program = bundle::program_in(dir);
    if !manifest.install_tasks || !program.is_file() {
        return true;
    }
    {
        use std::os::unix::fs::DirBuilderExt;
        let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(data);
    }
    let started = Command::new(&program)
        .current_dir(dir)
        .env("AURI_ADDON", &manifest.id)
        .env("AURI_ADDON_TASK", task)
        .env("AURI_ADDON_DATA", data)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn();
    let mut child = match started {
        Ok(child) => child,
        Err(e) => {
            tracing::warn!(addon = %manifest.id, task, error = %e, "the task of an add-on could not be started");
            return false;
        }
    };
    let since = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(ended)) => {
                if !ended.success() {
                    tracing::warn!(addon = %manifest.id, task, "the task of an add-on failed");
                }
                return ended.success();
            }
            Ok(None) if since.elapsed() < TASK_WAIT => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                tracing::warn!(addon = %manifest.id, task, "the task of an add-on did not end in time: it is ended");
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}
