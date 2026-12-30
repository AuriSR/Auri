//! What Auri finds on the screens of real programs: every recording is
//! replayed, and what the tracker says after each key is compared with what
//! it said when the recording was last looked through (`tests/narration`).
//! `BLESS=1 cargo test -p auri-terminal --test behavior narration` writes them anew.


use auri_ax::{Role, State};
use auri_terminal::{Color, Element, Emulator, Event, Frame, Front, Glimpse, Ground, Key, Outside, Rows, Runs, Screen, Style, Tracker};
use std::fmt::Write;
use std::time::Duration;
use crate::support::Step;

fn kind(name: &str) -> Key {
    match name {
        "Return" => Key::Enter,
        "Tab" | "shift+Tab" => Key::Tab,
        "Up" | "Down" | "Left" | "Right" | "Home" | "End" | "Prior" | "Next" => Key::Move,
        "BackSpace" | "alt+BackSpace" => Key::Erase,
        "Delete" => Key::Delete,
        // Which character a key types is not known to Auri's core either: it says a key that types was pressed.
        "space" => Key::Typing(None),
        one if one.chars().count() == 1 => Key::Typing(None),
        _ => Key::Other,
    }
}

fn element(e: &Element) -> String {
    let mut out = format!("{:?} {:?}", e.role, e.name);
    for (state, word) in [(State::Checked, "checked"), (State::Expanded, "expanded"), (State::Collapsed, "collapsed")] {
        if e.states.contains(state) {
            write!(out, " {word}").unwrap();
        }
    }
    if matches!(e.role, Role::CheckBox | Role::RadioButton) && !e.states.contains(State::Checked) {
        out.push_str(" not checked");
    }
    if let Some(level) = e.level {
        write!(out, " level {level}").unwrap();
    }
    if let Some((index, of)) = e.position {
        write!(out, " {index} of {of}").unwrap();
    }
    if !e.text.is_empty() {
        write!(out, " [{}]", e.text).unwrap();
    }
    out
}

/// What Auri has of the screen: the text and the caret as a terminal gives
/// them, the colours as they are on the screen (a row in reverse video is
/// one with another ground, and nothing says how its words are drawn).
/// The program ends when it gives the terminal's own screen back.
fn from_outside(outside: &mut Outside, screen: &Screen, columns: usize, name: &str, ended: bool, from: From) -> Frame {
    let whole = Frame::of(screen);
    let runs = whole
        .lines
        .iter()
        .map(|line| {
            let width = line.width();
            let seen = |style: Style| match style.ground() {
                Ground::Exchanged => Style { bg: Color::Rgb(229, 229, 229), ..Style::default() },
                Ground::Of(bg) if style.has(Style::INVERSE) => Style { bg, ..Style::default() },
                Ground::Of(bg) => Style { fg: style.fg, bg, flags: 0 },
            };
            let mut runs: Runs = line.runs.iter().map(|(at, style)| (*at, seen(*style))).collect();
            runs.push((width as u16, Style::default()));
            runs
        })
        .collect();
    let front = Front { name: if ended { "bash" } else { name }.into(), shell: ended, raw: true, echo: false };
    let cursor = (from == From::Outside).then_some(whole.cursor_visible);
    outside.frame(Glimpse {
        rows: Rows::of(&whole.text(), whole.caret(), Some(columns)),
        columns: Some(columns),
        runs: Some(runs),
        front: Some(front),
        cursor,
    })
}

/// What is known of the screen a program draws.
#[derive(Clone, Copy, PartialEq, Eq)]
enum From {
    /// All the program wrote.
    Inside,
    /// What a terminal and the screen of an X session tell.
    Outside,
    /// What a terminal tells in a Wayland session: whether its cursor shows is not known.
    Wayland,
}

impl From {
    fn directory(self) -> &'static str {
        match self {
            From::Inside => "narration",
            From::Outside => "outside",
            From::Wayland => "wayland",
        }
    }
}

