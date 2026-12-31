//! The commands that change how braille works, as NVDA has them: each goes
//! to the next value of a setting, says it, and keeps it. They have no keys
//! of their own; the user gives them some in the Input Gestures window.

use super::super::*;
use auri_control::{BrailleMessages, BrailleTether, FocusContext, RoutingMovesCaret, SettingValue};

/// The shapes a cursor goes through: the value of the setting, and its dots.
const SHAPES: [(&str, u8); 3] = [("dots_7_and_8", 0xC0), ("dot_8", 0x80), ("all_dots", 0xFF)];

/// `on` the other way round, as the value of a setting.
fn switched(on: &mut bool) -> SettingValue {
    *on = !*on;
    SettingValue::Bool(*on)
}

/// The one after `now` among `all`, and its name.
fn next<T: Copy + PartialEq>(all: &[(&'static str, T)], now: &mut T) -> SettingValue {
    let at = all.iter().position(|(_, value)| value == now).map_or(0, |at| (at + 1) % all.len());
    let (name, value) = all[at];
    *now = value;
    SettingValue::Text(name.into())
}

impl<P: Provider> Core<P> {
    /// False for a command that is none of them.
    pub(in crate::core) fn braille_switch(&mut self, id: &str, at: Instant) -> bool {
        let review = self.tethered_to_review();
        let b = &mut self.cfg.braille;
        let (key, value) = match id {
            "braille.mode" => {
                b.speech_output = !b.speech_output;
                ("braille.mode", SettingValue::Text(if b.speech_output { "speech_output" } else { "follow_cursors" }.into()))
            }
            "braille.show-cursor" => ("braille.show_cursor", switched(&mut b.show_cursor)),
            "braille.cursor-shape" if review => ("braille.cursor_shape_review", next(&SHAPES, &mut b.review_cursor)),
            "braille.cursor-shape" => ("braille.cursor_shape_focus", next(&SHAPES, &mut b.focus_cursor)),
            "braille.show-messages" => {
                let all = [
                    ("timeout", BrailleMessages::Timeout(b.message_seconds)),
                    ("indefinitely", BrailleMessages::Indefinitely),
                    ("off", BrailleMessages::Off),
                ];
                ("braille.show_messages", next(&all, &mut b.messages))
            }
            "braille.routing-moves-caret" => {
                let all =
                    [("never", RoutingMovesCaret::Never), ("automatic", RoutingMovesCaret::Automatically), ("always", RoutingMovesCaret::Always)];
                ("braille.routing_moves_caret", next(&all, &mut b.routing_moves_caret))
            }
            "braille.focus-context" => {
                let all = [("changed", FocusContext::Changed), ("fill", FocusContext::Fill), ("scroll", FocusContext::Scroll)];
                ("braille.focus_context", next(&all, &mut b.focus_context))
            }
            "braille.show-selection" => ("braille.show_selection", switched(&mut b.show_selection)),
            "braille.unicode-normalization" => ("braille.unicode_normalization", switched(&mut b.unicode_normalization)),
            "braille.speak-on-routing" => ("braille.speak_on_routing", switched(&mut b.speak_on_routing)),
            "braille.speak-on-navigating" => ("braille.speak_on_navigating", switched(&mut b.speak_on_navigating)),
            _ => return false,
        };
        self.braille_configured();
        let (language, name) = (self.cfg.language, auri_i18n::setting_label(self.cfg.language, key));
        let now = match &value {
            SettingValue::Bool(on) => self.msg(Message::OnOff { on: *on }),
            SettingValue::Text(chosen) => auri_i18n::choice_label(language, key, chosen),
            _ => String::new(),
        };
        self.say_result(&self.msg(Message::SettingNow { name: &name, value: &now }), Some(at));
        self.keep_setting(key, value);
        true
    }

    /// The display goes to the focus, wherever it was: to its cursor, or what is selected.
    pub(in crate::core) async fn braille_to_focus(&mut self, at: Instant) {
        self.braille.review_last = false;
        self.braille.shown_for = None;
        self.braille_dismiss();
        // Tethered to the Auri Cursor, the display comes along with it.
        if self.cfg.braille.tether == BrailleTether::Review {
            self.review_command("review.to-focus", 1, at).await;
        }
    }
}
