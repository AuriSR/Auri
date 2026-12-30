//! How the text of a piece is written: the runs of its text attributes,
//! for moving by style.
//!
//! Each object with text is asked for the runs of its own text, and the
//! objects inside it for theirs, as the text of the piece is put together;
//! the white space is then made regular as the text's is, so that the runs
//! fall on the characters of the piece. What a style is follows NVDA's style
//! attributes, read from the names browsers and toolkits give them: font,
//! size, weight, slant, underline, strike-through, the colors. Text inside a mark is marked.

use super::*;
use auri_ax::StyleRun;

/// The platform's role of text the page marks (highlights).
pub(super) const MARK: u32 = 127;
/// The platform's role of a terminal.
const TERMINAL: u32 = 60;
/// Runs asked for in the text of one object; the rest is taken as the last.
const MAX_RUNS: usize = 256;

use crate::provider::office::is_bold;

/// True for a line (under or through the text) that is drawn.
fn is_drawn(line: Option<&String>) -> bool {
    line.is_some_and(|l| !l.is_empty() && l != "none" && l != "false")
}

/// The style of text with these attributes.
fn style_of(attributes: &HashMap<String, String>, marked: bool) -> TextStyle {
    let get = |names: &[&str]| names.iter().find_map(|n| attributes.get(*n)).cloned().unwrap_or_default();
    TextStyle {
        font: get(&["family-name", "font-family"]).trim_matches(['\'', '"']).to_string(),
        size: get(&["size", "font-size"]),
        bold: is_bold(&get(&["weight", "font-weight"])),
        italic: matches!(get(&["style", "font-style"]).to_ascii_lowercase().as_str(), "italic" | "oblique"),
        underline: is_drawn(["underline", "text-underline-type", "text-underline-style"].iter().find_map(|n| attributes.get(*n))),
        strikethrough: is_drawn(["strikethrough", "text-line-through-type", "text-line-through-style"].iter().find_map(|n| attributes.get(*n))),
        color: get(&["fg-color", "color"]),
        background: get(&["bg-color", "background-color"]),
        // A terminal's (Ghostty names its own attributes so).
        exchanged: get(&["ghostty-inverse"]) == "true",
        marked,
    }
}

/// How each character of a text written by pieces is written, from the
/// styles of the text of an object (`own`, one for each of its characters)
/// and of the objects inside it, in the way `assemble` puts it together.
/// What an object inside gives no style for (its name) is written as its
/// placeholder is.
pub(super) fn assembled(text: &str, own: &[Arc<TextStyle>], inner: &[(Option<NodeId>, Option<Raw>)]) -> Vec<Arc<TextStyle>> {
    let plain = Arc::new(TextStyle::default());
    let mut out = Vec::new();
    let mut next = inner.iter();
    for (i, c) in text.chars().enumerate() {
        let mine = own.get(i).cloned().unwrap_or_else(|| plain.clone());
        if c != OBJECT_CHAR {
            out.push(mine);
            continue;
        }
        match next.next() {
            Some((Some(_), Some(inside))) if inside.styles.len() == inside.chars.len() => out.extend(inside.styles.iter().cloned()),
            Some((Some(_), Some(inside))) => out.extend(std::iter::repeat_n(mine, inside.chars.len())),
            Some(_) => {}
            None => break,
        }
    }
    out
}

/// The runs of a piece, from the style of each character of its text before
/// its white space was made regular (`raw`) and where each of those
/// characters went (`map`, as `regular` gives it).
fn runs(raw: &Raw, map: &[usize], length: usize) -> Vec<StyleRun> {
    let mut written: Vec<Option<Arc<TextStyle>>> = vec![None; length];
    for (i, c) in raw.chars.iter().enumerate() {
        let (Some(&at), Some(style)) = (map.get(i), raw.styles.get(i)) else { continue };
        // A character keeps its own style; the blank that stands for white
        // space takes the style of the first of it.
        if at < length && (!c.is_whitespace() || written[at].is_none()) {
            written[at] = Some(style.clone());
        }
    }
    let mut out: Vec<StyleRun> = Vec::new();
    for (at, style) in written.into_iter().enumerate() {
        let style = style.map_or_else(TextStyle::default, |s| (*s).clone());
        match out.last_mut() {
            Some(last) if last.style == style => last.end = at + 1,
            _ => out.push(StyleRun { start: at, end: at + 1, style }),
        }
    }
    out
}

