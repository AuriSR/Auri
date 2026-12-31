//! Going to an item of a list by its first letters.
//!
//! A letter typed goes to the next item that begins with it, and the same
//! letter again to the one after that. Letters typed quickly one after the
//! other are the beginning of one name. That is how lists of Windows work;
//! those of GTK 3 do not (see `letters.rs` of the bus's provider), so the
//! keys that type are Auri's while the focus is in one, and Auri looks for the
//! item and moves the focus to it. The application's report of its focus then
//! says the item, as after an arrow key; of an application that reports nothing
//! (`Went::Untold`), Auri reads the item at once.
//!
//! The focus Auri knows of follows the one it moved only when the application
//! has told of it, and a quick letter comes before that. `here` is where the
//! keyboard went, and counts as long as Auri's own focus is on one of the items
//! the search came from (`passed`).

use super::*;
use auri_ax::{ItemList, Went};

/// A letter within this time of the last one adds to the beginning of the name.
const TOGETHER: Duration = Duration::from_secs(1);
/// What the items say is kept this long: the same few letters are often typed several times.
const KEPT: Duration = Duration::from_secs(5);
/// Items looked at for one letter at most, and how long that may take.
const MOST_ITEMS: i32 = 20_000;
const MOST_TIME: Duration = Duration::from_secs(3);
/// Items asked for their text at once: few at first, since the item is often near, then more each time.
const FIRST_BLOCK: usize = 16;
const LARGEST_BLOCK: usize = 512;

#[derive(Default)]
pub(super) struct ByLetter {
    /// The list the letters were typed in, and the column that was searched.
    list: Option<(NodeId, Option<i32>)>,
    /// The letters typed so far, made comparable.
    beginning: String,
    /// When the last one was typed.
    typed: Option<Instant>,
    /// The item the keyboard was moved to, and those the search was on before.
    here: Option<i32>,
    passed: Vec<Option<i32>>,
    /// What the items say, of a list of `count` items, as it was read at `read`.
    texts: HashMap<i32, String>,
    count: i32,
    read: Option<Tick>,
    /// This list takes no focus from Auri: its letters are its own as long as the focus is on this item.
    left_alone: Option<NodeId>,
}

/// What came of a letter.
#[derive(Debug, PartialEq, Eq)]
enum Letter {
    /// The focus is on its item, or stays where it was.
    Done,
    /// The focus is on this item, and the application says nothing of it.
    Untold(NodeId),
    /// The keyboard is somewhere else by now.
    Elsewhere,
    /// Auri cannot move in this list.
    NotHere,
}

/// Text as it is compared: neither capitals nor the dots of a Turkish I tell letters apart.
pub(super) fn comparable(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).filter(|c| *c != '\u{307}').map(|c| if c == 'ı' { 'i' } else { c }).collect()
}

/// What an item must begin with: the letter alone when one letter was typed again and again.
fn sought(beginning: &str) -> &str {
    let mut letters = beginning.chars();
    match letters.next() {
        Some(first) if letters.all(|c| c == first) => &beginning[..first.len_utf8()],
        _ => beginning,
    }
}

/// Where the search starts, from the item the keyboard is on: at that item while a longer beginning is typed, which it
/// may still have, and otherwise after it.
fn search_from(beginning: &str, here: Option<i32>) -> i32 {
    match here {
        Some(here) if sought(beginning).chars().count() > 1 => here,
        Some(here) => here + 1,
        None => 0,
    }
}

impl ByLetter {
    fn start_again(&mut self) {
        self.beginning.clear();
        self.here = None;
        self.passed.clear();
    }

    /// A letter typed at `at` in `list`: what is searched for from now on, and the item the keyboard is on.
    fn typed(&mut self, list: &ItemList, character: char, at: Instant) -> Option<i32> {
        let went = self.went_to(list, at);
        let place = went.or(list.at);
        if went.is_none() {
            self.start_again();
        }
        let column = list.column.map(|(column, _)| column);
        let same_list = self.list.as_ref().is_some_and(|(node, of)| *node == list.list && *of == column);
        if !same_list || self.count != list.count || self.read.is_none_or(|read| read.elapsed() > KEPT) {
            self.texts.clear();
            // Counted from here and not from the last letter: someone who goes on typing would keep old names for good.
            self.read = Some(Tick::now());
        }
        self.list = Some((list.list.clone(), column));
        self.count = list.count;
        self.beginning.push_str(&comparable(&character.to_string()));
        self.typed = Some(at);
        place
    }

    /// The item the last letter went to, while a letter typed at `at` goes on from it. The focus Auri knows of may not
    /// have followed yet; anywhere but on the way there, something else moved it.
    fn went_to(&self, list: &ItemList, at: Instant) -> Option<i32> {
        let column = list.column.map(|(column, _)| column);
        let same_list = self.list.as_ref().is_some_and(|(node, of)| *node == list.list && *of == column);
        let quickly = self.typed.is_some_and(|typed| at.saturating_duration_since(typed) <= TOGETHER);
        self.here.filter(|here| same_list && quickly && (list.at == Some(*here) || self.passed.contains(&list.at)))
    }
}

