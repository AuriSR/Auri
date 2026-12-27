//! Pictures of a text document of LibreOffice, and the places in it that
//! its own links lead to.
//!
//! A picture in the text is a character of a paragraph. One beside the text
//! is told of only while it is on the screen: it is looked for by bringing
//! the document on the screen, a view at a time, without moving the caret.

use super::nav::{Found, Search, What};
use super::*;
use auri_ax::{AxResult, Floating, MarkKind, Target};

/// How long looking for a picture, or for where a link leads, may take.
const LOOKED_FOR: Duration = Duration::from_secs(2);
/// Characters of a heading a link is compared with.
const MAX_TITLE: i32 = 1000;

/// A title as links and headings write it: the number it may start with
/// ("2.1", empty when it has none), and the rest, its words parted by one blank.
#[derive(Debug, PartialEq, Eq)]
struct Title {
    number: String,
    words: String,
}

fn title(text: &str) -> Title {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let unnumbered = words.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ')' | ' '));
    if unnumbered.is_empty() {
        return Title { number: String::new(), words };
    }
    let number = words[..words.len() - unnumbered.len()].trim_matches(|c: char| !c.is_ascii_digit()).to_string();
    Title { number, words: unnumbered.to_string() }
}

/// What a line of a table of contents calls its heading: without the page after it.
fn without_page(text: &str) -> &str {
    match text.rsplit_once('\t') {
        Some((before, page)) if page.trim().chars().all(char::is_alphanumeric) => before,
        _ => text,
    }
}

/// The pictures that stand at `paragraph`.
fn beside<'a>(pictures: &'a [Floating], paragraph: &NodeId) -> Vec<&'a Floating> {
    pictures.iter().filter(|p| p.paragraph == *paragraph).collect()
}

fn picture(of: &Floating, which: usize) -> Search {
    Search::Found(Found { node: of.paragraph.clone(), start: 0, end: 0, text: of.name.clone(), what: What::Picture(which) })
}

fn object(node: &NodeId, mark: &auri_ax::TextMark) -> Search {
    Search::Found(Found { node: node.clone(), start: mark.start, end: mark.end, text: String::new(), what: What::Mark(MarkKind::Object) })
}

impl<P: Provider> Core<P> {
    /// The next (or previous) picture from the caret on, those beside a
    /// paragraph before those in its text; and whether the document was
    /// scrolled to find it.
    pub(super) async fn next_picture(&self, from: &(NodeId, i32), forward: bool) -> (AxResult<Search>, bool) {
        let mut scrolled = false;
        let found = self.look_for_picture(from, forward, &mut scrolled).await;
        (found, scrolled)
    }

    async fn look_for_picture(&self, from: &(NodeId, i32), forward: bool, scrolled: &mut bool) -> AxResult<Search> {
        let (paragraph, caret) = from;
        let Some(document) = self.office_text_here().cloned() else { return Ok(Search::Nothing) };
        let (own, pictures) = tokio::join!(self.provider.text_marks(paragraph, Target::Graphic), self.provider.floating_pictures(&document));
        let (own, mut pictures) = (own?, pictures?);
        // The one of this paragraph's pictures the caret was sent to: they
        // stand at its start. Moved on since, the caret is where it is.
        let sent_to = self.office.nav.picture_at(paragraph).filter(|_| *caret == 0);
        let here = beside(&pictures, paragraph);
        let near = match (forward, sent_to) {
            (true, Some(which)) => here.get(which + 1).map(|p| picture(p, which + 1)).or_else(|| own.first().map(|m| object(paragraph, m))),
            (true, None) => {
                let first = here.first().filter(|_| *caret == 0).map(|p| picture(p, 0));
                first.or_else(|| own.iter().find(|m| m.start > *caret).map(|m| object(paragraph, m)))
            }
            (false, Some(which)) => which.checked_sub(1).and_then(|before| Some(picture(here.get(before)?, before))),
            (false, None) => own
                .iter()
                .rfind(|m| m.end <= *caret)
                .map(|m| object(paragraph, m))
                .or_else(|| here.last().filter(|_| *caret > 0).map(|p| picture(p, here.len() - 1))),
        };
        if let Some(near) = near {
            return Ok(near);
        }
        let deadline = Tick::now() + LOOKED_FOR;
        let (mut last, mut seen) = (paragraph.clone(), here.len());
        loop {
            let Some(node) = self.provider.paragraphs_from(&last, forward, 1).await?.pop() else { return Ok(Search::Nothing) };
            if self.provider.show_paragraph(&node).await? {
                *scrolled = true;
                pictures = self.provider.floating_pictures(&document).await?;
                // One of the paragraph just left that was below the view.
                if let Some(late) = beside(&pictures, &last).get(seen).filter(|_| forward) {
                    return Ok(picture(late, seen));
                }
            }
            let (here, marks) = (beside(&pictures, &node), self.provider.text_marks(&node, Target::Graphic).await.unwrap_or_default());
            let found = if forward {
                here.first().map(|p| picture(p, 0)).or_else(|| marks.first().map(|m| object(&node, m)))
            } else {
                marks.last().map(|m| object(&node, m)).or_else(|| here.last().map(|p| picture(p, here.len() - 1)))
            };
            if let Some(found) = found {
                return Ok(found);
            }
            seen = here.len();
            last = node;
            if Tick::now() >= deadline {
                return Ok(Search::Stopped(last));
            }
        }
    }

