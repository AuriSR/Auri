//! The window of a spelling checker, as Orca presents it (NVDA reads it as
//! any dialog): when it opens, the misspelled word (spelled too, with the
//! setting), the suggestion chosen (the same), and the sentence it is in;
//! and the next error the same way, once a button of the window moved on.

use super::*;
use auri_ax::SpellingError;

/// How long after a key in the window it is looked at for the next error.
const NEXT_ERROR_AFTER: Duration = Duration::from_millis(400);

#[derive(Default)]
pub(super) struct SpellState {
    /// The window, and the error it was last said to show.
    shown: Option<(NodeId, SpellingError)>,
    /// When to look at it again.
    due: Option<Tick>,
}

impl<P: Provider> Core<P> {
    /// What a spelling checker's window says of its error.
    pub(in crate::core) fn spelling_words(&self, error: &SpellingError) -> String {
        let f = &self.cfg.formatting;
        let spelled = |word: &str| self.spelled(word);
        let mut parts = vec![self.office_msg(OfficeMessage::MisspelledWord(error.word.clone()))];
        if f.spell_error {
            parts.push(spelled(&error.word));
        }
        if let Some(suggestion) = &error.suggestion {
            parts.push(match &error.suggestions_label {
                Some(label) => format!("{label} {suggestion}"),
                None => suggestion.clone(),
            });
            if f.spell_suggestion {
                parts.push(spelled(suggestion));
            }
        }
        if f.spell_context && !error.sentence.is_empty() {
            parts.push(self.office_msg(OfficeMessage::Context(error.sentence.clone())));
        }
        parts.join(", ")
    }

    /// What the dialog focus entered said was said: for a spelling
    /// checker's window, its error.
    pub(in crate::core) fn dialog_text_said(&mut self, dialog: &NodeId, spelling: Option<SpellingError>) {
        if let Some(error) = spelling {
            self.office.spell.shown = Some((dialog.clone(), error));
            self.office.spell.due = None;
        }
    }

    /// A key was pressed in the window of a spelling checker: it is looked
    /// at again in a moment, for the next error.
    pub(in crate::core) fn spell_key(&mut self, cause: KeyCause) {
        let Some((dialog, _)) = self.office.spell.shown.as_ref() else { return };
        if !self.tracker.chain.contains(dialog) {
            self.office.spell.shown = None;
            self.office.spell.due = None;
            return;
        }
        if matches!(cause, KeyCause::Enter | KeyCause::Typing | KeyCause::Shortcut | KeyCause::Format(_) | KeyCause::Other) {
            self.office.spell.due = Some(Tick::now() + NEXT_ERROR_AFTER);
        }
    }

    pub(in crate::core) fn spell_deadline(&self) -> Option<Tick> {
        self.office.spell.due
    }

    pub(in crate::core) async fn spell_timer(&mut self) {
        if self.office.spell.due.take_if(|at| *at <= Tick::now()).is_none() {
            return;
        }
        let Some((dialog, shown)) = self.office.spell.shown.clone() else { return };
        let Ok(Some(error)) = self.provider.spelling_error(&dialog).await else { return };
        // The same word may be wrong twice in one sentence: where it is tells them apart.
        if error.word == shown.word && error.at == shown.at && error.sentence == shown.sentence {
            return;
        }
        let said = self.spelling_words(&error);
        self.office.spell.shown = Some((dialog.clone(), error));
        self.say(Presentation::message(said), Some(dialog), None, Some(CHANGE_GROUP), Priority::Normal, false);
    }
}
