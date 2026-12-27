//! Whether a line that is not finished asks the user something: a choice, a
//! password, an answer. Told by its shape, not by its words, which are in
//! any language.

/// What stands in the last brackets of a line, when it ends in them.
fn bracketed(line: &str) -> Option<&str> {
    let line = line.trim_end_matches(|c: char| c.is_whitespace() || "?:".contains(c));
    let open = match line.chars().next_back()? {
        ']' => '[',
        ')' => '(',
        _ => return None,
    };
    let inside = &line[..line.len() - 1];
    Some(&inside[inside.rfind(open)? + 1..])
}

/// `[Y/n]`, `(yes/no/[fingerprint])`, `[E/h]`: answers to choose from.
fn choice(line: &str) -> bool {
    let answer = |part: &str| {
        let part = part.trim_matches(|c| "[]() ".contains(c));
        (1..=12).contains(&part.chars().count()) && part.chars().all(char::is_alphabetic)
    };
    bracketed(line).is_some_and(|inside| inside.contains('/') && inside.split('/').all(answer))
}

/// True for a line, up to the caret, that asks for an answer. `stands`: it
/// has stood there for a moment with nothing written after it: then what
/// ends as a question or a label does is one too.
pub fn asks(line: &str, stands: bool) -> bool {
    let text = line.trim_end();
    choice(text) || (stands && text.chars().any(char::is_alphanumeric) && text.ends_with(['?', ':', '>', '？', '：']))
}

/// True for a line, up to the caret, that is a prompt by its shape: for the
/// shell of another computer, of which nothing else is known.
pub fn prompts(line: &str) -> bool {
    let text = line.trim_end();
    let blanks = line.chars().count() - text.chars().count();
    // A figure before the mark: a percentage, a price.
    let figure = text.chars().rev().nth(1).is_some_and(|c| c.is_ascii_digit()) && text.ends_with('%');
    blanks == 1 && text.chars().count() <= 200 && text.ends_with(['$', '#', '%', '❯', '➜', '»', 'λ']) && !figure
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_told_by_their_shape() {
        for line in [
            ":: Proceed with installation? [Y/n] ",
            "Do you want to continue? [Y/n] ",
            "Kuruluma devam edilsin mi? [E/h] ",
            "Are you sure you want to continue connecting (yes/no/[fingerprint])? ",
            "Overwrite (y/N): ",
        ] {
            assert!(asks(line, false), "{line}");
        }
        for line in ["compiled src/main.rs (3/10)", "see [docs/a/b.md]", "[1/2]", "done (ok)", ""] {
            assert!(!asks(line, false), "{line}");
        }
    }

    #[test]
    fn a_question_that_stands_waits_for_an_answer() {
        assert!(!asks("Your name: ", false));
        assert!(asks("Your name: ", true));
        assert!(asks("What now?", true));
        assert!(!asks("Working", true));
        assert!(!asks(":", true));
    }

    #[test]
    fn prompts_of_another_computer() {
        for line in ["tester@server:~$ ", "root@server:/# ", "server% ", "~/files ❯ "] {
            assert!(prompts(line), "{line}");
        }
        for line in ["50% ", "costs 5$", "", "text "] {
            assert!(!prompts(line), "{line}");
        }
    }
}
