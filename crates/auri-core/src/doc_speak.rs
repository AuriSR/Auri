//! What is said of a piece of a document where the reading comes to it: a
//! line, a sentence or all of it, with the links and controls in it where
//! they stand, and what the piece is.
//!
//! While the reading moves through the document, what a link, a heading or
//! a control is comes before its text, for a link its states before its
//! role: "link, Home", "visited, link, Docs", "heading level 2, Modes".
//! Sent to an element, its text comes first: "Home, link". That is the
//! established Windows screen reader's order (its speech puts the content
//! first only for focus and quick navigation); its name, when it is not
//! its text, comes before its role in both.

use super::*;
use auri_rules::Fragment;
use auri_text::layout::word_around;
use auri_text::Range;

/// A part of a line: text, or a link or control.
enum Part {
    Text(Words),
    /// An object in the line, what was typed into it when that is said after it, and
    /// the language it is in when that is not the language of the line.
    Object(Box<Snapshot>, Option<String>, Option<Arc<str>>),
    /// What is said where an object of the line ends: "out of highlighted".
    Left(String),
    /// Where text the page marks starts: inserted, deleted, highlighted.
    Marked(Role),
    /// Where a heading or a container in the line starts: what it is.
    Entered(Vec<Fragment>),
    /// A formula, as it is said.
    Formula(Vec<Fragment>),
}

/// An object that stands in a line, as it is said there: a control read by
/// itself is called what it is called, with what it holds; what it shows in
/// the line (`shown`) is what was typed into it, or chosen in it, and is
/// given beside it when it does not say it already. Anything else is called
/// what it shows.
pub(in crate::core) fn object_in_line(piece: &Loaded, inside: &Inline, shown: String) -> (Snapshot, Option<String>) {
    match piece.controls.iter().find(|(node, _)| *node == inside.node) {
        // Read by itself: called what it is called, with what it
        // holds. What it shows in the line is what was typed into
        // it, or chosen in it, and is said after it when it is not
        // said already.
        // A list is what it is called, if anything, and then the item chosen in it.
        Some((_, read)) if read.role() == Role::List => {
            let chosen = Some(shown).filter(|t| !t.is_empty() && *t != read.name.trim());
            (Snapshot { states: inside.states, ..read.clone() }, chosen)
        }
        Some((_, read)) => {
            let name = Some(read.name.trim()).filter(|n| !n.is_empty()).map_or_else(|| shown.clone(), str::to_string);
            let typed = Some(shown).filter(|t| holds_typed_text(read) && !t.is_empty() && *t != name && may_be_said(read, t));
            (Snapshot { name, states: inside.states, ..read.clone() }, typed)
        }
        None => (
            Snapshot {
                node: Some(inside.node.clone()),
                role: Some(inside.role),
                name: shown,
                states: inside.states,
                level: inside.level,
                current: inside.current,
                details: inside.details,
                description: inside.description.clone().unwrap_or_default(),
                description_for_hearing: inside.description.is_some(),
                ..Default::default()
            },
            None,
        ),
    }
}

impl<P: Provider> Core<P> {
    /// The role, level and states of an object, without its name: what
    /// is said with its text.
    fn what_it_is(&self, subject: &Snapshot) -> Vec<Fragment> {
        // Without its description either, which would be taken for the name it has not.
        let unnamed = Snapshot { name: String::new(), description: String::new(), ..subject.clone() };
        let said = present(&unnamed, Reason::Query, &Context::default(), &self.cfg.settings);
        let mut said: Vec<Fragment> = said.fragments.into_iter().filter(|f| !matches!(f, Fragment::Name(_) | Fragment::Unlabeled)).collect();
        // Of the descriptions only one the page wrote to be heard (NVDA's aria-description): a
        // title, or what a field is described by, would be said all the time.
        let description = subject.description.trim();
        if subject.description_for_hearing && self.cfg.settings.description && !description.is_empty() && description != subject.name.trim() {
            said.push(Fragment::Description(description.to_string()));
        }
        said
    }

    /// The same in the order it is said before the text: role and states
    /// (for a link the states first), the value, the level, and the rest.
    pub(in crate::core) fn what_it_is_first(&self, subject: &Snapshot) -> Vec<Fragment> {
        let (mut role, mut states, mut page, mut value, mut level, mut rest) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for fragment in self.what_it_is(subject) {
            match fragment {
                Fragment::Role(_) | Fragment::Landmark(_) | Fragment::RoleText(_) => role.push(fragment),
                Fragment::State(w) if w.of_the_page() => page.push(fragment),
                Fragment::State(_) => states.push(fragment),
                Fragment::Value(_) => value.push(fragment),
                Fragment::Level(_) => level.push(fragment),
                _ => rest.push(fragment),
            }
        }
        let mut out = if subject.role() == Role::Link { [states, role, page].concat() } else { [role, states, page].concat() };
        out.extend(value.into_iter().chain(level).chain(rest));
        out
    }

