//! Rendering fragments into speech text.
//!
//! All wording lives here. Role and state names are Auri's own, never the
//! platform's localized role names, so wording is identical across toolkits.
//! English and Turkish tables; a language is a column in each table and a
//! phrase for position and level.

use crate::{Fragment, Presentation, StateWord};
use auri_ax::{PagePart, Role};
use auri_i18n::Language;

/// Wording for one language.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lexicon {
    language: Language,
}

impl Lexicon {
    pub fn new(language: Language) -> Self {
        Lexicon { language }
    }

    /// The language of the wording.
    pub fn language(&self) -> Language {
        self.language
    }

    pub(crate) fn pick(&self, en: &'static str, tr: &'static str) -> &'static str {
        match self.language {
            Language::English => en,
            Language::Turkish => tr,
        }
    }

    pub fn role(&self, role: Role) -> &'static str {
        use Role::*;
        let (en, tr) = match role {
            Application => ("application", "uygulama"),
            Window => ("window", "pencere"),
            Dialog => ("dialog", "iletişim kutusu"),
            Alert => ("alert", "uyarı"),
            Button => ("button", "düğmesi"),
            ToggleButton => ("toggle button", "geçiş düğmesi"),
            CheckBox => ("check box", "onay kutusu"),
            RadioButton => ("radio button", "seçim düğmesi"),
            Switch => ("switch", "anahtar"),
            Slider => ("slider", "sürgü"),
            SpinButton => ("spin button", "dönen düğme"),
            ComboBox => ("combo box", "seçim kutusu"),
            Entry => ("edit", "yazı alanı"),
            PasswordEntry => ("password edit", "parola yazı alanı"),
            Text | Label | Paragraph => ("text", "metin"),
            Link => ("link", "link"),
            Heading => ("heading", "başlık"),
            List => ("list", "liste"),
            ListItem => ("list item", "liste ögesi"),
            Menu => ("menu", "menü"),
            MenuBar => ("menu bar", "menü çubuğu"),
            MenuItem | CheckMenuItem | RadioMenuItem => ("menu item", "menü ögesi"),
            Tab => ("tab", "sekme"),
            TabList => ("tab list", "sekme kontrolü"),
            Tree => ("tree", "ağaç görünümü"),
            TreeItem => ("tree item", "ağaç görünüm ögesi"),
            Table => ("table", "tablo"),
            Cell => ("cell", "hücre"),
            ColumnHeader => ("column header", "sütun başlığı"),
            RowHeader => ("row header", "satır başlığı"),
            ToolBar => ("tool bar", "araç çubuğu"),
            StatusBar => ("status bar", "durum çubuğu"),
            ProgressBar => ("progress bar", "aşama çubuğu"),
            // Orca's word, and at-spi's Turkish for it: NVDA has none.
            LevelBar => ("level bar", "düzey çubuğu"),
            ScrollBar => ("scroll bar", "kaydırma çubuğu"),
            Separator => ("separator", "ayraç"),
            Image => ("image", "grafik"),
            Document => ("document", "belge"),
            Section => ("section", "bölüm"),
            Landmark => ("landmark", "sınır imi"),
            Form => ("form", "form"),
            Grouping => ("grouping", "grup"),
            Panel => ("panel", "panel"),
            Filler => ("container", "doldurucu"),
            Tooltip => ("tool tip", "ipucu"),
            Notification => ("notification", "bildirim"),
            Terminal => ("terminal", "uçbirim"),
            Insertion => ("inserted", "eklenmiş"),
            Deletion => ("deleted", "silinmiş"),
            Mark => ("highlighted", "vurgulanan"),
            Math => ("math", "matematik"),
            Pager => ("workspace switcher", "çalışma alanı değiştirici"),
            Unknown(_) => ("unknown", "bilinmeyen"),
        };
        self.pick(en, tr)
    }

    pub fn state(&self, word: StateWord) -> &'static str {
        use StateWord::*;
        let (en, tr) = match word {
            Unavailable => ("unavailable", "geçersiz"),
            Checked => ("checked", "işaretli"),
            NotChecked => ("not checked", "işaretli değil"),
            PartiallyChecked => ("partially checked", "kısmen işaretli"),
            Pressed => ("pressed", "basılı"),
            NotPressed => ("not pressed", "basılı değil"),
            On => ("on", "açık"),
            Off => ("off", "kapalı"),
            Selected => ("selected", "seçili"),
            NotSelected => ("not selected", "seçili değil"),
            Expanded => ("expanded", "genişletildi"),
            Collapsed => ("collapsed", "daraltıldı"),
            Required => ("required", "gerekli"),
            Invalid => ("invalid entry", "geçersiz giriş"),
            ReadOnly => ("read only", "salt okunur"),
            HasPopup => ("has popup", "açılır menüsü var"),
            Submenu => ("submenu", "alt menü"),
            Visited => ("visited", "ziyaret edilmiş"),
            MultiLine => ("multi-line", "çok satırlı"),
            CurrentPage => ("current page", "geçerli sayfa"),
            CurrentStep => ("current step", "mevcut adım"),
            CurrentLocation => ("current location", "geçerli konum"),
            CurrentDate => ("current date", "geçerli tarih"),
            CurrentTime => ("current time", "geçerli zaman"),
            Current => ("current", "mevcut"),
            SortedAscending => ("sorted ascending", "a'dan z'ye sıralı"),
            SortedDescending => ("sorted descending", "z'den A'ya sıralı"),
            Sorted => ("sorted", "sıralı"),
            HasDetails => ("has details", "ayrıntı var"),
            HasComment => ("has comment", "açıklama var"),
            HasFootnote => ("has foot note", "dipnot var"),
            HasFormula => ("has formula", "formül var"),
        };
        self.pick(en, tr)
    }

    /// What stands between a name and the role word that follows it. Turkish
    /// role words follow the name as one phrase ("Kaydet düğmesi").
    /// What follows the word for a heading for its level, in NVDA's words:
    /// "heading level 2", "başlık seviyesi 2".
    fn heading_level(&self, level: u32) -> String {
        match self.language {
            Language::English => format!(" level {level}"),
            Language::Turkish => format!(" seviyesi {level}"),
        }
    }

    fn name_then_role(&self) -> &'static str {
        self.pick(", ", " ")
    }

    /// What a landmark of a kind, or a region, is called: "main landmark",
    /// "ana sınır imi", "region". The words of the containers the reading enters.
    pub fn landmark(&self, part: PagePart) -> String {
        auri_i18n::text(self.language, &auri_i18n::Message::Container { kind: crate::landmark_kind(Some(part)) })
    }

    /// The role word of an object, or of a landmark the words of its kind.
    fn role_of(&self, role: Role, part: Option<PagePart>) -> String {
        part.map_or_else(|| self.role(role).to_string(), |part| self.landmark(part))
    }

    pub fn unlabeled(&self) -> &'static str {
        self.pick("unlabeled", "etiketsiz")
    }

    pub(crate) fn fragment(&self, f: &Fragment) -> String {
        match f {
            Fragment::Context { name, role, part } if name.is_empty() => self.role_of(*role, *part),
            Fragment::Context { name, role, part } => format!("{}{}{}", name, self.name_then_role(), self.role_of(*role, *part)),
            Fragment::Name(n) => n.clone(),
            Fragment::Unlabeled => self.unlabeled().to_string(),
            Fragment::Role(r) => self.role(*r).to_string(),
            Fragment::RoleText(text) | Fragment::ErrorMessage(text) => text.clone(),
            Fragment::Landmark(part) => self.landmark(*part),
            Fragment::Value(v) => v.clone(),
            Fragment::State(s) => self.state(*s).to_string(),
            Fragment::Description(d) => d.clone(),
            // Whole phrases per language; the numbers stand alone in both.
            Fragment::Position { index, total } => match self.language {
                Language::English => format!("{index} of {total}"),
                Language::Turkish => format!("{index} bölü {total}"),
            },
            Fragment::Level(l) => match self.language {
                Language::English => format!("level {l}"),
                Language::Turkish => format!("seviye {l}"),
            },
            Fragment::Shortcut(keys) => keys
                .split_inclusive('+')
                .map(|part| {
                    let (word, plus) = part.strip_suffix('+').filter(|w| !w.is_empty()).map_or((part, ""), |w| (w, "+"));
                    let said = match (word, self.language) {
                        ("control", Language::English) => "Control",
                        ("control", Language::Turkish) => "Kontrol",
                        ("alt", _) => "Alt",
                        ("shift", Language::English) => "Shift",
                        ("shift", Language::Turkish) => "Şift",
                        ("super", Language::English) => "Super",
                        ("super", Language::Turkish) => "Süper",
                        (key, _) => key,
                    };
                    format!("{said}{plus}")
                })
                .collect(),
            Fragment::Message(m) | Fragment::Statement(m) => m.clone(),
            Fragment::Cue(cue) => cue.words().map(|words| auri_i18n::text(self.language, &words)).unwrap_or_default(),
            Fragment::Language(_) | Fragment::Pause => String::new(),
        }
    }
}

