//! A message spoken to its end, whatever is in it.
//!
//! The rules of a language give some texts up ("1=0,76" in English), or break
//! at them ("1/5/76" in Canadian French), as they did in IBM's own engine; and
//! all that was not spoken yet is lost with them. So a message is handed to the
//! engine sentence by sentence, with a mark before each. Where the engine fails,
//! another one reads the sentence it had come to in a plainer form, and goes on
//! after it. The marks change nothing in the sound.

use crate::FAILED;
use auri_eloquence_engine::{CallbackReturn, Engine, Message};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, PoisonError};

/// Samples the engine hands over at a time.
const BUFFER: usize = 2048;

/// What of a message the engine has come to.
#[derive(Default)]
struct Reached {
    /// How many parts it has begun.
    parts: usize,
    /// For each part the mark that is told when it is reached, if it is one.
    marks: Vec<Option<i32>>,
}

impl Reached {
    /// The engine has come to `part`. Its mark is told, but not twice where the part is read again.
    fn reach(&mut self, part: usize) {
        if part < self.parts {
            return;
        }
        self.parts = part + 1;
        if let Some(mark) = self.marks.get(part).copied().flatten() {
            crate::tell(&crate::tagged(b'M', mark as u32));
        }
    }
}

/// A sentence, or a mark between two.
enum Part {
    Text(Vec<u8>),
    Mark,
}

/// Gives an engine that is ready for the message: its language, voice, settings and dictionaries.
type Ready<'a> = Box<dyn FnMut() -> Result<Engine, u8> + 'a>;

pub struct Speaker<'a> {
    ready: Ready<'a>,
    engine: Engine,
    reached: Arc<Mutex<Reached>>,
    parts: Vec<Part>,
    /// The first part the engine was not handed yet.
    next: usize,
    /// The part after the last one that was read in a plainer form: from here on one may still be.
    untried: usize,
    /// The commands in the text of the parts before `obeyed`, which hold for what comes after them.
    commands: Vec<u8>,
    obeyed: usize,
    /// The engine panicked: it is not to be used again.
    broken: bool,
    /// Something could not be read in any form.
    left_out: bool,
}

impl<'a> Speaker<'a> {
    pub fn new(mut ready: Ready<'a>) -> Result<Self, u8> {
        let reached = Arc::default();
        let engine = listened(ready()?, &reached);
        Ok(Self { ready, engine, reached, parts: Vec::new(), next: 0, untried: 0, commands: Vec::new(), obeyed: 0, broken: false, left_out: false })
    }

    pub fn text(&mut self, text: &[u8]) -> Result<(), u8> {
        for sentence in sentences(text) {
            self.part(Part::Text(sentence.to_vec()), None)?;
        }
        Ok(())
    }

    pub fn mark(&mut self, mark: i32) -> Result<(), u8> {
        self.part(Part::Mark, Some(mark))
    }

    /// Speaks what is left of the message.
    pub fn end(mut self) -> Result<(), u8> {
        loop {
            self.finish();
            let Some(why) = self.failed() else { break };
            self.go_on_after(&why)?;
            self.hand_over()?;
        }
        if self.left_out {
            eprintln!("a word was left out");
            return Err(FAILED);
        }
        Ok(())
    }

    fn part(&mut self, part: Part, mark: Option<i32>) -> Result<(), u8> {
        self.parts.push(part);
        self.reached.lock().unwrap_or_else(PoisonError::into_inner).marks.push(mark);
        self.hand_over()
    }

    /// Hands the engine every part it was not handed yet.
    fn hand_over(&mut self) -> Result<(), u8> {
        while self.next < self.parts.len() {
            let at = self.next;
            self.next += 1;
            let text = match &self.parts[at] {
                Part::Text(text) => text.clone(),
                Part::Mark => Vec::new(),
            };
            self.hand(at, &text);
            if let Some(why) = self.failed() {
                self.go_on_after(&why)?;
            }
        }
        Ok(())
    }

