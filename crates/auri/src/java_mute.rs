//! A Java program read twice. A Swing program that Auri reads through its
//! agent may also be on the accessibility bus, put there by the Java ATK
//! Wrapper where that is installed and switched on. Both tell of the same
//! keys: the user would hear everything twice, the second time with less
//! (the wrapper knows no label that only stands before a field). While the
//! agent serves a process, what the wrapper reports of it is not passed on.
//!
//! So is a JavaFX program: JavaFX shows its windows through GTK, which puts
//! each on the bus as a frame with nothing in it. That frame would be said
//! when the window comes to the front, over what the agent tells of it.
//!
//! Only these are silenced: the wrapper, known by the toolkit it names, and
//! GTK in a JavaFX program that has no SWT in it. A program built with SWT
//! is GTK's on the bus, and stays read there though a window of Swing or of
//! JavaFX inside it is read through the agent.

use crate::java_access::JavaAccess;
use auri_ax::{AxEvent, EventKind, NodeId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::mpsc;

/// More applications than this are not remembered: the oldest answers are asked for again.
const MOST_KNOWN: usize = 512;

/// What is asked of the accessibility bus.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    /// One application that reported and is not known.
    One(Arc<str>),
    /// Every application: the programs the agents serve changed.
    All,
}

/// The applications of the bus, by their names on it: whether what they report is passed on.
pub(crate) struct Buses {
    /// True for one that is silenced; none for one being asked about.
    known: Mutex<HashMap<Arc<str>, Option<bool>>>,
    unknown: mpsc::UnboundedSender<Asked>,
}

impl Buses {
    pub(crate) fn new() -> (Buses, mpsc::UnboundedReceiver<Asked>) {
        let (unknown, asked) = mpsc::unbounded_channel();
        (Buses { known: Mutex::new(HashMap::new()), unknown }, asked)
    }

    fn known(&self) -> std::sync::MutexGuard<'_, HashMap<Arc<str>, Option<bool>>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The programs the agents serve changed: every application is asked about again. What is known of them
    /// stays until the answers are there, so that one silenced does not speak in between.
    pub(crate) fn again(&self) {
        let _ = self.unknown.send(Asked::All);
    }

    /// True for an application whose reports are not passed on. One not known yet is asked about, and passed
    /// on until the answer is there.
    fn silenced(&self, bus: &Arc<str>) -> bool {
        let mut known = self.known();
        match known.get(bus) {
            Some(answer) => answer.unwrap_or(false),
            None => {
                if known.len() >= MOST_KNOWN {
                    known.clear();
                }
                known.insert(bus.clone(), None);
                let _ = self.unknown.send(Asked::One(bus.clone()));
                false
            }
        }
    }

    fn answer(&self, bus: &Arc<str>, silenced: bool) {
        let mut known = self.known();
        if known.len() >= MOST_KNOWN && !known.contains_key(bus) {
            known.clear();
        }
        known.insert(bus.clone(), Some(silenced));
    }

    fn all(&self) -> Vec<Arc<str>> {
        self.known().keys().cloned().collect()
    }
}

/// True for the name of the toolkit the Java ATK Wrapper gives.
pub(crate) fn is_wrapper(toolkit: &str) -> bool {
    let toolkit = toolkit.trim().to_ascii_lowercase();
    toolkit.contains("access-bridge") || toolkit.contains("atk-wrapper") || toolkit.contains("atkwrapper")
}

/// The bit of a program's toolkits that says it runs JavaFX.
const JAVAFX: u8 = 2;

/// True for the name of the toolkit GTK gives, which JavaFX shows its windows through.
pub(crate) fn is_gtk(toolkit: &str) -> bool {
    toolkit.trim().eq_ignore_ascii_case("gtk")
}

/// True when the libraries a process has loaded hold SWT, whose windows are read through the bus.
pub(crate) fn has_swt(maps: &str) -> bool {
    maps.lines().any(|l| l.rsplit('/').next().is_some_and(|file| file.starts_with("libswt-")))
}

/// The object an event of the bus is about.
fn about(kind: &EventKind) -> Option<&NodeId> {
    match kind {
        EventKind::FocusGained(n)
        | EventKind::FocusLost(n)
        | EventKind::WindowActivated(n)
        | EventKind::WindowDeactivated(n)
        | EventKind::SelectionChanged(n)
        | EventKind::TextElsewhere(n)
        | EventKind::Changed(n)
        | EventKind::SelectedChildrenChanged(n)
        | EventKind::ActiveDescendantChanged { node: n, .. }
        | EventKind::Announcement { node: n, .. }
        | EventKind::Appeared(n)
        | EventKind::Notified(n)
        | EventKind::StopSpeech(n)
        | EventKind::ProgressChanged(n)
        | EventKind::DocumentLoaded(n)
        | EventKind::Toggled { node: n, .. }
        | EventKind::CaretMoved { node: n, .. }
        | EventKind::PageCaretMoved { node: n, .. }
        | EventKind::TextInserted { node: n, .. }
        | EventKind::TextDeleted { node: n, .. } => Some(n),
        // That an object or an application is gone is always passed on: what was kept of it is let go.
        EventKind::Defunct(_) | EventKind::ApplicationGone(_) | EventKind::Disconnected | EventKind::Reconnected => None,
    }
}