    /// What is said for an object by its name. Moving, the name of a link,
    /// a button or a heading is its text and comes last; that of a field
    /// that holds a value (a combo box, a slider) is what it is called and
    /// comes first, as the name of a field to type into does.
    fn object_said(&self, object: &Snapshot, came: Came) -> Vec<Fragment> {
        if came == Came::Found {
            return present(object, Reason::Query, &Context::default(), &self.cfg.settings).fragments;
        }
        let name = object.name.trim();
        let called =
            matches!(object.role(), Role::ComboBox | Role::Slider | Role::SpinButton | Role::ProgressBar | Role::LevelBar | Role::List) || holds_typed_text(object);
        let mut said = Vec::new();
        if called && !name.is_empty() {
            said.push(Fragment::Name(name.to_string()));
        }
        said.extend(self.what_it_is_first(object));
        if !called && !name.is_empty() {
            said.push(Fragment::Message(name.to_string()));
        }
        said
    }

    /// The text of `range` with the links and controls in it said where
    /// they stand.
    pub(in crate::core) fn in_line(&self, piece: &Loaded, range: Range, came: Came) -> Vec<Fragment> {
        let words = |start: usize, end: usize, after_object: bool| piece.words(Range { start, end }, after_object);
        let mut parts = Vec::new();
        let mut at = range.start;
        let mut after_object = false;
        // Where highlights and containers end within what is said: "out of
        // highlighted" is said there, also at its very end, as NVDA says the
        // end of a container in a line (`speakExitForLine`, `end_relative`).
        let mut ends: Vec<(usize, String)> = Vec::new();
        let left_highlight = self.msg(Message::OutOf { kind: self.lexicon.role(Role::Mark) });
        // What stands in the line, in order; a container before what it holds.
        let mut here: Vec<(Range, Option<&Held>, Option<&Inline>)> = piece.held.iter().map(|held| (held.range, Some(held), None)).collect();
        let objects = piece.inline.iter().filter(|i| is_object_in_line(i.role));
        here.extend(objects.map(|i| (Range { start: i.start, end: i.end }, None, Some(i))));
        here.sort_by_key(|(place, ..)| place.start);
        for (place, held, inside) in here {
            // Not on this line, or inside one that was said already.
            if place.end <= at || place.start >= range.end {
                continue;
            }
            while let Some((end, left)) = ends.first().cloned().filter(|(e, _)| *e <= place.start) {
                ends.remove(0);
                // Never back over what was said already.
                if end >= at {
                    parts.push(Part::Text(words(at, end, after_object)));
                    parts.push(Part::Left(left));
                    // Right after an object, what follows is still after it.
                    (at, after_object) = (end, after_object && end == at);
                }
            }
            // Said where it starts, not again on a line that starts inside
            // it, and left where it ends.
            let mut ends_at = |end: usize, left: &str| {
                if end <= range.end {
                    // Of those that end at the same place, the one that started last is left first.
                    let first = ends.partition_point(|(e, _)| *e < end);
                    ends.insert(first, (end, left.to_string()));
                }
            };
            if let Some(held) = held {
                parts.push(Part::Text(words(at, place.start.max(at), after_object)));
                (at, after_object) = (place.start.max(at), after_object && place.start <= at);
                if place.start >= range.start {
                    parts.push(Part::Entered(vec![Fragment::Message(held.entered.clone())]));
                }
                if let Some(left) = &held.left {
                    ends_at(place.end, left);
                }
                continue;
            }
            let Some(inside) = inside else { continue };
            let (start, end) = (inside.start.max(at), inside.end.min(range.end));
            parts.push(Part::Text(words(at, start, after_object)));
            // Text the page marks is where it starts and ends in the line,
            // not an object: what it holds is read in it, links included.
            if is_marked_text(inside.role) {
                // A highlight is a container to NVDA: said where it starts, not
                // again on a line that starts inside it, and left where it
                // ends. Inserted and deleted text is a field of one line:
                // said on each line it is on, never left in a line.
                let highlight = inside.role == Role::Mark;
                if !highlight || inside.start >= range.start {
                    parts.push(Part::Marked(inside.role));
                }
                if highlight {
                    ends_at(inside.end, &left_highlight);
                }
                (at, after_object) = (start, false);
                continue;
            }
            // A heading in a line with other words is what it is on each
            // line it is on, and the links in it are said where they stand.
            if inside.role == Role::Heading {
                let heading = Snapshot { node: Some(inside.node.clone()), role: Some(inside.role), level: inside.level, states: inside.states, ..Default::default() };
                parts.push(Part::Entered(self.what_it_is_first(&heading)));
                (at, after_object) = (start, false);
                continue;
            }
            // Its words, in their language; what it is after them where the
            // user was sent to it, and never as it is read (NVDA).
            if let Some(words) = piece.formula_words_at(inside.start).filter(|_| inside.role == Role::Math) {
                let mut said = self.in_math_language(words.speech.clone(), &words.language, piece.language.as_deref());
                if came == Came::Found && inside.start == range.start {
                    said.push(Fragment::Role(Role::Math));
                }
                parts.push(Part::Formula(said));
                (at, after_object) = (end, true);
                continue;
            }
            let shown = piece.text(Range { start, end }).split_whitespace().collect::<Vec<_>>().join(" ");
            let object = object_in_line(piece, inside, shown);
            parts.push(Part::Object(Box::new(object.0), object.1, piece.foreign_in(start, end).cloned()));
            at = end;
            after_object = true;
        }
        for (end, left) in ends {
            if end >= at {
                parts.push(Part::Text(words(at, end, after_object)));
                parts.push(Part::Left(left));
                (at, after_object) = (end, after_object && end == at);
            }
        }
        parts.push(Part::Text(words(at, range.end, after_object)));
        let mut out = Vec::new();
        // The names of the objects said so far, and the text waiting to be
        // said: a control named by that text says it in its place.
        let mut names: Vec<String> = Vec::new();
        let mut text: Option<Words> = None;
        // The language of the piece again, after something that is in another.
        let own_language = || piece.language.as_deref().map(|l| Fragment::Language(Some(l.to_string())));
        for part in parts {
            match part {
                // A control named by the text beside it (a check box inside
                // its label) has said those words already.
                Part::Text(words) if !words.text.is_empty() && !names.contains(&words.text) => {
                    out.extend(text.replace(words).map(Words::into_fragment));
                }
                Part::Text(_) => {}
                // Where marked text starts: what it is, in Auri's words.
                Part::Marked(role) => {
                    out.extend(text.take().map(Words::into_fragment));
                    out.push(Fragment::Role(role));
                }
                Part::Formula(said) => {
                    out.extend(text.take().map(Words::into_fragment));
                    out.extend(said);
                }
                // Auri's own words, as those for what is left are.
                Part::Entered(said) => {
                    out.extend(text.take().map(Words::into_fragment));
                    out.push(Fragment::Language(None));
                    out.extend(said);
                    out.extend(own_language());
                }
                // Auri's own words, never in the language of the page.
                Part::Left(words) => {
                    out.extend(text.take().map(Words::into_fragment));
                    out.push(Fragment::Language(None));
                    out.push(Fragment::Message(words));
                    out.extend(own_language());
                }
                Part::Object(object, typed, language) => {
                    // The label before a control that is named by it is said once, with the control.
                    if text.as_ref().is_some_and(|t| t.text == object.name) {
                        text = None;
                    }
                    out.extend(text.take().map(Words::into_fragment));
                    out.extend(language.as_ref().map(|l| Fragment::Language(Some(l.to_string()))));
                    // What is wrong with what was entered comes after what was entered, as NVDA says it.
                    let (wrong, said): (Vec<Fragment>, Vec<Fragment>) =
                        self.object_said(&object, came).into_iter().partition(|f| matches!(f, Fragment::ErrorMessage(_)));
                    out.extend(said);
                    out.extend(typed.map(Fragment::Message));
                    out.extend(wrong);
                    if language.is_some() {
                        out.push(own_language().unwrap_or(Fragment::Language(None)));
                    }
                    names.push(object.name);
                }
            }
        }
        out.extend(text.map(Words::into_fragment));
        in_language(piece.language.as_deref(), out)
    }

