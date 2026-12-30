//! NVDA's content recognition (its Windows OCR; Tesseract here): the
//! navigator object is recognized where it is on the screen, and what was
//! recognized is read as NVDA's result document is. The arrows go through
//! it by line, word and character, Home and End to the ends of its lines,
//! Control+Home and Control+End to its ends; Enter and Space click the word
//! at the caret, Escape leaves it and says the focus again. A real change of
//! focus leaves it too. Refreshed by hand (Auri+F5) or, with the setting,
//! every second and a half, when new lines are said.
//!
//! The platform captures the screen and recognizes it (a [`Recognizer`]).
//! Recognition takes long: it runs beside the state owner, which hears of
//! it when it is done.

use super::recognition_result::RecognizedLine;
use super::recognition_result::ResultText;
use super::*;
use auri_ax::Role;
use auri_i18n::RecognitionMessage;
use futures_util::future::BoxFuture;

/// How long NVDA waits before it recognizes a result again (`autoRefreshInterval`).
const REFRESH: Duration = Duration::from_millis(1500);

/// What a key of the result moves by, and so says.
enum Step {
    Line,
    Word,
    Character,
}

/// Why nothing was recognized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecognitionError {
    /// The OCR engine is not installed.
    NotInstalled,
    /// It has no data for the language asked for.
    NoLanguage,
    /// The desktop gave no picture of the screen: the user or its settings refused.
    NotAllowed,
    /// A picture of the screen would show the Screen Curtain alone.
    Curtain,
    Failed,
}

/// The text that was recognized, in lines of words with where each is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recognition {
    pub lines: Vec<RecognizedLine>,
    /// What was recognized, in whose coordinates the words are: the area
    /// asked for, or all of the screen where nothing told the place of the
    /// window. A rectangle without a size: nobody knows where on the screen
    /// the words are.
    pub area: ScreenArea,
}

/// What recognizes the screen: the platform's way.
pub trait Recognizer: Send + Sync {
    /// The text in `area` in `language` (Tesseract's code).
    fn recognize(&self, area: ScreenArea, language: &str) -> BoxFuture<'static, Result<Recognition, RecognitionError>>;
    /// The codes of the languages it recognizes.
    fn languages(&self) -> BoxFuture<'static, Vec<String>>;
    /// The left button clicked at a point of `area`, in the coordinates of
    /// its rectangle: for where the toolkit tells no place on the screen.
    /// False when it could not be, or nothing tells where that is now.
    fn click(&self, area: ScreenArea, x: i32, y: i32) -> BoxFuture<'static, bool>;
}

/// A recognition that came back: which one, and what it found.
pub(super) struct Recognized {
    number: u64,
    found: Result<Recognition, RecognitionError>,
}

/// The result being read.
pub(super) struct Shown {
    /// What was asked for, and is again to refresh it.
    pub(super) area: ScreenArea,
    /// What the places of the words are in.
    pub(super) found_in: ScreenArea,
    /// The object recognized, and how far its area is from where it is in
    /// its window: a word is clicked in the window (NVDA clicks its middle).
    pub(super) node: NodeId,
    pub(super) offset: (i32, i32),
    pub(super) text: ResultText,
    pub(super) caret: usize,
    /// The focus as the result came: a real change of focus leaves it.
    focus: Option<NodeId>,
}

#[derive(Default)]
pub(super) struct RecognitionState {
    pub(super) recognizer: Option<Arc<dyn Recognizer>>,
    tell: Option<mpsc::UnboundedSender<Recognized>>,
    pub(super) news: Option<mpsc::UnboundedReceiver<Recognized>>,
    /// The recognition under way: its number, and whether it is the first of a result.
    asked: Option<(u64, bool)>,
    /// What does it: ended when another takes its place.
    work: Option<tokio::task::AbortHandle>,
    /// What the first recognition of a result is of: the object, where it is
    /// on the screen, and how far that is from where it is in its window.
    of: Option<(NodeId, ScreenArea, (i32, i32))>,
    number: u64,
    /// The language the result is recognized in.
    language: String,
    pub(super) shown: Option<Shown>,
    /// When the result is recognized again.
    refresh_at: Option<Tick>,
    /// The last refresh failed: the next failure in a row is not said again.
    refresh_failing: bool,
    /// Say all of the result: the lines queued, and the next line to queue.
    pub(super) saying: without_pauses::Saying<usize>,
    pub(super) next_line: Option<usize>,
    /// The new lines of a refresh, queued to be said.
    pub(super) live: Vec<u64>,
}

