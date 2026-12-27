//! The text of a rich text editor of a web page read as one, and where each
//! of its characters comes from. Such an editor is read as NVDA reads it on
//! Windows: the text of its paragraphs with a line break between them, a
//! picture by its name.

use auri_ax::OBJECT_CHAR;
use std::collections::HashSet;
use std::sync::Arc;

/// Characters `flat_start..flat_end` of the editor's text, standing for
/// `node_length` characters of the object at `path` from `node_start` on: as
/// many as they are for its text, one for the name of a picture in it, and
/// none for a line break put between paragraphs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    pub flat_start: i32,
    pub flat_end: i32,
    pub path: Arc<str>,
    pub node_start: i32,
    pub node_length: i32,
}

impl Run {
    fn node_offset(&self, flat: i32) -> i32 {
        if self.node_length == self.flat_end - self.flat_start {
            return self.node_start + flat - self.flat_start;
        }
        self.node_start + if flat >= self.flat_end { self.node_length } else { 0 }
    }
}

/// An editor's text, built in the order of its objects.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct EditorText {
    chars: Vec<char>,
    runs: Vec<Run>,
    /// Each object whose text was read, and how deep inside the editor it is:
    /// the deepest one that has the caret says where it is.
    pub objects: Vec<(Arc<str>, u8)>,
    /// Those of them with nothing but text in them.
    pub leaves: HashSet<Arc<str>>,
    /// The line break owed after a paragraph, given once something follows
    /// it: the paragraph and its length.
    owed: Option<(Arc<str>, i32)>,
}

impl EditorText {
    pub fn len(&self) -> i32 {
        i32::try_from(self.chars.len()).unwrap_or(i32::MAX)
    }

    pub fn chars(&self) -> &[char] {
        &self.chars
    }

    /// The text ends with a line break, or there is none yet.
    pub fn at_line_start(&self) -> bool {
        self.chars.last().is_none_or(|c| *c == '\n')
    }

    /// The pieces of text between `start` and `end`, in their order: not what stands for a picture.
    pub fn text_runs(&self, start: i32, end: i32) -> Vec<Run> {
        let text = |r: &&Run| r.node_length > 0 && r.node_length == r.flat_end - r.flat_start;
        self.runs.iter().filter(|r| r.flat_start >= start && r.flat_end <= end).filter(text).cloned().collect()
    }

    /// True when the object at `path` is read as part of this text.
    pub fn holds(&self, path: &str) -> bool {
        self.objects.iter().any(|(p, _)| &**p == path)
    }

    /// Add `text`, which stands for `node_length` characters of the object
    /// at `path` from `node_start` on (`None`: one for each of its own).
    pub fn append(&mut self, text: &str, path: &Arc<str>, node_start: i32, node_length: Option<i32>) {
        if text.is_empty() {
            return;
        }
        let node_length = node_length.unwrap_or_else(|| i32::try_from(text.chars().count()).unwrap_or(i32::MAX));
        if node_length > 0 {
            if let Some((owed_path, end)) = self.owed.take() {
                if !self.at_line_start() {
                    self.append("\n", &owed_path, end, Some(0));
                }
            }
        }
        let start = self.len();
        self.chars.extend(text.chars());
        self.runs.push(Run { flat_start: start, flat_end: self.len(), path: path.clone(), node_start, node_length });
    }

