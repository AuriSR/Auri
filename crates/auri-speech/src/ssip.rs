//! Speech Dispatcher backend, speaking its socket protocol (SSIP) directly.
//!
//! Auri sends one utterance at a time in one server priority class and
//! cancels its own messages explicitly; ordering and interruption are decided
//! by Auri's queue. The server's events are best-effort, so the queue never
//! depends on them to make progress.

pub use crate::voices::{by_variant, varied_name, VoiceChoice, VoiceInfo};
use crate::{Backend, BackendEvent, SpeechError, SpeechSettings};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::unix::OwnedWriteHalf;
use tokio::net::UnixStream;
use tokio::sync::mpsc;

#[path = "ssip_language.rs"]
mod language;
#[path = "ssip_marks.rs"]
mod marks;

const REPLY_TIMEOUT: Duration = Duration::from_secs(2);

/// How to reach and configure the speech server.
#[derive(Clone, Debug, Default)]
pub struct SsipConfig {
    /// Socket path. `None`: `SPEECHD_ADDRESS`, then the default per-user socket.
    pub socket: Option<PathBuf>,
    /// Start the server when it is not running.
    pub autospawn: bool,
    /// Synthesizer, voice, rate and the rest.
    pub settings: SpeechSettings,
}

/// Entries of a list of the speech server that are taken: a bound on what
/// a server may make Auri keep, well above the fifteen thousand voices
/// that eSpeak NG lists with its variants.
const MAX_LISTED: usize = 100_000;

/// The synthesizers (output modules) the speech server offers. Asked on a
/// connection of its own, which is closed again: what Auri speaks through
/// is not touched.
pub async fn list_output_modules(config: &SsipConfig) -> Result<Vec<String>, SpeechError> {
    let mut asking = SsipBackend::connect(SsipConfig { settings: SpeechSettings::default(), ..config.clone() }).await?;
    let reply = asking.command("LIST OUTPUT_MODULES").await;
    asking.close().await;
    Ok(listed(reply?).map(|line| line.trim().to_string()).filter(|m| !m.is_empty()).collect())
}

/// The voices of the synthesizer `module` (`None`: of the one the speech
/// server uses by default). Asked on a connection of its own, as
/// [`list_output_modules`] does.
///
/// Not to be asked while Auri speaks: the queue asks, through its backend
/// ([`crate::SpeechHandle::voices`]; see [`crate::queue::LIST_QUIET`] for
/// what the speech server does otherwise).
pub async fn list_voices(config: &SsipConfig, module: Option<&str>) -> Result<Vec<VoiceInfo>, SpeechError> {
    let settings = SpeechSettings { output_module: module.map(str::to_string), ..SpeechSettings::default() };
    let mut asking = SsipBackend::connect(SsipConfig { settings, ..config.clone() }).await?;
    let reply = asking.command("LIST SYNTHESIS_VOICES").await;
    asking.close().await;
    Ok(listed(reply?).filter_map(voice_line).collect())
}

/// The lines of a list: every line of the reply but the last, which says
/// that the list is complete.
fn listed(reply: Reply) -> impl Iterator<Item = String> {
    let entries = reply.lines.len().saturating_sub(1);
    reply.lines.into_iter().take(entries.min(MAX_LISTED))
}

/// One line of the list of voices: name, language and variant, separated
/// by tabs. The name is kept to the letter, blanks at its end included: a
/// voice is set only by the very name it is listed with (eSpeak NG lists
/// "Cherokee " so, and does not know "Cherokee").
fn voice_line(line: String) -> Option<VoiceInfo> {
    let mut parts = line.split('\t');
    let name = parts.next().filter(|n| !n.trim().is_empty())?.to_string();
    let mut rest = parts.map(str::trim);
    Some(VoiceInfo { name, language: rest.next().unwrap_or("").to_string(), variant: rest.next().unwrap_or("").to_string() })
}

