//! Mathematics, as NVDA reads it: a formula of a page is said in words and
//! shown in a braille code of mathematics where it stands in the text, and
//! the user may go into it (Auri+Alt+M, or Enter on it in browse mode) and
//! move through its parts. The arrows go to the part before and after, into
//! a part and out of it; Escape leaves the formula.
//!
//! The words come from the platform's [`MathReader`]. Without one, or where
//! it cannot read a formula, its letters and signs are said as they stand.

use super::*;
use auri_ax::Role;
use auri_control::MathSettings;
use auri_i18n::MathMessage;
use auri_rules::Fragment;
use futures_util::future::BoxFuture;

/// A formula, or a part of it, in words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MathWords {
    pub speech: String,
    /// The language of the words (`en`): there may be none in the user's.
    pub language: String,
    /// The formula in braille, or in the characters of a code written with them.
    pub braille: String,
}

/// What reads formulas: MathCAT, which NVDA uses. The settings it is given
/// name a language and a braille code, never `auto`.
pub trait MathReader: Send + Sync {
    /// All of the formula `mathml`; `None` when it cannot be read.
    fn read(&self, mathml: Arc<str>, settings: MathSettings) -> BoxFuture<'static, Option<MathWords>>;
    /// The user goes into `mathml`: the part of it they come to first.
    fn open(&self, mathml: Arc<str>, settings: MathSettings) -> BoxFuture<'static, Option<MathWords>>;
    /// One of MathCAT's commands in the formula gone into: what is said, and the formula with the part marked.
    fn navigate(&self, command: &'static str, settings: MathSettings) -> BoxFuture<'static, Option<MathWords>>;
    /// The part the user is on, as the settings say it is copied.
    fn copied(&self, settings: MathSettings) -> BoxFuture<'static, Option<String>>;
}

/// The formula the user is in.
pub(super) struct Inside {
    braille: String,
    settings: MathSettings,
    /// The focus as it was gone into: a real change of focus leaves it.
    focus: Option<NodeId>,
}

#[derive(Default)]
pub(super) struct MathState {
    reader: Option<Arc<dyn MathReader>>,
    inside: Option<Inside>,
}

/// The letters and signs of a formula, without how they stand.
fn letters(mathml: &str) -> String {
    let mut out = String::new();
    for part in mathml.split('<') {
        let text = part.split_once('>').map_or(part, |(_, text)| text).trim();
        if !text.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(text);
        }
    }
    out.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&")
}

/// The commands inside a formula that move or read, and MathCAT's name of each.
/// Those of the ten place markers are made from their number.
const MOVES: &[(&str, &str)] = &[
    ("math.previous", "MovePrevious"),
    ("math.next", "MoveNext"),
    ("math.zoom-out", "ZoomOut"),
    ("math.zoom-in", "ZoomIn"),
    ("math.previous-cell", "MoveCellPrevious"),
    ("math.next-cell", "MoveCellNext"),
    ("math.cell-above", "MoveCellUp"),
    ("math.cell-below", "MoveCellDown"),
    ("math.read-previous", "ReadPrevious"),
    ("math.read-next", "ReadNext"),
    ("math.larger-parts", "ToggleZoomLockUp"),
    ("math.smaller-parts", "ToggleZoomLockDown"),
    ("math.describe-previous", "DescribePrevious"),
    ("math.describe-next", "DescribeNext"),
    ("math.zoom-out-all", "ZoomOutAll"),
    ("math.zoom-in-all", "ZoomInAll"),
    ("math.read-position", "WhereAmI"),
    ("math.read-full-position", "WhereAmIAll"),
    ("math.read-current", "ReadCurrent"),
    ("math.read-cell", "ReadCellCurrent"),
    ("math.read-or-describe", "ToggleSpeakMode"),
    ("math.describe-current", "DescribeCurrent"),
    ("math.start", "MoveStart"),
    ("math.line-start", "MoveLineStart"),
    ("math.column-start", "MoveColumnStart"),
    ("math.end", "MoveEnd"),
    ("math.line-end", "MoveLineEnd"),
    ("math.column-end", "MoveColumnEnd"),
    ("math.back", "MoveLastLocation"),
];

