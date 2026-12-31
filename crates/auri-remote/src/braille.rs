//! Braille in a session, as NVDA's Remote Access shares it: a controlled
//! computer writes its cells to the display of the computer controlling
//! it, sized to the smallest display of those controlling it; and the keys
//! of that display, and its braille keyboard, run on the controlled
//! computer. A key goes as NVDA sends it: its driver, its name, the cell
//! of a routing key, the dots typed, and the script it runs, which NVDA
//! looks up by name (Auri's commands are named as NVDA's scripts where
//! NVDA has one).

use serde_json::{json, Map, Value};

/// Where NVDA's global commands are, as a script's path names them.
const GLOBAL: [&str; 2] = ["globalCommands", "GlobalCommands"];
/// Where Auri's commands that NVDA has no script for are: for another Auri.
const AURI: [&str; 2] = ["auri", "Auri"];

/// NVDA's script for typed dots: braille input.
pub const DOTS_SCRIPT: &str = "braille_dots";

/// Auri's commands and NVDA's scripts that do the same.
const SCRIPTS: &[(&str, &str)] = &[
    ("braille.scroll-back", "braille_scrollBack"),
    ("braille.scroll-forward", "braille_scrollForward"),
    ("braille.previous-line", "braille_previousLine"),
    ("braille.next-line", "braille_nextLine"),
    ("braille.route-to", "braille_routeTo"),
    ("braille.tether", "braille_toggleTether"),
    ("braille.erase-last-cell", "braille_eraseLastCell"),
    ("braille.enter", "braille_enter"),
    ("braille.translate", "braille_translate"),
    ("braille.toggle-shift", "braille_toggleShift"),
    ("braille.toggle-control", "braille_toggleControl"),
    ("braille.toggle-alt", "braille_toggleAlt"),
    ("braille.toggle-super", "braille_toggleWindows"),
    ("braille.toggle-auri", "braille_toggleNVDAKey"),
    ("braille.toggle-control-shift", "braille_toggleControlShift"),
    ("braille.toggle-alt-shift", "braille_toggleAltShift"),
    ("braille.toggle-super-shift", "braille_toggleWindowsShift"),
    ("braille.toggle-auri-shift", "braille_toggleNVDAKeyShift"),
    ("braille.toggle-control-alt", "braille_toggleControlAlt"),
    ("braille.toggle-control-alt-shift", "braille_toggleControlAltShift"),
    ("braille.to-focus", "braille_toFocus"),
    ("braille.report-formatting", "braille_reportFormatting"),
    ("braille.unicode-normalization", "braille_cycleUnicodeNormalization"),
    ("braille.auto-scroll", "toggleBrailleAutoScroll"),
    ("braille.auto-scroll-faster", "increaseBrailleAutoScrollRate"),
    ("braille.auto-scroll-slower", "decreaseBrailleAutoScrollRate"),
    ("braille.mode", "toggleBrailleMode"),
    ("braille.focus-context", "braille_toggleFocusContextPresentation"),
    ("braille.show-cursor", "braille_toggleShowCursor"),
    ("braille.cursor-shape", "braille_cycleCursorShape"),
    ("braille.show-messages", "braille_cycleShowMessages"),
    ("braille.show-selection", "braille_cycleShowSelection"),
    ("braille.routing-moves-caret", "braille_cycleReviewRoutingMovesSystemCaret"),
    ("braille.speak-on-routing", "braille_toggleSpeakOnRouting"),
    ("braille.speak-on-navigating", "toggleSpeakingOnNavigatingByUnit"),
    ("help.input", "toggleInputHelp"),
    ("menu.open", "showGui"),
    ("read.time", "dateTime"),
    ("review.current-line", "review_currentLine"),
    ("review.say-all", "review_sayAll"),
];

/// The start of the name of NVDA's script that presses a key (`kb:control+a`).
const EMULATED: &str = "kb:";

/// A key of a braille display, or dots of its braille keyboard, sent to the computer controlled.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrailleGesture {
    /// The display's driver (NVDA's `brltty`).
    pub source: String,
    /// The key's name in that driver (`fwinlt`); none for typed dots.
    pub id: Option<String>,
    /// The script it runs: its module, class and name.
    pub script: Option<[String; 3]>,
    /// The cell of a routing key.
    pub routing: Option<u32>,
    /// The dots typed (dot 1 the lowest bit), and the space bar with them.
    pub dots: u8,
    pub space: bool,
}

impl BrailleGesture {
    /// A key of the display named `id`, which runs `command` here.
    pub fn key(source: &str, id: &str, command: Option<&str>, routing: Option<u32>) -> BrailleGesture {
        BrailleGesture { source: source.into(), id: Some(id.into()), script: command.map(script_of), routing, ..BrailleGesture::default() }
    }

    /// Dots typed on the braille keyboard (with the space bar), which NVDA reads back as braille input.
    pub fn dots(source: &str, dots: u8, space: bool) -> BrailleGesture {
        let script = [GLOBAL[0].into(), GLOBAL[1].into(), DOTS_SCRIPT.into()];
        BrailleGesture { source: source.into(), script: Some(script), dots, space, ..BrailleGesture::default() }
    }