impl SsipConfig {
    pub fn socket_path(&self) -> Option<PathBuf> {
        if let Some(p) = &self.socket {
            return Some(p.clone());
        }
        if let Ok(a) = std::env::var("SPEECHD_ADDRESS") {
            if let Some(p) = a.strip_prefix("unix_socket:") {
                return Some(PathBuf::from(p));
            }
        }
        let run = std::env::var_os("XDG_RUNTIME_DIR")?;
        Some(PathBuf::from(run).join("speech-dispatcher/speechd.sock"))
    }
}

struct Reply {
    code: u16,
    lines: Vec<String>,
}

struct Link {
    writer: OwnedWriteHalf,
    replies: mpsc::UnboundedReceiver<Reply>,
    events: mpsc::UnboundedReceiver<Reply>,
}

pub struct SsipBackend {
    config: SsipConfig,
    link: Option<Link>,
    /// Server message identifier → Auri's utterance identifier.
    ids: HashMap<String, u64>,
    /// When the speech server was last asked to start.
    spawned: Option<std::time::Instant>,
    /// The voices of the synthesizer, for speaking in other languages:
    /// asked once for each synthesizer.
    voices: Option<(Option<String>, VoiceChoice)>,
    /// A synthesizer whose voices could not be listed, and when.
    unlisted: Option<(Option<String>, std::time::Instant)>,
    /// What speaks instead of the voice set, for another language.
    speaking_as: Option<language::SpokenAs>,
    /// The marks of each message handed over that has some (by the server's message identifier).
    marks: HashMap<String, marks::MessageMarks>,
    /// Output modules found to report no marks: their messages are cut at each mark.
    markless: std::collections::HashSet<Option<String>>,
    /// Events worked out and not yet given (the marks a module did not report, before the end).
    told: std::collections::VecDeque<BackendEvent>,
}

/// The speech server is asked to start at most this often: a server that
/// cannot start must not cost every utterance the wait for it.
const RESPAWN_INTERVAL: Duration = Duration::from_secs(30);

impl SsipBackend {
    /// Connect to the speech server.
    pub async fn connect(config: SsipConfig) -> Result<Self, SpeechError> {
        let mut b = SsipBackend {
            config,
            link: None,
            ids: HashMap::new(),
            spawned: None,
            voices: None,
            unlisted: None,
            speaking_as: None,
            marks: HashMap::new(),
            markless: Default::default(),
            told: Default::default(),
        };
        b.ensure_link().await?;
        Ok(b)
    }

