//! Browse mode in the text documents of LibreOffice, as NVDA has it in
//! Word: off until the mode key switches it on, for each document; the
//! caret of the application is where the reading is, and the arrows and the
//! other keys that move it stay the application's; the single letters move
//! by what the document holds (see `office_nav`), Enter follows the link at
//! the caret, and what would change the text is kept from it.
//!
//! LibreOffice's own key for following a link writes a page break where the
//! caret is in none, and the action its links offer does nothing: Auri
//! follows a link itself, one to a place in the document by moving there,
//! one to a page or a mail address by handing it to the desktop. An address
//! of any other kind is not opened: a document may hold any.

use super::*;
use auri_ax::{AxResult, MarkKind, Target};

/// Documents whose mode is remembered.
const MAX_MODES: usize = 32;
/// Characters of an address that is opened.
const MAX_ADDRESS: usize = 4096;
/// The platform's role of a comment, whose text is written in browse mode too.
const COMMENT: Role = Role::Unknown(97);

#[derive(Default)]
pub(in crate::core) struct BrowsingState {
    /// The text document the caret is in the text of.
    here: Option<NodeId>,
    /// The documents the mode was switched in, the latest last, and whether
    /// browse mode is on there.
    modes: Vec<(NodeId, bool)>,
    /// The mode of the document come to is to be told, when it is another.
    entered: bool,
}

impl BrowsingState {
    /// The text document the caret is in, its paragraph on the screen or not.
    pub(in crate::core) fn document(&self) -> Option<&NodeId> {
        self.here.as_ref()
    }

    /// The focus is in none any more.
    pub(in crate::core) fn left(&mut self) {
        self.here = None;
    }
}

/// What `address`, that of a link of a document, leads to.
#[derive(Debug, PartialEq, Eq)]
enum LeadsTo<'a> {
    /// A place in the document: what it is called, and what kind of thing it is.
    Inside(&'a str, &'a str),
    /// A page or a mail address: the desktop opens it.
    Outside,
    /// Anything else (a file, a program's own address), which is not opened.
    Elsewhere,
}

fn leads_to(address: &str) -> LeadsTo<'_> {
    if let Some(place) = address.strip_prefix('#') {
        return match place.rsplit_once('|') {
            Some((name, kind)) => LeadsTo::Inside(name, kind),
            None => LeadsTo::Inside(place, ""),
        };
    }
    let scheme = address.split_once(':').map(|(scheme, _)| scheme.to_ascii_lowercase()).unwrap_or_default();
    let written_well = address.len() <= MAX_ADDRESS && !address.contains(|c: char| c.is_control());
    match scheme.as_str() {
        "http" | "https" if written_well => LeadsTo::Outside,
        "mailto" if written_well && !attaches(address) => LeadsTo::Outside,
        _ => LeadsTo::Elsewhere,
    }
}

/// Whether a mail address asks for a file to be attached to the message:
/// some mail programs do so without a word, with any file of the user.
fn attaches(address: &str) -> bool {
    let Some((_, fields)) = address.split_once('?') else { return false };
    // However its letters are written ("%61ttach").
    let mut plain = Vec::with_capacity(fields.len());
    let mut rest = fields.as_bytes();
    while let Some((first, after)) = rest.split_first() {
        let digits = after.get(..2).filter(|_| *first == b'%').and_then(|d| std::str::from_utf8(d).ok());
        match digits.and_then(|d| u8::from_str_radix(d, 16).ok()) {
            Some(written) => {
                plain.push(written);
                rest = after.get(2..).unwrap_or_default();
            }
            None => {
                plain.push(*first);
                rest = after;
            }
        }
    }
    let plain = String::from_utf8_lossy(&plain).to_lowercase();
    plain.split(['&', ';', '?']).any(|field| field.trim_start().starts_with("attach"))
}