    /// A key pressed with modifiers on the computer controlled: NVDA's
    /// emulated key (a script `kb:control+a`), which is what a braille
    /// keyboard types with modifiers held. Modifiers in Auri's names.
    pub fn emulated(source: &str, key: &str, modifiers: &[&str]) -> BrailleGesture {
        let nvda = |m: &str| if m == "super" { "windows".to_string() } else { m.to_string() };
        let name: Vec<String> = modifiers.iter().map(|m| nvda(m)).chain([key.to_string()]).collect();
        let script = [GLOBAL[0].into(), GLOBAL[1].into(), format!("{EMULATED}{}", name.join("+"))];
        BrailleGesture { source: source.into(), script: Some(script), ..BrailleGesture::default() }
    }

    /// The key and the modifiers of an emulated key, in Auri's names; `None`
    /// for another gesture, or a modifier Auri does not press.
    pub fn emulated_key(&self) -> Option<(String, Vec<&'static str>)> {
        let name = self.script.as_ref()?[2].strip_prefix(EMULATED)?;
        let mut parts: Vec<&str> = name.split('+').collect();
        let key = parts.pop().filter(|k| !k.is_empty())?.to_lowercase();
        let modifiers = parts
            .into_iter()
            .map(|m| match m.to_lowercase().as_str() {
                "control" | "ctrl" => Some("control"),
                "alt" => Some("alt"),
                "shift" => Some("shift"),
                "windows" => Some("super"),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        Some((key, modifiers))
    }

    /// The command of Auri's the gesture's script is, when it names one;
    /// `Some(DOTS_SCRIPT)` for typed dots.
    pub fn command(&self) -> Option<&str> {
        let [module, class, name] = self.script.as_ref()?;
        if [module.as_str(), class.as_str()] == AURI {
            return Some(name);
        }
        if name == DOTS_SCRIPT {
            return Some(DOTS_SCRIPT);
        }
        SCRIPTS.iter().find(|(_, script)| script == name).map(|(command, _)| *command)
    }

    /// The fields of NVDA's `braille_input` message.
    pub(crate) fn fields(&self) -> Map<String, Value> {
        let mut fields = Map::new();
        fields.insert("source".into(), json!(self.source));
        if let Some(id) = &self.id {
            fields.insert("id".into(), json!(id));
        }
        if let Some(script) = &self.script {
            fields.insert("scriptPath".into(), json!(script));
        }
        if let Some(cell) = self.routing {
            fields.insert("cellIndexes".into(), json!([cell]));
            // For a computer that knows the older field only.
            fields.insert("routingIndex".into(), json!(cell));
        }
        fields.insert("dots".into(), json!(self.dots));
        fields.insert("space".into(), json!(self.space));
        fields
    }

    /// Read from a `braille_input` message: what is not of the right kind is left out.
    pub(crate) fn read(object: &Map<String, Value>) -> BrailleGesture {
        let text = |name: &str| object.get(name).and_then(Value::as_str).map(str::to_string);
        let script = object.get("scriptPath").and_then(Value::as_array).filter(|p| p.len() == 3).and_then(|p| {
            let part = |i: usize| p[i].as_str().map(str::to_string);
            Some([part(0)?, part(1)?, part(2)?])
        });
        let cell = |v: &Value| v.as_u64().and_then(|c| u32::try_from(c).ok());
        let routing = object
            .get("cellIndexes")
            .and_then(Value::as_array)
            .and_then(|cells| cells.first())
            .and_then(cell)
            .or_else(|| object.get("routingIndex").and_then(cell));
        BrailleGesture {
            source: text("source").unwrap_or_default(),
            id: text("id"),
            script,
            routing,
            dots: object.get("dots").and_then(Value::as_u64).and_then(|d| u8::try_from(d).ok()).unwrap_or(0),
            space: object.get("space").and_then(Value::as_bool).unwrap_or(false),
        }
    }
}

/// The script path of Auri's command: NVDA's script where it has one.
fn script_of(command: &str) -> [String; 3] {
    match SCRIPTS.iter().find(|(c, _)| *c == command) {
        Some((_, script)) => [GLOBAL[0].into(), GLOBAL[1].into(), (*script).into()],
        None => [AURI[0].into(), AURI[1].into(), command.into()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_goes_as_nvda_sends_it_and_its_script_is_found_again() {
        let key = BrailleGesture::key("brltty", "route", Some("braille.route-to"), Some(7));
        let fields = key.fields();
        assert_eq!(fields["scriptPath"], json!(["globalCommands", "GlobalCommands", "braille_routeTo"]));
        assert_eq!((fields["cellIndexes"].clone(), fields["routingIndex"].clone()), (json!([7]), json!(7)));
        let back = BrailleGesture::read(&fields);
        assert_eq!(back, key);
        assert_eq!(back.command(), Some("braille.route-to"));
        // A command NVDA has no script for is Auri's, for another Auri.
        let own = BrailleGesture::key("brltty", "home", Some("read.focus"), None);
        assert_eq!(BrailleGesture::read(&own.fields()).command(), Some("read.focus"));
        // Dots typed.
        let typed = BrailleGesture::read(&BrailleGesture::dots("brltty", 0x13, false).fields());
        assert_eq!((typed.command(), typed.dots, typed.space), (Some(DOTS_SCRIPT), 0x13, false));
        // From NVDA: the older routing field, a key bound to nothing.
        let mut nvda = Map::new();
        nvda.insert("source".into(), json!("freedomScientific"));
        nvda.insert("id".into(), json!("routing"));
        nvda.insert("routingIndex".into(), json!(3));
        let read = BrailleGesture::read(&nvda);
        assert_eq!((read.routing, read.command()), (Some(3), None));
    }
}
