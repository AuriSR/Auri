//! What runs on a thread of MathCAT: its rules and preferences, then what is
//! asked of it, one after the other.

use super::*;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// The most of an error of MathCAT that is kept: it may hold the formula.
const MAX_ERROR: usize = 200;

pub(super) enum Job {
    Read(String),
    Open(String),
    Navigate(String),
    Copy(CopyAs),
}

pub(super) fn run(asked: mpsc::Receiver<Asked>) {
    let ready = guarded(start);
    if let Err(error) = &ready {
        tracing::warn!(%error, "MathCAT did not start");
    }
    let mut set: Option<Preferences> = None;
    for (job, preferences, reply) in asked {
        // Nobody waits for it any more: the formula was passed long ago.
        // One that the user moves in is still moved in.
        if reply.is_closed() && matches!(job, Job::Read(_)) {
            continue;
        }
        let answer = ready.clone().and_then(|()| {
            guarded(|| {
                if set.as_ref() != Some(&preferences) {
                    set = None;
                    prefer(&preferences)?;
                    set = Some(preferences.clone());
                }
                perform(job, &preferences)
            })
        });
        if answer.is_err() {
            // What failed may have left another braille code set, as copying sets one: all are set again.
            set = None;
        }
        let _ = reply.send(answer);
    }
}

/// `work`, a panic in it being an error: MathCAT is asked again after it.
fn guarded<T>(work: impl FnOnce() -> Result<T, MathError>) -> Result<T, MathError> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| Err(MathError::Engine("panicked".into())))
}

fn start() -> Result<(), MathError> {
    keep_panic_hook();
    // The rules in the program itself.
    libmathcat::set_rules_dir("Rules").map_err(engine)?;
    for (name, value) in [("TTS", "None"), ("Impairment", "Blindness"), ("Overview", "false"), ("BrailleNavHighlight", "EndPoints")] {
        libmathcat::set_preference(name, value).map_err(engine)?;
    }
    Ok(())
}

/// MathCAT puts a panic hook of its own in place of the program's when it is
/// first called. It is made to do so here, once, and both are kept.
fn keep_panic_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let ours = std::panic::take_hook();
        libmathcat::init_panic_handler();
        let theirs = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            theirs(info);
            ours(info);
        }));
    });
}

fn prefer(p: &Preferences) -> Result<(), MathError> {
    let zoom = if p.auto_zoom_out { "true" } else { "false" };
    for (name, value) in [
        ("Language", p.language.as_str()),
        ("SpeechStyle", &p.speech_style),
        ("Verbosity", &p.verbosity),
        ("NavMode", &p.navigation_mode),
        ("NavVerbosity", &p.navigation_verbosity),
        ("AutoZoomOut", zoom),
        ("BrailleCode", &p.braille_code),
    ] {
        libmathcat::set_preference(name, value).map_err(engine)?;
    }
    Ok(())
}

fn perform(job: Job, preferences: &Preferences) -> Answer {
    match job {
        Job::Read(mathml) => {
            libmathcat::set_mathml(mathml).map_err(engine)?;
            let speech = spoken(&libmathcat::get_spoken_text().map_err(engine)?);
            Ok(Read { speech, braille: braille("") })
        }
        Job::Open(mathml) => {
            libmathcat::set_mathml(mathml).map_err(engine)?;
            navigate("ZoomIn")
        }
        Job::Navigate(command) => navigate(&command),
        Job::Copy(copy_as) => copied(copy_as, preferences).map(|speech| Read { speech, braille: String::new() }),
    }
}

fn navigate(command: &str) -> Answer {
    let speech = spoken(&libmathcat::do_navigate_command(command).map_err(engine)?);
    // All of the formula, the part the user is on marked with dots 7 and 8.
    let at = libmathcat::get_navigation_mathml_id().map(|(id, _)| id).unwrap_or_default();
    Ok(Read { speech, braille: braille(&at) })
}

