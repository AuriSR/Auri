//! NVDA's line indentation reporting where the caret moves in editable
//! text: NVDA's own test of it, its tones, its words, the first line after
//! focus, reading the line again, the empty last line a toolkit gives no
//! line for, NVDA+F, a new line Enter indented, and what never says it (say all, characters, words, paragraphs). Against the
//! in-memory provider, with paused time, and an audio output that records
//! what it is asked to play.
use auri_ax::{AxEvent, EventKind, Role, State};
use auri_control::{FormattingSettings, LineIndentation};
use auri_core::{Core, CoreConfig, EventQueue, KeyCause, MoveUnit, SharedLog, UserInput};
use auri_i18n::Language;
use auri_speech::recording::RecordingBackend;
use auri_testkit::{node, MockProvider};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use LineIndentation::{Off, Speech, SpeechAndTones, Tones};

const CODE: u32 = 10;
const NOTES: u32 = 11;
const SAVE: u32 = 12;
/// The text of NVDA's own test of line indentation (its
/// symbolPronunciationTests, in Notepad): a blank line first.
const NVDA_TEXT: &str = "\ndef foo\n\thello\n\n\tworld\n\ndef bar\n";
/// Where its lines start, the first one's after it.
const NVDA_LINES: [i32; 7] = [1, 9, 16, 17, 24, 25, 33];
const NOTES_TEXT: &str = "    four\n\tone tab\nnone\n";

struct Harness {
    provider: MockProvider,
    queue: Arc<EventQueue>,
    input: mpsc::UnboundedSender<UserInput>,
    log: SharedLog,
    /// Whether the made-up output can be heard.
    audio: Arc<AtomicBool>,
    /// What the speech backend was handed, part by part.
    recording: auri_speech::recording::Recording,
}

fn reporting(mode: LineIndentation) -> FormattingSettings {
    FormattingSettings { line_indentation: mode, ..Default::default() }
}

fn start(formatting: FormattingSettings, language: Language) -> Harness {
    let p = MockProvider::new();
    let app = p.add(node(1), None, Role::Application, "Editor", &[]);
    let w = p.add(node(2), Some(&app), Role::Window, "Editor", &[]);
    let multi = [State::Focusable, State::Editable, State::MultiLine];
    p.add(node(CODE), Some(&w), Role::Entry, "Code", &multi);
    p.set_text(&node(CODE), NVDA_TEXT, 0);
    p.add(node(NOTES), Some(&w), Role::Entry, "Notes", &multi);
    p.set_text(&node(NOTES), NOTES_TEXT, 0);
    p.add(node(SAVE), Some(&w), Role::Button, "Save", &[State::Focusable]);
    let queue = Arc::new(EventQueue::new(64));
    let (backend, recording) = RecordingBackend::new(Duration::from_millis(10));
    let (tx, rx) = mpsc::unbounded_channel();
    let speech = auri_speech::spawn(backend, tx);
    let (input, input_rx) = mpsc::unbounded_channel();
    let audio = Arc::new(AtomicBool::new(true));
    let heard = audio.clone();
    let cfg = CoreConfig { announce_lifecycle: false, language, formatting, ..Default::default() };
    let core = Core::new(Arc::new(p.clone()), queue.clone(), speech, rx, cfg).with_input(input_rx).with_sounds(move |_| heard.load(Ordering::SeqCst));
    let log = core.log();
    tokio::spawn(core.run(std::future::pending()));
    Harness { provider: p, queue, input, log, audio, recording }
}