/// The next recognition that came back.
pub(super) async fn next_recognized(news: &mut Option<mpsc::UnboundedReceiver<Recognized>>) -> Recognized {
    match news {
        Some(rx) => match rx.recv().await {
            Some(done) => done,
            None => {
                *news = None;
                std::future::pending().await
            }
        },
        None => std::future::pending().await,
    }
}

impl<P: Provider> Core<P> {
    /// Attach the platform's way of recognizing the screen.
    pub fn with_recognizer(mut self, recognizer: Arc<dyn Recognizer>) -> Self {
        let (tell, news) = mpsc::unbounded_channel();
        self.recognition = RecognitionState { recognizer: Some(recognizer), tell: Some(tell), news: Some(news), ..Default::default() };
        self
    }

    /// A recognition result is being read: its keys are Auri's.
    pub(super) fn reading_result(&self) -> bool {
        self.recognition.shown.is_some()
    }

    fn say_recognition(&mut self, message: RecognitionMessage, at: Option<Instant>) {
        self.say_result(auri_i18n::recognition_text(self.cfg.language, message), at);
    }

    /// The language recognized: the setting's; without one, Auri's own
    /// where Tesseract has it, or else the first it has (NVDA's OCR takes
    /// the user's language when it is there, and the first otherwise).
    fn ocr_language(&self, installed: &[String]) -> String {
        let own = self.cfg.language.tesseract();
        match self.cfg.ocr.language.trim() {
            "" if installed.is_empty() || installed.iter().any(|l| l == own) => own.into(),
            "" => installed[0].clone(),
            code => code.into(),
        }
    }

    /// Run a command of content recognition, or one that is the result's
    /// while it is read. False when `id` is none of those.
    pub(super) async fn recognition_command(&mut self, id: &str, at: Instant) -> bool {
        let reading = self.reading_result();
        match id {
            "ocr.recognize" => self.recognize_navigator(at).await,
            "ocr.cycle-language" => self.cycle_ocr_language(at).await,
            "ocr.toggle-auto-refresh" => self.toggle_ocr_refresh(at),
            _ if id.starts_with("result.") => {
                if reading {
                    self.result_command(id, at).await;
                }
            }
            "browse.refresh" if reading => self.refresh_result(at),
            "find.start" | "find.next" | "find.previous" if reading => self.say_recognition(RecognitionMessage::NotSupported, Some(at)),
            "read.line" if reading => self.say_result_line(at),
            "read.say-all" if reading => self.start_result_say_all(Some(at)),
            _ => return false,
        }
        true
    }

    /// NVDA+R: the navigator object recognized where it is on the screen.
    async fn recognize_navigator(&mut self, at: Instant) {
        if self.reading_result() {
            return self.say_recognition(RecognitionMessage::AlreadyInResult, Some(at));
        }
        if self.recognition.recognizer.is_none() {
            return self.say_recognition(RecognitionMessage::NotAvailable, Some(at));
        }
        let mut of = None;
        if let Some(node) = self.navigator().await {
            if let Some(rect) = self.provider.location(&node).await.ok().flatten().filter(|r| r.width > 0 && r.height > 0) {
                if let Some(area) = self.on_the_screen(&node, rect).await {
                    let place = match area {
                        ScreenArea::Screen(r) | ScreenArea::ActiveWindow(r) => r,
                    };
                    of = Some((node, area, (place.x - rect.x, place.y - rect.y)));
                }
            }
        }
        let Some((node, area, offset)) = of else { return self.say_recognition(RecognitionMessage::NotVisible, Some(at)) };
        self.say_recognition(RecognitionMessage::Recognizing, Some(at));
        self.recognition.of = Some((node, area, offset));
        let installed = match &self.recognition.recognizer {
            Some(recognizer) if self.cfg.ocr.language.trim().is_empty() => recognizer.languages().await,
            _ => Vec::new(),
        };
        self.recognition.language = self.ocr_language(&installed);
        self.ask_recognition(area, true);
    }

    /// Recognize `area`, beside the state owner; a recognition under way is forgotten.
    fn ask_recognition(&mut self, area: ScreenArea, first: bool) {
        let (Some(recognizer), Some(tell)) = (self.recognition.recognizer.clone(), self.recognition.tell.clone()) else { return };
        self.recognition.number += 1;
        let number = self.recognition.number;
        self.recognition.asked = Some((number, first));
        self.recognition.refresh_at = None;
        let recognizing = recognizer.recognize(area, &self.recognition.language);
        let work = tokio::spawn(async move {
            let found = recognizing.await;
            let _ = tell.send(Recognized { number, found });
        });
        if let Some(before) = self.recognition.work.replace(work.abort_handle()) {
            before.abort();
        }
    }

