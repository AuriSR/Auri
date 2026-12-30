//! Typing on the display's braille keyboard, as NVDA's braille input does:
//! the cells go to `auri_braille`'s input, which reads them back through
//! the input table, and what it asks for is done here. Text is typed by
//! the keyboard's typing, or put into the field where no key of the layout
//! types it; a key is pressed (one of Auri's runs its command); a cell that
//! made no text yet is said by its dots and shown at the cursor.

use super::super::*;
use auri_braille::input::{dot_numbers, DOT7, DOT8};
use auri_braille::keys::Held;
use auri_braille::{BackTranslator, Input, InputAction, InputContext, Key, Modifier};
use auri_i18n::{braille_input_text, BrailleInputMessage, BrailleKeyDoes};

/// How long after braille input typed text the application's report of it is taken for that typing.
const TYPED_EXPLAINS: Duration = Duration::from_secs(1);

/// The modifiers NVDA's commands hold for the next cell, by command.
fn toggled(id: &str) -> Option<&'static [Modifier]> {
    Some(match id {
        "braille.toggle-shift" => &[Modifier::Shift],
        "braille.toggle-control" => &[Modifier::Control],
        "braille.toggle-alt" => &[Modifier::Alt],
        "braille.toggle-super" => &[Modifier::Super],
        "braille.toggle-auri" => &[Modifier::Auri],
        "braille.toggle-control-shift" => &[Modifier::Control, Modifier::Shift],
        "braille.toggle-alt-shift" => &[Modifier::Alt, Modifier::Shift],
        "braille.toggle-super-shift" => &[Modifier::Super, Modifier::Shift],
        "braille.toggle-auri-shift" => &[Modifier::Auri, Modifier::Shift],
        "braille.toggle-control-alt" => &[Modifier::Control, Modifier::Alt],
        "braille.toggle-control-alt-shift" => &[Modifier::Control, Modifier::Alt, Modifier::Shift],
        _ => return None,
    })
}

impl<P: Provider> Core<P> {
    /// The input table set, else the one of Auri's language.
    fn braille_input_table(&self) -> String {
        self.cfg.braille.input_table.clone().unwrap_or_else(|| auri_braille::translate::table_for_language(self.cfg.language.code()).to_string())
    }

    /// The input, read through the table in force (compiled when first needed).
    pub(in crate::core) fn braille_input(&mut self) -> &mut Input {
        let table = self.braille_input_table();
        // One that cannot be read is no reason to type in no language.
        let language = auri_braille::translate::table_for_language(self.cfg.language.code());
        match &mut self.braille.input {
            Some(input) if input.table().name() == table => {}
            Some(input) => input.set_table(BackTranslator::first_of(&[&table, language])),
            None => self.braille.input = Some(Input::new(BackTranslator::first_of(&[&table, language]))),
        }
        self.braille.input.get_or_insert_with(|| Input::new(BackTranslator::first_of(&[&table, language])))
    }

    /// Where the cells go: text one types into, unless browse mode is over it.
    fn braille_input_context(&self) -> InputContext {
        InputContext {
            text: (self.text.is_some() || self.terminal.is_some()) && !self.in_browse_mode(),
            protected: self.text.as_ref().is_some_and(|t| t.marked || t.masked),
            speak_typed: self.cfg.echo_characters,
        }
    }

    /// A key of the braille keyboard: NVDA's `bk:` gestures.
    /// In input help a key of the braille keyboard says what it is and what it does, and types
    /// nothing, as NVDA's (its braille keyboard's commands do not bypass input help).
    pub(super) fn braille_keyboard_help(&mut self, key: Key, at: Instant) {
        let (dots, space, does) = match key {
            Key::Dots { dots: DOT7, space: false, .. } | Key::Backspace(_) => (DOT7, false, BrailleKeyDoes::Erase),
            Key::Dots { dots: DOT8, space: false, .. } | Key::Enter(_) => (DOT8, false, BrailleKeyDoes::Enter),
            Key::Dots { dots, space: false, .. } if dots == DOT7 | DOT8 => (dots, false, BrailleKeyDoes::Translate),
            Key::Dots { dots, space, .. } => (dots, space, BrailleKeyDoes::Input),
            _ => return,
        };
        let text = braille_input_text(self.cfg.language, &BrailleInputMessage::Help { dots: &dot_numbers(dots), space, does });
        // Input help speaks whatever the speech mode, as NVDA's does on demand.
        self.on_demand = true;
        self.say_result(&text, Some(at));
        self.on_demand = false;
    }