    fn hand(&mut self, at: usize, text: &[u8]) {
        self.with_engine(|engine| {
            engine.insert_index(at as i32);
            if !text.is_empty() {
                engine.add_text(text);
            }
        });
    }

    fn with_engine(&mut self, act: impl FnOnce(&mut Engine)) {
        let engine = &mut self.engine;
        // What broke is thrown away, so nothing sees it as it was left.
        self.broken |= catch_unwind(AssertUnwindSafe(|| act(engine))).is_err();
    }

    /// Why the engine speaks no more, or left something out.
    fn failed(&self) -> Option<String> {
        if self.broken {
            return Some("the engine broke".into());
        }
        self.engine.fault().or_else(|| self.engine.text_lost()).map(str::to_string)
    }

    /// Another engine reads the sentence at which this one failed, which it may have begun, in a plainer form. What
    /// follows it is to be handed over next.
    fn go_on_after(&mut self, why: &str) -> Result<(), u8> {
        // The part begun last, or the text after it if that is a mark; one that was tried before is not tried again.
        let at = {
            let mut reached = self.reached.lock().unwrap_or_else(PoisonError::into_inner);
            let mut at = reached.parts.saturating_sub(1).max(self.untried);
            while at < self.next && matches!(self.parts[at], Part::Mark) {
                reached.reach(at);
                at += 1;
            }
            at
        };
        for part in &self.parts[self.obeyed..at] {
            if let Part::Text(text) = part {
                self.commands.extend(commands(text));
            }
        }
        self.obeyed = at;
        eprintln!("{why}; the sentence is read in a plainer form");
        let text = match self.parts.get(at) {
            Some(Part::Text(text)) if at < self.next => text.clone(),
            _ => {
                self.next = at;
                return self.renew();
            }
        };
        self.untried = at + 1;
        self.next = at + 1;
        self.renew()?;
        let text = plainer(&text);
        self.hand(at, &text);
        self.finish();
        if self.failed().is_none() {
            return Ok(());
        }
        // One of its words it is, then: each is read by itself, and that one spelled.
        self.renew()?;
        for word in text.split(|c| *c == b' ').filter(|word| !word.is_empty()) {
            for (last, form) in [(false, word.to_vec()), (true, spelled(word))] {
                self.with_engine(|engine| {
                    engine.add_text(&[b" ", &form[..], b" "].concat());
                });
                self.finish();
                if self.failed().is_none() {
                    break;
                }
                self.renew()?;
                self.left_out |= last;
            }
        }
        Ok(())
    }

    /// Has the engine speak all it was handed.
    fn finish(&mut self) {
        self.with_engine(|engine| {
            engine.synthesize();
        });
    }

    fn renew(&mut self) -> Result<(), u8> {
        self.engine = listened((self.ready)()?, &self.reached);
        self.broken = false;
        let commands = std::mem::take(&mut self.commands);
        if !commands.is_empty() {
            self.with_engine(|engine| {
                engine.add_text(&commands);
            });
        }
        self.commands = commands;
        Ok(())
    }
}

/// `engine`, with its sound and the marks it comes to written to the standard output.
fn listened(mut engine: Engine, reached: &Arc<Mutex<Reached>>) -> Engine {
    let reached = reached.clone();
    engine.register_callback(Some(Box::new(move |message| {
        match message {
            Message::Waveform(samples) => {
                let mut block = crate::tagged(b'A', samples.len() as u32);
                block.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
                crate::tell(&block);
            }
            Message::Index(part) => reached.lock().unwrap_or_else(PoisonError::into_inner).reach(usize::try_from(part).unwrap_or(0)),
            _ => {}
        }
        CallbackReturn::DataProcessed
    })));
    engine.set_output_buffer(BUFFER);
    engine
}