impl JavaAccess {
    /// True for an event of the accessibility bus that tells of a program an agent serves, through the Java
    /// ATK Wrapper: the agent tells the same. Costs nothing while no Java program is read.
    pub fn silences(&self, event: &AxEvent) -> bool {
        if !self.linked() {
            return false;
        }
        about(&event.kind).is_some_and(|node| self.buses.silenced(&node.app))
    }

    /// Answer what [`Buses`] asks, for as long as Auri runs.
    pub(crate) fn answer_buses(self: &Arc<Self>, provider: Arc<auri_atspi::AtspiProvider>, mut asked: mpsc::UnboundedReceiver<Asked>) {
        let access = self.clone();
        tokio::spawn(async move {
            while let Some(asked) = asked.recv().await {
                let buses: Vec<Arc<str>> = match asked {
                    Asked::One(bus) => vec![bus],
                    Asked::All => {
                        let mut all = access.buses.all();
                        // Without a Java program read, nothing more is asked of the bus than what is known.
                        if access.linked() {
                            all.extend(provider.application_buses().await.into_iter().map(Arc::from));
                        }
                        all.sort_unstable();
                        all.dedup();
                        all
                    }
                };
                for bus in buses {
                    let silenced = access.silences_bus(&provider, &bus).await;
                    access.buses.answer(&bus, silenced);
                }
            }
        });
    }

    async fn silences_bus(&self, provider: &auri_atspi::AtspiProvider, bus: &Arc<str>) -> bool {
        if !self.linked() {
            return false;
        }
        let (pid, toolkit) = provider.process_and_toolkit(bus).await;
        let silenced = match pid.and_then(|pid| self.toolkits_of(pid).map(|toolkits| (pid, toolkits))) {
            Some(_) if is_wrapper(&toolkit) => true,
            Some((pid, toolkits)) if toolkits & JAVAFX != 0 && is_gtk(&toolkit) => {
                let maps = tokio::task::spawn_blocking(move || std::fs::read_to_string(format!("/proc/{pid}/maps"))).await;
                maps.ok().and_then(Result::ok).is_some_and(|maps| !has_swt(&maps))
            }
            _ => false,
        };
        if silenced {
            tracing::info!(bus = %bus, pid, toolkit, "a Java program is also on the accessibility bus: read through the agent alone");
        }
        silenced
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wrapper_is_known_by_the_toolkit_it_names() {
        assert!(is_wrapper("J2SE-access-bridge"));
        assert!(is_wrapper(" j2se-access-bridge "));
        assert!(is_wrapper("java-atk-wrapper"));
        // A program of SWT is GTK's on the bus, and one of Qt its own.
        assert!(!is_wrapper("gtk"));
        assert!(!is_wrapper("GTK"));
        assert!(!is_wrapper("Qt"));
        assert!(!is_wrapper(""));
    }

    #[test]
    fn a_program_with_swt_in_it_is_known_by_its_libraries() {
        assert!(is_gtk("gtk"));
        assert!(is_gtk("GTK"));
        assert!(!is_gtk("Qt"));
        assert!(has_swt("7f00-7f01 r-xp 00000000 08:01 1 /home/u/.swt/lib/linux/x86_64/libswt-gtk-4965r11.so\n"));
        assert!(has_swt("7f00-7f01 r-xp 00000000 08:01 1 /tmp/libswt-pi4-gtk-4965r11.so (deleted)\n"));
        assert!(!has_swt("7f00-7f01 r-xp 00000000 08:01 1 /usr/lib/jvm/x/lib/libglass.so\n7f02-7f03 r-xp 0 0 0 /usr/lib/libgtk-3.so.0\n"));
    }

    #[test]
    fn an_application_is_passed_on_until_it_is_known_to_be_read_twice() {
        let (buses, mut asked) = Buses::new();
        let bus: Arc<str> = ":1.7".into();
        // Not known: passed on, and asked about once.
        assert!(!buses.silenced(&bus));
        assert!(!buses.silenced(&bus));
        assert_eq!(asked.try_recv().ok(), Some(Asked::One(bus.clone())));
        assert!(asked.try_recv().is_err());
        buses.answer(&bus, true);
        assert!(buses.silenced(&bus));
        // The programs served changed: all are asked about again, and one silenced stays so meanwhile.
        buses.again();
        assert_eq!(asked.try_recv().ok(), Some(Asked::All));
        assert!(buses.silenced(&bus));
        assert_eq!(buses.all(), vec![bus.clone()]);
        buses.answer(&bus, false);
        assert!(!buses.silenced(&bus));
        // One that never reported is known from the answer for all.
        let other: Arc<str> = ":1.9".into();
        buses.answer(&other, true);
        assert!(buses.silenced(&other));
        assert!(asked.try_recv().is_err());
    }

    #[test]
    fn what_is_gone_is_always_passed_on() {
        let node = NodeId::new(":1.7", "/a", 0);
        assert!(about(&EventKind::FocusGained(node.clone())).is_some());
        assert!(about(&EventKind::Defunct(node)).is_none());
        assert!(about(&EventKind::ApplicationGone(":1.7".into())).is_none());
    }
}
