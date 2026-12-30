//! What a key event becomes: a command for the state owner, the kind of a
//! key pressed (nothing else of it), speech silenced at once.

use super::*;

/// How many of the times the backend stopped by itself are remembered.
const LOSSES_KEPT: usize = 4;

/// What the state owner is told about a key: its kind, nothing else.
fn key_cause(class: KeyClass) -> Option<KeyCause> {
    use auri_core::MoveUnit as C;
    use auri_input::MoveUnit as I;
    Some(match class {
        KeyClass::Move { unit, select } => KeyCause::Move {
            unit: match unit {
                I::Character => C::Character,
                I::Word => C::Word,
                I::Line => C::Line,
                I::Paragraph => C::Paragraph,
                I::LineEdge => C::LineEdge,
                I::Page => C::Page,
                I::DocumentEdge => C::DocumentEdge,
            },
            select,
        },
        KeyClass::Backspace => KeyCause::Backspace,
        KeyClass::Delete => KeyCause::Delete,
        KeyClass::Typing => KeyCause::Typing,
        KeyClass::Enter => KeyCause::Enter,
        KeyClass::Paste => KeyCause::Paste,
        KeyClass::Shortcut => KeyCause::Shortcut,
        KeyClass::Format(kind) => KeyCause::Format(match kind {
            auri_input::FormatKey::Toggle => auri_core::FormatKey::Toggle,
            auri_input::FormatKey::Align => auri_core::FormatKey::Align,
            auri_input::FormatKey::Size => auri_core::FormatKey::Size,
            auri_input::FormatKey::Style => auri_core::FormatKey::Style,
        }),
        KeyClass::Focus => KeyCause::Focus,
        KeyClass::Other => KeyCause::Other,
        // What the command of a key in front does to the rest, it does itself.
        KeyClass::Modifier | KeyClass::InFront => return None,
    })
}

/// What the key thread does with what it sees: silence speech at once, and
/// tell the state owner the rest.
pub(super) fn sink(speech: SpeechHandle, commands: mpsc::UnboundedSender<UserInput>, flags: Arc<Flags>) -> impl Fn(InputEvent) + Send + 'static {
    // Speech silenced for the name of a command key: the key reported right
    // after it does not silence it again, which could cut off its name.
    let silenced = AtomicBool::new(false);
    move |event: InputEvent| {
        let silenced_for_name = silenced.swap(false, Ordering::SeqCst);
        let forward = match event {
            InputEvent::CommandKey { name, cancels } => {
                if cancels {
                    speech.cancel_all();
                    silenced.store(true, Ordering::SeqCst);
                }
                UserInput::CommandKey { gesture: name.to_string(), at: Instant::now() }
            }
            // The fast path: silence speech from the key thread itself.
            InputEvent::KeyPressed { cancels, class, at } => {
                if cancels && !silenced_for_name {
                    speech.cancel_all();
                }
                match key_cause(class) {
                    Some(cause) => UserInput::Key { cause, at },
                    None if cancels && class == KeyClass::Modifier => UserInput::Silenced,
                    None => return,
                }
            }
            InputEvent::KeyReleased { at } => UserInput::KeyReleased { at },
            InputEvent::Command { id, repeat, at } => UserInput::Command { id, repeat, at },
            InputEvent::Typed { character, at } => UserInput::Typed { character, at },
            InputEvent::TypedThrough { character, at } => UserInput::TypedThrough { character, at },
            InputEvent::CapsLock { on } => UserInput::CapsLock { on },
            InputEvent::NumLock { on } => UserInput::NumLock { on },
            InputEvent::ScrollLock { on } => UserInput::ScrollLock { on },
            InputEvent::Modifier { held, at } => UserInput::AuriModifier { held, at },
            InputEvent::Unbound => UserInput::Unbound,
            InputEvent::RemoteKey { code, pressed, num_lock, first_level, .. } => UserInput::RemoteKey { code, pressed, num_lock, first_level },
            InputEvent::Panic => {
                flags.released.store(true, Ordering::SeqCst);
                UserInput::KeyboardReleased
            }
            InputEvent::Lost(reason) => {
                tracing::error!(%reason, "the keyboard backend stopped");
                flags.lost.store(true, Ordering::SeqCst);
                let mut losses = flags.losses.lock().unwrap_or_else(PoisonError::into_inner);
                losses.push(Instant::now());
                // The last ones are enough to know that there are many.
                let old = losses.len().saturating_sub(LOSSES_KEPT);
                losses.drain(..old);
                UserInput::KeyboardLost
            }
        };
        // Unbounded on purpose: keys arrive at human speed, and losing the end
        // of a modifier hold would leave the state owner with a wrong picture.
        let _ = commands.send(forward);
    }
}
