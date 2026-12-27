//! NVDA+K: the destination of the link where the reading is in browse
//! mode, or where the focus is (NVDA's `reportLinkDestination`). Pressed
//! once, the address is said; twice, it is shown in a window of its own,
//! with buttons to copy it and to close it (NVDA's browseable message), and
//! said where no window can be shown. A text or an image inside a link is
//! on the link, as NVDA has it for a graphic.

use super::*;
use auri_protocol::MessageDescription;

/// How far up from where the reading is a link is looked for.
const LINK_DEPTH: usize = 4;

impl<P: Provider> Core<P> {
    /// The link at `node`, or that `node` is inside of.
    async fn link_around(&self, node: NodeId) -> Option<(NodeId, Snapshot)> {
        let mut current = Some(node);
        for _ in 0..LINK_DEPTH {
            let node = current.take()?;
            let subject = self.provider.snapshot(&node).await.ok()?;
            if subject.role() == Role::Link {
                return Some((node, subject));
            }
            if matches!(subject.role(), Role::Document | Role::Window | Role::Dialog | Role::Application) {
                return None;
            }
            current = subject.parent.clone();
        }
        None
    }

    pub(super) async fn read_link_destination(&mut self, repeat: u8, at: Instant) {
        if repeat > 2 {
            return;
        }
        if let Some((text, address)) = self.office_link_for_destination().await {
            return self.say_destination(&text, address, repeat, at);
        }
        let reading = self.in_browse_mode().then(|| self.browse.cursor.clone()).flatten();
        let Some(start) = reading.or_else(|| self.tracker.focus.clone()) else {
            return self.say_result(&self.msg(Message::NotALink), Some(at));
        };
        // Sent to a heading or a cell as a whole: the link in it.
        let start = if self.in_browse_mode() { self.pressed_at(start).await } else { start };
        let Some((link, subject)) = self.link_around(start).await else {
            return self.say_result(&self.msg(Message::NotALink), Some(at));
        };
        let target = match self.provider.link_target(&link).await {
            Ok(target) => target,
            Err(_) => return self.say_result(&self.msg(Message::LinkDestinationUnavailable), Some(at)),
        };
        self.say_destination(&subject.name, target.unwrap_or_default(), repeat, at);
    }

    /// Say where the link called `name` leads, or show it.
    fn say_destination(&mut self, name: &str, target: String, repeat: u8, at: Instant) {
        if target.trim().is_empty() {
            return self.say_result(&self.msg(Message::LinkNoDestination), Some(at));
        }
        if repeat <= 1 {
            return self.say_result(&target, Some(at));
        }
        let name = match name.trim() {
            "" => self.msg(Message::Graphic),
            name => name.to_string(),
        };
        let title = self.msg(Message::LinkDestinationTitle { name: &name });
        self.show_message(title, target, at);
    }

    /// NVDA's browseable message: `text` in a window of Auri's interface
    /// titled `title`; said where no window can be shown.
    pub(super) fn show_message(&mut self, title: String, text: String, at: Instant) {
        if !self.show_message_window(title, text.clone()) {
            self.say_result(&text, Some(at));
        }
    }

    /// Show `text` in the window of messages; false when no window can be shown.
    pub(super) fn show_message_window(&mut self, title: String, text: String) -> bool {
        // A destination may be a whole document (a `data:` link): the window shows its start.
        let shows = text.chars().take(auri_protocol::MAX_MESSAGE).collect();
        self.shown_message = Some(MessageDescription { title, text: shows });
        self.windows && self.interface.as_ref().is_some_and(|open| open("message"))
    }

    /// The window of the message asks what it shows, or has it copied.
    pub(super) fn on_message_request(&mut self, request: auri_control::CoreRequest) {
        use auri_control::CoreRequest;
        match request {
            CoreRequest::MessageDescribe(reply) => {
                let _ = reply.send(self.shown_message.clone());
            }
            // The window that asks says what it shows: another may have been opened since.
            CoreRequest::MessageCopy { text, reply } => {
                let copied = self.clipboard.as_ref().is_some_and(|copy| copy(&text));
                let _ = reply.send(copied);
                // NVDA's words after its Copy button.
                self.say_result(&self.msg(if copied { Message::CopiedToClipboard } else { Message::UnableToCopy }), None);
            }
            _ => {}
        }
    }
}
