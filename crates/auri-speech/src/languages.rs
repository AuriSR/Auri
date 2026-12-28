//! Speaking in the language of what is read: an utterance is spoken in
//! parts, each in its language, as NVDA's speech switches the language of
//! its synthesizer where the text says it changes (`LangChangeCommand`,
//! "Automatic language switching"). Over Speech Dispatcher the voice is
//! changed between parts, as Orca changes it.

use crate::voices::{varied_name, VoiceChoice, VoiceInfo};
use crate::SpeechSettings;
use std::ops::Range;

/// A stretch of the text of an utterance in a language: a tag such as
/// `en` or `en-US`. Offsets are in bytes of the text.
pub type LanguageRun = (Range<usize>, String);

/// A stretch of the text of an utterance spoken with the pitch of the voice
/// changed, by so much of NVDA's scale of 0 to 100 (its `PitchCommand`: a
/// capital letter that is spelled). Offsets are in bytes of the text.
pub type PitchRun = (Range<usize>, i8);

/// A part of an utterance, spoken after the one before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub text: String,
    /// Its language; `None`: the voice that is set.
    pub language: Option<String>,
    /// A short pause sets it apart from the part before (a break of the
    /// utterance, NVDA's chunks of speech): it is a message of its own,
    /// in the same voice too.
    pub apart: bool,
    /// The index marks at its beginning (NVDA's `IndexCommand`): reached as
    /// it begins to be spoken.
    pub marks: Vec<u32>,
    /// By how much the pitch of the voice is changed for it (see
    /// [`PitchRun`]); 0: not at all. It is a message of its own then.
    pub pitch: i8,
}

impl Part {
    pub fn new(text: impl Into<String>, language: Option<&str>) -> Part {
        Part { text: text.into(), language: language.map(str::to_string), apart: false, marks: Vec::new(), pitch: 0 }
    }
}

/// An index mark in the text of an utterance: where it is (a byte offset)
/// and its number, told as the speech reaches it.
pub type Mark = (usize, u32);

/// The parts of `text` to be spoken one after the other, each with its
/// language (`None`: the voice that is set). Together they are the whole
/// text, in order. What holds no letter or digit (the comma and the blank
/// between two words) is spoken with what comes before it, so that the
/// voice does not change for it. At each of `breaks` a part starts that is
/// set apart from the one before, whatever their languages.
pub fn parts(text: &str, runs: &[LanguageRun], breaks: &[usize]) -> Vec<Part> {
    parts_marked(text, runs, breaks, &[])
}

/// The parts of `text` as [`parts`] makes them, and a part starting at each
/// of `marks`, which carries the marks there; what is not set apart runs on
/// into it all the same (a backend speaks neighbours in one voice as one).
/// Marks at the very end go with an empty last part.
pub fn parts_marked(text: &str, runs: &[LanguageRun], breaks: &[usize], marks: &[Mark]) -> Vec<Part> {
    parts_pitched(text, runs, breaks, marks, &[])
}