impl<P: Provider> Core<P> {
    /// Focus settled on `subject`: whether it is the text of a text document.
    pub(in crate::core) fn office_placed(&mut self, subject: &Snapshot, ancestors: &[Snapshot]) {
        let document = office_document(subject, ancestors).filter(|d| d.office_kind == Some(OfficeKind::Text)).and_then(|d| d.node.clone());
        let in_comment = ancestors.iter().any(|a| a.role() == COMMENT);
        let here = document.filter(|_| subject.libreoffice && matches!(subject.role(), Role::Paragraph | Role::Heading) && !in_comment);
        self.office.browsing.entered = here.is_some() && self.office.browsing.here != here;
        self.office.browsing.here = here;
    }

    /// The text document of LibreOffice the caret is in.
    pub(in crate::core) fn office_text_here(&self) -> Option<&NodeId> {
        let text = self.text.as_ref()?;
        let here = self.office.browsing.here.as_ref()?;
        (text.document.as_ref() == Some(here) && self.tracker.focus.as_ref() == Some(&text.node)).then_some(here)
    }

    /// The document browse mode's commands are about: the page being read,
    /// or the text document the caret is in.
    pub(in crate::core) fn document_here(&self) -> Option<NodeId> {
        self.browse.document.clone().or_else(|| self.office_text_here().cloned())
    }

    /// True while browse mode is on in the text document the caret is in.
    /// Where the text is scrolled away from the caret (with the mouse),
    /// LibreOffice does away with its paragraph and the focus is nowhere for
    /// Auri: the keys must not write into the document then.
    pub(in crate::core) fn office_browsing(&self) -> bool {
        let here = self.office_text_here().or_else(|| self.office.browsing.document().filter(|_| self.tracker.focus.is_none()));
        here.is_some_and(|here| self.office_mode_of(here) == Some(true))
    }

    /// Whether browse mode is on in `document`, when it was switched there.
    fn office_mode_of(&self, document: &NodeId) -> Option<bool> {
        self.office.browsing.modes.iter().find(|(d, _)| d == document).map(|(_, on)| *on)
    }

    /// The keys that are Auri's in browse mode in a text document.
    pub(in crate::core) fn office_browse_layer(&self, letters_off: bool) -> u32 {
        match self.office_browsing() {
            true if letters_off => browse::layers::OFFICE_BROWSE,
            true => browse::layers::OFFICE_BROWSE | browse::layers::LETTERS,
            false => 0,
        }
    }

    /// The document come to was given a mode by hand: it is told when it is
    /// not the one told last.
    pub(in crate::core) fn tell_office_mode(&mut self) {
        if !std::mem::take(&mut self.office.browsing.entered) {
            return;
        }
        let mode = self.office_text_here().and_then(|here| self.office_mode_of(here));
        if let Some(on) = mode {
            self.say_mode(!on);
        }
    }

    /// The mode key, in a text document. False anywhere else.
    fn toggle_office_mode(&mut self, at: Instant) {
        let on = !self.office_browsing();
        let Some(here) = self.office_text_here().or_else(|| self.office.browsing.document().filter(|_| !on)).cloned() else { return };
        let modes = &mut self.office.browsing.modes;
        modes.retain(|(d, _)| *d != here);
        modes.push((here, on));
        if modes.len() > MAX_MODES {
            modes.remove(0);
        }
        self.apply_layers();
        self.report_mode_toggled(!on, at);
    }