/// `text` cut after each line and at each blank after what may end a sentence. Together they are the whole text.
fn sentences(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut left = text;
    std::iter::from_fn(move || {
        if left.is_empty() {
            return None;
        }
        let ends = |at: &usize| left[*at] == b'\n' || (matches!(left[*at], b'.' | b'!' | b'?') && left.get(at + 1) == Some(&b' '));
        let (sentence, after) = left.split_at((0..left.len()).find(ends).map_or(left.len(), |at| at + 1));
        left = after;
        Some(sentence)
    })
}

/// The words of `text` that are commands, but for pauses and words written as their sounds: these are spoken where they stand.
fn commands(text: &[u8]) -> Vec<u8> {
    let holds = |word: &&[u8]| {
        word.starts_with(b"`") && !word.starts_with(b"`[") && !(word.starts_with(b"`p") && word.get(2).is_some_and(u8::is_ascii_digit))
    };
    text.split(u8::is_ascii_whitespace).filter(holds).flat_map(|word| [b" ", word, b" "].concat()).collect()
}

/// `text` with its letters, digits and signs apart from each other, and long words cut: "1 = 0 , 76". Commands and
/// words written as their sounds stay as they are.
fn plainer(text: &[u8]) -> Vec<u8> {
    const MOST: usize = 30;
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Letter,
        Digit,
        Sign,
    }
    let kind = |c: u8| match c {
        b'0'..=b'9' => Kind::Digit,
        b'a'..=b'z' | b'A'..=b'Z' | b'\'' | 0x92 | 0xc0.. | 0x83 | 0x8a | 0x8c | 0x8e | 0x9a | 0x9c | 0x9e | 0x9f => Kind::Letter,
        _ => Kind::Sign,
    };
    let mut out = Vec::with_capacity(text.len() * 2);
    for word in text.split(u8::is_ascii_whitespace).filter(|word| !word.is_empty()) {
        out.push(b' ');
        if word.starts_with(b"`") {
            out.extend(word);
            continue;
        }
        let mut last = None;
        let mut run = 0;
        for (at, c) in word.iter().enumerate() {
            let its = kind(*c);
            let ends = at + 1 == word.len() && matches!(c, b'.' | b',' | b';' | b':' | b'!' | b'?');
            if last.is_some_and(|last| last != its || its == Kind::Sign || run == MOST) && !ends {
                out.push(b' ');
                run = 0;
            }
            out.push(*c);
            last = Some(its);
            run += 1;
        }
    }
    out.push(b' ');
    out
}

/// The letters of a word one by one; what is a command is left as it is.
fn spelled(word: &[u8]) -> Vec<u8> {
    if word.starts_with(b"`") {
        return word.to_vec();
    }
    word.iter().filter(|c| !matches!(c, b'\'' | 0x92)).flat_map(|c| [*c, b' ']).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_cut_into_its_sentences() {
        let cut = |text: &'static str| sentences(text.as_bytes()).map(|s| std::str::from_utf8(s).unwrap()).collect::<Vec<_>>();
        assert_eq!(cut("One. Two 3.5, a!\nb\n\n c?"), ["One.", " Two 3.5, a!\n", "b\n", "\n", " c?"]);
        assert!(cut("").is_empty());
    }

    #[test]
    fn what_a_text_sets_holds_after_it() {
        assert_eq!(commands(b" `pp0 one `p1 `vs80 two `[.1me] "), b" `pp0  `vs80 ");
    }

    #[test]
    fn a_plainer_text_has_its_letters_digits_and_signs_apart() {
        assert_eq!(plainer(b"isn't 1=0,76. `p1 x2"), b" isn't 1 = 0 , 76. `p1 x 2 ");
        assert_eq!(plainer(&[b'a'; 61]), format!(" {0} {0} a ", "a".repeat(30)).as_bytes());
        assert_eq!(spelled(b"h've"), b"h v e ");
        assert_eq!(spelled(b"`p1"), b"`p1");
    }
}