/// The parts of `text` as [`parts_marked`] makes them, and a part for each
/// of `pitches`, spoken with its pitch: never one with a neighbour of
/// another pitch.
pub fn parts_pitched(text: &str, runs: &[LanguageRun], breaks: &[usize], marks: &[Mark], pitches: &[PitchRun]) -> Vec<Part> {
    let pitches: Vec<&PitchRun> =
        pitches.iter().filter(|(r, p)| *p != 0 && r.start < r.end && r.end <= text.len() && text.is_char_boundary(r.start) && text.is_char_boundary(r.end)).collect();
    let pitch_at = |at: usize| pitches.iter().find(|(r, _)| r.contains(&at)).map_or(0, |(_, p)| *p);
    let mut marks: Vec<Mark> = marks.iter().copied().filter(|(at, _)| *at <= text.len() && text.is_char_boundary(*at)).collect();
    marks.sort_by_key(|(at, _)| *at);
    let mut cut: Vec<(Range<usize>, Option<String>)> = Vec::new();
    let mut at = 0;
    let mut runs: Vec<&LanguageRun> = runs.iter().filter(|(r, _)| r.start < r.end && r.end <= text.len()).collect();
    runs.sort_by_key(|(r, _)| r.start);
    for (range, language) in runs {
        let start = range.start.max(at);
        if start >= range.end || !text.is_char_boundary(start) || !text.is_char_boundary(range.end) {
            continue;
        }
        if start > at {
            cut.push((at..start, None));
        }
        cut.push((start..range.end, Some(language.clone())));
        at = range.end;
    }
    if at < text.len() {
        cut.push((at..text.len(), None));
    }
    let mut breaks: Vec<usize> = breaks.iter().copied().filter(|b| *b > 0 && *b < text.len() && text.is_char_boundary(*b)).collect();
    breaks.sort_unstable();
    breaks.dedup();
    let marked_at = |at: usize| marks.iter().filter(|(m, _)| *m == at).map(|(_, n)| *n).collect::<Vec<u32>>();
    let mut out: Vec<Part> = Vec::new();
    for (range, language) in cut {
        // The stretch, cut where a part is set apart and where a mark is.
        let inside = breaks
            .iter()
            .copied()
            .chain(marks.iter().map(|(at, _)| *at))
            .chain(pitches.iter().flat_map(|(r, _)| [r.start, r.end]))
            .filter(|b| *b > range.start && *b < range.end);
        let mut starts: Vec<usize> = std::iter::once(range.start).chain(inside).collect();
        starts.sort_unstable();
        starts.dedup();
        for (i, start) in starts.iter().copied().enumerate() {
            let end = starts.get(i + 1).copied().unwrap_or(range.end);
            let (words, apart) = (&text[start..end], breaks.binary_search(&start).is_ok());
            let wordless = !words.chars().any(char::is_alphanumeric);
            let (here, pitch) = (marked_at(start), pitch_at(start));
            match out.last_mut() {
                // What holds no words goes on in the voice and at the pitch of what is before it.
                Some(last) if !apart && here.is_empty() && (wordless || (last.language == language && last.pitch == pitch)) => last.text.push_str(words),
                _ => out.push(Part { text: words.to_string(), language: language.clone(), apart: apart && !out.is_empty(), marks: here, pitch }),
            }
        }
    }
    // What came before the first words (a blank) goes with them, and so do its marks.
    if out.len() > 1 && !out[0].text.chars().any(char::is_alphanumeric) {
        let lead = out.remove(0);
        out[0].text.insert_str(0, &lead.text);
        out[0].apart = false;
        let mut marks = lead.marks;
        marks.append(&mut out[0].marks);
        out[0].marks = marks;
    }
    // Marks of an empty text, or at its end.
    let end = marked_at(text.len());
    if !end.is_empty() && (text.is_empty() || !out.is_empty()) {
        out.push(Part { text: String::new(), language: None, apart: false, marks: end, pitch: 0 });
    }
    out
}

/// Neighbouring parts that come to the same voice, as one message: its
/// text, the voice, its marks (byte offsets in its text), and whether a part
/// set apart comes after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Joined<V> {
    pub text: String,
    pub voice: V,
    pub marks: Vec<Mark>,
    pub apart_after: bool,
}

/// `parts` as the messages a backend hands over, each part in the voice
/// `voices` gives it (one for each part): neighbours in one voice are one
/// message, a part set apart begins a message of its own. A part without
/// text (marks at the end) goes with the message before it.
pub fn join<V: PartialEq>(parts: &[Part], voices: Vec<V>) -> Vec<Joined<V>> {
    let mut out: Vec<Joined<V>> = Vec::new();
    for (part, voice) in parts.iter().zip(voices) {
        let at_end = part.text.is_empty() && !part.apart;
        match out.last_mut() {
            Some(last) if !part.apart && (last.voice == voice || at_end) => {
                last.marks.extend(part.marks.iter().map(|m| (last.text.len(), *m)));
                last.text.push_str(&part.text);
            }
            last => {
                if let Some(last) = last.filter(|_| part.apart) {
                    last.apart_after = true;
                }
                out.push(Joined { text: part.text.clone(), voice, marks: part.marks.iter().map(|m| (0, *m)).collect(), apart_after: false });
            }
        }
    }
    out
}