    /// The text of the object at `path` is `text` now, and nothing else of
    /// the editor changed: as if all of it were read again. False where it
    /// has to be: something stands inside the object, or it came to be empty
    /// or to end with a line break, or no longer is, which changes what is
    /// put between it and the next.
    pub fn replace(&mut self, path: &str, text: &str) -> bool {
        if !self.leaves.contains(path) || text.is_empty() || text.contains(OBJECT_CHAR) {
            return false;
        }
        let Some(at) = self.runs.iter().position(|r| &*r.path == path && r.node_length > 0) else { return false };
        let place = self.runs[at].flat_start as usize..self.runs[at].flat_end as usize;
        if (self.chars[place.clone()].last() == Some(&'\n')) != text.ends_with('\n') {
            return false;
        }
        let before = self.runs[at].node_length;
        self.chars.splice(place, text.chars());
        let length = i32::try_from(text.chars().count()).unwrap_or(i32::MAX);
        let more = length - before;
        self.runs[at].node_length = length;
        self.runs[at].flat_end += more;
        for run in &mut self.runs[at + 1..] {
            run.flat_start += more;
            run.flat_end += more;
            // The line break after it stands for its end.
            if &*run.path == path {
                run.node_start += more;
            }
        }
        if let Some((_, end)) = self.owed.as_mut().filter(|(owed, _)| &**owed == path) {
            *end += more;
        }
        true
    }

    /// A paragraph ended: a line break comes before whatever follows it.
    pub fn owe_break(&mut self, path: &Arc<str>, end: i32) {
        self.owed = Some((path.clone(), end));
    }

    /// The text `start..end`, within the text.
    pub fn range(&self, start: i32, end: i32) -> String {
        let to = |i: i32| usize::try_from(i.max(0)).unwrap_or(0).min(self.chars.len());
        let (start, end) = (to(start), to(end));
        self.chars[start..end.max(start)].iter().collect()
    }

    /// The pictures in `start..end`: each is one character of its object,
    /// and its name is longer.
    pub fn wholes(&self, start: i32, end: i32) -> Vec<(i32, i32)> {
        let one = |r: &&Run| r.node_length == 1 && r.flat_end - r.flat_start > 1 && r.flat_start >= start && r.flat_end <= end;
        self.runs.iter().filter(one).map(|r| (r.flat_start, r.flat_end)).collect()
    }

    /// Where `node_offset` of the object at `path` is in the whole text.
    pub fn offset_of(&self, path: &str, node_offset: i32) -> Option<i32> {
        let mut ending = None;
        for run in self.runs.iter().filter(|r| &*r.path == path && r.node_length > 0) {
            if run.node_start <= node_offset && node_offset < run.node_start + run.node_length {
                if run.node_length == run.flat_end - run.flat_start {
                    return Some(run.flat_start + node_offset - run.node_start);
                }
                return Some(run.flat_start);
            }
            if node_offset == run.node_start + run.node_length {
                ending = Some(run.flat_end);
            }
        }
        ending
    }

    /// The object and its own offset for the character at `flat`, or for
    /// the end of the text. `None` when nothing was read.
    pub fn locate(&self, flat: i32) -> Option<(Arc<str>, i32)> {
        match self.runs.iter().find(|r| r.flat_start <= flat && flat < r.flat_end) {
            Some(run) => Some((run.path.clone(), run.node_offset(flat))),
            None => self.runs.last().map(|last| (last.path.clone(), last.node_offset(last.flat_end))),
        }
    }

    /// The line `offset` is on, with the line break that ends it: what NVDA's
    /// `findStartOfLine` and `findEndOfLine` find. An offset past the end is
    /// on the last line.
    pub fn line_at(&self, offset: i32) -> (i32, i32) {
        let n = self.chars.len();
        if n == 0 {
            return (0, 0);
        }
        let at = usize::try_from(offset.max(0)).unwrap_or(0).min(n - 1);
        let start = self.chars[..at].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
        let end = if self.chars[at] == '\n' { at + 1 } else { self.chars[at..].iter().position(|c| *c == '\n').map_or(n, |i| at + i + 1) };
        let int = |i: usize| i32::try_from(i).unwrap_or(i32::MAX);
        (int(start), int(end))
    }
}

/// Two characters that read the same: a page that turns a space into a
/// space that does not break, as editors do at the end of a line, has not
/// changed what was typed.
fn same(a: char, b: char) -> bool {
    a == b || (matches!(a, ' ' | '\u{a0}') && matches!(b, ' ' | '\u{a0}'))
}