/// Render a presentation as one utterance.
///
/// Each context is its own sentence; the subject's fragments are joined by
/// commas: `"Notifications, grouping. Play sound, check box, checked"`.
pub fn render_speech(p: &Presentation, lex: &Lexicon) -> String {
    render_spoken(p, lex).text
}

/// An utterance as it is rendered, with the stretches of it that are in a
/// language of their own: what the page says, between the
/// [`Fragment::Language`] marks of a presentation; and where a
/// [`Fragment::Pause`] sets what follows apart. Offsets are in bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spoken {
    pub text: String,
    pub languages: Vec<(std::ops::Range<usize>, String)>,
    /// Where a part starts that is spoken apart from what comes before it,
    /// after a short pause; the two spaces before it are written for it.
    pub breaks: Vec<usize>,
    /// The stretches spoken with the pitch of the voice changed, and by
    /// how much of NVDA's scale of 0 to 100 (a capital that is spelled);
    /// and where a beep is played as speech comes there. Both are given
    /// once the marks of the text are taken out of it ([`Spoken::unmarked`]).
    pub pitches: Vec<(std::ops::Range<usize>, i8)>,
    pub beeps: Vec<usize>,
}

/// What a pause between two pieces is written as: NVDA's chunks, as its tests show them.
const PAUSE: &str = "  ";