    pub(super) async fn braille_typed(&mut self, key: Key) {
        if self.braille_key_to_remote(key) {
            return;
        }
        self.braille_key_pressed();
        let (cx, now) = (self.braille_input_context(), Instant::now());
        let plain = |held: Held| held.modifiers().is_empty();
        let actions = match key {
            Key::Dots { dots: DOT7, space: false, held } | Key::Backspace(held) if plain(held) => {
                let before = self.char_before_caret().await;
                self.braille_input().erase(&cx, before, now)
            }
            Key::Dots { dots: DOT8, space: false, held } | Key::Enter(held) if plain(held) => self.braille_input().enter(&cx, now),
            Key::Dots { dots, space: false, held } if dots == DOT7 | DOT8 && plain(held) => self.braille_input().translate(&cx, now),
            Key::Backspace(held) => self.braille_input().key_with("backspace", &held.modifiers(), &cx, now),
            Key::Enter(held) => self.braille_input().key_with("enter", &held.modifiers(), &cx, now),
            // The space bar with dots: NVDA binds nothing to it.
            Key::Dots { dots, space: true, .. } if dots != 0 => return,
            Key::Dots { dots, held, .. } => self.braille_input().cell_with(dots, &held.modifiers(), &cx, now),
            _ => return,
        };
        self.braille_input_do(actions).await;
    }

    /// NVDA's braille input commands, without keys of their own: Enter,
    /// erasing, reading back, and the modifiers held for the next cell.
    /// False for a command that is none of them.
    pub(in crate::core) async fn braille_input_command(&mut self, id: &str) -> bool {
        let (cx, now) = (self.braille_input_context(), Instant::now());
        let actions = match id {
            "braille.erase-last-cell" => {
                let before = self.char_before_caret().await;
                self.braille_input().erase(&cx, before, now)
            }
            "braille.enter" => self.braille_input().enter(&cx, now),
            "braille.translate" => self.braille_input().translate(&cx, now),
            _ => match toggled(id) {
                Some(modifiers) => self.braille_input().toggle(modifiers, &cx, now),
                None => return false,
            },
        };
        self.braille_input_do(actions).await;
        true
    }

    async fn braille_input_do(&mut self, actions: Vec<InputAction>) {
        for action in actions {
            match action {
                InputAction::Type { text, echo } => self.braille_type(text, echo).await,
                InputAction::Press { key, modifiers } => {
                    let names: Vec<&'static str> = modifiers.iter().map(|m| m.name()).collect();
                    let pressed = self.types(Typing::Key { key: key.clone(), modifiers: names.clone() });
                    // A character no key types is still typed where nothing holds it.
                    if !pressed && names.is_empty() && key.chars().count() == 1 {
                        self.braille_type(key, true).await;
                    }
                }
                InputAction::SayDots(dots) => self.say_braille_input(&BrailleInputMessage::Dots(&dot_numbers(dots))),
                InputAction::SayProtected => {
                    let star = self.star();
                    self.say_braille_input_text(&star);
                }
                InputAction::SayGuess(text) => self.say_braille_input_text(&text),
                InputAction::Unsupported => self.say_braille_input(&BrailleInputMessage::Unsupported),
                InputAction::Modifier(m, true) => self.say_braille_input(&BrailleInputMessage::Held(m.name())),
                InputAction::Modifier(m, false) => self.say_braille_input(&BrailleInputMessage::Released(m.name())),
            }
        }
    }

    /// Type `text` where the caret is: through the keyboard, else into the field itself.
    async fn braille_type(&mut self, text: String, echo: bool) {
        self.braille.typed = Some((Instant::now(), echo));
        if self.types(Typing::Text(text.clone())) {
            return;
        }
        let Some((node, caret)) = self.text.as_ref().map(|t| (t.node.clone(), t.caret)) else { return };
        let _ = self.provider.insert_text(&node, caret, &text).await;
    }

    /// Whether text the application reports as inserted at `arrival` was
    /// typed by braille input, and then whether its characters are said
    /// (not those of a contracted word, typed at once).
    pub(in crate::core) fn braille_typed_lately(&self, arrival: Instant) -> Option<bool> {
        let (at, echo) = self.braille.typed?;
        (arrival.saturating_duration_since(at) <= TYPED_EXPLAINS && arrival >= at).then_some(echo)
    }

    /// The character before the caret of the focus, as it is now.
    async fn char_before_caret(&mut self) -> Option<char> {
        let caret = self.text.as_ref()?.caret.checked_sub(1).filter(|c| *c >= 0)?;
        let line = self.line_at(caret).await?;
        line.text.chars().nth(usize::try_from(caret - line.start).ok()?)
    }

    fn say_braille_input(&mut self, message: &BrailleInputMessage<'_>) {
        let text = braille_input_text(self.cfg.language, message);
        self.say_braille_input_text(&text);
    }

    /// Said, as NVDA speaks it, and not shown on the display.
    fn say_braille_input_text(&mut self, text: &str) {
        self.say(Presentation::message(text), None, None, None, Priority::Normal, false);
    }

    /// The cells typed and not read back yet, shown at the cursor of the
    /// line, and where the cursor is among them.
    pub(in crate::core) fn braille_untranslated(&self) -> Option<(String, usize)> {
        let input = self.braille.input.as_ref()?;
        let (cells, cursor) = input.untranslated(self.text.as_ref().is_some_and(|t| t.marked || t.masked));
        (!cells.is_empty()).then(|| (auri_braille::translate::unicode(&cells), cursor))
    }
}
