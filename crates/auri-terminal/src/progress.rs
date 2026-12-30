//! Lines a command writes over and over: a bar, a percentage, a mark that
//! turns, a time that counts. What changes in such a line is no text to be
//! read: scraps of figures and of a bar. From two looks at a terminal this
//! tells what was written new, how far a bar is, and what only counts.

use crate::widgets::{bar, clean, stated};

/// How far something in a terminal is.
#[derive(Clone, Debug, PartialEq)]
pub struct Meter {
    /// What stands before it: "Receiving objects".
    pub name: String,
    pub percent: f64,
}

/// What was written between two looks, when lines were written over.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Written {
    /// New lines, and what a line grew by.
    pub lines: Vec<String>,
    pub meters: Vec<Meter>,
    /// A line that says other words now: one that may be written over again shortly.
    pub status: Option<String>,
}

/// Lines at the bottom that are looked at for being written over: the
/// status of a program is a line, or a few, not a screen.
const MOST_STATUS: usize = 24;
/// Lines compared at most while looking for how far a terminal scrolled: a
/// text of thousands of alike lines is taken as text after text.
const MOST_COMPARED: usize = 200_000;

/// Marks that turn while a program works.
fn turns(c: char) -> bool {
    matches!(c, '\u{2800}'..='\u{28ff}' | '◐' | '◓' | '◑' | '◒' | '◴' | '◷' | '◶' | '◵' | '✢' | '✳' | '✶' | '✻' | '✽' | '✺' | '⏳' | '⌛')
}

/// Units that follow a figure, and change as it grows.
fn unit(word: &str) -> bool {
    const UNITS: &[&str] = &[
        "b", "kb", "mb", "gb", "tb", "kib", "mib", "gib", "tib", "k", "m", "g", "t", "s", "ms", "h", "d", "sec", "secs", "min", "mins", "bytes",
        "eta", "bps", "kbit", "mbit", "gbit",
    ];
    UNITS.contains(&word.to_lowercase().as_str())
}

/// The words of a line, without figures, units and what bars are drawn with.
fn words(line: &str) -> Vec<&str> {
    line.split(|c: char| !c.is_alphabetic()).filter(|word| word.chars().count() > 1 && !unit(word)).collect()
}

/// `3/10`, `3 of 10` or `1.5/3.2`: the two figures.
fn fraction(line: &str) -> Option<(f64, f64)> {
    let figure = |c: char| c.is_ascii_digit() || c == '.';
    let marks = line.match_indices('/').map(|(at, _)| (at, at + 1)).chain(line.match_indices(" of ").map(|(at, _)| (at, at + 4)));
    marks.into_iter().find_map(|(end, start)| {
        let before = &line[line[..end].trim_end_matches(figure).len()..end];
        let after = &line[start..start + line[start..].find(|c| !figure(c)).unwrap_or(line.len() - start)];
        // Not a date.
        let alone = !line[..end - before.len()].ends_with('/') && !line[start + after.len()..].starts_with('/');
        let (n, m) = (before.parse::<f64>().ok()?, after.parse::<f64>().ok()?);
        (alone && n <= m && m > 1.0).then_some((n, m))
    })
}

/// A bar of one line whose rest is told by its colour alone: how far it is,
/// from its half character or from the figures beside it.
fn coloured(line: &str) -> Option<f64> {
    let cells = || line.chars().filter(|c| "━╸╺".contains(*c));
    let end = cells().position(|c| c != '━').map(|at| 100.0 * at as f64 / cells().count() as f64);
    fraction(line).map(|(n, m)| 100.0 * n / m).or(end)
}

/// The rows `curl` writes over tell the percentage twice, without its sign.
fn curl(line: &str) -> Option<f64> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    let row = fields.len() >= 11 && fields[0] == fields[2] && fields.iter().all(|f| f.starts_with(|c: char| c.is_ascii_digit() || c == '-'));
    fields.first().filter(|_| row)?.parse().ok().filter(|p| (0.0..=100.0).contains(p))
}

/// Percentages that tell how full or how busy something is, not how far.
fn gauge(line: &str) -> bool {
    const GAUGES: &[&str] = &["cpu", "mem", "memory", "ram", "swap", "disk", "battery", "usage", "load", "humidity", "volume", "brightness"];
    words(line).iter().any(|word| GAUGES.contains(&word.to_lowercase().as_str()))
}

