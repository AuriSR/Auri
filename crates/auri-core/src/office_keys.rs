//! The keys of office documents: NVDA's announcements of what a formatting
//! key did (its soffice module: "Bold on", the new size or style), and the
//! commands of the office part (formatting, comment, formula, headers).

use super::*;
use crate::FormatKey;

/// How long after a formatting key what it did is said (NVDA's
/// `GESTURE_ANNOUNCEMENT_TIMEOUT`).
const FORMAT_KEY_ANSWERS: Duration = Duration::from_secs(2);
/// How long after a key that changes the size or the style the text is read
/// for what it is now: the application has applied it by then.
const FORMAT_SETTLES: Duration = Duration::from_millis(350);

#[derive(Default)]
pub(super) struct KeyState {
    /// A key that turns a style on or off, or aligns, was pressed: the first
    /// button of the tool bar that goes on (or off) until then says it.
    armed: Option<(FormatKey, Tick)>,
    /// A key that changes the size or the style was pressed: the text at the
    /// caret is read for it at this time.
    due: Option<(FormatKey, Tick)>,
}

impl<P: Provider> Core<P> {
    /// A key was pressed: one that formats text, in LibreOffice, is answered.
    pub(in crate::core) fn office_key(&mut self, cause: KeyCause) {
        let KeyCause::Format(kind) = cause else { return };
        let Some(focus) = self.tracker.focus.clone() else { return };
        if !self.tracker.presented.as_ref().is_some_and(|p| p.libreoffice) {
            return;
        }
        match kind {
            FormatKey::Toggle | FormatKey::Align => {
                self.office.keys.armed = Some((kind, Tick::now() + FORMAT_KEY_ANSWERS));
                self.provider.watch_toggles(Some(&focus));
            }
            // Only in text: in a spreadsheet the same keys do other things
            // (Control+1 opens the formatting of cells).
            FormatKey::Size | FormatKey::Style if self.text.as_ref().is_some_and(|t| t.document.is_some()) => {
                self.office.keys.due = Some((kind, Tick::now() + FORMAT_SETTLES))
            }
            FormatKey::Size | FormatKey::Style => {}
        }
    }

    pub(in crate::core) fn format_key_deadline(&self) -> Option<Tick> {
        [self.office.keys.armed.map(|a| a.1), self.office.keys.due.map(|d| d.1)].into_iter().flatten().min()
    }

    pub(in crate::core) async fn format_key_timer(&mut self) {
        let now = Tick::now();
        if self.office.keys.armed.is_some_and(|(_, until)| until <= now) {
            self.office.keys.armed = None;
            self.provider.watch_toggles(None);
        }
        let Some((kind, _)) = self.office.keys.due.take_if(|(_, at)| *at <= now) else { return };
        self.braille_formatting_changed();
        let Some((node, caret)) = self.text.as_ref().map(|t| (t.node.clone(), t.caret)) else { return };
        let Ok(format) = self.provider.text_format(&node, caret).await else { return };
        let said = match kind {
            FormatKey::Size => format.size.map(|s| self.office_msg(OfficeMessage::FontSize(s))),
            _ => format.style,
        };
        if let Some(said) = said {
            self.say(Presentation::message(said), Some(node), None, Some(CHANGE_GROUP), Priority::Normal, false);
        }
    }

    /// A button of the tool bar went on or off while a formatting key waits
    /// for its answer: said as NVDA says it ("Bold on"). A button that is
    /// not on screen (LibreOffice keeps copies of them) does not answer; an
    /// alignment answers by the button that goes on.
    pub(in crate::core) async fn toggle_reported(&mut self, node: NodeId, on: bool, arrival: Instant) {
        let Some((kind, until)) = self.office.keys.armed else { return };
        if until <= Tick::now() {
            self.office.keys.armed = None;
            self.provider.watch_toggles(None);
            return;
        }
        if kind == FormatKey::Align && !on {
            return;
        }
        self.braille_formatting_changed();
        let Ok(button) = self.provider.snapshot(&node).await else { return };
        if button.role() != Role::ToggleButton || !button.states.contains(auri_ax::State::Showing) || button.name.trim().is_empty() {
            return;
        }
        self.office.keys.armed = None;
        self.provider.watch_toggles(None);
        let said = self.office_msg(OfficeMessage::Toggled { name: button.name.trim().to_string(), on });
        self.say(Presentation::message(said), Some(node), Some(arrival), Some(CHANGE_GROUP), Priority::Normal, false);
    }

    /// The commands of the office part. False for one that is none of them.
    pub(in crate::core) async fn office_command(&mut self, id: &str, repeat: u8, at: Instant) -> bool {
        match id {
            "read.formatting" => self.read_formatting(at).await,
            "read.comment" => self.read_comment(at).await,
            "read.formula" => self.read_formula(at).await,
            "table.set-column-headers" => self.set_sheet_headers(true, repeat, at).await,
            "table.set-row-headers" => self.set_sheet_headers(false, repeat, at).await,
            "table.spreadsheet-row" => self.toggle_sheet_row(at),
            "table.read-row" if self.in_sheet() => self.read_sheet_line(true, at).await,
            "table.read-column" if self.in_sheet() => self.read_sheet_line(false, at).await,
            _ => return false,
        }
        true
    }

    /// NVDA+Alt+C: the comment where the user is: on the cell of a
    /// spreadsheet, or on the text at the caret.
    async fn read_comment(&mut self, at: Instant) {
        let focus = match self.tracker.focus.clone() {
            Some(f) => self.provider.snapshot(&f).await.ok(),
            None => None,
        };
        let comment = match (&focus, self.text.as_ref()) {
            (Some(cell), _) if cell.libreoffice && focus::is_cell(cell) => {
                cell.note.clone().map(|text| auri_ax::Comment { text, author: None, date: None })
            }
            (_, Some(t)) => self.provider.comment_at(&t.node, t.caret).await.ok().flatten(),
            _ => None,
        };
        let text = match comment {
            Some(c) => self.office_msg(OfficeMessage::CommentText { text: c.text, author: c.author, date: c.date }),
            None => self.office_msg(OfficeMessage::NoComment),
        };
        self.say_result(&text, Some(at));
    }
}
