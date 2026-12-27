//! The MathML of a formula, put together again from the objects a browser
//! makes of it. Each is told by its `tag`, and some by what the page wrote
//! on it; the letters are the text of the objects at the end.
//!
//! Chromium gives a variable of one letter as it draws it, a slanted letter
//! of its own (U+1D44E for "a"): it is the letter again here.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Objects of one formula that are asked, at most.
const MAX_OBJECTS: usize = 3000;
/// How deep they are followed.
const MAX_DEPTH: usize = 48;
/// The elements that hold letters and signs, and no others.
const TOKENS: [&str; 5] = ["mi", "mn", "mo", "mtext", "ms"];
/// What says how the formula is written elsewhere, not what it is.
const NOT_READ: [&str; 2] = ["annotation", "annotation-xml"];
/// What the page may have written on an element that changes how it reads.
const WRITTEN: [(&str, &[&str]); 9] = [
    ("menclose", &["notation"]),
    ("mfenced", &["open", "close", "separators"]),
    ("mfrac", &["linethickness"]),
    ("mo", &["form", "stretchy", "fence", "separator", "largeop", "movablelimits", "accent"]),
    ("mtable", &["columnalign", "columnlines", "rowlines"]),
    ("mtd", &["columnspan", "rowspan"]),
    ("mi", &["mathvariant"]),
    ("mn", &["mathvariant"]),
    ("ms", &["lquote", "rquote"]),
];

type Written<'a> = std::pin::Pin<Box<dyn std::future::Future<Output = AxResult<String>> + Send + 'a>>;

impl AtspiProvider {
    /// The MathML of `n`, an object with the role of a formula; `None` when
    /// it has none (`role="math"` on something else). The element itself
    /// may be the one object inside what the page gives that role.
    pub(super) async fn mathml(&self, n: &NodeId) -> AxResult<Option<Arc<str>>> {
        let mut root = n.clone();
        if !self.is_math_element(&root).await? {
            let children = self.children(n).await?;
            let [only] = children.as_slice() else { return Ok(None) };
            if !self.is_math_element(only).await? {
                return Ok(None);
            }
            root = only.clone();
        }
        let asked = AtomicUsize::new(0);
        let inside = self.elements_inside(&root, 0, &asked).await?;
        // Too much of it to ask for, or nothing in it: no formula that can be told whole.
        if inside.is_empty() || asked.load(Ordering::Relaxed) > MAX_OBJECTS {
            return Ok(None);
        }
        Ok(Some(format!("<math>{inside}</math>").into()))
    }

    async fn is_math_element(&self, n: &NodeId) -> AxResult<bool> {
        Ok(self.attributes(n).await?.get("tag").is_some_and(|t| t.eq_ignore_ascii_case("math")))
    }

    async fn elements_inside(&self, n: &NodeId, depth: usize, asked: &AtomicUsize) -> AxResult<String> {
        let children = self.children(n).await?;
        if depth >= MAX_DEPTH || asked.fetch_add(children.len(), Ordering::Relaxed) + children.len() > MAX_OBJECTS {
            asked.store(MAX_OBJECTS + 1, Ordering::Relaxed);
            return Ok(String::new());
        }
        let inside = join_all(children.iter().map(|c| self.element(c, depth + 1, asked))).await;
        inside.into_iter().collect()
    }