    /// A command of browse mode, in a text document of LibreOffice. False
    /// where the caret is in none, and for a command that has no meaning there.
    pub(in crate::core) async fn office_browse_command(&mut self, id: &str, at: Instant) -> bool {
        if self.office_text_here().is_none() {
            let ours = id == "mode.toggle" || ["browse.", "nav.", "elements.", "find."].iter().any(|of| id.starts_with(of));
            if !ours || !self.office_browsing() {
                return false;
            }
            // The way out works wherever the caret is.
            if id != "mode.toggle" && !self.back_to_office_caret(None).await {
                self.unread(None);
                return true;
            }
        }
        match id {
            "mode.toggle" => self.toggle_office_mode(at),
            // A key that would change the text.
            "browse.keep-key" => self.trap_key(at),
            "browse.activate" => self.follow_office_link(at).await,
            "browse.tab-next" => self.office_quick_nav(Target::Link, true, at).await,
            "browse.tab-previous" => self.office_quick_nav(Target::Link, false, at).await,
            "browse.container-start" => self.leave_office_container(false, at).await,
            "browse.container-end" => self.leave_office_container(true, at).await,
            _ => return self.office_nav_command(id, at).await,
        }
        true
    }

    /// The link the caret is on: its text and its address.
    async fn office_link(&self) -> AxResult<Option<(String, String)>> {
        let Some((node, caret)) = self.text.as_ref().map(|t| (t.node.clone(), t.caret)) else { return Ok(None) };
        let links = self.provider.text_marks(&node, Target::Link).await?;
        let Some(link) = links.into_iter().find(|m| m.start <= caret && caret < m.end) else { return Ok(None) };
        let text = self.provider.text_range(&node, link.start, link.end).await.unwrap_or_default();
        Ok(match link.kind {
            MarkKind::Link(address) => Some((text, address)),
            _ => None,
        })
    }

    /// The link the caret is on, for the key that says where a link leads.
    pub(in crate::core) async fn office_link_for_destination(&self) -> Option<(String, String)> {
        self.office_text_here()?;
        self.office_link().await.ok().flatten()
    }

    /// Enter and Space: follow the link the caret is on.
    async fn follow_office_link(&mut self, at: Instant) {
        let (text, address) = match self.office_link().await {
            Ok(Some(link)) => link,
            Ok(None) => return self.say_result(&self.msg(Message::NothingToActivate), Some(at)),
            Err(e) => return self.say_document_error(e, at),
        };
        self.follow_office_address(&address, &text, at).await
    }

    /// Follow the link with this text and this address.
    pub(super) async fn follow_office_address(&mut self, address: &str, text: &str, at: Instant) {
        let followed = match leads_to(address) {
            LeadsTo::Inside(name, kind) => match self.go_inside_office(name, kind, text, at).await {
                Ok(found) => found,
                Err(e) => return self.say_document_error(e, at),
            },
            LeadsTo::Outside => self.open_address.as_ref().is_some_and(|open| open(address)),
            LeadsTo::Elsewhere => false,
        };
        if !followed {
            self.say_result(&self.office_msg(OfficeMessage::LinkNotFollowed), Some(at));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_leads_into_the_document_or_out_to_a_page_and_nothing_else_is_opened() {
        assert_eq!(leads_to("#Chapter 2|outline"), LeadsTo::Inside("Chapter 2", "outline"));
        assert_eq!(leads_to("#a|b|table"), LeadsTo::Inside("a|b", "table"));
        assert_eq!(leads_to("#__RefHeading___Toc1"), LeadsTo::Inside("__RefHeading___Toc1", ""));
        for address in [
            "https://example.org/a?b=c",
            "HTTP://example.org",
            "mailto:ann@example.org",
            "mailto:a@b?subject=100%25%",
            "mailto:a@b?subject=see the attached",
        ] {
            assert_eq!(leads_to(address), LeadsTo::Outside, "{address}");
        }
        for address in [
            "file:///etc/passwd",
            "vnd.sun.star.script:x",
            "javascript:alert(1)",
            "notes.odt",
            "mailto:a@b?subject=x&attach=/etc/passwd",
            "mailto:a@b?%61ttachment=x",
            "",
            "-h",
            "https://a\n--b",
        ] {
            assert_eq!(leads_to(address), LeadsTo::Elsewhere, "{address}");
        }
        assert_eq!(leads_to(&format!("https://example.org/{}", "a".repeat(5000))), LeadsTo::Elsewhere);
    }
}
