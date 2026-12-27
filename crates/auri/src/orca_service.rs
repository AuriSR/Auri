//! Orca's service on the session bus, answered while Auri runs in Orca's
//! place, so that programs written for Orca speak through Auri.
//!
//! Such a program calls PresentMessage with a text on Orca's service and
//! gets back true. Auri answers under the same name, path and interface,
//! and under those Orca 51 and later serve instead, where SpeakMessage
//! speaks too. The text is said as a message of Auri's own, queued after
//! what is being said, as Orca queues it; the call returns at once.
//!
//! Programs that stop speech through it (FastSM, the Prism library behind
//! TeamTalk) call the InterruptSpeech command of Orca's speech module;
//! those written for Orca 51 (tts-rs) call InterruptSpeech on its speech
//! manager before they speak, and fail when it is not there. Both answer,
//! with that alone. Quit, and everything else that is Orca's own, is
//! refused: a script that switches readers calls Quit to learn whether
//! Orca itself is there.
//!
//! Each name is asked for allowing another owner to take it, and while
//! another has it Auri waits in the bus's queue. Orca asks for its name
//! without taking it, and quits when it is only queued, so Auri gives both
//! names up as soon as an Orca process connects to the bus: it cannot tell
//! which of the two that Orca serves. Once Orca has one of them, Auri asks
//! for both again, waiting behind Orca for that one and answering the
//! other, which Orca leaves alone. If Orca goes without taking either,
//! Auri asks for both again.
//!
//! In a Wayland session Auri says once, when it finds Orca with a name,
//! that both will speak: there the desktop's screen reader switch starts
//! Orca, and someone who had it on before starting Auri hears two readers.
//!
//! AURI_ORCA_SERVICE=off in the environment leaves the service out.

use auri_core::HostNews;
use futures_util::StreamExt;
use std::collections::HashSet;
use tokio::sync::mpsc::UnboundedSender;
use zbus::fdo::{self, DBusProxy, RequestNameFlags, RequestNameReply};
use zbus::names::{BusName, WellKnownName};
use zbus::{interface, Connection};

pub const BUS_NAME: &str = "org.gnome.Orca.Service";
pub const OBJECT_PATH: &str = "/org/gnome/Orca/Service";
/// The name and path Orca 51 and later serve in place of the ones above, which they leave alone.
pub const ORCA1_BUS_NAME: &str = "org.gnome.Orca1.Service";
pub const ORCA1_OBJECT_PATH: &str = "/org/gnome/Orca1/Service";
const SPEECH_MANAGER_PATH: &str = "/org/gnome/Orca1/Service/SpeechManager";
/// Orca's speech module, under the name Orca gives it.
const SPEECH_MODULE: &str = "SpeechAndVerbosityManager";
const MODULE_PATH: &str = "/org/gnome/Orca/Service/SpeechAndVerbosityManager";
const INTERRUPT_COMMAND: &str = "InterruptSpeech";
const BUS_NAMES: [&str; 2] = [BUS_NAME, ORCA1_BUS_NAME];
/// The environment variable that leaves the service out when it is "off".
pub const SWITCH_VARIABLE: &str = "AURI_ORCA_SERVICE";
/// Characters of a message that are said; more could take minutes.
const MAX_MESSAGE_LENGTH: usize = 10_000;
/// Program names in the command line of an Orca process: its script, and the script Nix wraps it as.
const ORCA_PROGRAMS: [&str; 2] = ["orca", ".orca-wrapped"];

/// What a call asks of the state owner.
#[derive(Clone)]
struct Speaker {
    news: UnboundedSender<HostNews>,
}

impl Speaker {
    fn present(&self, text: String) {
        // Orca presents nothing for an empty message, and still answers true.
        if text.is_empty() {
            return;
        }
        let text = match text.char_indices().nth(MAX_MESSAGE_LENGTH) {
            Some((end, _)) => text[..end].to_string(),
            None => text,
        };
        let _ = self.news.send(HostNews::Message(text));
    }

    fn interrupt(&self) {
        let _ = self.news.send(HostNews::Interrupt);
    }
}

fn not_ours(method: &str) -> fdo::Error {
    fdo::Error::NotSupported(format!("{method} is Orca's own; Auri does not do it"))
}

fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Orca's service before version 51.
struct Service(Speaker);