/// The braille of the formula. Speech does not wait on it: without it there is none.
fn braille(at: &str) -> String {
    // MathCAT's words of the error may hold the formula: they are not kept in the journal.
    libmathcat::get_braille(at).unwrap_or_else(|_| {
        tracing::debug!("no braille of a formula");
        String::new()
    })
}

fn copied(copy_as: CopyAs, preferences: &Preferences) -> Result<String, MathError> {
    let code = match copy_as {
        CopyAs::Latex => "LaTeX",
        CopyAs::AsciiMath => "ASCIIMath",
        CopyAs::Speech => return libmathcat::do_navigate_command("ReadCurrent").map(|s| spoken(&s)).map_err(engine),
        CopyAs::MathMl => return libmathcat::get_navigation_mathml().map(|(mathml, _)| standalone(&mathml)).map_err(engine),
    };
    libmathcat::set_preference("BrailleCode", code).map_err(engine)?;
    let text = libmathcat::get_navigation_braille().map_err(engine);
    libmathcat::set_preference("BrailleCode", preferences.braille_code.as_str()).map_err(engine)?;
    text.map(|t| t.trim().to_string())
}

/// MathML that stands by itself: a `math` element with its name space,
/// without the marks MathCAT put in it.
fn standalone(mathml: &str) -> String {
    let mut out = String::with_capacity(mathml.len());
    let mut rest = mathml.trim();
    // The attributes `id` and `data-…` are MathCAT's; the text between tags is left as it is.
    while let Some(open) = rest.find('<') {
        let (text, tag) = rest.split_at(open);
        out.push_str(text);
        let end = tag.find('>').map_or(tag.len(), |e| e + 1);
        out.push_str(&without_marks(&tag[..end]));
        rest = &tag[end..];
    }
    out.push_str(rest);
    const SPACE: &str = "<math xmlns='http://www.w3.org/1998/Math/MathML'";
    match out.strip_prefix("<math") {
        Some(_) if out.split('>').next().is_some_and(|t| t.contains("xmlns")) => out,
        Some(rest) => format!("{SPACE}{rest}"),
        None => format!("{SPACE}>{out}</math>"),
    }
}

/// A tag without the attributes `id` and `data-…`.
fn without_marks(tag: &str) -> String {
    let mut out = String::with_capacity(tag.len());
    let mut rest = tag;
    while let Some(space) = rest.find(' ') {
        out.push_str(&rest[..space]);
        let attribute = &rest[space..];
        let Some(equals) = attribute.find('=') else { return out + attribute };
        let quote = attribute[equals + 1..].chars().next().filter(|c| matches!(c, '\'' | '"'));
        let Some(end) = quote.and_then(|q| attribute[equals + 2..].find(q)).map(|e| equals + 2 + e + 1) else { return out + attribute };
        let name = attribute[..equals].trim();
        if name != "id" && !name.starts_with("data-") {
            out.push_str(&attribute[..end]);
        }
        rest = &attribute[end..];
    }
    out + rest
}

/// MathCAT's words without the pauses they start and end with, one space between them.
fn spoken(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    text.trim_matches([' ', ',', ';']).to_string()
}

fn engine(error: impl std::fmt::Display) -> MathError {
    let text = error.to_string();
    MathError::Engine(text.lines().next().unwrap_or_default().trim().chars().take(MAX_ERROR).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_copied_as_mathml_that_stands_by_itself() {
        let part = "<mfrac data-from-mathml='mfrac' id='M1-2' linethickness='0'>\n<mi id=\"a>b\">x = 1</mi></mfrac>";
        assert_eq!(standalone("<mi id='q'>x</mi>"), "<math xmlns='http://www.w3.org/1998/Math/MathML'><mi>x</mi></math>");
        assert!(standalone(&part.replace("a>b", "ab")).contains("<mfrac linethickness='0'>\n<mi>x = 1</mi></mfrac>"));
        assert_eq!(standalone("<math xmlns='y' id='z'><mi>x</mi></math>"), "<math xmlns='y'><mi>x</mi></math>");
    }
}