    /// A recognition came back.
    pub(super) fn on_recognized(&mut self, done: Recognized) {
        let Some((number, first)) = self.recognition.asked else { return };
        if done.number != number {
            return;
        }
        self.recognition.asked = None;
        match (first, done.found) {
            (true, Err(RecognitionError::NotInstalled)) => self.say_recognition(RecognitionMessage::NotInstalled, None),
            (true, Err(RecognitionError::NoLanguage)) => self.say_recognition(RecognitionMessage::NoLanguage, None),
            (true, Err(RecognitionError::NotAllowed)) => self.say_recognition(RecognitionMessage::NotAllowed, None),
            (true, Err(RecognitionError::Curtain)) => self.say_recognition(RecognitionMessage::BehindCurtain, None),
            (true, Err(RecognitionError::Failed)) => self.say_recognition(RecognitionMessage::Failed, None),
            (true, Ok(found)) => {
                if let Some(of) = self.recognition.of.take() {
                    self.show_result(of, &found);
                }
            }
            // The user left the result meanwhile.
            (false, _) if !self.reading_result() => {}
            (false, Err(_)) => {
                // Refreshing by itself, a failure is said once and refreshing goes on.
                if !(self.cfg.ocr.auto_refresh && self.recognition.refresh_failing) {
                    self.say_recognition(RecognitionMessage::RefreshFailed, None);
                }
                self.recognition.refresh_failing = true;
                self.schedule_refresh();
            }
            (false, Ok(found)) => {
                self.recognition.refresh_failing = false;
                self.update_result(&found);
            }
        }
    }

    /// The result has the focus, as NVDA's document gets it: its name, and the line at its start.
    fn show_result(&mut self, (node, area, offset): (NodeId, ScreenArea, (i32, i32)), found: &Recognition) {
        // A lock screen came meanwhile: nothing behind it is read.
        if self.lock.up {
            return;
        }
        let text = ResultText::new(&found.lines);
        let line = self.result_line_words(&text.line_text(0));
        let named =
            format!("{}, {}, {line}", auri_i18n::recognition_text(self.cfg.language, RecognitionMessage::Result), self.lexicon.role(Role::Document));
        self.recognition.shown = Some(Shown { area, found_in: found.area, node, offset, text, caret: 0, focus: self.tracker.focus.clone() });
        self.apply_layers();
        self.braille_new_object();
        // As the focus is said: the display shows the result's line, not a message.
        self.say_presented_result(Presentation::message(named), None);
        if self.cfg.ocr.auto_say_all {
            self.start_result_say_all(None);
        }
        self.schedule_refresh();
    }

    /// The result recognized again: the caret where it was, the lines that are new said (NVDA's live text).
    fn update_result(&mut self, found: &Recognition) {
        let Some(shown) = &mut self.recognition.shown else { return };
        let text = ResultText::new(&found.lines);
        let before = shown.text.line_texts();
        let new: Vec<String> = text.line_texts().into_iter().filter(|line| !line.trim().is_empty() && !before.contains(line)).collect();
        shown.caret = text.same_place(&shown.text, shown.caret);
        shown.text = text;
        shown.found_in = found.area;
        if self.cfg.ocr.auto_refresh {
            for line in new {
                let said = self.say(Presentation::message(line), None, None, None, Priority::Normal, false);
                self.recognition.live.extend(said);
            }
        }
        self.schedule_refresh();
    }

    fn schedule_refresh(&mut self) {
        let wanted = self.cfg.ocr.auto_refresh && self.reading_result() && self.recognition.asked.is_none();
        self.recognition.refresh_at = wanted.then(|| Tick::now() + REFRESH);
    }

    /// The setting of refreshing changed.
    pub(super) fn recognition_configured(&mut self) {
        self.schedule_refresh();
    }

    pub(super) fn recognition_deadline(&self) -> Option<Tick> {
        self.recognition.refresh_at
    }

    /// Time to recognize the result again.
    pub(super) fn recognition_timer(&mut self) {
        self.recognition.refresh_at = None;
        if let Some(area) = self.recognition.shown.as_ref().map(|s| s.area) {
            self.ask_recognition(area, false);
        }
    }

    /// NVDA+F5 in the result.
    fn refresh_result(&mut self, at: Instant) {
        if self.cfg.ocr.auto_refresh {
            return self.say_recognition(RecognitionMessage::AlreadyRefreshed, Some(at));
        }
        if let Some(area) = self.recognition.shown.as_ref().map(|s| s.area) {
            self.ask_recognition(area, false);
        }
    }

