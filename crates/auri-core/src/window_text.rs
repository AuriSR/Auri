//! The text of the window in front in a window of its own, where it is read,
//! selected and copied with the keys of any text: what an application lets
//! nobody select, and what is scrolled out of view. It is what was there
//! when it was asked for. The page read in browse mode is taken as browse
//! mode reads it. What is in a password field is never in it.

use super::*;
use auri_ax::Outline;
use auri_i18n::WindowText;
use auri_text::Range;

/// Characters read of one object, and of all of the window: a little more than is shown.
const MOST: usize = auri_protocol::MAX_MESSAGE + 1;
/// Characters read of a terminal, from its end: they fit with what is around it.
const MOST_OF_TERMINAL: usize = auri_protocol::MAX_MESSAGE / 4 * 3;
/// How long reading the texts may take.
const BUDGET: Duration = Duration::from_secs(3);
/// Texts asked for at once.
const AT_ONCE: usize = 4;

impl<P: Provider> Core<P> {
    pub(super) async fn show_window_text(&mut self, at: Instant) {
        let window = match self.tracker.chain.last().cloned() {
            Some(window) => Some(window),
            None => self.provider.active_window().await.ok().flatten(),
        };
        let nothing = auri_i18n::window_text(self.cfg.language, WindowText::Nothing);
        let Some(window) = window.filter(|_| self.plain_window.is_none() || !self.tracker.chain.is_empty()) else {
            return self.say_result(&nothing, Some(at));
        };
        let title = self.provider.snapshot(&window).await.map(|s| s.name.trim().to_string()).unwrap_or_default();
        let (text, cut) = match self.text_of_window(&window, &title).await {
            Ok(read) => read,
            Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            Err(_) => (String::new(), false),
        };
        if text.is_empty() {
            return self.say_result(&nothing, Some(at));
        }
        // That there is more is its last line.
        let more = if cut { format!("\n{}", self.msg(Message::TextCutOff)) } else { String::new() };
        let fits = auri_protocol::MAX_MESSAGE - more.chars().count();
        let text = text.chars().take(fits).collect::<String>() + &more;
        let name = if title.is_empty() { self.provider.application_name(&window).await.unwrap_or_default() } else { title };
        if !self.show_message_window(auri_i18n::window_text(self.cfg.language, WindowText::Title { window: &name }), text) {
            self.say_result(&self.msg(Message::InterfaceNotStarted), Some(at));
        }
    }

    /// What the objects of `window` say, a line for each; and whether that is not all.
    async fn text_of_window(&self, window: &NodeId, title: &str) -> Result<(String, bool), AxError> {
        let deadline = Tick::now() + BUDGET;
        let document = self.browse.document.clone();
        let (objects, mut cut) = review::all_objects(&*self.provider, window, document.as_ref()).await?;
        let mut lines: Vec<String> = Vec::new();
        let mut length = 0;
        for together in objects.chunks(AT_ONCE) {
            if length >= MOST || Tick::now() >= deadline {
                cut = true;
                break;
            }
            let read = together.iter().map(|o| async {
                match document.as_ref() == Some(&o.node) {
                    true => self.text_of_document(&o.node, deadline).await,
                    false => self.text_of_object(o).await,
                }
            });
            for (text, more) in futures_util::future::join_all(read).await {
                cut |= more;
                let text = text.trim_end();
                // The title a toolkit draws in the window itself, and a label said again by what it labels.
                if text.trim().is_empty() || lines.last().is_some_and(|last| last == text) || (lines.is_empty() && text.trim() == title) {
                    continue;
                }
                length += text.chars().count() + 1;
                lines.push(text.to_string());
            }
        }
        Ok((lines.join("\n"), cut || length > MOST))
    }

    /// The text of an object, or its name where it has none; and whether its start was left out.
    async fn text_of_object(&self, o: &Outline) -> (String, bool) {
        if o.role == Role::PasswordEntry {
            return Default::default();
        }
        let shown = |text: String| text.chars().filter(|c| *c == '\n' || !(c.is_control() || *c == auri_ax::OBJECT_CHAR)).collect::<String>();
        if o.has_text {
            // Asked of the object itself: a field may be protected without having the role.
            let Ok(subject) = self.provider.snapshot(&o.node).await else { return Default::default() };
            if doc::is_protected(&subject) {
                return Default::default();
            }
            let length = self.provider.text_state(&o.node).await.map_or(0, |state| state.length);
            // Of a terminal the end is what matters, of anything else the start.
            let of_end = o.role == Role::Terminal;
            let most = i32::try_from(if of_end { MOST_OF_TERMINAL } else { MOST }).unwrap_or(i32::MAX);
            let start = if of_end { (length - most).max(0) } else { 0 };
            if length > 0 {
                let text = self.provider.text_range(&o.node, start, length.min(start.saturating_add(most))).await.unwrap_or_default();
                if !doc::may_be_said(&subject, &text) {
                    return Default::default();
                }
                let text = shown(text);
                if !text.trim().is_empty() {
                    return (text, start > 0);
                }
            }
        }
        (shown(o.name.trim().to_string()), false)
    }

    /// The page as browse mode reads it, a line for each piece.
    async fn text_of_document(&self, document: &NodeId, deadline: Tick) -> (String, bool) {
        let Ok(Some(first)) = self.edge_of_document(document, false).await else { return (String::new(), false) };
        let (mut out, mut length, mut piece) = (String::new(), 0, first.piece);
        loop {
            if !piece.opaque {
                let text = piece.text(Range { start: 0, end: piece.len() });
                let text = text.trim();
                if !text.is_empty() {
                    length += text.chars().count() + 1;
                    out.push_str(text);
                    out.push('\n');
                }
            }
            if length >= MOST || Tick::now() >= deadline {
                return (out, true);
            }
            match self.neighbour(document, &piece.node, true).await {
                Ok(Some(next)) => piece = next,
                _ => return (out, false),
            }
        }
    }
}