    async fn ensure_link(&mut self) -> Result<(), SpeechError> {
        if self.link.is_some() {
            return Ok(());
        }
        let path = self.config.socket_path().ok_or_else(|| SpeechError::Unavailable("no socket path".into()))?;
        let stream = match UnixStream::connect(&path).await {
            Ok(s) => s,
            Err(first) => {
                // A server that went away later (it crashed, or was stopped to
                // get rid of a stuck voice) is started again, like the first time.
                let recently = self.spawned.is_some_and(|at| at.elapsed() < RESPAWN_INTERVAL);
                if !self.config.autospawn || recently {
                    return Err(SpeechError::Unavailable(format!("{}: {first}", path.display())));
                }
                self.spawned = Some(std::time::Instant::now());
                tracing::info!("speech server not reachable; asking it to start");
                let spawn = tokio::process::Command::new("speech-dispatcher").arg("--spawn").kill_on_drop(true).status();
                if tokio::time::timeout(Duration::from_secs(5), spawn).await.is_err() {
                    tracing::warn!("starting the speech server took too long");
                }
                let mut last = first;
                let mut found = None;
                for _ in 0..20 {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    match UnixStream::connect(&path).await {
                        Ok(s) => {
                            found = Some(s);
                            break;
                        }
                        Err(e) => last = e,
                    }
                }
                found.ok_or_else(|| SpeechError::Unavailable(format!("{}: {last}", path.display())))?
            }
        };
        let (r, writer) = stream.into_split();
        let (rtx, replies) = mpsc::unbounded_channel();
        let (etx, events) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            let mut lines = BufReader::new(r).lines();
            let mut acc: Vec<String> = Vec::new();
            while let Ok(Some(l)) = lines.next_line().await {
                let Some(code) = l.get(..3).and_then(|c| c.parse::<u16>().ok()) else { continue };
                let last = l.as_bytes().get(3) == Some(&b' ');
                acc.push(l.get(4..).unwrap_or("").to_string());
                if last {
                    let rep = Reply { code, lines: std::mem::take(&mut acc) };
                    let sent = if (700..800).contains(&code) { etx.send(rep) } else { rtx.send(rep) };
                    if sent.is_err() {
                        break;
                    }
                }
            }
        });
        self.link = Some(Link { writer, replies, events });
        self.ids.clear();
        self.marks.clear();
        // A new connection speaks in the voice set.
        self.speaking_as = None;
        let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
        self.command(&format!("SET SELF CLIENT_NAME {}:auri:main", sanitize_token(&user))).await?;
        self.command("SET SELF NOTIFICATION ALL ON").await?;
        self.command("SET SELF PRIORITY MESSAGE").await?;
        self.command("SET SELF SSML_MODE off").await?;
        self.apply_settings().await
    }

    /// Tell the speech server how to speak: every parameter that is set, in
    /// an order in which none undoes another (the voice after the
    /// synthesizer and the language it belongs to).
    async fn apply_settings(&mut self) -> Result<(), SpeechError> {
        let s = self.config.settings.clone();
        // What speaks instead of the voice set is undone only by setting
        // the voice again, or, with none set, the language.
        let mut restored = voice_name(&s).is_none();
        if let Some(m) = &s.output_module {
            self.command(&format!("SET SELF OUTPUT_MODULE {}", sanitize_token(m))).await?;
        }
        if let Some(l) = &s.language {
            self.command(&format!("SET SELF LANGUAGE {}", sanitize_token(l))).await?;
        }
        // A voice the synthesizer does not have (it was chosen for another
        // one) must not cost the connection: the server's choice stays.
        if let Some(v) = voice_name(&s) {
            match self.command(&format!("SET SELF SYNTHESIS_VOICE {v}")).await {
                Ok(_) => restored = true,
                Err(SpeechError::Protocol(_)) => tracing::warn!("the speech server does not know the voice that is set"),
                Err(e) => return Err(e),
            }
        }
        if restored {
            self.speaking_as = None;
        }
        for (name, value) in [("RATE", s.rate), ("PITCH", s.pitch), ("VOLUME", s.volume)] {
            if let Some(v) = value {
                self.command(&format!("SET SELF {name} {}", v.clamp(-100, 100))).await?;
            }
        }
        if let Some(p) = s.punctuation.as_deref().filter(|p| matches!(*p, "none" | "some" | "most" | "all")) {
            self.command(&format!("SET SELF PUNCTUATION {p}")).await?;
        }
        // Capitals are told by Auri itself where a character is spelled, as NVDA tells them, and
        // nowhere else: the synthesizer tells none. One that does not know the setting speaks all the same.
        if let Err(SpeechError::Protocol(e)) = self.command("SET SELF CAP_LET_RECOGN none").await {
            tracing::debug!(error = %e, "the speech server does not take how capitals are told");
        }
        Ok(())
    }

    async fn write(&mut self, data: &str) -> Result<(), SpeechError> {
        let link = self.link.as_mut().ok_or_else(|| SpeechError::Unavailable("not connected".into()))?;
        if let Err(e) = link.writer.write_all(data.as_bytes()).await {
            self.link = None;
            return Err(SpeechError::Unavailable(e.to_string()));
        }
        Ok(())
    }

    async fn reply(&mut self) -> Result<Reply, SpeechError> {
        let link = self.link.as_mut().ok_or_else(|| SpeechError::Unavailable("not connected".into()))?;
        match tokio::time::timeout(REPLY_TIMEOUT, link.replies.recv()).await {
            Ok(Some(r)) => Ok(r),
            Ok(None) => {
                self.link = None;
                Err(SpeechError::Unavailable("connection closed".into()))
            }
            Err(_) => {
                // A reply that never comes means the server or its engine is stuck.
                self.link = None;
                Err(SpeechError::Timeout)
            }
        }
    }

    async fn command(&mut self, line: &str) -> Result<Reply, SpeechError> {
        self.write(&format!("{line}\r\n")).await?;
        let r = self.reply().await?;
        if (200..300).contains(&r.code) {
            Ok(r)
        } else {
            Err(SpeechError::Protocol(format!("{} {}", r.code, r.lines.join(" "))))
        }
    }

}