    /// The result is left: by Escape, a real change of focus, or a lock screen.
    fn leave_result(&mut self) {
        self.silence_result();
        self.recognition.refresh_failing = false;
        self.recognition.shown = None;
        self.recognition.asked = self.recognition.asked.filter(|(_, first)| *first);
        self.recognition.refresh_at = None;
        self.apply_layers();
    }

    /// The focus moved, or a lock screen came: a result being read is left, without a word.
    pub(super) fn recognition_sync(&mut self) {
        let left = self.recognition.shown.as_ref().is_some_and(|shown| shown.focus != self.tracker.focus || self.lock.up);
        if left {
            self.leave_result();
        }
    }

    async fn result_command(&mut self, id: &str, at: Instant) {
        if id == "result.exit" {
            self.leave_result();
            return self.read_focus(1, at).await;
        }
        if id == "result.activate" {
            return self.activate_result_word().await;
        }
        let Some(shown) = &mut self.recognition.shown else { return };
        let (text, caret) = (&shown.text, shown.caret);
        let line = text.line_of(caret);
        let (start, end) = text.line_bounds(line).unwrap_or((0, 0));
        let (to, unit) = match id {
            "result.next-line" => (text.line_bounds(line + 1).map(|(s, _)| s), Step::Line),
            "result.previous-line" => (line.checked_sub(1).and_then(|l| text.line_bounds(l)).map(|(s, _)| s), Step::Line),
            "result.first-line" => (Some(0), Step::Line),
            "result.last-line" => (text.line_bounds(text.line_count().saturating_sub(1)).map(|(s, _)| s), Step::Line),
            "result.next-word" => (text.next_word(caret), Step::Word),
            "result.previous-word" => (text.previous_word(caret), Step::Word),
            "result.next-character" => (Some(caret + 1).filter(|c| *c <= text.last()), Step::Character),
            "result.previous-character" => (caret.checked_sub(1), Step::Character),
            "result.line-start" => (Some(start), Step::Character),
            // The last character of the line, its line feed when it has none.
            "result.line-end" => (Some(end.saturating_sub(1).max(start).min(end)), Step::Character),
            _ => return,
        };
        // Past either end the caret stays, and what it is on is said again.
        shown.caret = to.unwrap_or(caret);
        let caret = shown.caret;
        let (line, word, character) = (shown.text.line_text(shown.text.line_of(caret)), shown.text.word_text(caret), shown.text.character(caret));
        let said = match unit {
            Step::Line => self.result_line_words(&line),
            Step::Word => self.result_line_words(&word),
            Step::Character => match character {
                Some(c) if c != '\n' => self.char_moved_onto(c),
                _ => self.msg(Message::Blank),
            },
        };
        self.say_result(&said, Some(at));
    }

    /// A line or a word as said: "blank" for nothing.
    fn result_line_words(&self, text: &str) -> String {
        match text.trim() {
            "" => self.msg(Message::Blank),
            text => text.to_string(),
        }
    }

    /// NVDA+L in the result: its line at the caret.
    fn say_result_line(&mut self, at: Instant) {
        let Some(shown) = &self.recognition.shown else { return };
        let line = self.result_line_words(&shown.text.line_text(shown.text.line_of(shown.caret)));
        self.say_result(&line, Some(at));
    }

    /// The next language Tesseract recognizes, kept and said.
    async fn cycle_ocr_language(&mut self, at: Instant) {
        let Some(recognizer) = self.recognition.recognizer.clone() else {
            return self.say_recognition(RecognitionMessage::NotAvailable, Some(at));
        };
        let languages = recognizer.languages().await;
        if languages.is_empty() {
            return self.say_recognition(RecognitionMessage::NotAvailable, Some(at));
        }
        let now = self.ocr_language(&languages);
        let next = match languages.iter().position(|l| *l == now) {
            Some(i) => languages[(i + 1) % languages.len()].clone(),
            None => languages[0].clone(),
        };
        self.cfg.ocr.language = next.clone();
        self.keep_setting("ocr.language", auri_control::SettingValue::Text(next.clone()));
        let name = auri_i18n::recognition_language_name(self.cfg.language, &next);
        self.say_result(&name, Some(at));
    }

    fn toggle_ocr_refresh(&mut self, at: Instant) {
        let on = !self.cfg.ocr.auto_refresh;
        self.cfg.ocr.auto_refresh = on;
        self.keep_setting("ocr.auto_refresh", auri_control::SettingValue::Bool(on));
        self.say_recognition(if on { RecognitionMessage::AutoRefreshOn } else { RecognitionMessage::AutoRefreshOff }, Some(at));
        self.schedule_refresh();
    }
}