#[interface(name = "org.gnome.Orca.Service")]
impl Service {
    fn present_message(&self, message: String) -> bool {
        self.0.present(message);
        true
    }
    fn get_version(&self) -> String {
        version()
    }
    fn list_modules(&self) -> Vec<String> {
        vec![SPEECH_MODULE.to_string()]
    }
    /// What Auri does of the service, as Orca describes its own.
    fn list_commands(&self) -> Vec<(String, String)> {
        [("GetVersion", "Returns the screen reader's version."), ("PresentMessage", "Presents message to the user.")]
            .map(|(name, what)| (name.to_string(), what.to_string()))
            .to_vec()
    }
    fn show_preferences(&self) -> fdo::Result<bool> {
        Err(not_ours("ShowPreferences"))
    }
    fn quit(&self) -> fdo::Result<bool> {
        Err(not_ours("Quit"))
    }
}

/// Orca's service from version 51 on.
struct Service1(Speaker);

#[interface(name = "org.gnome.Orca1.Service")]
impl Service1 {
    fn present_message(&self, message: String) -> bool {
        self.0.present(message);
        true
    }
    fn speak_message(&self, message: String) -> bool {
        self.0.present(message);
        true
    }
    fn get_version(&self) -> String {
        version()
    }
    fn quit(&self) -> fdo::Result<bool> {
        Err(not_ours("Quit"))
    }
}

/// The speech manager of Orca 51 and later: InterruptSpeech alone. Its
/// Rate property is left out on purpose: Prism takes it for Orca 51 being
/// there, and keeps to the old name while it is missing.
struct SpeechManager(Speaker);

#[interface(name = "org.gnome.Orca1.SpeechManager")]
impl SpeechManager {
    fn interrupt_speech(&self, _notify_user: bool) -> bool {
        self.0.interrupt();
        true
    }
}

/// Orca's speech module before version 51: its InterruptSpeech command alone.
struct Module(Speaker);

#[interface(name = "org.gnome.Orca.Module")]
impl Module {
    fn list_commands(&self) -> Vec<(String, String)> {
        vec![(INTERRUPT_COMMAND.to_string(), "Interrupts speech.".to_string())]
    }
    fn list_runtime_getters(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn list_runtime_setters(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn execute_command(&self, command: String, _notify_user: bool) -> bool {
        if command != INTERRUPT_COMMAND {
            return false;
        }
        self.0.interrupt();
        true
    }
}

/// Whether process `pid` is Orca, by the program names in its command line.
pub fn is_orca(pid: u32) -> bool {
    let Ok(line) = std::fs::read(format!("/proc/{pid}/cmdline")) else { return false };
    line.split(|b| *b == 0).take(3).any(|argument| {
        let argument = String::from_utf8_lossy(argument);
        let program = argument.rsplit('/').next().unwrap_or_default();
        ORCA_PROGRAMS.contains(&program)
    })
}

/// Answer Orca's service until the session bus goes away. `alongside` is
/// given in a Wayland session: the shortcut of the desktop's screen reader
/// switch, when it is known, said once Orca is found with a name.
pub(crate) async fn serve(news: UnboundedSender<HostNews>, alongside: Option<Option<&'static str>>) {
    if std::env::var(SWITCH_VARIABLE).is_ok_and(|v| v.eq_ignore_ascii_case("off")) {
        tracing::debug!("Orca's service is left out, as {SWITCH_VARIABLE} says");
        return;
    }
    let speaker = Speaker { news: news.clone() };
    let connection = zbus::connection::Builder::session()
        .and_then(|b| b.serve_at(OBJECT_PATH, Service(speaker.clone())))
        .and_then(|b| b.serve_at(ORCA1_OBJECT_PATH, Service1(speaker.clone())))
        .and_then(|b| b.serve_at(SPEECH_MANAGER_PATH, SpeechManager(speaker.clone())))
        .and_then(|b| b.serve_at(MODULE_PATH, Module(speaker)));
    let connection = match connection {
        Ok(builder) => builder.build().await,
        Err(e) => Err(e),
    };
    let connection = match connection {
        Ok(c) => c,
        Err(e) => return tracing::warn!(error = %e, "no session bus: programs that ask Orca to speak are not heard"),
    };
    if let Err(e) = keep_names(&connection, news, alongside).await {
        tracing::warn!(error = %e, "Orca's service stopped");
    }
}

/// The names Auri has, and the Orca it gave them up for.
struct Names<'c> {
    connection: &'c Connection,
    bus: DBusProxy<'c>,
    owned: HashSet<String>,
    /// The connections of an Orca process the names were given up for, while it has taken neither.
    yielding_to: HashSet<String>,
    news: UnboundedSender<HostNews>,
    alongside: Option<Option<&'static str>>,
    noticed: bool,
}

async fn keep_names(connection: &Connection, news: UnboundedSender<HostNews>, alongside: Option<Option<&'static str>>) -> zbus::Result<()> {
    let bus = DBusProxy::new(connection).await?;
    let mut owners = bus.receive_name_owner_changed().await?;
    let mut acquired = bus.receive_name_acquired().await?;
    let mut lost = bus.receive_name_lost().await?;
    let mut names = Names { connection, bus, owned: HashSet::new(), yielding_to: HashSet::new(), news, alongside, noticed: false };
    names.request_all().await;
    loop {
        tokio::select! {
            Some(signal) = acquired.next() => {
                let Ok(args) = signal.args() else { continue };
                if BUS_NAMES.contains(&args.name.as_str()) {
                    tracing::debug!(name = %args.name, "Auri answers Orca's service");
                    names.owned.insert(args.name.to_string());
                }
            }
            Some(signal) = lost.next() => {
                let Ok(args) = signal.args() else { continue };
                if names.owned.remove(args.name.as_str()) {
                    tracing::debug!(name = %args.name, "Auri no longer answers Orca's service");
                }
            }
            Some(signal) = owners.next() => {
                let Ok(args) = signal.args() else { continue };
                let new = args.new_owner.as_ref().map(|o| o.to_string());
                names.owner_changed(args.name.as_str(), args.old_owner.is_some(), new).await;
            }
            else => return Ok(()),
        }
    }
}

impl Names<'_> {
    async fn request_all(&mut self) {
        for name in BUS_NAMES {
            if self.owned.contains(name) {
                continue;
            }
            let reply = self.connection.request_name_with_flags(WellKnownName::from_static_str_unchecked(name), RequestNameFlags::AllowReplacement.into()).await;
            match reply {
                Ok(RequestNameReply::InQueue | RequestNameReply::Exists) => self.note_orca(name, None).await,
                Ok(_) => {}
                Err(e) => tracing::warn!(name, error = %e, "could not ask for Orca's service"),
            }
        }
    }