impl<P: Provider> Core<P> {
    /// The item with the focus, or the list itself, whose letters are Auri's.
    fn item_by_letter(&self) -> Option<&NodeId> {
        let item = self.tracker.presented.as_ref().filter(|s| s.searched_by_letter)?.node.as_ref()?;
        let here = self.cfg.first_letter && self.tracker.focus.as_ref() == Some(item);
        (here && self.by_letter.left_alone.as_ref() != Some(item)).then_some(item)
    }

    /// The group of the keys that type, while the focus is in such a list.
    pub(super) fn first_letter_layer(&self) -> u32 {
        if self.item_by_letter().is_some() {
            browse::layers::FIRST_LETTER
        } else {
            0
        }
    }

    /// A key that types was pressed while the focus was in such a list. False when it is in none.
    pub(super) async fn first_letter(&mut self, character: char, at: Instant) -> bool {
        let Some(item) = self.item_by_letter().cloned() else { return false };
        let came = match tokio::time::timeout(MOST_TIME, self.go_by_letter(&item, character, at)).await {
            Ok(came) => came,
            Err(_) => {
                self.by_letter.beginning.clear();
                self.skip("the items of the list took too long to read", Some(item.clone()));
                Letter::Done
            }
        };
        tracing::debug!(?came, "a letter typed in a list");
        match came {
            Letter::Done => {}
            Letter::Untold(item) => self.on_focus(item, at, true).await,
            Letter::Elsewhere => {
                self.by_letter.start_again();
                self.pass_key(at);
            }
            Letter::NotHere => {
                self.by_letter = ByLetter { left_alone: Some(item), ..ByLetter::default() };
                self.apply_layers();
                self.pass_key(at);
            }
        }
        true
    }

    async fn go_by_letter(&mut self, item: &NodeId, character: char, at: Instant) -> Letter {
        let list = match self.provider.item_list(item).await {
            Ok(Some(list)) => list,
            Ok(None) => return Letter::NotHere,
            Err(error) => {
                tracing::debug!(%error, "the list a letter was typed in could not be read");
                return Letter::Elsewhere;
            }
        };
        // Tab and a letter right after it: the letter is for what has the keyboard now.
        let keyboard = self.by_letter.went_to(&list, at).or(list.at);
        if !self.provider.item_has_keyboard(&list, keyboard).await.unwrap_or(false) {
            return Letter::Elsewhere;
        }
        let place = self.by_letter.typed(&list, character, at);
        while let Some(found) = self.next_by_letter(&list, place).await {
            if Some(found) == place {
                self.by_letter.here = Some(found);
                return Letter::Done;
            }
            let from = ItemList { at: place, ..list.clone() };
            match self.provider.go_to_item(&from, found).await {
                Ok(went @ (Went::There | Went::Untold(_))) => {
                    self.by_letter.passed.push(list.at);
                    self.by_letter.passed.push(place);
                    self.by_letter.here = Some(found);
                    return if let Went::Untold(item) = went { Letter::Untold(item) } else { Letter::Done };
                }
                // A row that is there for the application only (its filter hides it), or is gone: the next one.
                Ok(Went::Nowhere) | Err(AxError::Gone) => {
                    self.by_letter.texts.insert(found, String::new());
                }
                Err(error) => {
                    tracing::debug!(%error, "an item of a list took no focus");
                    return Letter::NotHere;
                }
            }
        }
        // The next letter begins another name, from the same item.
        self.by_letter.beginning.clear();
        self.skip("no item begins with what was typed", Some(list.list));
        Letter::Done
    }

    /// The first item that begins with what was typed, from the one the keyboard is on and around to it again.
    async fn next_by_letter(&mut self, list: &ItemList, here: Option<i32>) -> Option<i32> {
        let count = list.count;
        let beginning = sought(&self.by_letter.beginning).to_string();
        let start = search_from(&self.by_letter.beginning, here);
        let mut block = FIRST_BLOCK;
        for offset in 0..count.min(MOST_ITEMS) {
            let place = (start + offset).rem_euclid(count);
            if !self.by_letter.texts.contains_key(&place) {
                let ahead = (offset..count).take(block).map(|offset| (start + offset).rem_euclid(count));
                let places: Vec<i32> = ahead.filter(|place| !self.by_letter.texts.contains_key(place)).collect();
                let texts = self.provider.item_texts(list, &places).await;
                self.by_letter.texts.extend(places.into_iter().zip(texts).filter_map(|(place, text)| Some((place, comparable(&text?)))));
                block = (block * 2).min(LARGEST_BLOCK);
            }
            // One that did not answer may be the one: it is not passed over.
            if self.by_letter.texts.get(&place)?.starts_with(&beginning) {
                return Some(place);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capitals_and_the_dot_of_an_i_tell_no_letters_apart() {
        for text in ["Istanbul", "İstanbul", "istanbul", "ıstanbul"] {
            assert_eq!(comparable(text), "istanbul");
        }
        assert_eq!(comparable("Über"), "über");
    }

    #[test]
    fn one_letter_again_and_again_goes_from_item_to_item() {
        assert_eq!((sought("d"), sought("ddd"), sought("do")), ("d", "d", "do"));
        assert_eq!(search_from("d", Some(4)), 5);
        assert_eq!(search_from("dd", Some(4)), 5);
        assert_eq!(search_from("do", Some(4)), 4, "the item may begin with both letters");
        assert_eq!(search_from("d", None), 0);
    }
}