    fn element<'a>(&'a self, n: &'a NodeId, depth: usize, asked: &'a AtomicUsize) -> Written<'a> {
        Box::pin(async move {
            // Answers from the copy of a page never wait: the deadline around the read gets its chance.
            tokio::task::consume_budget().await;
            let attributes = self.attributes(n).await?;
            let tag = attributes.get("tag").map(|t| t.to_ascii_lowercase()).unwrap_or_default();
            if NOT_READ.contains(&tag.as_str()) {
                return Ok(String::new());
            }
            if TOKENS.contains(&tag.as_str()) {
                let letters = self.letters(n).await?;
                return Ok(element(&tag, &attributes, &escaped(&if tag == "mi" { upright(&letters) } else { letters })));
            }
            let inside = self.elements_inside(n, depth, asked).await?;
            // An element of MathML; anything else (a span the page put in) is what it holds.
            Ok(if tag.starts_with('m') && tag.chars().all(|c| c.is_ascii_alphanumeric()) && tag != "mark" {
                element(&tag, &attributes, &inside)
            } else {
                inside
            })
        })
    }

    /// The letters and signs an element at the end holds.
    async fn letters(&self, n: &NodeId) -> AxResult<String> {
        let text = match self.text_of(n, 0).await {
            Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            text => text.unwrap_or_default(),
        };
        if !text.trim().is_empty() {
            return Ok(text.trim().to_string());
        }
        let children = self.children(n).await?;
        let names = join_all(children.iter().take(16).map(|c| self.name(c))).await;
        Ok(names.into_iter().filter_map(Result::ok).collect::<String>().trim().to_string())
    }
}

/// The element `tag` around `inside`, with what the page wrote on it that matters.
fn element(tag: &str, attributes: &HashMap<String, String>, inside: &str) -> String {
    let mut out = format!("<{tag}");
    for name in WRITTEN.iter().filter(|(t, _)| *t == tag).flat_map(|(_, names)| *names) {
        if let Some(value) = attributes.get(*name).filter(|v| !v.is_empty()) {
            out.push_str(&format!(" {name}=\"{}\"", escaped(value)));
        }
    }
    out.push_str(&format!(">{inside}</{tag}>"));
    out
}

fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // Not allowed in XML at all.
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Slanted letters of mathematics as the letters they are.
fn upright(text: &str) -> String {
    const GREEK: [char; 58] = [
        'Α', 'Β', 'Γ', 'Δ', 'Ε', 'Ζ', 'Η', 'Θ', 'Ι', 'Κ', 'Λ', 'Μ', 'Ν', 'Ξ', 'Ο', 'Π', 'Ρ', 'ϴ', 'Σ', 'Τ', 'Υ', 'Φ', 'Χ', 'Ψ', 'Ω', '∇', 'α', 'β',
        'γ', 'δ', 'ε', 'ζ', 'η', 'θ', 'ι', 'κ', 'λ', 'μ', 'ν', 'ξ', 'ο', 'π', 'ρ', 'ς', 'σ', 'τ', 'υ', 'φ', 'χ', 'ψ', 'ω', '∂', 'ϵ', 'ϑ', 'ϰ', 'ϕ',
        'ϱ', 'ϖ',
    ];
    let letter = |c: char| match u32::from(c) {
        n @ 0x1D434..=0x1D44D => char::from_u32(n - 0x1D434 + u32::from('A')),
        n @ 0x1D44E..=0x1D467 => char::from_u32(n - 0x1D44E + u32::from('a')),
        0x210E => Some('h'),
        0x1D6A4 => Some('ı'),
        0x1D6A5 => Some('ȷ'),
        n @ 0x1D6E2..=0x1D71B => GREEK.get((n - 0x1D6E2) as usize).copied(),
        _ => None,
    };
    text.chars().map(|c| letter(c).unwrap_or(c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slanted_letters_are_the_letters_they_are() {
        assert_eq!(upright("𝑎𝐵ℎ𝛼𝜋𝛤𝜕𝜖𝜛"), "aBhαπΓ∂ϵϖ");
        // Another alphabet says something of its own.
        assert_eq!(upright("ℝ𝐱sin"), "ℝ𝐱sin");
    }

    #[test]
    fn an_element_keeps_what_the_page_wrote_on_it_that_changes_how_it_reads() {
        let on = HashMap::from([("tag".to_string(), "mfrac".to_string()), ("linethickness".into(), "0".into()), ("class".into(), "x".into())]);
        assert_eq!(element("mfrac", &on, "<mi>n</mi>"), "<mfrac linethickness=\"0\"><mi>n</mi></mfrac>");
        assert_eq!(element("mi", &on, &escaped("a<b&\"")), "<mi>a&lt;b&amp;&quot;</mi>");
    }
}
