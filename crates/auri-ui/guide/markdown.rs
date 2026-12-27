//! The user guide's Markdown made HTML: the little of Markdown the guide is
//! written in (docs/user-guide), so that its pages read as they are on a
//! code hosting site and as one page in Auri. Before every heading stands a
//! line with its anchor (`<a id="Speech"></a>`), the places F1 and the
//! guide's links go to; then paragraphs, lists of `* ` or `1. ` items,
//! tables of `|` rows with a line of dashes under the first, blocks of code
//! between lines of three backticks, and in text `code`, **bold**,
//! [links](https://example.org) and [links within the guide](speech.md#Speech),
//! which lose the name of the page. Lines that are an HTML comment are
//! passed over. Nothing else is taken for Markdown, and every character
//! that HTML gives a meaning to is written as the character it is.

/// A heading: its level, anchor and text.
pub type Heading = (usize, String, String);

/// The HTML of `markdown`, and its headings in their order.
pub fn to_html(markdown: &str) -> (String, Vec<Heading>) {
    let mut html = String::new();
    let mut headings = Vec::new();
    let lines: Vec<&str> = markdown.lines().collect();
    let mut anchor: Option<String> = None;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim_end();
        if line.trim().is_empty() {
            i += 1;
        } else if line.trim_start().starts_with("```") {
            // A block of code, as it is written, up to the line that closes it.
            i += 1;
            html.push_str("<pre><code>");
            while i < lines.len() && !lines[i].trim_start().starts_with("```") {
                html.push_str(&escape(lines[i]));
                html.push('\n');
                i += 1;
            }
            html.push_str("</code></pre>\n");
            i += 1;
        } else if let Some(id) = anchor_line(line) {
            anchor = Some(id.to_string());
            i += 1;
        } else if is_comment(line) {
            i += 1;
        } else if let Some((level, text)) = heading(line) {
            // The page around the chapters has the heading of the first level: a chapter's title is one below it.
            let (level, id) = (level + 1, anchor.take().unwrap_or_default());
            html.push_str(&format!("<h{level} id=\"{}\">{}</h{level}>\n", attribute(&id), inline(&text)));
            headings.push((level, id, text));
            i += 1;
        } else if line.starts_with('|') {
            let start = i;
            while i < lines.len() && lines[i].trim_start().starts_with('|') {
                i += 1;
            }
            table(&lines[start..i], &mut html);
        } else if let Some((ordered, item)) = item(line) {
            let tag = if ordered { "ol" } else { "ul" };
            html.push_str(&format!("<{tag}>\n"));
            let mut text = item.to_string();
            i += 1;
            loop {
                // An item goes on in the lines after it that are not another, a blank or a heading.
                while i < lines.len() && continues(lines[i]) {
                    text.push(' ');
                    text.push_str(lines[i].trim());
                    i += 1;
                }
                html.push_str(&format!("<li>{}</li>\n", inline(&text)));
                match lines.get(i).and_then(|l| self::item(l)) {
                    Some((of, next)) if of == ordered => {
                        text = next.to_string();
                        i += 1;
                    }
                    _ => break,
                }
            }
            html.push_str(&format!("</{tag}>\n"));
        } else {
            let mut text = line.trim().to_string();
            i += 1;
            while i < lines.len() && continues(lines[i]) && !lines[i].trim_start().starts_with('|') {
                text.push(' ');
                text.push_str(lines[i].trim());
                i += 1;
            }
            html.push_str(&format!("<p>{}</p>\n", inline(&text)));
        }
    }
    (html, headings)
}

/// Whether a line goes on with what is before it.
fn continues(line: &str) -> bool {
    let line = line.trim_end();
    !line.trim().is_empty() && item(line).is_none() && heading(line).is_none() && anchor_line(line).is_none() && !line.trim_start().starts_with("```")
}

/// An item of a list, and whether the list is numbered.
fn item(line: &str) -> Option<(bool, &str)> {
    if let Some(text) = line.strip_prefix("* ") {
        return Some((false, text));
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0).then(|| line[digits..].strip_prefix(". ")).flatten().map(|text| (true, text))
}

/// The anchor of the heading that comes next, in a line of its own.
fn anchor_line(line: &str) -> Option<&str> {
    let id = line.strip_prefix("<a id=\"")?.strip_suffix("\"></a>")?;
    let good = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    good.then_some(id)
}

/// A line that is for whoever edits the page.
fn is_comment(line: &str) -> bool {
    line.starts_with("<!--") && line.ends_with("-->")
}

/// A heading's level and text.
fn heading(line: &str) -> Option<(usize, String)> {
    let level = line.bytes().take_while(|b| *b == b'#').count();
    if !(1..=4).contains(&level) || line.as_bytes().get(level) != Some(&b' ') {
        return None;
    }
    Some((level, line[level + 1..].trim().to_string()))
}

/// A table: its first row is its heading; the line of dashes under it is passed over.
fn table(rows: &[&str], html: &mut String) {
    let cells = |row: &str| -> Vec<String> {
        let row = row.trim();
        let row = row.strip_prefix('|').unwrap_or(row);
        let row = row.strip_suffix('|').unwrap_or(row);
        row.split('|').map(|c| c.trim().to_string()).collect()
    };
    let rule = |row: &str| row.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '));
    html.push_str("<table>\n");
    for (n, row) in rows.iter().enumerate() {
        if rule(row) {
            continue;
        }
        let tag = if n == 0 { "th" } else { "td" };
        html.push_str("<tr>");
        for cell in cells(row) {
            let scope = if n == 0 { " scope=\"col\"" } else { "" };
            html.push_str(&format!("<{tag}{scope}>{}</{tag}>", inline(&cell)));
        }
        html.push_str("</tr>\n");
    }
    html.push_str("</table>\n");
}

