//! The words of SSML a program asks to be spoken (NVDA's speakSsml): its
//! text without the markup, the entities read, a break a space; and, for a
//! program waiting with a callback for its marks, the stretches between
//! them, each with the mark that ends it.

/// The text SSML says.
pub(super) fn text(ssml: &str) -> String {
    let mut out = String::new();
    let mut rest = ssml;
    while let Some(at) = rest.find(['<', '&']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if rest.starts_with('<') {
            // A tag not closed runs to the end.
            let (end, inside) = match rest.find('>') {
                Some(e) => (e + 1, &rest[1..e]),
                None => (rest.len(), &rest[1..]),
            };
            // A break, and the end of a paragraph or a sentence, part words.
            let tag = inside.trim_start_matches('/').trim();
            let name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or_default();
            if matches!(name, "break" | "p" | "s") && !out.ends_with(' ') && !out.is_empty() {
                out.push(' ');
            }
            rest = &rest[end..];
        } else {
            let end = rest.find(';').filter(|e| *e <= 10);
            match end.and_then(|e| entity(&rest[1..e])) {
                Some(c) => {
                    out.push(c);
                    rest = &rest[end.unwrap_or(0) + 1..];
                }
                None => {
                    out.push('&');
                    rest = &rest[1..];
                }
            }
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text of SSML in stretches, each followed by the name of the mark that ends it (the last by none).
pub(super) fn marked(ssml: &str) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    let (mut from, mut search) = (0, 0);
    while let Some(at) = ssml[search..].find('<').map(|a| search + a) {
        let end = ssml[at..].find('>').map_or(ssml.len(), |e| at + e + 1);
        let inside = ssml[at + 1..end].trim_end_matches('>');
        let tag = inside.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or_default();
        // A mark without a name marks nothing.
        if let Some(name) = (tag == "mark").then(|| attribute(inside, "name")).flatten() {
            out.push((text(&ssml[from..at]), Some(name)));
            from = end;
        }
        search = end;
    }
    out.push((text(&ssml[from..]), None));
    out
}

/// The value of an attribute of a tag (`name="value"` or with single quotes), its entities read.
fn attribute(tag: &str, key: &str) -> Option<String> {
    let mut rest = tag;
    while let Some(at) = rest.find(key) {
        let after = rest[at + key.len()..].trim_start();
        if rest[..at].ends_with(char::is_whitespace) {
            if let Some(value) = after.strip_prefix('=').map(str::trim_start) {
                let quote = value.chars().next().filter(|q| *q == '"' || *q == '\'')?;
                let value = &value[1..];
                return Some(text(&value[..value.find(quote)?]));
            }
        }
        rest = &rest[at + key.len()..];
    }
    None
}

fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let number = name.strip_prefix('#')?;
            let value = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(value)
        }
    }
}