/// The style of each of the `length` characters of a text, from its runs:
/// `run` gives the attributes of the run at an offset and where it ends,
/// one question each. A run that cannot be had is not taken for the rest
/// of the text: the error is passed on, and the text is not said to be
/// written in one style when its application did not say so.
async fn by_runs<F, A>(length: usize, marked: bool, run: F) -> AxResult<Vec<Arc<TextStyle>>>
where
    F: Fn(i32) -> A,
    A: std::future::Future<Output = AxResult<(HashMap<String, String>, i32, i32)>>,
{
    let mut out: Vec<Arc<TextStyle>> = Vec::with_capacity(length);
    for _ in 0..MAX_RUNS {
        if out.len() >= length {
            break;
        }
        let offset = out.len() as i32;
        let (attributes, _, end) = run(offset).await?;
        let style = Arc::new(style_of(&attributes, marked));
        // A run that does not reach past where it was asked (some toolkits
        // answer an empty one) is taken for the rest of the text.
        let end = if end > offset { (end as usize).min(length) } else { length };
        out.extend(std::iter::repeat_n(style, end - out.len()));
    }
    // Past the runs that are asked for, the text is written as the last of them.
    let last = out.last().cloned().unwrap_or_else(|| Arc::new(TextStyle { marked, ..TextStyle::default() }));
    out.resize(length, last);
    Ok(out)
}

/// Where each character of a text starts in its bytes.
struct Bytes(Vec<i32>);

impl Bytes {
    fn of(text: &str) -> Bytes {
        Bytes(text.char_indices().map(|(at, _)| at as i32).chain([text.len() as i32]).collect())
    }

    /// The bytes before a character.
    fn before(&self, character: i32) -> i32 {
        self.0.get(character.max(0) as usize).or(self.0.last()).copied().unwrap_or(character)
    }

    /// The character a byte is of; past the text, as many further.
    fn character(&self, byte: i32) -> i32 {
        match self.0.last() {
            Some(end) if byte > *end => self.0.len() as i32 - 1 + byte - end,
            _ => self.0.partition_point(|at| *at <= byte) as i32 - 1,
        }
    }
}

impl AtspiProvider {
    /// The style of each character of the text of `n` (`text`, as it was
    /// read): its runs, one question each.
    pub(super) async fn char_styles(&self, n: &NodeId, text: &str, marked: bool) -> AxResult<Vec<Arc<TextStyle>>> {
        // The offsets of a run of a block are those of the block, from where the run starts.
        let base = match run_of(n) {
            Some(_) => self.run_part(n).await.and_then(|(_, start, ..)| i32::try_from(start).ok()).ok_or(AxError::Gone)?,
            None => 0,
        };
        let run = |offset: i32| async move {
            let (attributes, start, end): (HashMap<String, String>, i32, i32) =
                self.caller.call(&n.app, &n.path, IFACE_TEXT, "GetAttributeRun", &(offset + base, true)).await?;
            Ok((attributes, start - base, end - base))
        };
        by_runs(text.chars().count(), marked, run).await
    }

    async fn has_byte_runs(&self, n: &NodeId) -> AxResult<bool> {
        let toolkit = self.ensure_application(&n.app).await.toolkit;
        Ok(matches!(toolkit, Toolkit::Gtk3 | Toolkit::Gtk4) && self.raw_role(n).await? == TERMINAL)
    }

    /// The runs of stretches of the text of `n`, each within one line (see
    /// `Provider::stretch_styles`): the stretches are asked for together,
    /// the runs of one of them one after the other.
    pub(in crate::provider) async fn styled_stretches(&self, n: &NodeId, stretches: &[(i32, i32)]) -> AxResult<Vec<Vec<StyleRun>>> {
        // The terminals of GTK 3 and GTK 4 (VTE) count the characters of a run in the bytes of their text.
        let bytes = match stretches.iter().map(|(_, to)| *to).max() {
            Some(most) if self.has_byte_runs(n).await? => {
                let text: String = self.caller.call(&n.app, &n.path, IFACE_TEXT, "GetText", &(0i32, most)).await?;
                (!text.is_ascii()).then(|| Bytes::of(&text))
            }
            _ => None,
        };
        let bytes = bytes.as_ref();
        let runs_of = |(from, to): (i32, i32)| async move {
            let mut out: Vec<StyleRun> = Vec::new();
            let mut at = from;
            for _ in 0..MAX_RUNS {
                if at >= to {
                    break;
                }
                let (attributes, _, end): (HashMap<String, String>, i32, i32) =
                    self.caller.call(&n.app, &n.path, IFACE_TEXT, "GetAttributeRun", &(bytes.map_or(at, |b| b.before(at)), true)).await?;
                let end = bytes.map_or(end, |b| b.character(end));
                // One that ends before where it was asked is of the character asked for alone.
                let end = end.clamp(at + 1, to);
                let style = style_of(&attributes, false);
                match out.last_mut() {
                    Some(last) if last.style == style => last.end = (end - from) as usize,
                    _ => out.push(StyleRun { start: (at - from) as usize, end: (end - from) as usize, style }),
                }
                at = end;
            }
            Ok(out)
        };
        futures_util::future::try_join_all(stretches.iter().map(|stretch| runs_of(*stretch))).await
    }

