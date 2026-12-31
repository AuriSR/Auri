//! Braille in a Remote Access session, as NVDA shares it. Controlled, Auri
//! writes for the smallest display of the computers controlling it (on its
//! own display too, if it has one, in one row) and sends them what it
//! shows; their display's keys run here. Controlling, its display shows
//! what the other computer sends, but for its own messages, and its keys
//! go there, but for panning and routing while a message of its own is up.

use super::super::*;
use super::{options, Buffer};
use auri_braille::Key;
use auri_remote::BrailleGesture;

/// NVDA's name of the driver of a display BRLTTY drives.
const DRIVER: &str = "brltty";

impl<P: Provider> Core<P> {
    /// The size of what is written, and of its rows, from the display here
    /// and those of the computers controlling this one. `fresh`: written
    /// anew even when the size stays.
    pub(in crate::core) fn braille_lay_out(&mut self, fresh: bool) {
        let row = |(columns, rows): (usize, usize)| if rows > 1 { columns } else { columns * rows };
        let (size, columns) = match (self.braille.display, self.braille.remote_size) {
            (Some((c, r)), None) => (c * r, row((c, r))),
            // Shared: one row, as small as the smallest display.
            (Some(display), Some(remote)) => (row(display).min(remote), row(display).min(remote)),
            (None, Some(remote)) => (remote, remote),
            (None, None) => (0, 0),
        };
        if !fresh && (size, columns) == (self.braille.size, self.braille.columns) {
            return;
        }
        if size == 0 {
            // Nothing is shown any more: nothing goes on from it.
            self.braille_scroll_ends();
            self.braille.line = None;
        }
        self.braille.size = size;
        self.braille.columns = columns;
        self.braille.main = Buffer::new(size, options(&self.cfg.braille)).with_columns(columns);
        self.braille.flash = None;
        self.braille.shown_for = None;
        self.braille.sent = None;
    }

    /// Tell the session the display here: the computers this one controls write for it.
    pub(in crate::core) fn braille_tell_remote(&self) {
        let Some(remote) = &self.remote else { return };
        let cells = self.braille.display.map_or(0, |(columns, rows)| if rows > 1 { columns } else { columns * rows });
        let name = if cells > 0 { DRIVER } else { "noBraille" };
        let _ = remote.send(RemoteRequest::Display { name: name.into(), cells: u32::try_from(cells).unwrap_or(u32::MAX) });
    }

    /// What the session asks of braille: false when a key of a display controlling this computer stops Auri.
    pub(in crate::core) async fn on_braille_remote(&mut self, output: RemoteOutput) -> bool {
        match output {
            RemoteOutput::BrailleSize(size) => {
                let size = size.and_then(|s| usize::try_from(s).ok()).filter(|s| *s > 0);
                let gained = size.is_some() && size != self.braille.remote_size;
                let before = (self.braille.size, self.braille.columns);
                self.braille.remote_size = size;
                self.braille_lay_out(false);
                // A computer that begins to take this one's braille gets what is shown now. Laid out
                // anew, the window is written again anyway; the same size, it is sent again here.
                if gained && before == (self.braille.size, self.braille.columns) {
                    self.braille.sent = None;
                    self.braille_show();
                }
            }
            RemoteOutput::ReceivingBraille(on) => {
                self.braille.receiving = on;
                if !on {
                    self.braille.remote_cells = None;
                }
                self.braille.sent = None;
                self.braille_show();
            }
            RemoteOutput::Braille(cells) => {
                if self.braille.receiving {
                    self.braille.remote_cells = Some(cells);
                    self.braille_show();
                }
            }
            RemoteOutput::BrailleInput(gesture) => return self.braille_remote_key(gesture).await,
            _ => {}
        }
        true
    }

    /// The cells of the other computer, for the display here: as many as it has.
    pub(in crate::core) fn braille_received(&self) -> Option<Vec<u8>> {
        let cells = self.braille.remote_cells.as_ref().filter(|_| self.braille.receiving && self.braille.flash.is_none())?;
        let mut cells = cells.clone();
        cells.resize(self.braille.size, 0);
        Some(cells)
    }