/// What a bar or a percentage is of: the words before it.
fn name(line: &str) -> String {
    let of_name = |token: &&str| {
        let mut letters = token.split(|c: char| !c.is_alphabetic()).filter(|part| !part.is_empty()).peekable();
        letters.peek().is_some() && !letters.all(unit) && !token.starts_with(['[', '|', '('])
    };
    let words: Vec<&str> = line.split_whitespace().skip_while(|token| token.chars().all(turns)).take_while(of_name).collect();
    clean(&words.join(" ")).trim_end_matches([':', '-', '.', ',']).to_string()
}

/// How far the bar or the percentage of a line is; `was`: what the line said before.
pub(crate) fn meter(line: &str, was: Option<&str>, unfinished: bool) -> Option<Meter> {
    let counted = || {
        let ((n, m), (before, of)) = (fraction(line)?, fraction(was?)?);
        (m == of && n >= before).then_some(100.0 * n / m)
    };
    let said = || stated(line).filter(|_| (unfinished || was.is_some_and(|was| stated(was).is_some())) && !gauge(line));
    let drawn = || if line.contains('━') && stated(line).is_none() { coloured(line) } else { bar(line) };
    let percent = drawn().or_else(said).or_else(|| curl(line)).or_else(counted)?;
    Some(Meter { name: name(line), percent: percent.round() })
}

/// True when `now` is what `was` became by being written over.
fn alike(was: &str, now: &str) -> bool {
    let token = |line: &'_ str| line.split_whitespace().next().filter(|t| t.contains(char::is_alphabetic)).map(str::to_string);
    if token(was).is_some() && token(was) == token(now) {
        return true;
    }
    match (words(was).first(), words(now).first()) {
        (Some(a), Some(b)) => a == b,
        (None, None) => !was.trim().is_empty() && !was.contains(char::is_alphabetic) && !now.contains(char::is_alphabetic) || curl(now).is_some(),
        _ => bar(was).is_some() && bar(now).is_some(),
    }
}

/// The lines of a text without the blank ones it ends in.
fn rows(text: &str) -> Vec<&str> {
    let mut rows: Vec<&str> = text.split('\n').map(str::trim_end).collect();
    while rows.last().is_some_and(|row| row.is_empty()) {
        rows.pop();
    }
    rows
}

/// Fewer columns than any terminal has: a line is never cut off after less of it.
pub const NARROWEST: usize = 20;

/// Whether `now` is what is left of the line `then` at the top of a screen
/// that scrolled. A terminal gives a line that is wider than itself as one
/// line, and of one whose first rows are out of sight only the rest.
pub fn is_rest_of(now: &str, then: &str) -> bool {
    !now.is_empty() && then.strip_suffix(now).is_some_and(|gone| gone.chars().count() >= NARROWEST)
}