    /// What is said for part of a piece: a line of it, a sentence, or all
    /// of it. `entering`: the reading comes to the piece from somewhere
    /// else, and is told what the piece is.
    pub(in crate::core) async fn presentation_of(&mut self, piece: &Loaded, range: Range, entering: bool, came: Came) -> Presentation {
        let subject = &piece.subject;
        let role = subject.role();
        if piece.opaque {
            return present(subject, Reason::Query, &Context::default(), &self.cfg.settings);
        }
        // What holds pieces is said by what it is. One that holds words of
        // its own is read as what it is where it is entered or found, as
        // NVDA says a container, then its words; its other lines by their
        // words alone.
        // The text of a list with nothing in it to choose is what it is called.
        let only_its_name = role == Role::List && piece.text(range).trim() == subject.name.trim();
        if holds_pieces(role) && !piece.chars.is_empty() && !range_blank(piece, range) && !only_its_name {
            let mut fragments = match entering || came == Came::Found {
                true => present(subject, Reason::Query, &Context::default(), &self.cfg.settings).fragments,
                false => Vec::new(),
            };
            let cut = range.end > range.start + MAX_SPOKEN || (piece.truncated && range.end >= piece.len());
            let range = Range { start: range.start, end: range.end.min(range.start + MAX_SPOKEN) };
            fragments.extend(self.in_line(piece, range, came));
            if cut {
                fragments.push(Fragment::Message(self.msg(Message::TextCutOff)));
            }
            return Presentation { fragments };
        }
        if holds_pieces(role) {
            let mut presentation = present(subject, Reason::Query, &Context::default(), &self.cfg.settings);
            if role == Role::List && subject.child_count > 0 {
                presentation.fragments.push(Fragment::Message(self.msg(Message::WithItems { count: subject.child_count })));
            }
            if role == Role::Table {
                if let Some((rows, columns)) = self.said_table_size(subject.id()).await {
                    presentation.fragments.push(Fragment::Message(self.msg(Message::TableSize { rows, columns })));
                }
            }
            return presentation;
        }
        let cut = range.end > range.start + MAX_SPOKEN || (piece.truncated && range.end >= piece.len());
        let range = Range { start: range.start, end: range.end.min(range.start + MAX_SPOKEN) };
        let whole = range.start == 0 && range.end >= piece.len();
        let mut fragments = self.in_line(piece, range, came);
        // A line inside a piece that was entered before is said by its text,
        // except that moving through a heading, a link or a control, what
        // it is is said on each of its lines.
        let within = !(entering || whole) && (came == Came::Found || holds_typed_text(subject));
        if is_plain(role) || within {
            if fragments.is_empty() {
                fragments.push(Fragment::Message(self.msg(Message::Blank)));
            }
            // More text than was read or is said: the user is told so.
            if cut {
                fragments.push(Fragment::Message(self.msg(Message::TextCutOff)));
            }
            return Presentation { fragments };
        }
        let named = !subject.name.trim().is_empty();
        if holds_typed_text(subject) {
            // What it is called, what it is, and then what was typed into it.
            let mut presentation = present(subject, Reason::Query, &Context::default(), &self.cfg.settings);
            let typed = piece.text(range);
            if !typed.trim().is_empty() && typed.trim() != subject.name.trim() {
                text::add_content(&mut presentation, typed.trim().to_string(), role == Role::SpinButton);
            }
            return presentation;
        }
        // A combo box around a field to type into: what it is called, and
        // then the field with what was typed into it, as NVDA reads it. What
        // such a one holds is told by the field.
        if whole && role == Role::ComboBox && piece.inline.iter().any(|i| i.role == Role::Entry) {
            let mut said = in_language(piece.language.as_deref(), self.object_said(&Snapshot { value: None, ..subject.clone() }, came));
            said.extend(fragments);
            return Presentation { fragments: said };
        }
        let only_text = fragments.iter().all(|f| matches!(f, Fragment::Message(_) | Fragment::Language(_)));
        // The name of a heading tells nothing of the links in it: they are
        // said where they stand. That of a link or a control is what it holds.
        let holds_objects = !is_said_in_line(role) && piece.inline.iter().any(|i| is_said_in_line(i.role));
        // The name of what holds a formula is its loose letters, and a name does not tell which words are in another language.
        if whole && (named || only_text) && !holds_objects && piece.formulas.is_empty() && piece.foreign.is_empty() {
            // All of it at once: by its name, as focus would say it.
            let name = if named { subject.name.trim().to_string() } else { piece.text(range).trim().to_string() };
            return Presentation { fragments: in_language(piece.language.as_deref(), self.object_said(&Snapshot { name, ..subject.clone() }, came)) };
        }
        match came {
            Came::Found => fragments.extend(self.what_it_is(subject)),
            Came::Moving => fragments.splice(0..0, self.what_it_is_first(subject)).for_each(drop),
        }
        Presentation { fragments }
    }