/// A message cut at each of its marks inside it: each piece begins with the marks there. Marks at its end stay at
/// the end of the last piece.
pub fn cut_at_marks<V: Clone>(m: Joined<V>) -> Vec<Joined<V>> {
    let length = m.text.len();
    let mut starts: Vec<usize> =
        std::iter::once(0).chain(m.marks.iter().map(|(at, _)| *at).filter(|at| *at > 0 && *at < length && m.text.is_char_boundary(*at))).collect();
    starts.sort_unstable();
    starts.dedup();
    let last = starts.len() - 1;
    starts
        .iter()
        .enumerate()
        .map(|(i, &start)| {
            let end = starts.get(i + 1).copied().unwrap_or(length);
            let marks = m.marks.iter().filter(|(at, _)| (start..end).contains(at) || (i == last && *at >= end)).map(|(at, mark)| (at.min(&end) - start, *mark)).collect();
            Joined { text: m.text[start..end].to_string(), voice: m.voice.clone(), marks, apart_after: i == last && m.apart_after }
        })
        .collect()
}

/// A message with marks as SSML: its text, each mark of SSML's where it is.
/// Not within `<speak>`, as NVDA hands it to eSpeak NG, which pauses at the
/// end of that; Speech Dispatcher's SSML is put in one.
///
/// A mark after blanks has a line end among them: eSpeak NG 1.52, looking
/// past a full stop and a space for a capital that ends the sentence, loses
/// a mark there ("Save. <mark/>Cancel" tells none), and not past a line end,
/// which it hears as the space it is (the sound is the same).
pub fn ssml(text: &str, marks: &[Mark]) -> String {
    let escape = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut out = String::new();
    let mut from = 0;
    for (at, mark) in marks {
        let at = (*at).clamp(from, text.len());
        if !text.is_char_boundary(at) {
            continue;
        }
        out.push_str(&escape(&text[from..at]));
        let blanks = &out[out.trim_end_matches([' ', '\t', '\n', '\r']).len()..];
        if !blanks.is_empty() && !blanks.contains('\n') {
            out.pop();
            out.push('\n');
        }
        out.push_str(&format!("<mark name=\"{mark}\"/>"));
        from = at;
    }
    out.push_str(&escape(&text[from..]));
    out
}

/// Languages that go by two names: the one texts and settings use, and the
/// one synthesizers list their voices by. Chinese is Mandarin where nothing
/// else is said, and Norwegian is Bokmål, which reads Nynorsk too.
const ALSO_CALLED: [(&str, &str); 3] = [("zh", "cmn"), ("no", "nb"), ("nn", "nb")];

/// A language tag in lower case, `_` read as `-`: its language, and its
/// region or other subtags (empty when it has none).
fn split(tag: &str) -> (String, String) {
    let tag = tag.trim().to_ascii_lowercase().replace('_', "-");
    match tag.split_once('-') {
        Some((language, rest)) => (language.to_string(), rest.to_string()),
        None => (tag, String::new()),
    }
}

/// Which of `voices` speaks `language` best, when any does: that of the
/// dialect asked for; that of the language alone; the dialect of its own
/// name (fr-FR); then the shortest, by name (en-GB before en-US and en-029,
/// as eSpeak's own English is). A language no voice has by the name it was
/// asked for is looked for by its other name.
pub fn best_voice(voices: &[VoiceInfo], language: &str) -> Option<usize> {
    let (wanted, dialect) = split(language);
    let of = |name: &str| {
        let rank = |d: &str| {
            let wanted_dialect = !dialect.is_empty() && d == dialect;
            (!wanted_dialect, !d.is_empty(), d != name, d.len(), d.to_string())
        };
        let spoken = voices.iter().enumerate().filter(|(_, v)| split(&v.language).0 == name);
        spoken.min_by_key(|(i, v)| (rank(&split(&v.language).1), *i)).map(|(i, _)| i)
    };
    let other = || ALSO_CALLED.iter().find(|(name, _)| *name == wanted).and_then(|(_, other)| of(other));
    of(&wanted).filter(|_| !wanted.is_empty()).or_else(other)
}