/// What was written between two looks at a terminal, when lines of it were
/// written over or hold bars; `None` when it only wrote text after text.
/// `caret`: the line the caret is on.
pub fn written(old: &str, new: &str, caret: usize) -> Option<Written> {
    let (old, new) = (rows(old), rows(new));
    // How far it scrolled: as many lines as can be are where they were.
    let same = |by: usize| old[by..].iter().zip(&new).enumerate().take_while(|(at, (a, b))| a == b || *at == 0 && is_rest_of(b, a)).count();
    let first = old.len().saturating_sub(MOST_STATUS.max(new.len()));
    let (mut by, mut kept, mut left) = (first, 0, MOST_COMPARED);
    for at in first..=old.len() {
        let alike = same(at);
        left = left.checked_sub(alike + 1)?;
        if alike > kept {
            (by, kept) = (at, alike);
        }
    }
    let (gone, came) = (&old[by + kept..], &new[kept..]);
    if gone.len() > MOST_STATUS || came.is_empty() {
        return None;
    }
    // Rows of figures are alike whatever they say: they are written over only
    // where the text above them stayed, not where rows of them went by.
    let stayed = kept > 0 || old.len() == 1;
    let figures = |line: &str| !line.contains(char::is_alphabetic) && bar(line).is_none();
    let mut left: Vec<Option<&str>> = gone.iter().copied().map(Some).collect();
    let mut found = Written::default();
    let mut over = false;
    for (at, line) in came.iter().enumerate() {
        // The line it was: at the same place, at the same place from the bottom, or any that is left.
        let below = (at + gone.len()).checked_sub(came.len());
        let places = [Some(at), below].into_iter().flatten().chain(0..gone.len());
        let was = places
            .filter(|i| *i < gone.len())
            .find(|i| left[*i].is_some_and(|was| was == *line || (stayed || !figures(was)) && alike(was, line) || *i == at && !was.is_empty() && line.starts_with(was)))
            .and_then(|i| left[i].take());
        if was == Some(line) || line.is_empty() {
            continue;
        }
        let unfinished = kept + at == caret;
        if let Some(meter) = meter(line, was, unfinished) {
            over = true;
            found.meters.push(meter);
            continue;
        }
        match was {
            // It grew: by dots that count, or by words.
            Some(was) if line.starts_with(was) => {
                let more = line[was.len()..].trim();
                let counts = !more.is_empty() && more.chars().all(|c| "․.·•#=*…".contains(c));
                over |= counts;
                if !counts {
                    found.lines.push(more.to_string());
                }
            }
            Some(was) => {
                over = true;
                if words(was) != words(line) {
                    let said = clean(line.trim_matches(|c: char| turns(c) || c.is_whitespace()));
                    // More was written below it: it is not written over again.
                    if came.len() > gone.len() && !unfinished {
                        found.lines.push(said);
                    } else {
                        found.status = Some(said);
                    }
                }
            }
            // It works on something: the mark that is going to turn is no text.
            None if line.starts_with(turns) => {
                over = true;
                found.lines.push(clean(line.trim_start_matches(turns)));
            }
            None => found.lines.push(line.to_string()),
        }
    }
    over.then_some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is told of a terminal that showed `old` and shows `new`, the caret on its last line.
    fn told(old: &str, new: &str) -> Option<Written> {
        written(old, new, new.trim_end_matches('\n').matches('\n').count())
    }

    #[track_caller]
    fn at(old: &str, new: &str, name: &str, percent: f64) {
        let told = told(old, new).expect("a line written over");
        assert_eq!((told.lines.as_slice(), told.status.as_deref()), ([].as_slice(), None));
        assert_eq!(told.meters, [Meter { name: name.into(), percent }]);
    }

    #[test]
    fn output_like_what_stands_above_it_is_no_line_written_over() {
        let long = format!("# {}", "a file shown for the second time ".repeat(4));
        let (_, rest) = long.split_at(80);
        // The first row of the long line scrolled out of sight.
        assert_eq!(told(&format!("$ cat f\n{long}\nset x\n$ cat f"), &format!("{rest}\nset x\n$ cat f\n{long}\nset x\n$ ")), None);
    }

    #[test]
    fn a_bar_that_goes_on_is_its_percentage() {
        at("$ x\n[#####-----] 50%", "$ x\n[######----] 60%", "", 60.0);
        at("$ x", "$ x\n[#####-----] 50%", "", 50.0);
        at("$ wget\nfile.iso   5%[>       ] 10.1M  3.0MB/s", "$ wget\nfile.iso   16%[====>   ] 12.4M  3.1MB/s", "file.iso", 16.0);
        at("$ apt\nProgress: [ 45%] [#########...........]", "$ apt\nProgress: [ 50%] [##########..........]", "Progress", 50.0);
        at("   ━━━━━━━━━━━━━━━━━━━━ 12.4/30.1 MB 3.1 MB/s eta 0:00:06", "   ━━━━━━━━━━━━━━━━━━━━ 15.4/30.1 MB 3.1 MB/s eta 0:00:05", "", 51.0);
        at("    Building [=====>              ] 23/100: serde, syn", "    Building [======>             ] 26/100: libc", "Building", 35.0);
    }

    #[test]
    fn figures_alone_tell_it_where_a_line_is_written_over() {
        at(
            "$ git\nReceiving objects:  45% (450/1000), 1.2 MiB | 2.0 MiB/s",
            "$ git\nReceiving objects:  52% (520/1000), 1.4 MiB | 2.0 MiB/s",
            "Receiving objects",
            52.0,
        );
        at("[23/460] Building CXX object a.o", "[46/460] Building CXX object b.o", "", 10.0);
        at(
            " 45  100M   45 45.2M    0     0  12.3M      0  0:00:08  0:00:03  0:00:05 12.3M",
            " 57  100M   57 57.2M    0     0  12.3M      0  0:00:08  0:00:04  0:00:04 12.3M",
            "",
            57.0,
        );
        // How busy something is, is no progress.
        assert_eq!(told("cpu 45%", "cpu 52%"), Some(Written::default()));
        // A line that is finished and says a percentage is text.
        assert_eq!(written("$ test", "$ test\n98% of the tests passed\n$ ", 2), None);
    }

    #[test]
    fn what_only_counts_or_turns_is_nothing() {
        for (old, new) in [
            ("⠙ Installing", "⠹ Installing"),
            ("Working |", "Working /"),
            ("Thinking (3s)", "Thinking (4s)"),
            ("912 MB copied, 5 s, 240 MB/s", "1.2 GB copied, 6 s, 241 MB/s"),
            ("frame=  120 fps= 30 size=  10kB time=00:00:04", "frame=  150 fps= 30 size=  12kB time=00:00:05"),
            ("Waiting...", "Waiting....."),
        ] {
            assert_eq!(told(old, new), Some(Written::default()), "{new}");
        }
    }

    #[test]
    fn lines_above_a_bar_are_said_without_it() {
        let told_of = told(
            "$ cargo build\n   Compiling a v1\n    Building [==>       ] 2/10: a, b",
            "$ cargo build\n   Compiling a v1\n   Compiling b v2\n    Building [===>      ] 3/10: b",
        )
        .unwrap();
        assert_eq!(told_of.lines, ["   Compiling b v2"]);
        assert_eq!(told_of.meters.len(), 1);
        // The terminal scrolled meanwhile.
        let scrolled = told("one\ntwo\nthree\nPulling [==>       ]", "two\nthree\nfour\nPulling [====>     ]").unwrap();
        assert_eq!((scrolled.lines, scrolled.meters[0].name.as_str()), (vec!["four".to_string()], "Pulling"));
        // One is done, the next has begun.
        let next = told("Receiving objects:  90% (9/10)", "Receiving objects: 100% (10/10), done.\nResolving deltas:  10% (1/10)").unwrap();
        assert_eq!(next.lines.len(), 0);
        assert_eq!(
            next.meters.iter().map(|m| (m.name.as_str(), m.percent)).collect::<Vec<_>>(),
            [("Receiving objects", 100.0), ("Resolving deltas", 10.0)]
        );
    }

    #[test]
    fn several_bars_have_their_names() {
        let old = "a1b2c3: Downloading [==>       ]  2MB/10MB\nd4e5f6: Waiting";
        let new = "a1b2c3: Downloading [====>     ]  4MB/10MB\nd4e5f6: Downloading [>         ]  1MB/10MB";
        let told = told(old, new).unwrap();
        assert_eq!(told.meters.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["a1b2c3: Downloading", "d4e5f6: Downloading"]);
    }

    #[test]
    fn a_line_with_other_words_is_a_status() {
        let told_of = told("⠙ Fetching index", "⠹ Fetching packages").unwrap();
        assert_eq!(told_of.status.as_deref(), Some("Fetching packages"));
        let done = told("⠙ Fetching index", "✔ Fetching finished\n$ ").unwrap();
        assert_eq!((done.status, done.lines), (None, vec!["✔ Fetching finished".to_string(), "$".to_string()]));
    }

    #[test]
    fn text_after_text_is_text() {
        assert_eq!(told("$ ls", "$ ls\nmusic\npictures\n$ "), None);
        assert_eq!(told("$ make\none", "$ make\none two\nthree"), None);
        assert_eq!(told("", ""), None);
        assert_eq!(told("a\nb", "c\nd"), None);
        // Rows of figures that went by, not a counter: nothing above them stayed.
        let rows = |from: u32, to: u32| (from..=to).map(|n| n.to_string()).collect::<Vec<_>>().join("\n");
        assert_eq!(told(&rows(1, 20), &format!("{}\n$ ", rows(50, 80))), None);
        assert_eq!(told(&format!("$ seq 80\n{}", rows(1, 2)), &format!("{}\n$ ", rows(50, 80))), None);
        assert_eq!(told("$ x\n12", "$ x\n13"), Some(Written::default()));
    }

    #[test]
    fn thousands_of_alike_lines_are_soon_compared() {
        let old = "y\n".repeat(20_000);
        let started = std::time::Instant::now();
        assert_eq!(told(&old, &format!("{}n\n", &old[2..])), None);
        assert!(started.elapsed() < std::time::Duration::from_secs(1), "took {:?}", started.elapsed());
    }
}