    /// What is shown here goes to the computers controlling this one too.
    pub(in crate::core) fn braille_send_remote(&self, drawn: &[u8]) {
        if let (Some(remote), Some(size)) = (&self.remote, self.braille.remote_size) {
            let _ = remote.send(RemoteRequest::Braille(drawn[..size.min(drawn.len())].to_vec()));
        }
    }

    /// While this computer controls the other one, a key of its display goes
    /// there: true when it went. Panning and routing stay here while a
    /// message of Auri's own is shown, and dismiss nothing.
    pub(in crate::core) fn braille_key_to_remote(&mut self, key: Key) -> bool {
        if !self.braille.receiving {
            return false;
        }
        let gesture = match key.name() {
            Some(name) => {
                let command = self.display_keys.command(name);
                let moves = matches!(command.as_deref(), Some("braille.route-to" | "braille.scroll-back" | "braille.scroll-forward"));
                if moves && self.braille.flash.is_some() {
                    return false;
                }
                let routing = if let Key::Route(cell) = key { Some(u32::from(cell)) } else { None };
                BrailleGesture::key(DRIVER, name, command.as_deref(), routing)
            }
            None => {
                let held = match key {
                    Key::Dots { held, .. } | Key::Backspace(held) | Key::Enter(held) => held.modifiers(),
                    _ => return false,
                };
                match key {
                    // With modifiers held, the key they make, as NVDA's emulated keys: the other computer presses it.
                    _ if !held.is_empty() => {
                        let names: Vec<&str> = held.iter().map(|m| m.name()).collect();
                        match self.braille_held_key(key) {
                            Some(pressed) => BrailleGesture::emulated(DRIVER, &pressed, &names),
                            // A cell that is no character of the table: nothing goes, and nothing is done here either.
                            None => return true,
                        }
                    }
                    Key::Dots { dots, space, .. } => BrailleGesture::dots(DRIVER, dots, space),
                    Key::Backspace(_) => BrailleGesture::key(DRIVER, "dot7", Some("braille.erase-last-cell"), None),
                    _ => BrailleGesture::key(DRIVER, "dot8", Some("braille.enter"), None),
                }
            }
        };
        // A message of Auri's own goes, and the other computer's cells come back.
        if self.braille.flash.take().is_some() {
            self.braille_show();
        }
        if let Some(remote) = &self.remote {
            let _ = remote.send(RemoteRequest::BrailleKey(gesture));
        }
        true
    }

    /// The key a key of the braille keyboard is with modifiers held: Backspace,
    /// Enter, the space bar, or the character a cell is in the input table.
    fn braille_held_key(&mut self, key: Key) -> Option<String> {
        match key {
            Key::Backspace(_) => Some("backspace".into()),
            Key::Enter(_) => Some("enter".into()),
            Key::Dots { dots: 0, .. } => Some("space".into()),
            Key::Dots { dots, .. } => {
                let text = self.braille_input().table().back(&[dots], true);
                let mut chars = text.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) if !c.is_whitespace() => Some(c.to_lowercase().collect()),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// A key of the display of a computer controlling this one, run here:
    /// by the command its script names, else as the key of a display here.
    /// False when the command stops Auri.
    async fn braille_remote_key(&mut self, gesture: BrailleGesture) -> bool {
        let at = Instant::now();
        // NVDA's emulated key: what the braille keyboard there typed with modifiers held, pressed here.
        if let Some((key, modifiers)) = gesture.emulated_key() {
            self.braille_key_pressed();
            let _ = self.types(Typing::Key { key, modifiers });
            return true;
        }
        let command = match gesture.command() {
            Some(auri_remote::braille::DOTS_SCRIPT) => {
                self.braille_typed(Key::Dots { dots: gesture.dots, space: gesture.space || gesture.dots == 0, held: Default::default() }).await;
                return true;
            }
            Some(command) => Some(command.to_string()),
            None => gesture.id.as_deref().and_then(|id| self.display_keys.command(id)),
        };
        let Some(command) = command else { return true };
        match (command.as_str(), gesture.routing) {
            ("braille.route-to", Some(cell)) => self.braille_route(cell as usize).await,
            (id, _) if self.braille_moved(id).await => {}
            (id, _) => return self.braille_command(id, at).await,
        }
        true
    }
}