    /// What is said when the reading arrives on a character or a word.
    pub(in crate::core) fn unit_presentation(&self, from: &At, to: &At, unit: Unit) -> Presentation {
        let piece = &to.piece;
        let mut fragments = Vec::new();
        // A formula is one character, and one word: all of it is said.
        if let Some(words) = piece.formula_words_at(to.offset) {
            if from.piece.node != piece.node && !is_plain(piece.subject.role()) {
                fragments.extend(self.what_it_is_first(&piece.subject));
            }
            fragments.extend(self.in_math_language(words.speech.clone(), &words.language, None));
            return Presentation { fragments };
        }
        // A word of the page, rather than the name of a mark or a message.
        let mut page_word = false;
        let said = match unit {
            Unit::Character => match piece.chars.get(to.offset) {
                // The place of a control without text: what it is is said.
                Some(c) if *c == auri_ax::OBJECT_CHAR => String::new(),
                Some(c) if *c != '\n' => self.char_moved_onto(*c),
                _ => self.msg(Message::Blank),
            },
            _ => {
                let word = piece.text(word_around(&piece.chars, to.offset));
                let word = word.trim();
                let mut chars = word.chars();
                match (chars.next(), chars.next()) {
                    (None, _) if piece.inline_at(to.offset).is_some() => String::new(),
                    (None, _) => self.msg(Message::Blank),
                    // A word of one character is spelled, as NVDA spells it: a mark by its name, a capital told.
                    (Some(c), None) => {
                        // A letter is the page's word still, in the page's language.
                        page_word = c.is_alphanumeric();
                        self.char_name(c)
                    }
                    _ => {
                        page_word = true;
                        word.to_string()
                    }
                }
            }
        };
        let silent = said.is_empty();
        // Coming into another kind of piece, or into a link or a control:
        // what it is comes first, the piece before what is inside it.
        let same_piece = from.piece.node == piece.node;
        if !same_piece && !is_plain(piece.subject.role()) {
            fragments.extend(self.what_it_is_first(&piece.subject));
        }
        let entered =
            piece.inline_at(to.offset).filter(|i| silent || !same_piece || from.piece.inline_at(from.offset).map(|o| &o.node) != Some(&i.node));
        if let Some(inside) = entered {
            let object = Snapshot {
                node: Some(inside.node.clone()),
                role: Some(inside.role),
                states: inside.states,
                current: inside.current,
                details: inside.details,
                level: inside.level,
                ..Default::default()
            };
            fragments.extend(self.what_it_is_first(&object));
        }
        if page_word {
            let language = piece.foreign_in(to.offset, to.offset + 1).or(piece.language.as_ref());
            fragments.extend(in_language(language.map(|l| &**l), vec![Fragment::Message(said)]));
        } else if !silent {
            fragments.push(Fragment::Message(said));
        }
        Presentation { fragments }
    }