    /// Follow a link to a place in its document: a heading or a table by
    /// its name, and a mark (a line of a table of contents) by the heading
    /// that is called as the link is: the one with its number too, where
    /// several are called the same. False when no such place is found.
    pub(super) async fn go_inside_office(&mut self, name: &str, kind: &str, link: &str, at: Instant) -> AxResult<bool> {
        let Some((from, _)) = self.office_caret() else { return Ok(false) };
        let name = name.replace("%20", " ");
        let target = if kind == "table" { Target::Table } else { Target::Heading(None) };
        let wanted: Vec<Title> = match kind {
            "outline" => vec![title(&name), title(without_page(link))],
            _ => vec![title(without_page(link))],
        };
        // Called the same, with another number or none.
        let mut alike: Option<Found> = None;
        // Most lead on from where they are; those back up are looked for next.
        for forward in [true, false] {
            let deadline = Tick::now() + LOOKED_FOR;
            let mut last = from.clone();
            while Tick::now() < deadline {
                let some = self.marked_from(&last, forward, target).await?;
                let Some((reached, _)) = some.last() else { break };
                last = reached.clone();
                for (node, marks) in some {
                    let Some(mark) = marks.into_iter().next() else { continue };
                    let (there, exactly) = match &mark.kind {
                        MarkKind::Table(tables) => match tables.first() {
                            Some(table) => {
                                let called = self.provider.snapshot(table).await.map(|s| s.name).unwrap_or_default();
                                // Its name goes on with the number of the page its part is on.
                                (called.strip_prefix(name.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('-')), true)
                            }
                            None => (false, true),
                        },
                        _ => {
                            let text = self.provider.text_range(&node, 0, mark.end.min(MAX_TITLE)).await.unwrap_or_default();
                            let text = title(&text);
                            let there = !text.words.is_empty() && wanted.iter().any(|w| w.words == text.words);
                            (there, wanted.contains(&text))
                        }
                    };
                    let found = || Found { node, start: 0, end: 0, text: String::new(), what: What::Mark(mark.kind) };
                    if there && exactly {
                        self.land_in_office(found(), at).await;
                        return Ok(true);
                    }
                    if there && alike.is_none() {
                        alike = Some(found());
                    }
                }
            }
        }
        let Some(found) = alike else { return Ok(false) };
        self.land_in_office(found, at).await;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_the_same_with_and_without_its_number_and_its_page() {
        let of = |number: &str, words: &str| Title { number: number.into(), words: words.into() };
        assert_eq!(title("2.1 The  first\u{a0}steps"), of("2.1", "The first steps"));
        assert_eq!(title("2.1.The first steps"), of("2.1", "The first steps"), "as LibreOffice writes it in a link");
        assert_eq!(title(without_page("2.1 The first steps\t14")), of("2.1", "The first steps"));
        assert_eq!(title("1984"), of("", "1984"));
        assert_eq!(without_page("Tabs\tin the text"), "Tabs\tin the text");
    }
}