impl Harness {
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    async fn focus(&self, n: u32) {
        self.provider.set_focus(&node(n));
        self.queue.push(AxEvent::now(EventKind::FocusGained(node(n))));
        self.settle().await;
    }
    fn key(&self, cause: KeyCause) {
        self.input.send(UserInput::Key { cause, at: Instant::now() }).unwrap();
        self.input.send(UserInput::KeyReleased { at: Instant::now() }).unwrap();
    }
    /// A caret key was pressed, and the application moved the caret to `to`; returns what was said.
    async fn arrow(&self, n: u32, unit: MoveUnit, to: i32) -> String {
        self.key(KeyCause::Move { unit, select: false });
        let text = self.provider.text(&node(n)).unwrap_or_default();
        self.provider.set_text(&node(n), &text, to);
        let before = self.said().len();
        self.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(n), offset: to }));
        self.settle().await;
        self.said()[before..].join(" | ")
    }
    async fn down(&self, n: u32, to: i32) -> String {
        self.arrow(n, MoveUnit::Line, to).await
    }
    async fn command(&self, id: &str, repeat: u8) -> String {
        let before = self.said().len();
        self.input.send(UserInput::Command { id: id.into(), repeat, at: Instant::now() }).unwrap();
        self.settle().await;
        self.said()[before..].join(" | ")
    }
    fn transcript(&self) -> Vec<String> {
        self.log.lock().unwrap().transcript().lines().map(str::to_string).collect()
    }
    fn said(&self) -> Vec<String> {
        self.transcript().iter().filter_map(|l| l.strip_prefix("say  ")).map(|l| l.trim_matches('"').to_string()).collect()
    }
    fn last(&self) -> String {
        self.said().last().cloned().unwrap_or_default()
    }
    fn cues(&self) -> Vec<String> {
        self.transcript().iter().filter_map(|l| l.strip_prefix("cue  ")).map(str::to_string).collect()
    }
}

/// Every line of NVDA's text after the first, as Down says it.
async fn nvda_lines(h: &Harness) -> Vec<String> {
    let mut said = Vec::new();
    for at in NVDA_LINES {
        said.push(h.down(CODE, at).await);
    }
    said
}

#[tokio::test(start_paused = true)]
async fn nvdas_own_test_is_said_as_nvda_says_it() {
    let h = start(reporting(Speech), Language::English);
    h.focus(CODE).await;
    assert_eq!(h.last(), "Editor, window. Code, edit, multi-line", "the first line has none: no \"no indent\"");
    assert_eq!(nvda_lines(&h).await, ["def foo", "tab  hello", "no indent  blank", "tab  world", "no indent  blank", "def bar", "blank"]);
}

#[tokio::test(start_paused = true)]
async fn with_blank_lines_ignored_a_blank_line_keeps_what_was_said_last() {
    let h = start(FormattingSettings { ignore_blank_lines: true, ..reporting(Speech) }, Language::English);
    h.focus(CODE).await;
    assert_eq!(nvda_lines(&h).await, ["def foo", "tab  hello", "blank", "world", "blank", "no indent  def bar", "blank"]);
}

#[tokio::test(start_paused = true)]
async fn in_turkish_the_words_are_nvdas_turkish_symbols() {
    let h = start(reporting(Speech), Language::Turkish);
    h.focus(CODE).await;
    assert_eq!(nvda_lines(&h).await[1..3], ["sekme  hello", "girinti yok  boş"]);
}

#[tokio::test(start_paused = true)]
async fn nothing_is_said_of_it_while_it_is_not_reported() {
    let h = start(reporting(Off), Language::English);
    h.focus(CODE).await;
    assert_eq!(nvda_lines(&h).await, ["def foo", "hello", "blank", "world", "blank", "def bar", "blank"]);
    assert!(h.cues().is_empty(), "{:?}", h.cues());
}

/// Notes with four spaces, two tabs, deeper than a tone tells, and a blank line.
async fn toned(h: &Harness) -> Vec<String> {
    let deep = format!("{}deep", " ".repeat(73));
    h.provider.set_text(&node(NOTES), &format!("start\n    four\n\t\ttwo\n{deep}\n\n"), 0);
    h.focus(NOTES).await;
    let mut said = Vec::new();
    for at in [6, 15, 21, 99] {
        said.push(h.down(NOTES, at).await);
    }
    said
}

