//! What is new in a release, for the user to read before it is installed.
//!
//! Every release carries `CHANGELOG.md`. Of each version that is newer than the Auri that runs, the first sentence of
//! each entry is taken, in plain text and as a line of its own: a user who skipped a version hears of that one too.

use crate::Version;

/// The file of a release that says what is new.
pub(crate) const FILE: &str = "CHANGELOG.md";
/// The longest such file read, in bytes, and the longest text made of it, in characters.
pub(crate) const MOST_FILE: u64 = 1024 * 1024;
const MOST_TEXT: usize = 20_000;

/// What `changelog` says is new after the Auri that calls itself `running`, up to `newest`. With more than one
/// version, a line with its number stands above what is new in each.
pub(crate) fn since(changelog: &str, running: &str, newest: Version) -> String {
    let mut versions: Vec<(Version, Vec<String>)> = Vec::new();
    // Whether the lines read now belong to a version that is told, and to an entry of it.
    let (mut told, mut in_entry) = (false, false);
    for line in changelog.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            let version = heading.split_whitespace().next().and_then(Version::parse);
            let version = version.filter(|v| v.is_newer_than(running) && *v <= newest);
            (told, in_entry) = (version.is_some(), false);
            versions.extend(version.map(|v| (v, Vec::new())));
        } else if let (true, Some((_, entries))) = (told, versions.last_mut()) {
            if let Some(entry) = line.strip_prefix("- ") {
                entries.push(entry.trim().into());
                in_entry = true;
            } else if let (true, true, Some(entry)) = (in_entry, line.starts_with("  "), entries.last_mut()) {
                entry.push(' ');
                entry.push_str(line.trim());
            } else {
                in_entry = false;
            }
        }
    }
    versions.retain(|(_, entries)| !entries.is_empty());
    let several = versions.len() > 1;
    let mut text = String::new();
    for (version, entries) in versions {
        if several {
            text.push_str(&format!("Auri {version}\n"));
        }
        for entry in entries {
            let line = first_sentence(&plain(&entry)).to_string();
            if text.chars().count() + line.chars().count() > MOST_TEXT {
                return text.trim_end().into();
            }
            text.push_str(&line);
            text.push('\n');
        }
    }
    text.trim_end().into()
}

/// An entry without the marks of Markdown: a link is its words, and no control character is left.
fn plain(entry: &str) -> String {
    let mut out = String::with_capacity(entry.len());
    let mut rest = entry;
    while let Some(c) = rest.chars().next() {
        let link = (c == '[').then(|| rest.split_once("](").and_then(|(words, after)| Some((&words[1..], after.split_once(')')?.1)))).flatten();
        match link {
            Some((words, after)) if !words.contains(['[', ']']) => {
                out.push_str(words);
                rest = after;
                continue;
            }
            _ if c == '`' => {}
            _ if rest.starts_with("**") => rest = &rest[1..],
            _ if c.is_control() => out.push(' '),
            _ => out.push(c),
        }
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// The first sentence of `text`. It ends with a full stop, a question mark or an exclamation mark that a space and
/// the beginning of another sentence follow; not inside brackets.
fn first_sentence(text: &str) -> &str {
    let mut depth = 0i32;
    for (at, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            '.' | '!' | '?' if depth <= 0 => {
                let after = text[at + 1..].trim_start_matches(['"', ')']);
                let mut next = after.chars();
                if next.next() == Some(' ') && next.next().is_some_and(|c| c.is_uppercase() || c.is_ascii_digit() || matches!(c, '"' | '(')) {
                    return &text[..text.len() - after.len()];
                }
            }
            _ => {}
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHANGELOG: &str = "# Changes\n\nWhat is different.\n\n## Unreleased\n\n- Not out yet.\n\n## 1.4.0 - 2026-12-31\n\n\
        - Auri+Q asks what\n  to do, as [the guide](docs/x.md#Quit) says. It can be turned off.\n\
        - The command is `auri update install`. It needs **no** password.\n\n  A second part.\n\n\
        ## 1.3.0 - 2026-12-29\n\nThe words before the entries.\n\n- Reads version 2.5 of a file, e.g. a letter (see below. Really) well.\n\n\
        ## 1.2.0\n\n- Old news.\n";

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn the_first_sentence_of_each_entry_is_told_of_the_versions_that_are_new_to_the_user() {
        assert_eq!(since(CHANGELOG, "1.3.0", version("1.4.0")), "Auri+Q asks what to do, as the guide says.\nThe command is auri update install.");
        assert_eq!(
            since(CHANGELOG, "1.2.0", version("1.4.0")),
            "Auri 1.4.0\nAuri+Q asks what to do, as the guide says.\nThe command is auri update install.\n\
             Auri 1.3.0\nReads version 2.5 of a file, e.g. a letter (see below. Really) well."
        );
        assert_eq!(since(CHANGELOG, "1.4.0", version("1.4.0")), "");
        assert_eq!(since("<html>Not found</html>", "1.2.0", version("1.4.0")), "");
    }

    #[test]
    fn a_sentence_ends_where_another_begins() {
        for (text, first) in [
            ("Auri says \"Restart?\" Then it waits.", "Auri says \"Restart?\""),
            ("It takes 0.4 seconds. 34 languages do.", "It takes 0.4 seconds."),
            ("Said as \"Volume 0.4\", not more", "Said as \"Volume 0.4\", not more"),
            ("One (two. Three). Four.", "One (two. Three)."),
        ] {
            assert_eq!(first_sentence(text), first);
        }
    }

    #[test]
    fn what_is_no_link_or_mark_stays_and_a_very_long_text_is_cut() {
        assert_eq!(plain("a [b] (c) [d](e f"), "a [b] (c) [d](e f");
        assert_eq!(plain("a * b, [x](y) [z](w)\u{7}"), "a * b, x z ");
        let long = format!("## 2.0.0\n{}", "- Ünlü bir değişiklik daha.\n".repeat(5000));
        assert!(since(&long, "1.0.0", version("2.0.0")).chars().count() <= MOST_TEXT);
    }

    /// What the user is shown must be understood without the sentences after it: read it in the output of this test
    /// (`cargo test -p auri-update changelog -- --nocapture`) before a release.
    #[test]
    fn every_version_of_the_changelog_has_something_to_tell() {
        let changelog = include_str!("../../../CHANGELOG.md").replace("## Unreleased", "## 999.0.0");
        let told = since(&changelog, "1.0.0", version("999.0.0"));
        println!("{told}");
        assert!(told.contains("Auri 1.3.0\nThe Resource Monitor tells you") && told.contains("Auri 1.1.0\nAuri updates itself, as NVDA does.\n"));
        assert!(!told.contains(['`', '*']) && told.lines().all(|line| !line.trim().is_empty()), "{told}");
    }
}