/// The voice to speak in `language` with, of the voices of the synthesizer
/// set, when the voice set is not for it. `None`: the voice set is for it
/// (the same language, and the same dialect or none asked for), or the
/// synthesizer has no voice for the language, or the voice set cannot be
/// told (none is set, nor a language): the voice set speaks it. As NVDA's
/// speech takes a language for the synthesizer's own when they are the
/// same language: another dialect of it (`en-US` for a voice of `en-GB`)
/// counts only with dialect switching on; for another language, the voice
/// of the dialect asked for is taken where there is one.
pub fn voice_for(choice: &VoiceChoice, base: &SpeechSettings, language: &str) -> Option<String> {
    let index = chosen(choice, base, language)?;
    let voice = &choice.voices[index];
    let variant = base.variant.as_deref().filter(|v| !v.trim().is_empty() && choice.varied.get(index).copied().unwrap_or(false));
    Some(match variant {
        Some(variant) => varied_name(&voice.name, variant),
        None => voice.name.clone(),
    })
}

/// The language of the voice [`voice_for`] would take: what is asked for
/// where no voice is set, and the synthesizer chooses its voice for the
/// language.
pub fn language_for(choice: &VoiceChoice, base: &SpeechSettings, language: &str) -> Option<String> {
    chosen(choice, base, language).map(|index| choice.voices[index].language.clone())
}

/// Which of the voices [`voice_for`] takes.
fn chosen(choice: &VoiceChoice, base: &SpeechSettings, language: &str) -> Option<usize> {
    let (wanted, dialect) = split(language);
    if wanted.is_empty() {
        return None;
    }
    let set = base.voice.as_deref().and_then(|name| choice.voices.iter().find(|v| v.name == name)).map(|v| v.language.as_str());
    let (own, own_dialect) = split(set.or(base.language.as_deref())?);
    if own == wanted && (!base.auto_dialect || dialect.is_empty() || dialect == own_dialect) {
        return None;
    }
    let index = best_voice(&choice.voices, language)?;
    let (speaks, spoken_dialect) = split(&choice.voices[index].language);
    // The voice set speaks it already, by the language's other name.
    if speaks != wanted && speaks == own {
        return None;
    }
    // Another dialect of the voice set's own language that no voice speaks: the voice set.
    if own == wanted && spoken_dialect != dialect {
        return None;
    }
    Some(index)
}

/// What an utterance's text is when it is spoken: the text, the stretches
/// of it in their languages, where a part is set apart (see [`parts`]), and
/// its marks, and the stretches spoken with their pitch changed.
pub type Pronounced = (String, Vec<LanguageRun>, Vec<usize>, Vec<Mark>, Vec<PitchRun>);