    /// What is said for what the reading leaves moving by character or by
    /// word from `from` to `to`, innermost first: the links and controls it
    /// was inside, and then the piece it was in when that is a heading, a
    /// link or a control: "out of link". NVDA says that of what it presents
    /// in a single line where it is left with extra detail, by character
    /// or word, and never where it is left by line.
    pub(super) fn left_closely(&self, from: &At, to: &At) -> Vec<Fragment> {
        let same_piece = from.piece.node == to.piece.node;
        let covers = |start: usize, end: usize, offset: usize| start <= offset && offset < end;
        let mut left: Vec<Role> = from
            .piece
            .inline
            .iter()
            .rev()
            .filter(|i| is_object_in_line(i.role) && covers(i.start, i.end, from.offset) && !(same_piece && covers(i.start, i.end, to.offset)))
            .map(|i| i.role)
            .collect();
        let role = from.piece.subject.role();
        if !same_piece && (is_said_in_line(role) || role == Role::Heading) {
            left.push(role);
        }
        // What it is called is the word for its role, as the role is said where it is entered.
        left.into_iter().map(|role| Fragment::Message(self.msg(Message::OutOf { kind: self.lexicon.role(role) }))).collect()
    }
}

/// What the page says among `fragments` is in `language`, when it is in
/// one: the fragments between two marks of it (see
/// [`Fragment::Language`]). Nothing is marked where nothing is said.
fn in_language(language: Option<&str>, mut fragments: Vec<Fragment>) -> Vec<Fragment> {
    if let Some(language) = language.filter(|_| !fragments.is_empty()) {
        fragments.insert(0, Fragment::Language(Some(language.to_string())));
        fragments.push(Fragment::Language(None));
    }
    fragments
}

/// Nothing to say in `range` of the text of `piece` but blanks.
fn range_blank(piece: &Loaded, range: Range) -> bool {
    piece.text(range).trim().is_empty()
}