fn narrate(name: &str, from: From) -> String {
    let cast = crate::support::load(name);
    let mut seen = Outside::default();
    let mut alternate = false;
    let last_key = cast.steps.iter().rposition(|step| matches!(step, Step::Key(_))).unwrap_or(usize::MAX);
    if from != From::Inside {
        // The shell it was started from, for a program that takes the other screen.
        let mut ahead = Emulator::new(cast.columns, cast.rows);
        let takes = cast.steps.iter().any(|step| matches!(step, Step::Out(bytes) if { ahead.write(bytes); ahead.screen().is_alternate() }));
        if takes || name.starts_with("ask") {
            let front = Some(Front { name: "bash".into(), shell: true, raw: true, echo: false });
            seen.frame(Glimpse { rows: Rows::of("$ ls\nfiles\n$ program", 20, None), front, ..Glimpse::default() });
        }
    }
    let mut emulator = Emulator::new(cast.columns, cast.rows);
    let mut tracker = Tracker::new();
    let mut out = String::new();
    for (index, (step, at)) in cast.steps.iter().zip(&cast.at).enumerate() {
        let now = Duration::from_secs_f64(*at);
        match step {
            Step::Key(key) => {
                tracker.key(kind(key), now);
                writeln!(out, "key {key}").unwrap();
            }
            Step::Out(bytes) => {
                emulator.write(bytes);
                let screen = emulator.screen();
                alternate |= screen.is_alternate();
                let ended = (alternate && !screen.is_alternate()) || (name.starts_with("dialog_") && index > last_key);
                let frame = match from {
                    From::Inside => Frame::of(screen),
                    _ => from_outside(&mut seen, screen, cast.columns, name, ended, from),
                };
                let verdict = tracker.frame(frame, now);
                if verdict.lines {
                    writeln!(out, "  lines").unwrap();
                }
                for event in &verdict.events {
                    match event {
                        Event::Focus(path) => writeln!(out, "  focus: {}", path.iter().map(element).collect::<Vec<_>>().join(" > ")).unwrap(),
                        Event::Changed { after, .. } => writeln!(out, "  changed: {}", element(after)).unwrap(),
                        Event::Progress { name, percent } => writeln!(out, "  progress: {name:?} {percent}").unwrap(),
                        Event::Typed(typed) => writeln!(out, "  typed: {typed:?}").unwrap(),
                        Event::Wrote(text) => writeln!(out, "  wrote: {text:?}").unwrap(),
                        Event::Caret { unit, text } => writeln!(out, "  caret: {unit:?} {text:?}").unwrap(),
                    }
                }
            }
        }
    }
    out
}

fn compare(from: From) {
    let directory = crate::support::casts().parent().expect("tests").join(from.directory());
    let bless = std::env::var_os("BLESS").is_some();
    let mut wrong = Vec::new();
    let names = crate::support::all();
    assert!(!names.is_empty(), "the recordings are there");
    if !bless {
        // What was narrated of a recording that is no longer there is not kept.
        let mut kept: Vec<String> = std::fs::read_dir(&directory)
            .expect("the narrations")
            .filter_map(|e| e.ok()?.file_name().to_str()?.strip_suffix(".txt").map(str::to_string))
            .collect();
        kept.sort();
        assert_eq!(kept, names, "a narration for every recording, and for nothing else");
    }
    let new = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(from.directory());
    for name in names {
        let said = narrate(&name, from);
        let file = directory.join(format!("{name}.txt"));
        if bless {
            std::fs::create_dir_all(&directory).expect("the directory");
            std::fs::write(&file, &said).expect("written");
        } else if std::fs::read_to_string(&file).ok().as_deref() != Some(said.as_str()) {
            let _ = std::fs::create_dir_all(&new);
            let _ = std::fs::write(new.join(format!("{name}.txt")), &said);
            wrong.push(name);
        }
    }
    assert!(wrong.is_empty(), "narrated otherwise than before (what is narrated now is in {}): {wrong:?}", new.display());
}

#[test]
fn recordings_are_narrated_as_before() {
    compare(From::Inside);
}

/// The same recordings, with only what a terminal lets be seen from outside.
#[test]
fn what_is_seen_from_outside_is_narrated_as_before() {
    compare(From::Outside);
}

#[test]
fn what_is_known_in_a_wayland_session_is_narrated_as_before() {
    compare(From::Wayland);
}
