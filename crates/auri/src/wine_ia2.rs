//! What IAccessible2 says of an object of a browser's, or of a program made
//! with one, beyond MSAA, as its host reads it (`wine/access_ia2.c`): its
//! attributes as the page gives them (`xml-roles:navigation;tag:nav;`),
//! made the snapshot's as the bus's attributes are.

use auri_ax::{Current, PagePart, Role, Snapshot, Sort};
use std::collections::HashMap;

/// IAccessible2's attributes: `key:value;` each, with a backslash before a `\`, `:`, `;`, `,` or `=` of their own.
pub fn attributes(all: &str) -> HashMap<String, String> {
    let mut found = HashMap::new();
    let (mut key, mut value, mut in_value) = (String::new(), String::new(), false);
    let mut chars = all.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(escaped) = chars.next() {
                    if in_value {
                        value.push(escaped)
                    } else {
                        key.push(escaped)
                    }
                }
            }
            ':' if !in_value => in_value = true,
            ';' => {
                if !key.is_empty() {
                    found.insert(std::mem::take(&mut key), std::mem::take(&mut value));
                }
                (key, value, in_value) = (String::new(), String::new(), false);
            }
            c if in_value => value.push(c),
            c => key.push(c),
        }
    }
    if !key.is_empty() {
        found.insert(key, value);
    }
    found
}

/// What a part of a page is beyond its role, as the bus's parts are told (`page_part.rs` of the bus's provider):
/// a block quote by its element, an article, a figure and a region by their ARIA role, a landmark by the first of
/// its roles that is a landmark's.
fn page_part(role: Role, attributes: &HashMap<String, String>) -> Option<PagePart> {
    let roles: Vec<&str> = attributes.get("xml-roles").map(|r| r.split_whitespace().collect()).unwrap_or_default();
    let first = roles.first().copied().unwrap_or_default();
    let tag = attributes.get("tag").map(|t| t.to_ascii_lowercase()).unwrap_or_default();
    if tag == "blockquote" {
        return Some(PagePart::BlockQuote);
    }
    if first == "article" {
        return Some(PagePart::Article);
    }
    if first == "figure" || tag == "figure" {
        return Some(PagePart::Figure);
    }
    if first == "region" && matches!(role, Role::Landmark | Role::Section) {
        return Some(PagePart::Region);
    }
    if role == Role::Table && attributes.get("layout-guess").is_some_and(|v| v == "true") {
        return Some(PagePart::LayoutTable);
    }
    let landmark = roles.iter().find_map(|r| PagePart::landmark(r).map(|part| (part, *r)))?;
    (matches!(role, Role::Landmark | Role::Form) || landmark.1 == first).then_some(landmark.0)
}

/// The snapshot of an object, with what its attributes say.
pub fn with_attributes(mut snapshot: Snapshot, all: &str) -> Snapshot {
    if !all.is_empty() {
        apply(&mut snapshot, &attributes(all));
    }
    snapshot
}

/// What attributes read already say of an object, made its snapshot's.
pub fn apply(snapshot: &mut Snapshot, found: &HashMap<String, String>) {
    let role = snapshot.role();
    snapshot.page_part = page_part(role, found);
    snapshot.description_for_hearing = auri_ax::written_to_be_heard(found, &snapshot.description);
    snapshot.current = found.get("current").and_then(|v| Current::from_attribute(v));
    snapshot.placeholder = found.get("placeholder").filter(|p| !p.trim().is_empty()).cloned();
    snapshot.role_description = found.get("roledescription").filter(|d| !d.trim().is_empty()).cloned();
    snapshot.sort = found.get("sort").and_then(|v| Sort::from_attribute(v));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attributes_are_read_with_their_escapes() {
        let found = attributes(r"xml-roles:navigation;tag:nav;text-indent:0px;font-family:a\;b;");
        assert_eq!(found.get("xml-roles").map(String::as_str), Some("navigation"));
        assert_eq!(found.get("tag").map(String::as_str), Some("nav"));
        assert_eq!(found.get("font-family").map(String::as_str), Some("a;b"));
        // The last without its semicolon.
        assert_eq!(attributes("level:2").get("level").map(String::as_str), Some("2"));
        assert!(attributes("").is_empty());
    }

    #[test]
    fn a_page_part_is_told_as_the_bus_tells_it() {
        let said = |role: Role, all: &str| page_part(role, &attributes(all));
        assert_eq!(said(Role::Landmark, "xml-roles:navigation;tag:nav;"), Some(PagePart::Navigation));
        assert_eq!(said(Role::Landmark, "xml-roles:main;"), Some(PagePart::Main));
        assert_eq!(said(Role::Form, "xml-roles:form;tag:form;"), Some(PagePart::Form));
        assert_eq!(said(Role::Section, "xml-roles:note main;"), None);
        assert_eq!(said(Role::Section, "xml-roles:region;"), Some(PagePart::Region));
        assert_eq!(said(Role::Section, "tag:blockquote;"), Some(PagePart::BlockQuote));
        assert_eq!(said(Role::Paragraph, "tag:p;"), None);
    }

    #[test]
    fn what_the_page_says_of_an_object_is_its_snapshots() {
        let snapshot = Snapshot { role: Some(Role::Link), ..Snapshot::default() };
        let read = with_attributes(snapshot, "current:page;roledescription:slide;placeholder: ;");
        assert_eq!(read.current, Some(Current::Page));
        assert_eq!(read.role_description.as_deref(), Some("slide"));
        assert_eq!(read.placeholder, None);
    }
}
