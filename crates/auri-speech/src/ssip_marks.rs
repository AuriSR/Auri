//! The index marks of messages handed to the speech server: in SSML, its
//! marks, told back as the server reports them; where its output module
//! reports none, as each message begins and ends (and its messages are cut
//! at their marks from then on).

use super::*;

/// What became of the marks of a message handed over: told as the server
/// reports them, or as it begins (those at its beginning) and ends (those
/// it did not report).
pub(super) struct MessageMarks {
    marks: Vec<u32>,
    /// How many of them are at its beginning.
    leading: usize,
    /// How many of them were told.
    reported: usize,
    /// The server reported one of them itself.
    by_server: bool,
    /// The output module that speaks it.
    pub(super) module: Option<String>,
}

impl MessageMarks {
    pub(super) fn new(marks: &[crate::Mark], module: Option<String>) -> MessageMarks {
        MessageMarks { marks: marks.iter().map(|(_, m)| *m).collect(), leading: marks.iter().take_while(|(at, _)| *at == 0).count(), reported: 0, by_server: false, module }
    }

    fn told(&mut self, upto: usize) -> Vec<u32> {
        let upto = upto.min(self.marks.len());
        let told = self.marks.get(self.reported..upto).map(<[u32]>::to_vec).unwrap_or_default();
        self.reported = self.reported.max(upto);
        told
    }

    /// Those at its beginning, as it begins.
    pub(super) fn leading(&mut self) -> Vec<u32> {
        self.told(self.leading)
    }

    /// Those up to the one the server reported by its name.
    pub(super) fn reached(&mut self, name: &str) -> Vec<u32> {
        let Ok(mark) = name.trim().parse::<u32>() else { return Vec::new() };
        if !self.marks.contains(&mark) {
            return Vec::new();
        }
        self.by_server = true;
        match self.marks.iter().skip(self.reported).position(|m| *m == mark) {
            Some(i) => {
                let upto = self.reported + i + 1;
                self.told(upto)
            }
            None => Vec::new(),
        }
    }

    /// It had marks within it and the server reported none of them.
    pub(super) fn unreported_inside(&self) -> bool {
        !self.by_server && self.marks.len() > self.leading
    }

    /// Those not told yet, as it ends.
    pub(super) fn rest(&mut self) -> Vec<u32> {
        self.told(self.marks.len())
    }
}

impl SsipBackend {
    /// One message; with marks inside it (`marks`, byte offsets in `text`),
    /// in SSML, where they are marks of SSML's, and the message's marks are kept to be told.
    pub(super) async fn speak_once(&mut self, id: u64, text: &str, marks: &[crate::Mark]) -> Result<(), SpeechError> {
        self.ensure_link().await?;
        let ssml = marks.iter().any(|(at, _)| *at > 0);
        if ssml {
            self.command("SET SELF SSML_MODE on").await?;
        }
        let sent = self.speak_text(&if ssml { format!("<speak>{}</speak>", crate::languages::ssml(text, marks)) } else { text.to_string() }).await;
        if ssml {
            // Back as it was, whatever became of the message.
            let off = self.command("SET SELF SSML_MODE off").await;
            if let (Ok(_), Err(e)) = (&sent, off) {
                return Err(e);
            }
        }
        let server_id = sent?;
        if let Some(server_id) = server_id {
            // Old messages are forgotten, never those of the utterance
            // being handed over: one of several messages (an indentation,
            // its pause, the line) must still say when it begins and ends.
            if self.ids.len() > 256 {
                self.ids.retain(|_, utterance| *utterance == id);
                let ids = &self.ids;
                self.marks.retain(|message, _| ids.contains_key(message));
            }
            self.ids.insert(server_id.clone(), id);
            if !marks.is_empty() {
                let module = self.config.settings.output_module.clone();
                self.marks.insert(server_id, MessageMarks::new(marks, module));
            }
        }
        Ok(())
    }

    /// The server's identifier of the message it took.
    async fn speak_text(&mut self, text: &str) -> Result<Option<String>, SpeechError> {
        self.command("SPEAK").await?;
        self.write(&format!("{}\r\n.\r\n", escape_text(text))).await?;
        let r = self.reply().await?;
        if !(200..300).contains(&r.code) {
            return Err(SpeechError::Protocol(format!("{} {}", r.code, r.lines.join(" "))));
        }
        Ok(r.lines.first().cloned())
    }

    /// An event of the server about the message `message` of utterance `id`: what it comes to is to be told.
    pub(super) fn heard(&mut self, code: u16, message: &str, lines: &[String], id: u64) {
        match code {
            // Marks at its beginning are reached as it begins.
            701 => {
                self.told.push_back(BackendEvent::Began(id));
                if let Some(m) = self.marks.get_mut(message) {
                    self.told.extend(m.leading().into_iter().map(|mark| BackendEvent::Mark(id, mark)));
                }
            }
            700 => {
                let name = lines.get(2).map(String::as_str).unwrap_or("");
                if let Some(m) = self.marks.get_mut(message) {
                    self.told.extend(m.reached(name).into_iter().map(|mark| BackendEvent::Mark(id, mark)));
                }
            }
            // Those it did not report are reached as it ends; a module that reports none is known by it.
            702 => {
                if let Some(mut m) = self.marks.remove(message) {
                    if m.unreported_inside() && self.markless.insert(m.module.clone()) {
                        tracing::info!(module = ?m.module, "the speech server's output module reports no marks: its speech is cut at each mark");
                    }
                    self.told.extend(m.rest().into_iter().map(|mark| BackendEvent::Mark(id, mark)));
                }
                self.told.push_back(BackendEvent::Ended(id));
            }
            703 => {
                self.marks.remove(message);
                self.told.push_back(BackendEvent::Cancelled(id));
            }
            _ => {}
        }
    }
}
