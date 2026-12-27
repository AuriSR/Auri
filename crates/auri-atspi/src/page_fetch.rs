//! What one object of a page is, asked of the application for its copy.

use super::document::raw;
use super::page::{never_copied, Facts, Text, MAX_LINKS, MAX_TEXT_CHARS};
use super::page_route::cut_name;
use super::*;
use auri_ax::OBJECT_CHAR;
use zbus::zvariant::OwnedValue;

/// The platform's role "invalid", which Chromium gives an object it destroyed.
const ROLE_INVALID: u32 = 0;
/// Roles of documents other than the web document (spreadsheet,
/// presentation, text, email), as the platform numbers them.
const OTHER_DOCUMENTS: [u32; 4] = [92, 93, 94, 96];

/// Below a frame, an embedded object, or a document inside the document,
/// nothing is copied: the document of a frame can arrive without any word
/// of it.
fn is_boundary(role: u32) -> bool {
    matches!(role, raw::INTERNAL_FRAME | raw::EMBEDDED | raw::DOCUMENT_FRAME | raw::DOCUMENT_WEB) || OTHER_DOCUMENTS.contains(&role)
}

/// What was found of one object.
pub(super) enum Fetched {
    Facts(Box<Facts>),
    /// Something below which nothing is copied, or something that could
    /// not be read: it is asked for.
    Skipped,
    /// The application destroyed it.
    Destroyed,
}

fn unanswered<T>(r: &AxResult<T>) -> bool {
    matches!(r, Err(AxError::Unresponsive))
}

impl AtspiProvider {
    /// What one object is, in one joined question, then its text and the
    /// objects behind its placeholders. `Err` only when the application did
    /// not answer.
    pub(super) async fn fetch(&self, n: &NodeId, root: bool) -> AxResult<Fetched> {
        let property = |name: &'static str| async move { self.ask::<_, OwnedValue>(n, IFACE_PROPERTIES, "Get", &(IFACE_ACCESSIBLE, name)).await };
        let (role, name, states, description, attributes, parent, children) = tokio::join!(
            self.ask::<_, u32>(n, IFACE_ACCESSIBLE, "GetRole", &()),
            property("Name"),
            self.ask::<_, Vec<u32>>(n, IFACE_ACCESSIBLE, "GetState", &()),
            property("Description"),
            self.ask::<_, HashMap<String, String>>(n, IFACE_ACCESSIBLE, "GetAttributes", &()),
            property("Parent"),
            self.ask::<_, Vec<ObjRef>>(n, IFACE_ACCESSIBLE, "GetChildren", &()),
        );
        if unanswered(&role) || unanswered(&name) || unanswered(&states) || unanswered(&description) {
            return Err(AxError::Unresponsive);
        }
        if unanswered(&attributes) || unanswered(&parent) || unanswered(&children) {
            return Err(AxError::Unresponsive);
        }
        // Role 0 is how Chromium answers for an object it destroyed.
        if matches!(role, Ok(ROLE_INVALID) | Err(AxError::Gone)) {
            return Ok(Fetched::Destroyed);
        }
        let text = |v: AxResult<OwnedValue>| v.ok().and_then(|v| String::try_from(v).ok()).map(cut_name);
        let (Ok(role), Some(name), Ok(states), Some(description), Ok(attributes), Ok(parent), Ok(children)) =
            (role, text(name), states, text(description), attributes, parent, children)
        else {
            return Ok(Fetched::Skipped);
        };
        let Ok(parent) = ObjRef::try_from(parent) else { return Ok(Fetched::Skipped) };
        if !root && is_boundary(role) {
            return Ok(Fetched::Skipped);
        }
        let parent = self.node_of(&parent);
        // Never the text of a field that may hold a password, nor of anything inside one.
        let inside_guarded = parent.as_ref().is_some_and(|p| self.page().as_ref().is_some_and(|page| page.guards(p)));
        let text = if inside_guarded || never_copied(role, &states) { Text::Guarded } else { self.fetch_text(n).await? };
        let child_refs = children.len();
        let children = children.iter().filter_map(|r| self.node_of(r)).collect();
        Ok(Fetched::Facts(Box::new(Facts { role, name, description, states, attributes, parent, children, child_refs, text })))
    }

    /// The text of an object, and the object behind each of its first
    /// placeholders, found as the text of a piece finds it: never by the
    /// order of the children.
    async fn fetch_text(&self, n: &NodeId) -> AxResult<Text> {
        // To the end (-1): Firefox gives nothing at all for an end past the text.
        let text: String = match self.ask(n, IFACE_TEXT, "GetText", &(0i32, -1i32)).await {
            Ok(text) => text,
            Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            // What cannot give its text has none to the reader either.
            Err(_) => return Ok(Text::Nothing),
        };
        if text.is_empty() {
            return Ok(Text::Nothing);
        }
        if text.chars().nth(MAX_TEXT_CHARS).is_some() {
            return Ok(Text::Asked);
        }
        let placeholders = text.chars().filter(|c| *c == OBJECT_CHAR).count().min(MAX_LINKS);
        let inside = join_all((0..placeholders).map(|i| self.fetch_link(n, i as i32))).await;
        if inside.iter().any(unanswered) {
            return Err(AxError::Unresponsive);
        }
        Ok(Text::Held { text, inside: inside.into_iter().map(|o| o.ok().flatten()).collect() })
    }

    async fn fetch_link(&self, n: &NodeId, index: i32) -> AxResult<Option<NodeId>> {
        let link: ObjRef = match self.ask(n, IFACE_HYPERTEXT, "GetLink", &(index,)).await {
            Ok(link) => link,
            Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            Err(_) => return Ok(None),
        };
        let Some(link) = self.node_of(&link) else { return Ok(None) };
        match self.ask::<_, ObjRef>(&link, IFACE_HYPERLINK, "GetObject", &(0i32,)).await {
            // An object is never inside its own text.
            Ok(object) => Ok(self.node_of(&object).filter(|o| o != n)),
            Err(AxError::Unresponsive) => Err(AxError::Unresponsive),
            Err(_) => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_and_other_documents_are_not_copied_into() {
        for role in [raw::INTERNAL_FRAME, raw::EMBEDDED, raw::DOCUMENT_FRAME, raw::DOCUMENT_WEB, 92, 96] {
            assert!(is_boundary(role), "role {role}");
        }
        assert!(!is_boundary(raw::PARAGRAPH) && !is_boundary(raw::SECTION));
    }
}