#[tokio::test(start_paused = true)]
async fn a_tone_at_nvdas_pitch_tells_it_and_comes_before_the_line() {
    let h = start(reporting(Tones), Language::English);
    assert_eq!(toned(&h).await, ["four", "two", "73 space  deep", "blank"], "deeper than 72 quarter tones: words, no tone");
    assert_eq!(h.cues(), ["beep 246.94Hz 40ms", "beep 277.18Hz 40ms", "beep 220.00Hz 40ms"]);
    let t = h.transcript();
    let at = t.iter().position(|l| l == "cue  beep 246.94Hz 40ms").unwrap();
    assert_eq!(t[at + 1], "say  \"four\"", "the tone first, then the line: {t:?}");
}

#[tokio::test(start_paused = true)]
async fn speech_and_tones_say_the_words_after_the_tone_as_long_as_it_is_set() {
    let h = start(FormattingSettings { indent_tone_duration: 100, ..reporting(SpeechAndTones) }, Language::English);
    assert_eq!(toned(&h).await, ["4 space  four", "2 tab  two", "73 space  deep", "no indent  blank"]);
    assert_eq!(h.cues(), ["beep 246.94Hz 100ms", "beep 277.18Hz 100ms", "beep 220.00Hz 100ms"]);
}

#[tokio::test(start_paused = true)]
async fn a_tone_that_cannot_be_heard_says_nothing_in_its_place() {
    let h = start(reporting(Tones), Language::English);
    h.audio.store(false, Ordering::SeqCst);
    assert_eq!(toned(&h).await, ["four", "two", "73 space  deep", "blank"]);
    assert!(h.cues().is_empty());
}

#[tokio::test(start_paused = true)]
async fn runs_are_said_one_by_one_and_compared_as_they_are_written() {
    let h = start(reporting(Speech), Language::English);
    h.provider.set_text(&node(NOTES), "x\n  \t  a\n\u{a0}\u{a0}b\n  c\n  d\n    \n", 0);
    h.focus(NOTES).await;
    let mut said = Vec::new();
    for at in [2, 9, 13, 17, 21] {
        said.push(h.down(NOTES, at).await);
    }
    // No-break spaces are spaces in words, and another indentation than spaces.
    assert_eq!(said, ["2 space  tab  2 space  a", "2 space  b", "2 space  c", "d", "4 space  blank"]);
}

#[tokio::test(start_paused = true)]
async fn each_item_of_the_indentation_is_spoken_apart_from_the_line_with_no_comma() {
    let h = start(reporting(Speech), Language::English);
    h.provider.set_text(&node(NOTES), "x\n  \t  a\n    \n", 0);
    h.focus(NOTES).await;
    // Written as NVDA's tests write its chunks: two spaces, no comma.
    assert_eq!(h.down(NOTES, 2).await, "2 space  tab  2 space  a");
    // The speech backend is handed each of them as a part of its own, in order.
    let parts = h.recording.texts();
    assert_eq!(parts[parts.len() - 4..], ["2 space  ", "tab  ", "2 space  ", "a"]);
    assert_eq!(h.down(NOTES, 9).await, "4 space  blank");
    let parts = h.recording.texts();
    assert_eq!(parts[parts.len() - 2..], ["4 space  ", "blank"]);
    // A line with no indentation said is one part, as it always was.
    assert_eq!(h.down(NOTES, 14).await, "no indent  blank");
    assert_eq!(h.arrow(NOTES, MoveUnit::Line, 0).await, "x");
    assert_eq!(h.recording.texts().last().map(String::as_str), Some("x"));
}

