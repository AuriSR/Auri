//! What an object inside a piece is read as, beyond its role and its text,
//! as NVDA's browse mode reads it: a link the page names itself
//! (`aria-label`) by that name and not by what it holds; a link with
//! neither text nor name by a name made from where it leads
//! (`getNameForURL`); text the page marks (`mark`), which Chromium gives
//! only by its tag.

use super::*;

/// The most characters of a name made from an address, as NVDA cuts it.
const MAX_URL_NAME: usize = 30;

/// What the attributes of an object inside a piece say of how it is read.
#[derive(Clone, Default)]
pub(super) struct Told {
    /// The page names it itself: its name is what it says.
    pub(super) explicit_name: bool,
    /// Text the page marks.
    pub(super) marked: bool,
    /// What the page says it is the current one of.
    pub(super) current: Option<auri_ax::Current>,
    /// That it has details, and of what kind.
    pub(super) details: Option<auri_ax::Details>,
    /// Its description, when the page wrote it to be heard.
    pub(super) description: Option<String>,
    /// The MathML of a formula.
    pub(super) math: Option<Arc<str>>,
    /// The level of a heading.
    pub(super) level: Option<u32>,
}

impl Told {
    /// Something to say of the object beyond its role and states.
    pub(super) fn says_more(&self) -> bool {
        self.current.is_some() || self.details.is_some() || self.description.is_some() || self.math.is_some() || self.level.is_some()
    }
}

/// What NVDA's buffer renders by its name where the page names it
/// (`nameIsContent`), of what stands in a line: links, buttons, tabs and
/// the items of menus.
fn named_by_the_page(role: u32) -> bool {
    use raw::*;
    matches!(role, LINK | PUSH_BUTTON | TOGGLE_BUTTON | SWITCH | PAGE_TAB | MENU_ITEM | CHECK_MENU_ITEM | RADIO_MENU_ITEM)
}

impl AtspiProvider {
    /// What the attributes of `n`, of the platform's role `role`, say of
    /// how it is read inside a piece. One question (answered from the copy
    /// of the page where there is one), for a link, a button, a tab, an item
    /// of a menu, text that is
    /// an object of its own (what Chromium makes of `mark`) and the marked,
    /// inserted and deleted text Firefox gives roles to, a heading, and for
    /// what has details or a description one more; none for anything else.
    pub(super) async fn told_inside(&self, n: &NodeId, role: u32) -> Told {
        if !named_by_the_page(role) && !matches!(role, raw::STATIC | raw::MARK | raw::CONTENT_INSERTION | raw::CONTENT_DELETION | raw::HEADING) {
            return Told::default();
        }
        let attributes: HashMap<String, String> = match self.attributes(n).await {
            Ok(attributes) => attributes,
            Err(_) => return Told::default(),
        };
        let details = match attributes.contains_key("details-from") || attributes.contains_key("details-roles") {
            true => self.page_relations(n, false, &attributes).await.1,
            false => None,
        };
        let description = match attributes.contains_key("description-from") || attributes.contains_key("description") {
            true => self.description(n).await.ok().filter(|d| auri_ax::written_to_be_heard(&attributes, d)),
            false => None,
        };
        Told {
            explicit_name: named_by_the_page(role) && attributes.get("explicit-name").is_some_and(|v| v == "true"),
            marked: role == raw::STATIC && attributes.get("tag").is_some_and(|t| t.eq_ignore_ascii_case("mark")),
            current: attributes.get("current").and_then(|v| auri_ax::Current::from_attribute(v)),
            details,
            description,
            math: None,
            level: attributes.get("level").filter(|_| role == raw::HEADING).and_then(|level| level.parse().ok()),
        }
    }