/// `text` with each of its parts made what `pronounce` makes of it in its
/// language (`None`: the voice's), with the stretches of the parts that
/// have a language, the breaks and the marks where they are in the new
/// text. Parts are set apart by a space. A part set apart that comes to
/// nothing leaves the next part set apart; its marks go to the next part,
/// or to the end.
pub fn pronounced(
    text: &str,
    runs: &[LanguageRun],
    breaks: &[usize],
    marks: &[Mark],
    pitches: &[PitchRun],
    pronounce: impl Fn(&str, Option<&str>) -> String,
) -> Pronounced {
    let mut out = String::new();
    let (mut new_runs, mut new_breaks, mut new_marks, mut new_pitches) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut apart = false;
    let mut waiting: Vec<u32> = Vec::new();
    for part in parts_pitched(text, runs, breaks, marks, pitches) {
        apart |= part.apart;
        waiting.extend(part.marks);
        let said = if part.text.is_empty() { String::new() } else { pronounce(&part.text, part.language.as_deref()) };
        if said.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
            if std::mem::take(&mut apart) {
                new_breaks.push(out.len());
            }
        }
        apart = false;
        let start = out.len();
        new_marks.extend(waiting.drain(..).map(|mark| (start, mark)));
        out.push_str(&said);
        if let Some(language) = part.language {
            new_runs.push((start..out.len(), language));
        }
        if part.pitch != 0 {
            new_pitches.push((start..out.len(), part.pitch));
        }
    }
    new_marks.extend(waiting.drain(..).map(|mark| (out.len(), mark)));
    (out, new_runs, new_breaks, new_marks, new_pitches)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice() -> VoiceChoice {
        let voice = |name: &str, language: &str| VoiceInfo { name: name.into(), language: language.into(), variant: "none".into() };
        VoiceChoice {
            voices: vec![
                voice("English (Caribbean)", "en-029"),
                voice("Turkish", "tr"),
                voice("English (Great Britain)", "en-GB"),
                voice("English (America)", "en-US"),
                voice("German", "de"),
                voice("French (Belgium)", "fr-BE"),
                voice("French (France)", "fr-FR"),
            ],
            varied: vec![true, true, true, true, false, true, true],
            variants: vec!["Max".into()],
        }
    }

    #[test]
    fn a_language_is_found_by_the_name_its_voice_goes_by() {
        let voice = |language: &str| VoiceInfo { name: language.into(), language: language.into(), variant: "none".into() };
        let voices: Vec<VoiceInfo> = ["cmn", "cmn-latn-pinyin", "en-029", "en-gb", "en-us", "fr-be", "fr-fr", "nb", "pt", "pt-br"].map(voice).to_vec();
        let best = |language: &str| best_voice(&voices, language).map(|i| voices[i].language.as_str());
        assert_eq!(best("fr"), Some("fr-fr"));
        assert_eq!(best("fr_BE"), Some("fr-be"));
        assert_eq!(best("en"), Some("en-gb"));
        assert_eq!(best("pt-BR"), Some("pt-br"));
        assert_eq!(best("pt-AO"), Some("pt"));
        for (asked, spoken) in [("zh", "cmn"), ("zh_CN", "cmn"), ("no", "nb"), ("nn-NO", "nb"), ("nb_NO", "nb")] {
            assert_eq!(best(asked), Some(spoken), "{asked}");
        }
        assert_eq!((best("xx"), best("")), (None, None));
        // The voice set reads what it speaks by another name itself; another voice hands over to it.
        let choice = VoiceChoice { varied: vec![false; voices.len()], voices: voices.clone(), variants: Vec::new() };
        let set = |name: &str| SpeechSettings { voice: Some(name.into()), ..SpeechSettings::default() };
        assert_eq!(voice_for(&choice, &set("cmn"), "zh-CN"), None);
        assert_eq!(voice_for(&choice, &set("en-gb"), "zh-CN").as_deref(), Some("cmn"));
    }

    fn turkish(variant: Option<&str>) -> SpeechSettings {
        SpeechSettings { voice: Some("Turkish".into()), variant: variant.map(str::to_string), ..SpeechSettings::default() }
    }

    /// The parts of `text` without breaks: (text, language).
    fn by_language(text: &str, runs: &[LanguageRun]) -> Vec<(String, Option<String>)> {
        parts(text, runs, &[]).into_iter().map(|p| (p.text, p.language)).collect()
    }

    #[test]
    fn a_text_is_spoken_in_parts_by_language_and_whole() {
        let text = "Merhaba, Hello world, link, dünya";
        let runs = vec![(9..20, "en".to_string())];
        let spoken = by_language(text, &runs);
        assert_eq!(spoken, [("Merhaba, ".into(), None), ("Hello world".into(), Some("en".into())), (", link, dünya".into(), None)]);
        assert_eq!(spoken.iter().map(|(t, _)| t.as_str()).collect::<String>(), text);
        // Two runs of one language with only a comma between them are one part.
        let runs = vec![(0..5, "en".to_string()), (7..12, "en".to_string())];
        assert_eq!(by_language("Hello, world", &runs), [("Hello, world".into(), Some("en".into()))]);
        // No runs: the text as it is; runs out of the text or off a character are passed over.
        assert_eq!(by_language("Merhaba", &[]), [("Merhaba".into(), None)]);
        assert_eq!(by_language("ğü", &[(1..3, "en".into()), (2..9, "en".into())]), [("ğü".into(), None)]);
        // A blank before the first words goes with them.
        assert_eq!(by_language(" Hello", &[(1..6, "en".into())]), [(" Hello".into(), Some("en".into()))]);
        assert!(parts(text, &runs, &[]).iter().all(|p| !p.apart));
    }

    #[test]
    fn a_break_sets_a_part_apart_whatever_its_language() {
        let apart = |text: &str, language: Option<&str>| Part { apart: true, ..Part::new(text, language) };
        // Two parts in the voice set, a pause between them.
        assert_eq!(parts("tab  hello", &[], &[5]), [Part::new("tab  ", None), apart("hello", None)]);
        // Each run of an indentation apart, and a break where a language starts too.
        let text = "2 space  tab  Merhaba";
        assert_eq!(
            parts(text, &[(14..21, "tr".into())], &[9, 14]),
            [Part::new("2 space  ", None), apart("tab  ", None), apart("Merhaba", Some("tr"))]
        );
        // What holds no words is not spoken with the part before across a break.
        assert_eq!(parts("tab  :", &[], &[5]), [Part::new("tab  ", None), apart(":", None)]);
        // Breaks at either end, off a character or out of the text count for nothing.
        assert_eq!(parts("ğü", &[], &[0, 1, 4, 99]), [Part::new("ğü", None)]);
    }

    #[test]
    fn what_is_pronounced_keeps_its_breaks_where_its_parts_are_now() {
        let upper = |part: &str, _: Option<&str>| part.trim().to_uppercase();
        assert_eq!(pronounced("tab  hello", &[], &[5], &[], &[], upper), ("TAB HELLO".into(), Vec::new(), vec![4], Vec::new(), Vec::new()));
        // A part that comes to nothing leaves the next one apart.
        let dropped = |part: &str, _: Option<&str>| if part.trim() == "x" { String::new() } else { part.trim().to_string() };
        assert_eq!(pronounced("a  x  b", &[], &[3, 6], &[], &[], dropped), ("a b".into(), Vec::new(), vec![2], Vec::new(), Vec::new()));
        assert_eq!(pronounced("a, b", &[], &[], &[], &[], upper), ("A, B".into(), Vec::new(), Vec::new(), Vec::new(), Vec::new()));
    }

    #[test]
    fn marks_cut_the_text_into_parts_and_stay_where_their_parts_are_once_pronounced() {
        let marked = |text: &str, language: Option<&str>, marks: &[u32]| Part { marks: marks.to_vec(), ..Part::new(text, language) };
        // A mark at the start, one between two lines, two at one place, one at the end.
        let text = "one line. two";
        assert_eq!(
            parts_marked(text, &[], &[], &[(0, 1), (10, 2), (10, 3), (13, 4)]),
            [marked("one line. ", None, &[1]), marked("two", None, &[2, 3]), marked("", None, &[4])]
        );
        // Pronounced, each is where its part is now; one whose part came to nothing goes with the next.
        let upper = |part: &str, _: Option<&str>| if part.trim() == "x" { String::new() } else { part.trim().to_uppercase() };
        assert_eq!(pronounced("ab x cd", &[], &[], &[(0, 1), (3, 2), (5, 3)], &[], upper), ("AB CD".into(), Vec::new(), Vec::new(), vec![(0, 1), (3, 2), (3, 3)], Vec::new()));
        // Joined in one voice, they are marks within one message; cut, each piece begins with its own.
        let joined = join(&parts_marked(text, &[], &[], &[(0, 1), (10, 2)]), vec![(), ()]);
        assert_eq!(joined, [Joined { text: text.into(), voice: (), marks: vec![(0, 1), (10, 2)], apart_after: false }]);
        let cut = cut_at_marks(joined[0].clone());
        assert_eq!(cut.iter().map(|m| (m.text.as_str(), m.marks.clone())).collect::<Vec<_>>(), [("one line. ", vec![(0, 1)]), ("two", vec![(0, 2)])]);
        // A mark after blanks has a line end among them, where eSpeak NG keeps it after a full stop.
        assert_eq!(ssml("a < b", &[(0, 1), (4, 2)]), "<mark name=\"1\"/>a &lt;\n<mark name=\"2\"/>b");
        assert_eq!(ssml("Save.  Cancel", &[(7, 1)]), "Save. \n<mark name=\"1\"/>Cancel");
        assert_eq!(ssml("Save.\nCancel", &[(6, 1)]), "Save.\n<mark name=\"1\"/>Cancel");
        assert_eq!(ssml("Save.Cancel", &[(5, 1)]), "Save.<mark name=\"1\"/>Cancel");
    }

    #[test]
    fn a_stretch_with_its_pitch_changed_is_a_part_of_its_own_and_stays_one_once_pronounced() {
        // NVDA's spelling of a capital: the pitch up, the letter, the pitch back.
        let raised = |text: &str| Part { pitch: 30, ..Part::new(text, None) };
        assert_eq!(parts_pitched("cap A", &[], &[], &[], &[(4..5, 30)]), [Part::new("cap ", None), raised("A")]);
        // Set apart from what is spelled before and after it, as each character spelled is.
        let apart = |part: Part| Part { apart: true, ..part };
        assert_eq!(parts_pitched("a  B  c", &[], &[3, 6], &[], &[(3..4, 30)]), [Part::new("a  ", None), apart(raised("B  ")), apart(Part::new("c", None))]);
        // No change, or a stretch off a character or out of the text: as without.
        assert_eq!(parts_pitched("ğü", &[], &[], &[], &[(0..2, 0), (1..3, 30), (2..9, 30)]), [Part::new("ğü", None)]);
        // Pronounced, the stretch is where its part is now.
        let upper = |part: &str, _: Option<&str>| part.trim().to_uppercase();
        assert_eq!(pronounced("big A", &[], &[], &[], &[(4..5, 30)], upper), ("BIG A".into(), Vec::new(), Vec::new(), Vec::new(), vec![(4..5, 30)]));
        // Joined, a part of another pitch is a message of its own.
        let parts = parts_pitched("cap A", &[], &[], &[], &[(4..5, 30)]);
        let voices = parts.iter().map(|p| p.pitch).collect();
        assert_eq!(join(&parts, voices).iter().map(|m| (m.text.as_str(), m.voice)).collect::<Vec<_>>(), [("cap ", 0), ("A", 30)]);
    }

    #[test]
    fn a_language_is_spoken_by_a_voice_of_it_unless_the_voice_set_is_for_it() {
        let c = choice();
        assert_eq!(voice_for(&c, &turkish(None), "en"), Some("English (Great Britain)".into()));
        assert_eq!(voice_for(&c, &turkish(None), "en-US"), Some("English (America)".into()));
        assert_eq!(voice_for(&c, &turkish(None), "en_us"), Some("English (America)".into()));
        // Of several voices of the language, its own region, or the shortest.
        assert_eq!(voice_for(&c, &turkish(None), "fr"), Some("French (France)".into()));
        assert_eq!(voice_for(&c, &turkish(None), "fr-CA"), Some("French (France)".into()));
        assert_eq!(voice_for(&c, &turkish(None), "en-AU"), Some("English (Great Britain)".into()));
        // The variant set goes with the voice that has variants.
        assert_eq!(voice_for(&c, &turkish(Some("Max")), "en"), Some("English (Great Britain)+Max".into()));
        assert_eq!(voice_for(&c, &turkish(Some("Max")), "de"), Some("German".into()));
        // The voice set's own language, in its dialect or none: the voice set.
        assert_eq!(voice_for(&c, &turkish(None), "tr"), None);
        assert_eq!(voice_for(&c, &turkish(None), "tr-TR"), None);
        // Another dialect of the voice set's language: only with dialect switching on.
        let british = SpeechSettings { voice: Some("English (Great Britain)".into()), ..SpeechSettings::default() };
        assert_eq!(voice_for(&c, &british, "en"), None);
        assert_eq!(voice_for(&c, &british, "en-US"), None);
        let british = SpeechSettings { auto_dialect: true, ..british };
        assert_eq!(voice_for(&c, &british, "en-US"), Some("English (America)".into()));
        assert_eq!(voice_for(&c, &british, "en-AU"), None, "no voice speaks it: the voice set does");
        // A language no voice speaks, or a voice set that cannot be told.
        assert_eq!(voice_for(&c, &turkish(None), "ja"), None);
        assert_eq!(voice_for(&c, &SpeechSettings::default(), "en"), None);
        // A language set and no voice: told by the language.
        let language = SpeechSettings { language: Some("tr".into()), ..SpeechSettings::default() };
        assert_eq!(voice_for(&c, &language, "en"), Some("English (Great Britain)".into()));
    }
}
