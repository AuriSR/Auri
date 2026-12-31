//! What a notification offers to do, where the desktop gives no key for it.
//!
//! In GNOME's list of notifications the buttons of one ("Reply") are hidden and no key leads to them. How many there are
//! is said after the notification, and the Applications key opens a spoken list of them. It is spoken and no window of
//! Auri's: GNOME keeps the keyboard while its list of notifications is open, and closes it when a window takes over.

use super::first_letter::comparable;
use super::modal::Modal;
use super::*;
use auri_ax::Pressed;
use auri_rules::Fragment;

/// The open list.
pub(super) struct ActionsList {
    /// The notification they belong to.
    pub(super) of: NodeId,
    items: Vec<(NodeId, String)>,
    current: usize,
}

impl<P: Provider> Core<P> {
    /// The group of keys that opens the list, while a notification that is one of a list has the focus.
    pub(super) fn notification_layer(&self) -> u32 {
        let on_one = !self.lock.up && self.tracker.presented.as_ref().is_some_and(|s| s.offers.is_some());
        if on_one {
            browse::layers::NOTIFICATION
        } else {
            0
        }
    }

    /// How many actions a notification has is said after it.
    pub(super) fn say_offers(&self, subject: &Snapshot, presentation: &mut Presentation) {
        if let Some(count) = subject.offers.filter(|count| *count > 0) {
            presentation.fragments.push(Fragment::Message(self.msg(Message::Actions { count: count as usize })));
        }
    }

    /// The command: open the list.
    pub(super) async fn open_notification_actions(&mut self, at: Instant) {
        let on = self.tracker.presented.as_ref().filter(|s| s.offers.is_some()).and_then(|s| s.node.clone());
        let Some(of) = on else { return self.say_result(&self.msg(Message::NoActions), Some(at)) };
        let items = match self.provider.offered_actions(&of).await {
            Ok(items) => items,
            Err(_) => return self.unread(Some(of)),
        };
        if items.is_empty() {
            return self.say_result(&self.msg(Message::NoActions), Some(at));
        }
        let list = ActionsList { of, items, current: 0 };
        let said = [self.msg(Message::NotificationActions), self.action_said(&list)].join(". ");
        self.browse.modal = Some(Modal::Actions(list));
        self.apply_layers();
        self.say_result(&said, Some(at));
    }

    fn action_said(&self, list: &ActionsList) -> String {
        let Some((_, name)) = list.items.get(list.current) else { return String::new() };
        let place = Fragment::Position { index: list.current as u32 + 1, total: list.items.len() as u32 };
        render_speech(&Presentation { fragments: vec![Fragment::Message(modal::one_line(name)), place] }, &self.lexicon)
    }

    /// A key of the open list.
    pub(super) async fn actions_command(&mut self, mut list: ActionsList, id: &str, at: Instant) {
        let last = list.items.len().saturating_sub(1);
        match id {
            "modal.next" => list.current = (list.current + 1).min(last),
            "modal.previous" => list.current = list.current.saturating_sub(1),
            "modal.first" | "modal.page-up" => list.current = 0,
            "modal.last" | "modal.page-down" => list.current = last,
            "modal.accept" => {
                self.apply_layers();
                let Some((action, _)) = list.items.get(list.current) else { return };
                return match self.provider.press_offered(action).await {
                    Ok(Pressed::Done) => {}
                    // Without a keyboard to type with, the button has the focus, which is said, and the user presses Enter.
                    Ok(Pressed::WithEnter) => {
                        let _ = self.types(Typing::Key { key: "enter".into(), modifiers: Vec::new() });
                    }
                    Err(_) => self.say_result(&self.msg(Message::ActionGone), Some(at)),
                };
            }
            // Back on the notification, which is said again.
            "modal.cancel" => {
                self.apply_layers();
                return self.read_focus(0, at).await;
            }
            _ => {}
        }
        self.stay_on_action(list, at);
    }

    /// A letter typed in the open list goes to the next action that begins with it.
    pub(super) fn action_by_letter(&mut self, mut list: ActionsList, character: char, at: Instant) {
        let sought = comparable(&character.to_string());
        let after = (1..=list.items.len()).map(|step| (list.current + step) % list.items.len());
        if let Some(place) = after.into_iter().find(|place| comparable(&list.items[*place].1).starts_with(&sought)) {
            list.current = place;
        }
        self.stay_on_action(list, at);
    }

    fn stay_on_action(&mut self, list: ActionsList, at: Instant) {
        let said = self.action_said(&list);
        self.browse.modal = Some(Modal::Actions(list));
        self.say_result(&said, Some(at));
    }

    /// The focus came to `id`: the list of another notification is closed.
    pub(super) fn leave_actions_of_another(&mut self, id: &NodeId) {
        if matches!(&self.browse.modal, Some(Modal::Actions(list)) if list.of != *id) {
            self.browse.modal = None;
        }
    }
}
