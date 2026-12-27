//! What the Auri Cursor says: the line, the word, the character and the
//! object it is on.
//!
//! An empty line or word is "blank", one of spaces only "white space" (as
//! Orca's flat review says them). A character is said by its name. Pressing
//! the key of the current line or word twice spells it, three times spells
//! it with a word for each letter; for the current character, twice gives
//! that word and three times its value in decimal and hexadecimal, as NVDA
//! gives them.

use super::*;

/// The unit a review command presents.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unit {
    Line,
    Word,
}

impl<P: Provider> Core<P> {
    /// Auri+B: everything the window focus is in shows, line by line, as
    /// flat review sees it (NVDA's `script_speakForeground`, which reads all
    /// the controls of the foreground window). Any key stops it, as any key
    /// stops speech. Flat review itself is not moved.
    pub(in crate::core) async fn read_foreground(&mut self, at: Instant) {
        let window = match self.tracker.chain.last().cloned() {
            Some(window) => Some(window),
            None => match self.provider.active_window().await {
                Ok(window) => window,
                Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
                Err(_) => None,
            },
        };
        let Some(window) = window else { return self.say_result(&self.msg(Message::NothingToReview), Some(at)) };
        let wording = super::build::Wording { lexicon: &self.lexicon, settings: &self.cfg.settings };
        let picture = match super::build::build(&*self.provider, &window, &wording).await {
            Ok(picture) => picture,
            Err(AxError::Unresponsive) => return self.say_result(&self.msg(Message::ApplicationNotResponding), Some(at)),
            Err(_) => return self.say_result(&self.msg(Message::NothingToReview), Some(at)),
        };
        let lines: Vec<String> = picture.lines.iter().map(|line| line.text()).filter(|text| !text.trim().is_empty()).collect();
        if lines.is_empty() {
            return self.say_result(&self.msg(Message::NothingToReview), Some(at));
        }
        let keep = self.last_said.take();
        for (i, line) in lines.iter().enumerate() {
            // The first takes the place of what was being said; the others follow it.
            let priority = if i == 0 { Priority::Interrupt } else { Priority::Normal };
            self.say(Presentation::message(line.clone()), None, Some(at), None, priority, false);
        }
        self.last_said = keep;
    }

    /// Say something for a review command. What review had to tell first
    /// (that it was switched on, that the window is not whole) comes before it.
    pub(in crate::core) fn review_say(&mut self, text: String, at: Instant) {
        let text = match self.review.notice.take() {
            Some(notice) => format!("{}. {text}", notice.trim_end_matches('.')),
            None => text,
        };
        self.say_result(&text, Some(at));
    }

    /// A line or a word as it is said for the number of presses.
    fn unit_speech(&self, text: &str, repeat: u8, unit: Unit) -> String {
        let shown = text.trim_matches(['\n', '\r']);
        if shown.is_empty() {
            return self.msg(Message::Blank);
        }
        if shown.trim().is_empty() {
            return self.msg(Message::WhiteSpace);
        }
        let shown = shown.trim();
        let mut characters = shown.chars();
        match (repeat, characters.next(), characters.next()) {
            (0 | 1, Some(only), None) if unit == Unit::Word => self.char_name(only),
            (0 | 1, _, _) => shown.to_string(),
            (2, _, _) => self.spelled(shown),
            _ => self.spelled_in_words(shown),
        }
    }

    /// The line the Auri Cursor is on. Pressed once, it is read as a line:
    /// its indentation first, where it changed (NVDA's review reads it so).
    /// `repeat` 0: where review came by its find or a switch of its mode,
    /// which NVDA says without the indentation.
    pub(in crate::core) fn review_line(&mut self, repeat: u8, at: Instant) {
        let Some((model, place)) = self.reviewing() else { return };
        let (line, root) = (model.line_text(place), model.root.clone());
        let indent = if repeat == 1 { self.review_indent(&root, self.review.object.is_none(), &line) } else { Default::default() };
        let said = self.unit_speech(&line, repeat, Unit::Line);
        self.review_reads(Contents::Text(line));
        self.indent_tone(indent.tone, None, Some(at));
        if indent.words.is_empty() {
            return self.review_say(said, at);
        }
        // The indentation set apart by a pause, after what review had to tell first.
        let mut presentation = line_indent::indented(Vec::new(), indent.words, vec![said]);
        if let Some(notice) = self.review.notice.take() {
            presentation.fragments.insert(0, auri_rules::Fragment::Statement(notice));
        }
        self.say_presented_result(presentation, Some(at));
    }

    pub(in crate::core) fn review_word(&mut self, repeat: u8, at: Instant) {
        let Some((model, place)) = self.reviewing() else { return };
        let word = model.word_text(place);
        let said = self.unit_speech(&word, repeat, Unit::Word);
        self.review_reads(Contents::Text(word));
        self.review_say(said, at);
    }

    pub(in crate::core) fn review_character(&mut self, repeat: u8, at: Instant) {
        let Some((model, place)) = self.reviewing() else { return };
        let character = model.character(place);
        let said = match (character, repeat) {
            (Some(c), 3..) => self.character_value(c),
            (None | Some('\n' | '\r'), _) => self.msg(Message::Blank),
            (Some(c), 2) => self.spelled_in_words(&c.to_string()),
            (Some(c), _) => self.char_moved_onto(c),
        };
        self.review_reads(Contents::Text(character.map(String::from).unwrap_or_default()));
        self.review_say(said, at);
    }

    /// NVDA's value of a character: in decimal, then in hexadecimal, spelled.
    pub(in crate::core) fn character_value(&self, c: char) -> String {
        let code = c as u32;
        format!("{code}, {}", self.spelled(&format!("{code:#x}")))
    }

    /// An object as it is said when it is asked for (or, `Reason::Focus`,
    /// when it gets the focus), read fresh; `prefix` first.
    pub(in crate::core) async fn review_say_object(&mut self, node: NodeId, prefix: Option<String>, reason: Reason, at: Instant) {
        let said = match self.provider.snapshot(&node).await {
            Ok(subject) if !subject.is_unreadable() => {
                let details = self.provider.details(subject).await;
                render_speech(&present(&details, reason, &Context::default(), &self.cfg.settings), &self.lexicon)
            }
            Err(AxError::Unresponsive) => self.msg(Message::ApplicationNotResponding),
            // What cannot be read says nothing; what the Auri Cursor was told to say first still is.
            _ => match prefix {
                Some(prefix) => return self.review_say(prefix, at),
                None => return self.unread(Some(node)),
            },
        };
        let said = match prefix {
            Some(prefix) => format!("{prefix}. {said}"),
            None => said,
        };
        self.review_say(said, at);
    }
}