impl Backend for SsipBackend {
    async fn speak_in(&mut self, id: u64, text: &str, language: Option<&str>) -> Result<(), SpeechError> {
        self.speak_all(id, &[crate::Part::new(text, language)]).await.map(|_| ())
    }

    async fn speak_parts(&mut self, id: u64, parts: &[crate::Part]) -> Result<usize, SpeechError> {
        self.speak_all(id, parts).await
    }

    async fn speak(&mut self, id: u64, text: &str) -> Result<(), SpeechError> {
        self.speak_in(id, text, None).await
    }

    async fn cancel(&mut self) -> Result<(), SpeechError> {
        if self.link.is_none() {
            return Ok(());
        }
        self.command("CANCEL self").await.map(|_| ())
    }

    async fn next_event(&mut self) -> Option<BackendEvent> {
        loop {
            if let Some(told) = self.told.pop_front() {
                return Some(told);
            }
            let Some(link) = self.link.as_mut() else {
                // Disconnected: the queue's watchdog and the next speak() recover.
                return std::future::pending().await;
            };
            let Some(ev) = link.events.recv().await else {
                self.link = None;
                continue;
            };
            let Some(message) = ev.lines.first().cloned() else { continue };
            let Some(id) = self.ids.get(&message).copied() else { continue };
            self.heard(ev.code, &message, &ev.lines, id);
        }
    }

    async fn voices(&mut self, module: Option<&str>) -> Result<Vec<VoiceInfo>, SpeechError> {
        let listed = list_voices(&self.config, module).await?;
        // The list of the synthesizer in use is what speaking in another
        // language chooses a voice from: kept, so that the first words in
        // another language do not wait while it is listed a second time
        // (fifteen thousand entries with eSpeak NG), with nothing else
        // spoken or stopped meanwhile.
        if module == self.config.settings.output_module.as_deref() && !listed.is_empty() {
            self.voices = Some((self.config.settings.output_module.clone(), by_variant(listed.clone())));
            self.unlisted = None;
        }
        Ok(listed)
    }

    async fn configure(&mut self, settings: &SpeechSettings) -> Result<(), SpeechError> {
        let old = std::mem::replace(&mut self.config.settings, settings.clone());
        if old == *settings || self.link.is_none() {
            // Not connected: the next connection is made with the new settings.
            return Ok(());
        }
        // A parameter that is no longer set goes back to what the server
        // would choose, which only a new connection gives. The queue asks
        // for this between utterances only: the events of the old
        // connection are lost with it.
        let unset = |was: bool, is: bool| was && !is;
        let back_to_server = unset(old.output_module.is_some(), settings.output_module.is_some())
            || unset(old.language.is_some(), settings.language.is_some())
            || unset(old.voice.is_some(), settings.voice.is_some())
            || unset(old.rate.is_some(), settings.rate.is_some())
            || unset(old.pitch.is_some(), settings.pitch.is_some())
            || unset(old.volume.is_some(), settings.volume.is_some())
            || unset(old.punctuation.is_some(), settings.punctuation.is_some());
        if back_to_server {
            self.close().await;
            return self.ensure_link().await;
        }
        self.apply_settings().await
    }

    async fn close(&mut self) {
        if self.link.is_some() {
            let _ = self.write("QUIT\r\n").await;
        }
        self.link = None;
    }
}