/// Text as HTML: `code`, **bold** and [links](#Anchor) in it.
pub fn inline(text: &str) -> String {
    let mut out = String::new();
    for (n, part) in text.split('`').enumerate() {
        // Between backticks: code, as it is written.
        if n % 2 == 1 {
            out.push_str(&format!("<code>{}</code>", escape(part)));
            continue;
        }
        out.push_str(&links_and_bold(part));
    }
    out
}

fn links_and_bold(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let link = rest[open + 1..].find("](").and_then(|close| {
            let target_start = open + 1 + close + 2;
            let end = rest[target_start..].find(')')?;
            Some((&rest[open + 1..open + 1 + close], &rest[target_start..target_start + end], target_start + end + 1))
        });
        match link {
            Some((words, target, after)) if within(target).is_some() || target.starts_with("https://") => {
                out.push_str(&bold(&rest[..open]));
                let target = within(target).unwrap_or(target);
                out.push_str(&format!("<a href=\"{}\">{}</a>", attribute(target), bold(words)));
                rest = &rest[after..];
            }
            _ => {
                out.push_str(&bold(&rest[..=open]));
                rest = &rest[open + 1..];
            }
        }
    }
    out.push_str(&bold(rest));
    out
}

/// The place a link within the guide goes to: `#Place` of `#Place` and of
/// `page.md#Place`, for all pages are one in Auri.
fn within(target: &str) -> Option<&str> {
    let (page, _) = target.split_once('#')?;
    let named = page.is_empty() || page.strip_suffix(".md").is_some_and(|p| p.chars().all(|c| c.is_ascii_lowercase() || c == '-'));
    named.then(|| &target[page.len()..])
}

fn bold(text: &str) -> String {
    let parts: Vec<&str> = text.split("**").collect();
    // An odd number of markers: the last is a character.
    let pairs = (parts.len() - 1) / 2 * 2;
    let mut out = String::new();
    for (n, part) in parts.iter().enumerate() {
        if n > 0 {
            out.push_str(match n {
                n if n > pairs => "**",
                n if n % 2 == 1 => "<strong>",
                _ => "</strong>",
            });
        }
        out.push_str(&escape(part));
    }
    out
}

/// Characters HTML gives a meaning to, as characters.
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn attribute(text: &str) -> String {
    escape(text).replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guide_s_markdown_is_made_html() {
        let md = "<!-- for who edits -->\n<a id=\"Speech\"></a>\n\n# Speech\n\nAuri speaks\nwith a voice.\n\n* one `a<b`\n  goes on\n* two [Rate](settings.md#speech.rate)\n1. first\n2. second\n\n| Name | Key |\n|---|---|\n| Say all | Auri+Down |\n";
        let (html, headings) = to_html(md);
        assert_eq!(headings, vec![(2, "Speech".to_string(), "Speech".to_string())]);
        assert_eq!(
            html,
            "<h2 id=\"Speech\">Speech</h2>\n<p>Auri speaks with a voice.</p>\n<ul>\n<li>one <code>a&lt;b</code> goes on</li>\n<li>two <a href=\"#speech.rate\">Rate</a></li>\n</ul>\n<ol>\n<li>first</li>\n<li>second</li>\n</ol>\n<table>\n<tr><th scope=\"col\">Name</th><th scope=\"col\">Key</th></tr>\n<tr><td>Say all</td><td>Auri+Down</td></tr>\n</table>\n"
        );
    }

    #[test]
    fn a_block_of_code_is_kept_as_it_is_written() {
        let md = "Run:\n\n```rust\nfn main() {\n    a < b; // `not code`\n# not a heading\n}\n```\n\nDone.\n";
        let (html, headings) = to_html(md);
        assert!(headings.is_empty());
        assert_eq!(html, "<p>Run:</p>\n<pre><code>fn main() {\n    a &lt; b; // `not code`\n# not a heading\n}\n</code></pre>\n<p>Done.</p>\n");
        // Right under a paragraph or an item of a list, without a blank line between.
        let (html, _) = to_html("Run:\n```\na * b\n```\n* one\n```\nc\n```\nDone.\n");
        assert_eq!(html, "<p>Run:</p>\n<pre><code>a * b\n</code></pre>\n<ul>\n<li>one</li>\n</ul>\n<pre><code>c\n</code></pre>\n<p>Done.</p>\n");
    }

    #[test]
    fn a_heading_without_its_anchor_has_none() {
        // build.rs refuses such a guide: every heading is a place to go to.
        assert_eq!(to_html("## Odd\n").1, vec![(3, String::new(), "Odd".to_string())]);
        assert_eq!(anchor_line("<a id=\"a b\"></a>"), None);
        assert_eq!(heading("##NoSpace"), None);
    }

    #[test]
    fn what_is_not_markdown_is_text() {
        assert_eq!(inline("a **b** c ** d"), "a <strong>b</strong> c ** d");
        assert_eq!(inline("[x] and [y](javascript:alert(1)) <script>"), "[x] and [y](javascript:alert(1)) &lt;script&gt;");
        assert_eq!(inline("[Docs](https://example.org/a#b)"), "<a href=\"https://example.org/a#b\">Docs</a>");
        assert_eq!(inline("[up](../x.md#Y)"), "[up](../x.md#Y)");
    }
}