    async fn pid_of(&self, connection: &str) -> Option<u32> {
        let name = BusName::try_from(connection).ok()?;
        self.bus.get_connection_unix_process_id(name).await.ok()
    }

    async fn is_orca_connection(&self, connection: &str) -> bool {
        self.pid_of(connection).await.is_some_and(is_orca)
    }

    /// In a Wayland session, say once that both readers speak if the owner of `name` is Orca.
    async fn note_orca(&mut self, name: &str, owner: Option<String>) {
        let Some(switch) = self.alongside.filter(|_| !self.noticed) else { return };
        let owner = match owner {
            Some(owner) => owner,
            None => {
                let Ok(name) = BusName::try_from(name) else { return };
                match self.bus.get_name_owner(name).await {
                    Ok(owner) => owner.to_string(),
                    // Nobody has it, or its owner is gone already.
                    Err(_) => return,
                }
            }
        };
        if self.is_orca_connection(&owner).await {
            self.noticed = true;
            tracing::info!(name, "Orca has its name in this Wayland session; saying so");
            let _ = self.news.send(HostNews::OrcaAlongside { switch });
        }
    }

    async fn owner_changed(&mut self, name: &str, had_owner: bool, new: Option<String>) {
        let own = self.connection.unique_name().map(|n| n.to_string());
        if BUS_NAMES.contains(&name) {
            let Some(new) = new.filter(|n| Some(n) != own.as_ref()) else { return };
            if name == ORCA1_BUS_NAME {
                self.note_orca(name, Some(new.clone())).await;
            }
            // A program queued behind Auri is handed the name Auri gave up,
            // and asking again then would take Orca's name before Orca asks;
            // Orca may ask on another connection than the one yielded to, so
            // the new owner's process is what tells.
            if !self.yielding_to.is_empty() && self.is_orca_connection(&new).await {
                // Orca has one: wait behind it for that one, and answer the other.
                self.yielding_to.clear();
                self.request_all().await;
            }
            return;
        }
        if !name.starts_with(':') {
            return;
        }
        if new.is_none() && self.yielding_to.remove(name) {
            if self.yielding_to.is_empty() {
                tracing::debug!("Orca left without taking a name of its service");
                self.request_all().await;
            }
            return;
        }
        if had_owner || new.is_none() || (self.owned.is_empty() && self.yielding_to.is_empty()) {
            return;
        }
        if !self.is_orca_connection(name).await {
            return;
        }
        self.yielding_to.insert(name.to_string());
        // Orca asks for its name a moment after it connects, and quits when it is not given it.
        if !self.owned.is_empty() {
            tracing::info!("Orca is starting: Auri gives it the names of its service");
            for owned in std::mem::take(&mut self.owned) {
                if let Err(e) = self.connection.release_name(owned.as_str()).await {
                    tracing::warn!(name = owned, error = %e, "could not give up a name of Orca's service");
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "orca_service_tests.rs"]
mod tests;
