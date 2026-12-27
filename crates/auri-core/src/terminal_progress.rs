//! Lines a command writes over and over in a terminal. A bar or a
//! percentage is reported as the progress bar of a window is, with the
//! tones or the figures the setting for progress bars says; a mark that
//! turns or a time that counts is not said; and a line that says other words
//! is said whole, once it has stood for a moment. The lines written above it
//! are said as any.

use super::*;
use auri_terminal::{screenlike, written, Frame};

/// How long a line that is written over stands before it is said.
const STANDS: Duration = Duration::from_secs(1);

/// What is followed of the lines a command writes over.
#[derive(Default)]
pub(super) struct Over {
    /// The bar that is reported, of several: by its name.
    bar: Option<String>,
    /// A line that says other words, and since when.
    status: Option<(String, Tick)>,
}

impl<P: Provider> Core<P> {
    /// True when a command writes, not what the user types: after Enter, and
    /// whatever key came since while it goes on taking whole lines.
    fn command_writes(&self) -> bool {
        matches!(self.terminal_cause(), None | Some(KeyCause::Enter | KeyCause::Other)) || self.command_runs()
    }

    /// True while a program is in front that takes whole lines: it is no
    /// shell that waits, and none that draws the screen.
    pub(super) fn command_runs(&self) -> bool {
        self.terminal.as_ref().and_then(|t| t.tui.sight.front.as_ref()).is_some_and(|front| !front.shell && !front.raw)
    }

    /// Tells what was written when lines were written over. False when text
    /// was written after text, which is said as it always is.
    pub(super) fn terminal_written_over(&mut self, node: &NodeId, (old, old_caret): (&[char], i32), (new, caret): (&[char], i32)) -> bool {
        if !self.command_writes() {
            return false;
        }
        let was: String = old.iter().collect();
        // What a program with frames left on the screen is no line written over.
        let lines = old != new && !screenlike(&Frame::of_text(&was, old_caret.max(0) as usize));
        let told = lines.then(|| written(&was, &new.iter().collect::<String>(), row_of(new, caret.max(0) as usize))).flatten();
        let Some(over) = self.terminal.as_mut().map(|t| &mut t.over) else { return false };
        let Some(told) = told else {
            // Nothing new, or other text: the line that stood is said now.
            if over.status.as_ref().is_some_and(|(_, since)| old != new || since.elapsed() >= STANDS) {
                if let Some((status, _)) = over.status.take().filter(|_| old == new) {
                    self.terminal_wrote_line(node, &status, caret);
                }
            }
            return false;
        };
        if let Some(status) = told.status {
            over.status = Some((status, Tick::now()));
        }
        // Of several bars one is followed until it is full.
        let followed = told.meters.iter().find(|m| over.bar.as_ref() == Some(&m.name)).or(told.meters.first()).cloned();
        if let Some(meter) = &followed {
            over.bar = (meter.percent < 100.0).then(|| meter.name.clone());
        }
        self.terminal_wrote_line(node, &told.lines.join("\n"), caret);
        if let Some(meter) = followed.filter(|_| self.tells_new_text() && !self.terminal_quieted(node)) {
            self.terminal_progress(node, &meter.name, meter.percent);
        }
        true
    }

    /// Whole lines a command wrote, up to where the caret is.
    fn terminal_wrote_line(&mut self, node: &NodeId, text: &str, caret: i32) {
        if !text.is_empty() {
            self.terminal_wrote(node, text, (caret.max(0) as usize).saturating_sub(text.chars().count()), caret);
        }
    }
}