/// MathCAT's names of the commands of its ten place markers.
const MARKERS: [[&str; 10]; 4] = [
    ["MoveTo0", "MoveTo1", "MoveTo2", "MoveTo3", "MoveTo4", "MoveTo5", "MoveTo6", "MoveTo7", "MoveTo8", "MoveTo9"],
    [
        "SetPlacemarker0",
        "SetPlacemarker1",
        "SetPlacemarker2",
        "SetPlacemarker3",
        "SetPlacemarker4",
        "SetPlacemarker5",
        "SetPlacemarker6",
        "SetPlacemarker7",
        "SetPlacemarker8",
        "SetPlacemarker9",
    ],
    ["Read0", "Read1", "Read2", "Read3", "Read4", "Read5", "Read6", "Read7", "Read8", "Read9"],
    ["Describe0", "Describe1", "Describe2", "Describe3", "Describe4", "Describe5", "Describe6", "Describe7", "Describe8", "Describe9"],
];

/// MathCAT's name of the command `id`, when it is one that moves or reads in a formula.
fn mathcat_command(id: &str) -> Option<&'static str> {
    if let Some((_, name)) = MOVES.iter().find(|(i, _)| *i == id) {
        return Some(name);
    }
    let (kind, number) = id.strip_prefix("math.")?.rsplit_once('-')?;
    let kind = ["go-to-marker", "set-marker", "read-marker", "describe-marker"].iter().position(|k| *k == kind)?;
    MARKERS[kind].get(number.parse::<usize>().ok()?).copied()
}

impl<P: Provider> Core<P> {
    /// Attach what reads formulas.
    pub fn with_math_reader(mut self, reader: Arc<dyn MathReader>) -> Self {
        self.math.reader = Some(reader);
        self
    }

    /// The user is in a formula: its keys are Auri's.
    pub(super) fn in_formula(&self) -> bool {
        self.math.inside.is_some()
    }

    /// The settings for a formula of a piece in `language`: what is left to
    /// Auri there is the language around it, and the braille code used where
    /// Auri's own language is spoken.
    fn math_settings(&self, language: Option<&str>) -> MathSettings {
        let mut settings = self.cfg.math.clone();
        let own = self.cfg.language.code();
        if settings.language == "auto" {
            settings.language = language.unwrap_or(own).to_string();
        }
        if settings.braille_code == "auto" {
            settings.braille_code = MathSettings::braille_code_for(own).to_string();
        }
        settings
    }

    /// A formula of a piece of a page, in words.
    pub(super) async fn formula_words(&self, mathml: &Arc<str>, language: Option<&str>) -> MathWords {
        let read = match &self.math.reader {
            Some(reader) => reader.read(mathml.clone(), self.math_settings(language)).await,
            None => None,
        };
        read.filter(|words| !words.speech.is_empty()).unwrap_or_else(|| {
            let letters = letters(mathml);
            MathWords { braille: letters.clone(), speech: letters, language: String::new() }
        })
    }

    /// `text`, in the language of a formula's words, among words in
    /// `around` (none: in the voice set). Marked only where it is another
    /// language, and Auri speaks in the languages it is told.
    pub(super) fn in_math_language(&self, text: String, language: &str, around: Option<&str>) -> Vec<Fragment> {
        let start = |tag: &str| tag.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();
        let spoken = around.unwrap_or(self.cfg.language.code());
        if language.is_empty() || !self.cfg.speech.auto_language || start(language) == start(spoken) {
            return vec![Fragment::Message(text)];
        }
        vec![Fragment::Language(Some(language.to_string())), Fragment::Message(text), Fragment::Language(around.map(str::to_string))]
    }

    /// Run a command of mathematics. False when `id` is none.
    pub(super) async fn math_command(&mut self, id: &str, at: Instant) -> bool {
        if !id.starts_with("math.") {
            return false;
        }
        match id {
            "math.interact" => {
                if let Some((mathml, language)) = self.formula_here().await {
                    self.enter_formula(mathml, language, at).await;
                } else {
                    self.say_math(MathMessage::NotMath, at);
                }
            }
            // Its keys are on inside a formula only; run by a program outside one, nothing is done.
            _ if !self.in_formula() => {}
            "math.exit" => {
                self.leave_formula();
                // Back where the user was: the line there, as NVDA says what has the focus again.
                match self.in_browse_mode() {
                    true => self.read_document_line(1, at).await,
                    false => self.read_focus(1, at).await,
                }
            }
            "math.copy" => self.copy_formula(at).await,
            _ => {
                if let Some(command) = mathcat_command(id) {
                    self.move_in_formula(command, at).await;
                }
            }
        }
        true
    }