#[tokio::test(start_paused = true)]
async fn focus_says_the_indentation_of_its_line_only_when_it_has_some() {
    let h = start(reporting(Speech), Language::English);
    h.focus(SAVE).await;
    h.focus(NOTES).await;
    assert_eq!(h.last(), "Notes, edit, multi-line, 4 space  four");
    assert_eq!(h.down(NOTES, 9).await, "tab  one tab");
    h.focus(CODE).await;
    assert_eq!(h.last(), "Code, edit, multi-line");
    // Come back to, the text is new again: what it says is said again.
    h.provider.set_text(&node(NOTES), NOTES_TEXT, 9);
    h.focus(NOTES).await;
    assert_eq!(h.last(), "Notes, edit, multi-line, tab  one tab");
    // With something selected, what is selected is said, not the line.
    h.provider.set_selection(&node(NOTES), Some((0, 4)));
    h.focus(SAVE).await;
    h.focus(NOTES).await;
    assert_eq!(h.last(), "Notes, edit, multi-line, one tab, selected");
}

#[tokio::test(start_paused = true)]
async fn the_line_read_again_does_not_say_it_again() {
    let h = start(reporting(Speech), Language::English);
    h.focus(CODE).await;
    assert_eq!(h.down(CODE, 9).await, "tab  hello");
    assert_eq!(h.command("read.line", 1).await, "hello");
    // Twice: spelled as it is written, the tab by its name, and no indentation before it.
    assert_eq!(h.command("read.line", 2).await, "tab  h  e  l  l  o");
    // Coming back to a line whose indentation was said last.
    h.down(CODE, 16).await;
    assert_eq!(h.command("read.line", 1).await, "blank");
    h.down(CODE, 17).await;
    assert_eq!(h.command("read.line", 1).await, "world");
}

#[tokio::test(start_paused = true)]
async fn the_empty_last_line_a_toolkit_answers_with_an_error_is_a_line_all_the_same() {
    for ignore_blank_lines in [false, true] {
        let h = start(FormattingSettings { ignore_blank_lines, ..reporting(Speech) }, Language::English);
        h.provider.set_no_line_past_end(true);
        h.provider.set_text(&node(NOTES), "\tfoo\n", 0);
        h.focus(NOTES).await;
        assert!(h.last().ends_with("Notes, edit, multi-line, tab  foo"), "{}", h.last());
        if ignore_blank_lines {
            // Blank: nothing said of it, and what was said last stays.
            assert_eq!(h.down(NOTES, 5).await, "blank");
            assert_eq!(h.arrow(NOTES, MoveUnit::Page, 0).await, "foo");
            continue;
        }
        assert_eq!(h.down(NOTES, 5).await, "no indent  blank");
        assert_eq!(h.down(NOTES, 0).await, "tab  foo");
        // Auri+Up there: its first press reads it as a line, the second spells it.
        h.provider.set_text(&node(NOTES), "\tfoo\n", 5);
        assert_eq!(h.command("read.line", 1).await, "no indent  blank");
        assert_eq!(h.command("read.line", 2).await, "blank");
        // By character: no indentation.
        h.down(NOTES, 0).await;
        assert_eq!(h.arrow(NOTES, MoveUnit::Character, 5).await, "blank");
        assert_eq!(h.down(NOTES, 0).await, "foo");
    }
}

#[tokio::test(start_paused = true)]
async fn characters_words_and_paragraphs_say_nothing_of_it_and_leave_it_as_it_was() {
    let h = start(reporting(Speech), Language::English);
    h.focus(CODE).await;
    h.down(CODE, 9).await;
    assert_eq!(h.arrow(CODE, MoveUnit::Character, 10).await, "h");
    let word = h.arrow(CODE, MoveUnit::Word, 15).await;
    assert!(!word.contains("indent") && !word.contains(", "), "{word}");
    assert_eq!(h.down(CODE, 16).await, "no indent  blank");
    // Control+Down to the next paragraph: its text alone.
    assert_eq!(h.arrow(CODE, MoveUnit::Paragraph, 17).await, "world");
    assert_eq!(h.arrow(CODE, MoveUnit::Character, 18).await, "w");
    // What was said last is still the blank line's.
    assert_eq!(h.down(CODE, 17).await, "tab  world");
}