/// Make text safe to send as an SSIP message body: no carriage returns, no
/// other control characters, and no line that the server would read as the
/// end-of-message marker.
fn escape_text(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| {
            if c == '\n' {
                '\n'
            } else if c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    cleaned.split('\n').map(|l| if l.starts_with('.') { format!(".{l}") } else { l.to_string() }).collect::<Vec<_>>().join("\r\n")
}

/// The name of the voice that is set, as the speech server is told it: in
/// its variant when one is set too. A variant without a voice has nothing
/// to be a variant of, and the server's own choice of voice stays.
fn voice_name(s: &SpeechSettings) -> Option<String> {
    let voice = s.voice.as_deref().map(sanitize_name).filter(|v| !v.trim().is_empty())?;
    match s.variant.as_deref().map(sanitize_name).filter(|v| !v.trim().is_empty()) {
        Some(variant) => Some(sanitize_name(&varied_name(&voice, &variant))),
        None => Some(voice),
    }
}

/// A name the speech server gave (a voice) as it is sent back to it: one
/// line, without control characters, and otherwise to the letter.
fn sanitize_name(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(128).collect()
}

/// Restrict a value used inside a command line to characters the protocol
/// accepts in a parameter.
fn sanitize_token(s: &str) -> String {
    let t: String = s.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+')).collect();
    if t.is_empty() {
        "x".into()
    } else {
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_protects_the_end_marker_and_strips_controls() {
        assert_eq!(escape_text("one\n.\ntwo"), "one\r\n..\r\ntwo");
        assert_eq!(escape_text("a\r\nb\u{7}c"), "a \r\nb c");
        assert_eq!(escape_text(".hidden"), "..hidden");
    }

    #[test]
    fn a_voice_name_stays_one_line_and_a_list_ends_before_its_last_line() {
        assert_eq!(sanitize_name("English (America)\r\nQUIT"), "English (America)QUIT");
        let reply =
            Reply { code: 200, lines: vec!["Turkish\ttr\tnone".into(), "English (America)\ten-US\tnone".into(), "OK VOICE LIST SENT".into()] };
        let voices: Vec<VoiceInfo> = listed(reply).filter_map(voice_line).collect();
        assert_eq!(voices.len(), 2);
        assert_eq!((voices[1].name.as_str(), voices[1].language.as_str(), voices[1].variant.as_str()), ("English (America)", "en-US", "none"));
        assert_eq!(listed(Reply { code: 250, lines: vec!["OK MODULE LIST SENT".into()] }).count(), 0);
        // A blank at the end of a name is part of the name.
        let cherokee = voice_line("Cherokee \tchr-US-QAAA-X-WEST\tnone".into()).expect("a voice");
        assert_eq!((cherokee.name.as_str(), cherokee.language.as_str()), ("Cherokee ", "chr-US-QAAA-X-WEST"));
        assert!(voice_line(" \ten\tnone".into()).is_none());
    }

    #[test]
    fn a_voice_is_set_in_its_variant_and_a_variant_alone_sets_nothing() {
        let set = |voice: Option<&str>, variant: Option<&str>| {
            voice_name(&SpeechSettings { voice: voice.map(str::to_string), variant: variant.map(str::to_string), ..SpeechSettings::default() })
        };
        assert_eq!(set(Some("Turkish"), None).as_deref(), Some("Turkish"));
        assert_eq!(set(Some("Turkish"), Some("Alex")).as_deref(), Some("Turkish+Alex"));
        assert_eq!(set(None, Some("Alex")), None);
        assert_eq!(set(Some("Turkish"), Some("Alex\r\nQUIT")).as_deref(), Some("Turkish+AlexQUIT"));
        // A name is sent as it is listed, the blank at its end too.
        assert_eq!(set(Some("Cherokee "), None).as_deref(), Some("Cherokee "));
        assert_eq!(set(Some("Cherokee "), Some("Alicia")).as_deref(), Some("Cherokee +Alicia"));
        assert_eq!(set(Some("  "), Some("Alex")), None);
    }

    #[test]
    fn a_list_as_long_as_espeak_ng_s_with_its_variants_is_taken_whole() {
        let mut lines: Vec<String> = (0..15_000).map(|i| format!("voice {i}\ten\tnone")).collect();
        lines.push("OK VOICE LIST SENT".into());
        assert_eq!(listed(Reply { code: 200, lines }).count(), 15_000);
    }

    #[test]
    fn tokens_cannot_inject_commands() {
        assert_eq!(sanitize_token("espeak-ng\r\nQUIT"), "espeak-ngQUIT");
        assert_eq!(sanitize_token(""), "x");
    }
}