/// What changed from `old` to `new`, as (where, how many characters went,
/// how many came). An editor that writes a paragraph anew for a key reports
/// the whole paragraph going and coming back; this is the part that differs.
/// Where several places give the same text (a letter typed next to the same
/// letter), the one that ends at `caret` is taken, which is where the key was.
pub(crate) fn changed(old: &[char], new: &[char], caret: Option<i32>) -> Option<(i32, i32, i32)> {
    let mut p = 0;
    while p < old.len() && p < new.len() && same(old[p], new[p]) {
        p += 1;
    }
    let mut s = 0;
    while s < old.len() - p && s < new.len() - p && same(old[old.len() - 1 - s], new[new.len() - 1 - s]) {
        s += 1;
    }
    let (removed, inserted) = (old.len() - p - s, new.len() - p - s);
    if removed == 0 && inserted == 0 {
        return None;
    }
    if let Some(caret) = caret.and_then(|c| usize::try_from(c).ok()) {
        let target = caret.saturating_sub(inserted);
        while p > target && (removed == 0 || same(old[p - 1], old[p - 1 + removed])) && (inserted == 0 || same(new[p - 1], new[p - 1 + inserted])) {
            p -= 1;
        }
    }
    let int = |i: usize| i32::try_from(i).unwrap_or(i32::MAX);
    Some((int(p), int(removed), int(inserted)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    /// Two paragraphs, the second with a picture between two runs of text:
    /// the editor's own text is "\u{fffc}\u{fffc}".
    fn two_paragraphs() -> EditorText {
        let (root, first, second): (Arc<str>, Arc<str>, Arc<str>) = ("/root".into(), "/p1".into(), "/p2".into());
        let mut t = EditorText { objects: vec![(root, 0), (first.clone(), 1), (second.clone(), 1)], ..EditorText::default() };
        t.append("hello", &first, 0, None);
        t.owe_break(&first, 5);
        t.append("ab", &second, 0, None);
        t.append("smile", &second, 2, Some(1));
        t.append("cd", &second, 3, None);
        t
    }

    #[test]
    fn paragraphs_are_read_with_a_line_break_between_them() {
        let t = two_paragraphs();
        assert_eq!(t.range(0, t.len()), "hello\nabsmilecd");
        assert_eq!(t.line_at(2), (0, 6));
        assert_eq!(t.line_at(5), (0, 6), "the line break ends the line it is on");
        assert_eq!(t.line_at(6), (6, 15));
        assert_eq!(t.line_at(99), (6, 15), "past the end is the last line");
        assert_eq!(EditorText::default().line_at(0), (0, 0));
    }

    #[test]
    fn offsets_of_the_objects_and_of_the_whole_text_are_each_others() {
        let t = two_paragraphs();
        assert_eq!(t.offset_of("/p1", 3), Some(3));
        assert_eq!(t.offset_of("/p1", 5), Some(5), "the end of a paragraph is before its line break");
        assert_eq!(t.offset_of("/p2", 0), Some(6));
        assert_eq!(t.offset_of("/p2", 2), Some(8), "a picture is one character of its paragraph");
        assert_eq!(t.offset_of("/p2", 3), Some(13));
        assert_eq!(t.offset_of("/p2", 5), Some(15));
        assert_eq!(t.offset_of("/root", 0), None, "the editor's placeholders are no text of its own");
        assert_eq!(t.locate(3), Some(("/p1".into(), 3)));
        assert_eq!(t.locate(5), Some(("/p1".into(), 5)), "the line break stands for the end of its paragraph");
        assert_eq!(t.locate(10), Some(("/p2".into(), 2)), "any letter of a picture's name is the picture");
        assert_eq!(t.locate(15), Some(("/p2".into(), 5)), "the end of the text");
        assert!(t.holds("/p2") && !t.holds("/p3"));
        assert_eq!(t.wholes(0, t.len()), vec![(8, 13)], "the picture's name is one character");
        assert_eq!(t.wholes(0, 10), Vec::<(i32, i32)>::new());
    }

    /// Paragraphs of the texts given, one of them with bold text in it.
    fn paragraphs(texts: &[&str]) -> EditorText {
        let mut t = EditorText { objects: vec![("/root".into(), 0)], ..EditorText::default() };
        for (i, text) in texts.iter().enumerate() {
            let path: Arc<str> = format!("/p{i}").into();
            if !t.at_line_start() {
                t.append("\n", &"/root".into(), i as i32, Some(0));
            }
            t.objects.push((path.clone(), 1));
            if let Some((plain, bold)) = text.split_once('*') {
                let inner: Arc<str> = format!("/b{i}").into();
                t.append(plain, &path, 0, None);
                t.objects.push((inner.clone(), 2));
                t.leaves.insert(inner.clone());
                t.append(bold, &inner, 0, None);
                t.owe_break(&path, plain.chars().count() as i32 + 1);
            } else {
                t.leaves.insert(path.clone());
                t.append(text, &path, 0, None);
                t.owe_break(&path, text.chars().count() as i32);
            }
        }
        t
    }

    #[test]
    fn an_object_read_again_alone_gives_the_text_all_of_it_would() {
        let before = ["one", "çay *sıcak", "three", "four"];
        for (path, at, now) in [("/p0", 0, "on"), ("/p0", 0, "one more"), ("/b1", 1, "çay *s"), ("/p2", 2, "t"), ("/p3", 3, "fo ur")] {
            let mut t = paragraphs(&before);
            let mut after = before;
            after[at] = now;
            assert!(t.replace(path, now.split_once('*').map_or(now, |(_, bold)| bold)), "{path}");
            assert_eq!(t, paragraphs(&after), "{path}: {now}");
        }
        // Two after each other.
        let mut t = paragraphs(&before);
        assert!(t.replace("/p3", "x") && t.replace("/p0", "longer than it was"));
        assert_eq!(t, paragraphs(&["longer than it was", before[1], before[2], "x"]));
    }

    #[test]
    fn an_object_whose_change_may_be_more_than_its_text_is_not_read_alone() {
        let before = paragraphs(&["one", "two *three", "four\n"]);
        for (path, now) in [("/p0", ""), ("/p0", "\n"), ("/p0", "a\u{fffc}"), ("/p1", "two"), ("/p2", "four"), ("/root", "x"), ("/none", "x")] {
            let mut t = before.clone();
            assert!(!t.replace(path, now), "{path} {now:?}");
            assert_eq!(t, before, "left as it was");
        }
    }

    #[test]
    fn a_paragraph_written_anew_changes_only_where_it_differs() {
        assert_eq!(changed(&chars("helo"), &chars("hello"), Some(4)), Some((3, 0, 1)), "typed after the first l");
        assert_eq!(changed(&chars("helo"), &chars("hello"), Some(3)), Some((2, 0, 1)), "typed before it");
        assert_eq!(changed(&chars("hello"), &chars("helo"), Some(2)), Some((2, 1, 0)), "deleted where the caret is");
        assert_eq!(changed(&chars("hello"), &chars("helo"), None), Some((3, 1, 0)));
        assert_eq!(changed(&chars("hello\n\n"), &chars("hello\nx"), Some(7)), Some((6, 1, 1)));
        assert_eq!(changed(&chars("ab"), &chars("ab"), Some(1)), None);
        assert_eq!(changed(&chars("a\u{a0}"), &chars("a b"), Some(3)), Some((2, 0, 1)), "a space that does not break is still a space");
        assert_eq!(changed(&chars(""), &chars("x"), Some(1)), Some((0, 0, 1)));
        assert_eq!(changed(&chars("x"), &chars(""), Some(0)), Some((0, 1, 0)));
        assert_eq!(changed(&chars("aaa"), &chars("a"), Some(0)), Some((0, 2, 0)));
    }
}