    pub(in crate::provider) async fn styled_piece(&self, n: &NodeId) -> AxResult<Vec<StyleRun>> {
        let role = self.raw_role(n).await?;
        let budget = Budget::of(n, MAX_PIECE_CHARS);
        let read = self.raw_text_as(n, Ok(role), 0, Some(role == MARK), Around::PIECE, &budget);
        let raw = tokio::time::timeout(self.caller.timeout * WALK_DEADLINES, read).await.map_err(|_| AxError::Unresponsive)?;
        if let Some(e) = raw.failed {
            return Err(e);
        }
        let (text, map) = regular(&raw.chars, &raw.edges);
        Ok(runs(&raw, &map, text.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(pairs: &[(&str, &str)]) -> TextStyle {
        style_of(&pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), false)
    }

    #[test]
    fn the_bytes_of_a_text_are_told_by_its_characters() {
        // What a terminal says of "red" in it: from byte 16 on.
        let bytes = Bytes::of("│││││ red plain");
        assert_eq!((bytes.before(0), bytes.before(6), bytes.before(99)), (0, 16, 25));
        assert_eq!((bytes.character(16), bytes.character(1), bytes.character(25), bytes.character(30)), (6, 0, 15, 20));
    }

    #[test]
    fn a_style_is_read_from_the_names_browsers_and_toolkits_give() {
        let bold = style(&[("weight", "700"), ("family-name", "'Noto Sans'"), ("size", "12pt")]);
        assert!(bold.bold && bold.font == "Noto Sans" && bold.size == "12pt");
        assert!(style(&[("font-weight", "bold")]).bold);
        assert!(!style(&[("weight", "400")]).bold);
        assert!(style(&[("style", "italic")]).italic);
        assert!(style(&[("underline", "single")]).underline && !style(&[("underline", "none")]).underline);
        assert!(style(&[("text-line-through-type", "solid")]).strikethrough);
        assert_eq!(style(&[("fg-color", "0,0,238")]).color, "0,0,238");
        assert_eq!(style(&[("background-color", "yellow")]).background, "yellow");
    }

    #[test]
    fn runs_fall_on_the_characters_of_the_piece() {
        let plain = Arc::new(TextStyle::default());
        let bold = Arc::new(TextStyle { bold: true, ..TextStyle::default() });
        // "  is  bold ": white space made regular gives "is bold".
        let chars: Vec<char> = "  is  bold ".chars().collect();
        let mut styles = vec![plain.clone(); 6];
        styles.extend(vec![bold.clone(); 5]);
        let raw = Raw { chars, styles, ..Raw::default() };
        let (text, map) = regular(&raw.chars, &raw.edges);
        assert_eq!(text.iter().collect::<String>(), "is bold");
        let runs = runs(&raw, &map, text.len());
        assert_eq!(runs.iter().map(|r| (r.start, r.end, r.style.bold)).collect::<Vec<_>>(), [(0, 3, false), (3, 7, true)]);
    }

    /// Runs of a text of ten characters as an application gives them, by
    /// offset: bold up to 4, plain up to 10. `failing`: the offset whose
    /// question is answered with this error instead.
    async fn read_runs(failing: Option<(i32, AxError)>) -> AxResult<Vec<bool>> {
        let run = |offset: i32| {
            let failed = failing.clone().filter(|(at, _)| *at == offset).map(|(_, e)| e);
            async move {
                if let Some(e) = failed {
                    return Err(e);
                }
                let (weight, end) = if offset < 4 { ("700", 4) } else { ("400", 10) };
                Ok((HashMap::from([("weight".to_string(), weight.to_string())]), offset, end))
            }
        };
        Ok(by_runs(10, false, run).await?.iter().map(|s| s.bold).collect())
    }

    #[tokio::test]
    async fn a_run_that_cannot_be_had_is_told_and_not_taken_for_the_rest_of_the_text() {
        let bold = |n: usize| std::iter::repeat_n(true, n);
        let plain = |n: usize| std::iter::repeat_n(false, n);
        assert_eq!(read_runs(None).await, Ok(bold(4).chain(plain(6)).collect()));
        // The second run unanswered: not "bold to the end".
        assert_eq!(read_runs(Some((4, AxError::Unresponsive))).await, Err(AxError::Unresponsive));
        // An application that does not say how its text is written says so.
        assert_eq!(read_runs(Some((0, AxError::NotSupported))).await, Err(AxError::NotSupported));
        // Nothing to ask for no text.
        assert_eq!(by_runs(0, false, |_| async { Err(AxError::Unresponsive) }).await.map(|s| s.len()), Ok(0));
    }

    #[test]
    fn what_is_inside_an_object_is_written_as_it_is_or_as_its_placeholder() {
        let plain = Arc::new(TextStyle::default());
        let marked = Arc::new(TextStyle { marked: true, ..TextStyle::default() });
        let object = NodeId { app: ":1.1".into(), path: "/o/1".into(), generation: 0 };
        let styled = Raw { chars: "hi".chars().collect(), styles: vec![marked.clone(), marked.clone()], ..Raw::default() };
        let named = Raw { chars: "logo".chars().collect(), ..Raw::default() };
        let own = vec![plain.clone(); 4];
        let written = assembled("a\u{fffc}b\u{fffc}", &own, &[(Some(object.clone()), Some(styled)), (Some(object), Some(named))]);
        assert_eq!(written.iter().map(|s| s.marked).collect::<Vec<_>>(), [false, true, true, false, false, false, false, false]);
    }
}
