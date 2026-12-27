//! The display's keys bound to Auri's commands, shared by the
//! configuration, which sets them from the user's shortcuts, and the state
//! owner, which runs them; and the wait of the window of input gestures
//! for a key of the display. BRLTTY is asked for the keys bound, and for
//! all its commands while a key is waited for: the others stay its own.

use crate::device::Out;
use crate::keys::{self, BUILT_IN};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::mpsc::UnboundedSender;

#[derive(Default)]
struct Inner {
    /// The command each key runs, by the key's name.
    commands: HashMap<String, String>,
    /// Where a key goes while the window of input gestures waits for one.
    waiting: Option<Sender<&'static str>>,
    /// The display's task, told which keys to ask BRLTTY for.
    device: Option<UnboundedSender<Out>>,
}

impl Inner {
    fn tell_device(&self) {
        let Some(device) = &self.device else { return };
        let names: Vec<&str> = self.commands.keys().map(String::as_str).collect();
        let _ = device.send(Out::Keys(keys::accepted(&names, self.waiting.is_some())));
    }
}

/// The display's keys and their commands; clones share them.
#[derive(Clone)]
pub struct DisplayKeys(Arc<Mutex<Inner>>);

impl Default for DisplayKeys {
    /// NVDA's keys for a display BRLTTY drives.
    fn default() -> DisplayKeys {
        let commands = BUILT_IN.iter().map(|(name, command)| (name.to_string(), command.to_string())).collect();
        DisplayKeys(Arc::new(Mutex::new(Inner { commands, ..Inner::default() })))
    }
}

impl DisplayKeys {
    fn inner(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tell the display's task, from now on, which keys to take.
    pub fn drive(&self, device: UnboundedSender<Out>) {
        let mut inner = self.inner();
        inner.device = Some(device);
        inner.tell_device();
    }

    /// The keys and their commands from now on: (the key's name, the command).
    pub fn set(&self, bindings: impl IntoIterator<Item = (String, String)>) {
        let mut inner = self.inner();
        inner.commands = bindings.into_iter().collect();
        inner.tell_device();
    }

    /// The command the key named so runs.
    pub fn command(&self, name: &str) -> Option<String> {
        self.inner().commands.get(name).cloned()
    }

    /// Wait for a key of the display: the next one goes to the receiver
    /// instead of running its command, until [`DisplayKeys::stop_waiting`].
    pub fn wait(&self) -> Receiver<&'static str> {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut inner = self.inner();
        inner.waiting = Some(tx);
        inner.tell_device();
        rx
    }

    pub fn stop_waiting(&self) {
        let mut inner = self.inner();
        if inner.waiting.take().is_some() {
            inner.tell_device();
        }
    }

    /// The key named so was pressed: true when it was waited for, and is
    /// then nothing else.
    pub fn take(&self, name: &'static str) -> bool {
        let mut inner = self.inner();
        let Some(waiting) = inner.waiting.take() else { return false };
        let sent = waiting.send(name).is_ok();
        inner.tell_device();
        sent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvda_s_keys_until_changed_and_a_waited_key_runs_nothing() {
        let keys = DisplayKeys::default();
        assert_eq!(keys.command("fwinlt").as_deref(), Some("braille.scroll-back"));
        assert_eq!(keys.command("home"), None);
        let (device, mut told) = tokio::sync::mpsc::unbounded_channel();
        keys.drive(device);
        assert!(matches!(told.try_recv(), Ok(Out::Keys(_))));
        keys.set([("home".to_string(), "read.time".to_string())]);
        assert_eq!(keys.command("home").as_deref(), Some("read.time"));
        assert_eq!(keys.command("fwinlt"), None);
        let Ok(Out::Keys(ranges)) = told.try_recv() else { panic!("keys") };
        assert_eq!(ranges, keys::accepted(&["home"], false));
        let waited = keys.wait();
        assert_eq!(told.try_recv().ok(), Some(Out::Keys(keys::accepted(&[], true))));
        assert!(keys.take("fwinrt"));
        assert_eq!(waited.try_recv(), Ok("fwinrt"));
        // Once: the next key runs its command again.
        assert!(!keys.take("home"));
        keys.stop_waiting();
    }
}