impl Spoken {
    fn plain(text: String) -> Spoken {
        Spoken { text, ..Spoken::default() }
    }

    fn in_language(text: String, language: Option<&str>) -> Spoken {
        let languages = match language {
            Some(language) if !text.is_empty() => vec![(0..text.len(), language.to_string())],
            _ => Vec::new(),
        };
        Spoken { text, languages, ..Spoken::default() }
    }

    fn push(&mut self, more: Spoken) {
        let at = self.text.len();
        self.text.push_str(&more.text);
        self.languages.extend(more.languages.into_iter().map(|(r, l)| (r.start + at..r.end + at, l)));
        self.breaks.extend(more.breaks.into_iter().map(|b| b + at));
    }

    fn push_str(&mut self, more: &str) {
        self.text.push_str(more);
    }

    /// The pieces one after the other, `between` them, or a pause where
    /// one is set apart from the one before (`apart`, for each piece).
    fn join(parts: Vec<Spoken>, apart: &[bool], between: &str) -> Spoken {
        let mut out = Spoken::default();
        for (i, part) in parts.into_iter().enumerate() {
            if i > 0 {
                if apart.get(i).copied().unwrap_or(false) {
                    out.push_str(PAUSE);
                    out.breaks.push(out.text.len());
                } else {
                    out.push_str(between);
                }
            }
            out.push(part);
        }
        out
    }
}

/// [`render_speech`], with the language of what the page says.
pub fn render_spoken(p: &Presentation, lex: &Lexicon) -> Spoken {
    let mut sentences: Vec<Spoken> = Vec::new();
    let mut subject: Vec<Spoken> = Vec::new();
    // Which of the subject's pieces a pause sets apart from the one before,
    // and a pause that waits for the next piece.
    let mut apart: Vec<bool> = Vec::new();
    let mut pause = false;
    // Where the language says the role as one phrase with the name before it.
    let joined = lex.name_then_role() != ", ";
    let mut after_name = false;
    // The language of the page's words that follow; Auri's own words
    // (roles, states, positions, messages of its own) are never in it.
    let mut language: Option<&str> = None;
    // A heading and its level are one phrase, as NVDA says them: "heading level 2".
    let mut after_heading = false;
    for f in &p.fragments {
        if let Fragment::Language(l) = f {
            language = l.as_deref();
            continue;
        }
        if *f == Fragment::Pause {
            // Between two pieces of the subject: nothing to set apart before the first.
            pause = !subject.is_empty();
            (after_name, after_heading) = (false, false);
            continue;
        }
        let heading_before = std::mem::replace(&mut after_heading, matches!(f, Fragment::Role(Role::Heading)));
        if let (Fragment::Level(level), true, Some(heading)) = (f, heading_before, subject.last_mut()) {
            heading.push_str(&lex.heading_level(*level));
            continue;
        }
        let follows_name = std::mem::replace(&mut after_name, joined && matches!(f, Fragment::Name(n) if !n.is_empty()));
        let page_words = matches!(f, Fragment::Name(_) | Fragment::Message(_) | Fragment::Value(_) | Fragment::RoleText(_) | Fragment::ErrorMessage(_))
            .then_some(language)
            .flatten();
        match f {
            Fragment::Context { .. } => sentences.push(Spoken::plain(lex.fragment(f))),
            Fragment::Statement(text) => {
                // What was said of the subject so far is a sentence of its own.
                if !subject.is_empty() {
                    sentences.push(Spoken::join(std::mem::take(&mut subject), &std::mem::take(&mut apart), ", "));
                }
                pause = false;
                let text = text.trim().trim_end_matches(['.', ' ']);
                if !text.is_empty() {
                    sentences.push(Spoken::plain(text.to_string()));
                }
            }
            Fragment::Role(_) | Fragment::Landmark(_) | Fragment::RoleText(_) if follows_name => {
                if let Some(name) = subject.last_mut() {
                    name.push_str(lex.name_then_role());
                    // What the page names the role is in the page's language.
                    name.push(Spoken::in_language(lex.fragment(f), page_words));
                }
            }
            _ => {
                let s = lex.fragment(f);
                if !s.is_empty() {
                    subject.push(Spoken::in_language(s, page_words));
                    apart.push(std::mem::take(&mut pause));
                }
            }
        }
    }
    if !subject.is_empty() {
        sentences.push(Spoken::join(subject, &apart, ", "));
    }
    // A sentence that ends itself (a dialog that asks a question) is not
    // given a full stop on top of that.
    let mut said = Spoken::default();
    for sentence in sentences {
        if !said.text.is_empty() {
            said.push_str(if said.text.ends_with(['?', '!']) { " " } else { ". " });
        }
        said.push(sentence);
    }
    said
}
