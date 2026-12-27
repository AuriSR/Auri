//! What a part of a web page is beyond its role (a landmark of a kind, a
//! block quote, a figure), from what the browser says of it.

use super::raw;
use std::collections::HashMap;

/// What a part of a web page is beyond its role: from its role and what the
/// browser says of it: a block quote by its element, an article, a figure
/// and a region by their ARIA role, a landmark by the first of its roles
/// that is a landmark's, and only when the object is a landmark or that
/// role is its first.
pub(in crate::provider) fn page_part(raw_role: u32, attributes: &HashMap<String, String>) -> Option<auri_ax::PagePart> {
    use auri_ax::PagePart;
    let roles: Vec<&str> = attributes.get("xml-roles").map(|r| r.split_whitespace().collect()).unwrap_or_default();
    let first = roles.first().copied().unwrap_or_default();
    let tag = attributes.get("tag").map(|t| t.to_ascii_lowercase()).unwrap_or_default();
    if raw_role == raw::BLOCK_QUOTE || tag == "blockquote" {
        return Some(PagePart::BlockQuote);
    }
    if raw_role == raw::ARTICLE || (matches!(raw_role, raw::DOCUMENT_FRAME | raw::DOCUMENT_WEB) && first == "article") {
        return Some(PagePart::Article);
    }
    if first == "figure" || tag == "figure" {
        return Some(PagePart::Figure);
    }
    if raw_role == raw::CAPTION {
        return Some(PagePart::Caption);
    }
    if first == "region" && matches!(raw_role, raw::LANDMARK | raw::SECTION) {
        return Some(PagePart::Region);
    }
    if raw_role == raw::TABLE && attributes.get("layout-guess").is_some_and(|v| v == "true") {
        return Some(PagePart::LayoutTable);
    }
    // The pages of Chromium's PDF viewer, which are no elements of HTML and say no kind of landmark.
    if raw_role == raw::LANDMARK && roles.is_empty() && tag.is_empty() {
        return Some(PagePart::Region);
    }
    let landmark = roles.iter().find_map(|r| PagePart::landmark(r).map(|part| (part, *r)))?;
    (raw_role == raw::LANDMARK || landmark.1 == first).then_some(landmark.0)
}

/// What a page says of an object beyond its states (`aria-current`, `aria-roledescription`,
/// `aria-sort`, `aria-description`), as both browsers name them, and that it is of WebKitGTK.
pub(in crate::provider) fn page_words(s: &mut auri_ax::Snapshot, attributes: &HashMap<String, String>) {
    if attributes.get("toolkit").is_some_and(|t| t == "WebKitGTK") {
        s.toolkit = auri_ax::Toolkit::WebKitGtk;
    }
    s.description_for_hearing = auri_ax::written_to_be_heard(attributes, &s.description);
    s.current = attributes.get("current").and_then(|v| auri_ax::Current::from_attribute(v));
    s.role_description = attributes.get("roledescription").map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    s.sort = attributes.get("sort").and_then(|v| auri_ax::Sort::from_attribute(v));
}

#[cfg(test)]
mod tests {
    use super::*;
    use auri_ax::PagePart;

    #[test]
    fn parts_of_a_page_are_told_by_role_and_by_what_the_browser_says() {
        let said =
            |role: u32, attributes: &[(&str, &str)]| page_part(role, &attributes.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect());
        assert_eq!(said(raw::LANDMARK, &[("xml-roles", "main")]), Some(PagePart::Main));
        // A page of a PDF, and an element of a landmark's role that says no kind.
        assert_eq!(said(raw::LANDMARK, &[]), Some(PagePart::Region));
        assert_eq!(said(raw::LANDMARK, &[("tag", "div")]), None);
        assert_eq!(said(raw::LANDMARK, &[("xml-roles", "navigation")]), Some(PagePart::Navigation));
        assert_eq!(said(raw::FORM, &[("xml-roles", "form")]), Some(PagePart::Form));
        // A landmark role that is not the object's first one makes no landmark of something else.
        assert_eq!(said(raw::SECTION, &[("xml-roles", "note main")]), None);
        assert_eq!(said(raw::LANDMARK, &[("xml-roles", "region")]), Some(PagePart::Region));
        assert_eq!(said(raw::BLOCK_QUOTE, &[]), Some(PagePart::BlockQuote));
        assert_eq!(said(raw::SECTION, &[("tag", "BLOCKQUOTE")]), Some(PagePart::BlockQuote));
        assert_eq!(said(raw::ARTICLE, &[]), Some(PagePart::Article));
        assert_eq!(said(raw::PANEL, &[("xml-roles", "figure")]), Some(PagePart::Figure));
        assert_eq!(said(raw::CAPTION, &[]), Some(PagePart::Caption));
        assert_eq!(said(raw::TABLE, &[("layout-guess", "true")]), Some(PagePart::LayoutTable));
        assert_eq!(said(raw::TABLE, &[]), None);
        assert_eq!(said(raw::PARAGRAPH, &[]), None);
    }

    #[test]
    fn a_description_is_to_be_heard_when_the_page_wrote_it_for_that() {
        let heard = |attributes: &[(&str, &str)], description: &str| {
            let mut s = auri_ax::Snapshot { description: description.into(), ..Default::default() };
            page_words(&mut s, &attributes.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect());
            s.description_for_hearing
        };
        // Chromium says where it is from, Firefox gives the attribute's own text.
        assert!(heard(&[("description-from", "aria-description")], "Opens in a new tab"));
        assert!(heard(&[("description", "Opens in a new tab")], "Opens in a new tab"));
        assert!(!heard(&[("description-from", "tooltip")], "Opens in a new tab"));
        // Described by another element, which comes before the attribute.
        assert!(!heard(&[("description", "Opens in a new tab")], "What the other element says"));
        assert!(!heard(&[], "A title") && !heard(&[("description-from", "aria-description")], " "));
    }
}