    /// What `n` is called: its name, or its description where it has none
    /// (a button whose tooltip only describes it), as Orca names it. The
    /// same where the name is only a picture of a font of icons (a button
    /// that draws a thumb and says "Like" in its `title`): the browser takes
    /// the picture for the name, and nobody hears it.
    pub(super) async fn called(&self, n: &NodeId) -> AxResult<String> {
        let name = self.name(n).await?;
        if name.trim().is_empty() || auri_ax::only_icons(&name) {
            if let Some(words) = self.description(n).await.ok().filter(|d| !d.trim().is_empty() && !auri_ax::only_icons(d)) {
                return Ok(words);
            }
        }
        Ok(name)
    }

    /// A name for a link with neither text nor name, made from where it
    /// leads; empty when it leads nowhere that names anything.
    pub(super) async fn name_from_address(&self, n: &NodeId) -> String {
        self.link_address(n).await.ok().flatten().map(|uri| name_for_url(&uri)).unwrap_or_default()
    }
}

/// NVDA's `getNameForURL`: the last part of the path of an address without
/// its extension, then its query and its anchor; for an address of no path
/// (`javascript:`, `mailto:`) what follows the scheme, none for a picture
/// held in the address; cut at 30 characters.
pub(super) fn name_for_url(url: &str) -> String {
    if url.is_empty() {
        return String::new();
    }
    let colon = url.find(':');
    if let Some(c) = colon.filter(|c| !url[*c..].starts_with("://")) {
        if url.get(..11).is_some_and(|p| p.eq_ignore_ascii_case("data:image/")) {
            return String::new();
        }
        return cut(url[c + 1..].to_string());
    }
    let (query, anchor) = (url.rfind('?'), url.rfind('#'));
    let mut strip = true;
    let end = query.or(anchor).unwrap_or(url.len());
    let mut path_end = end.checked_sub(1);
    if let Some(e) = path_end.filter(|e| url.as_bytes()[*e] == b'/') {
        // A path that ends with a slash: its last part is no file name.
        path_end = e.checked_sub(1);
        strip = false;
    }
    let mut name = String::new();
    if let Some(mut e) = path_end {
        let start = match url[..=e].rfind('/') {
            None => 0,
            Some(slash) => {
                // The last part is the host: no extension to take off.
                if colon.is_some_and(|c| slash + 1 == c + 3) {
                    strip = false;
                }
                slash + 1
            }
        };
        if strip {
            if let Some(dot) = url[..=e].rfind('.').filter(|d| *d > start) {
                e = dot - 1;
            }
        }
        if e + 1 > start {
            name.push_str(&url[start..=e]);
        }
    }
    if let Some(q) = query {
        let to = anchor.filter(|a| *a > q).unwrap_or(url.len());
        name.push(' ');
        name.push_str(&url[q + 1..to]);
    }
    if let Some(a) = anchor {
        name.push(' ');
        name.push_str(&url[a + 1..]);
    }
    cut(name)
}

fn cut(name: String) -> String {
    if name.chars().count() > MAX_URL_NAME {
        let mut short: String = name.chars().take(MAX_URL_NAME).collect();
        short.push('\u{2026}');
        return short;
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_made_from_an_address_as_nvda_makes_it() {
        assert_eq!(name_for_url("https://example.com/path/report.pdf"), "report");
        assert_eq!(name_for_url("https://example.com/docs/guide.html?x=1#top"), "guide x=1 top");
        assert_eq!(name_for_url("https://example.com/docs/"), "docs");
        assert_eq!(name_for_url("https://example.com/"), "example.com");
        assert_eq!(name_for_url("https://example.com"), "example.com");
        assert_eq!(name_for_url("javascript:void(0)"), "void(0)");
        assert_eq!(name_for_url("mailto:a@example.com"), "a@example.com");
        assert_eq!(name_for_url("data:image/png;base64,AAAA"), "");
        assert_eq!(name_for_url("page.html#part"), "page part");
        assert_eq!(name_for_url(""), "");
        assert_eq!(name_for_url("https://example.com/a-very-long-file-name-that-goes-on-and-on.html"), "a-very-long-file-name-that-goe\u{2026}");
    }
}