#[tokio::test(start_paused = true)]
async fn say_all_says_nothing_of_it() {
    let h = start(reporting(SpeechAndTones), Language::English);
    h.focus(CODE).await;
    h.command("read.say-all", 1).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let said = h.said();
    // Lines without the end of a sentence are spoken as one, as NVDA's say all speaks them.
    assert!(said.iter().any(|s| s == "def foo hello world def bar"), "{said:?}");
    assert!(!said.iter().any(|s| s.contains("tab") || s.contains("indent")), "{said:?}");
    assert!(h.cues().is_empty(), "{:?}", h.cues());
}

#[tokio::test(start_paused = true)]
async fn report_formatting_says_the_lines_indentation_first_whatever_the_setting() {
    let h = start(reporting(Off), Language::English);
    h.focus(CODE).await;
    assert_eq!(h.down(CODE, 9).await, "hello");
    assert_eq!(h.command("read.formatting", 1).await, "tab");
    h.down(CODE, 1).await;
    assert_eq!(h.command("read.formatting", 1).await, "No formatting information");
    // It said nothing of what was said last: the indented line is news to the line keys.
    h.command("formatting.cycle-line-indentation", 1).await;
    assert_eq!(h.down(CODE, 9).await, "tab  hello");
    assert_eq!(h.command("read.formatting", 1).await, "tab");
    assert_eq!(h.command("read.line", 1).await, "hello");
}

/// Enter after `def foo():`, the editor indenting the new line.
async fn enter(h: &Harness, text: &str, at: i32, inserted: &str) -> String {
    h.key(KeyCause::Enter);
    let mut chars: Vec<char> = text.chars().collect();
    let len = inserted.chars().count();
    chars.splice(at as usize..at as usize, inserted.chars());
    let now: String = chars.iter().collect();
    h.provider.set_text(&node(NOTES), &now, at + len as i32);
    let before = h.said().len();
    h.queue.push(AxEvent::now(EventKind::TextInserted { node: node(NOTES), start: at, length: len as i32, inserted: None }));
    h.queue.push(AxEvent::now(EventKind::CaretMoved { node: node(NOTES), offset: at + len as i32 }));
    h.settle().await;
    h.said()[before..].join(" | ")
}

#[tokio::test(start_paused = true)]
async fn a_new_line_the_editor_indented_says_its_indentation_where_it_changed() {
    let h = start(reporting(Speech), Language::English);
    h.provider.set_text(&node(NOTES), "def foo():", 10);
    h.focus(NOTES).await;
    assert_eq!(enter(&h, "def foo():", 10, "\n    ").await, "4 space");
    let text = h.provider.text(&node(NOTES)).unwrap();
    assert_eq!(enter(&h, &text, 15, "\n    ").await, "", "the same indentation again: nothing, and no \"blank\"");
    let text = h.provider.text(&node(NOTES)).unwrap();
    assert_eq!(enter(&h, &text, 20, "\n").await, "", "not indented: nothing new");
}

#[tokio::test(start_paused = true)]
async fn tones_only_sound_while_auri_talks() {
    let h = start(reporting(SpeechAndTones), Language::English);
    h.focus(CODE).await;
    // On demand: the line keys say nothing; what was said last is the line's all the same.
    h.command("speech.mode", 1).await;
    assert_eq!(h.down(CODE, 9).await, "");
    assert_eq!(h.command("read.line", 1).await, "hello");
    h.down(CODE, 16).await;
    // Onto the next line by character, which leaves what was said last.
    h.arrow(CODE, MoveUnit::Character, 17).await;
    assert_eq!(h.command("read.line", 1).await, "tab  world", "words, and no tone");
    assert!(h.cues().is_empty(), "{:?}", h.cues());
}