    fn say_math(&mut self, message: MathMessage, at: Instant) {
        self.say_result(auri_i18n::math_text(self.cfg.language, message), Some(at));
    }

    /// The formula at the Auri Cursor (NVDA's review cursor, then its
    /// navigator object), or where browse mode reads, and the language around it.
    async fn formula_here(&mut self) -> Option<(Arc<str>, Option<Arc<str>>)> {
        let at = self.browse.at.clone().filter(|_| self.in_browse_mode());
        if let Some(found) = at.and_then(|at| at.piece.formula_at(at.offset)) {
            return Some(found);
        }
        let object = self.navigator().await?;
        let piece = self.load(&object).await.ok()?;
        piece.formula_at(0).filter(|_| piece.subject.role() == Role::Math)
    }

    /// Go into a formula: what it is, and the part come to first.
    pub(super) async fn enter_formula(&mut self, mathml: Arc<str>, language: Option<Arc<str>>, at: Instant) {
        let Some(reader) = self.math.reader.clone() else { return self.say_math(MathMessage::NotSupported, at) };
        let settings = self.math_settings(language.as_deref());
        let Some(words) = reader.open(mathml, settings.clone()).await else {
            return self.say_math(MathMessage::NotStarted, at);
        };
        self.math.inside = Some(Inside { braille: words.braille, settings, focus: self.tracker.focus.clone() });
        self.apply_layers();
        self.braille_new_object();
        let mut fragments = vec![Fragment::Role(Role::Math)];
        fragments.extend(self.in_math_language(words.speech, &words.language, None));
        self.say_presented_result(Presentation { fragments }, Some(at));
    }

    async fn move_in_formula(&mut self, command: &'static str, at: Instant) {
        let (Some(reader), Some(inside)) = (self.math.reader.clone(), &self.math.inside) else { return };
        let Some(words) = reader.navigate(command, inside.settings.clone()).await else {
            return self.say_math(MathMessage::NotMoved, at);
        };
        if let Some(inside) = &mut self.math.inside {
            inside.braille = words.braille;
        }
        let fragments = self.in_math_language(words.speech, &words.language, None);
        self.say_presented_result(Presentation { fragments }, Some(at));
    }

    async fn copy_formula(&mut self, at: Instant) {
        let (Some(reader), Some(inside)) = (self.math.reader.clone(), &self.math.inside) else { return };
        let text = reader.copied(inside.settings.clone()).await.filter(|t| !t.is_empty());
        let copied = text.is_some_and(|t| self.clipboard.as_ref().is_some_and(|copy| copy(&t)));
        self.say_result(&self.msg(if copied { Message::CopiedToClipboard } else { Message::UnableToCopy }), Some(at));
    }

    fn leave_formula(&mut self) {
        self.math.inside = None;
        self.apply_layers();
    }

    /// The focus moved, or a lock screen came: the formula is left, without a word.
    pub(super) fn math_sync(&mut self) {
        if self.math.inside.as_ref().is_some_and(|inside| inside.focus != self.tracker.focus || self.lock.up) {
            self.leave_formula();
        }
    }

    /// The formula the user is in, for the braille display, and the first
    /// cell of the part they are on (marked with dots 7 and 8).
    pub(super) fn formula_braille(&self) -> Option<(String, usize)> {
        let inside = self.math.inside.as_ref()?;
        let marked = |c: char| (0x2800..0x2900).contains(&u32::from(c)) && u32::from(c) & 0xC0 != 0;
        Some((inside.braille.clone(), inside.braille.chars().position(marked).unwrap_or(0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_letters_of_a_formula_are_what_stands_between_its_tags() {
        assert_eq!(letters("<math><mfrac linethickness=\"1\"><mi>a</mi><mn>2</mn></mfrac><mo>&lt;</mo></math>"), "a 2 <");
    }

    #[test]
    fn every_command_inside_a_formula_has_its_name_in_mathcat() {
        for command in crate::COMMANDS.iter().filter(|c| c.id.starts_with("math.") && !matches!(c.id, "math.interact" | "math.exit" | "math.copy")) {
            assert!(mathcat_command(command.id).is_some(), "{}", command.id);
        }
        assert_eq!(mathcat_command("math.set-marker-7"), Some("SetPlacemarker7"));
        assert_eq!(mathcat_command("math.set-marker-10"), None);
    }
}
