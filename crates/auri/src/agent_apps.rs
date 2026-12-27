//! A conversation with Auri Agent for each application (docs/developer/agent.md): the chat
//! opened in another application than the one before starts empty, and what
//! was said in an application is there again when the chat is opened in it.
//! Kept in memory only, for the applications the chat was used in last.

use crate::agent_chat::{Aside, Chat};
use auri_agent::Conversation;
use auri_core::AgentApplication;

/// How many applications' conversations are kept beside the one shown; the one used longest ago goes first.
const MOST_KEPT: usize = 8;

/// A conversation that is not shown now.
struct Kept {
    /// What the model is told of it.
    conversation: Conversation,
    /// What the chat showed of it.
    aside: Aside,
}

/// The conversations of the applications.
#[derive(Default)]
pub(crate) struct Apps {
    /// The application the conversation shown is of; `None`: none yet, it is the first one's the chat is opened in.
    shown: Option<AgentApplication>,
    /// Those of other applications, the one used last at the end.
    kept: Vec<(AgentApplication, Kept)>,
}

impl Apps {
    /// The chat is opened in `application`: its conversation is the one
    /// shown and gone on with, a new one when it has none. What was shown
    /// is kept for the application it is of.
    pub(crate) fn come_to(&mut self, application: AgentApplication, conversation: &mut Conversation, chat: &Chat) {
        if self.shown.as_ref() == Some(&application) {
            return;
        }
        let Some(left) = self.shown.replace(application.clone()) else { return };
        let its = match self.kept.iter().position(|(of, _)| *of == application) {
            Some(at) => self.kept.remove(at).1,
            None => Kept { conversation: Conversation::default(), aside: Aside::default() },
        };
        let aside = chat.swap(its.aside);
        let before = std::mem::replace(conversation, its.conversation);
        // A conversation nothing was said in is not worth a place.
        if !aside.is_empty() {
            self.kept.push((left, Kept { conversation: before, aside }));
        }
        if self.kept.len() > MOST_KEPT {
            self.kept.remove(0);
        }
    }

    /// There is one conversation for all applications: the one shown.
    pub(crate) fn forget(&mut self) {
        self.shown = None;
        self.kept.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use auri_protocol::AgentEntryKind;

    fn named(name: &str) -> AgentApplication {
        AgentApplication::Named(name.into())
    }

    fn shown(chat: &Chat) -> Vec<String> {
        chat.state(0, u64::MAX, true).entries.into_iter().map(|entry| entry.text).collect()
    }

    /// What a task leaves: an entry in the chat, and the user's words in what the model is told.
    fn said(chat: &Chat, conversation: &mut Conversation, text: &str) {
        chat.push(AgentEntryKind::User, text);
        chat.answered(&format!("done: {text}"));
        conversation.messages.push(auri_agent::Message::user(text));
    }

    #[test]
    fn each_application_has_a_conversation_of_its_own() {
        let (chat, mut apps, mut conversation) = (Chat::default(), Apps::default(), Conversation::default());
        // The first application the chat is opened in: what is there is its conversation.
        apps.come_to(named("editor"), &mut conversation, &chat);
        said(&chat, &mut conversation, "save the file");
        let first = chat.state(0, 0, true).conversation;
        // Opened there again: nothing changes.
        apps.come_to(named("editor"), &mut conversation, &chat);
        assert_eq!((chat.state(0, 0, true).conversation, shown(&chat).len()), (first, 2));

        // Another application: an empty chat, and the model is told nothing of the editor.
        apps.come_to(named("browser"), &mut conversation, &chat);
        assert_eq!((shown(&chat), conversation.messages.len(), chat.last_answer()), (Vec::new(), 0, None));
        assert_ne!(chat.state(0, 0, true).conversation, first, "a window that shows the editor's chat starts anew");
        said(&chat, &mut conversation, "open the first link");

        // Back in the editor: its conversation is there again, as it was.
        apps.come_to(named("editor"), &mut conversation, &chat);
        assert_eq!(shown(&chat), ["save the file", "done: save the file"]);
        assert_eq!((conversation.messages.len(), chat.last_answer().as_deref()), (1, Some("done: save the file")));
        // What is said now comes after what was said before, for a window that reads on.
        said(&chat, &mut conversation, "close it");
        let numbers: Vec<u64> = chat.state(0, u64::MAX, true).entries.iter().map(|entry| entry.number).collect();
        assert!(numbers.windows(2).all(|pair| pair[0] < pair[1]), "{numbers:?}");

        // A window that tells nothing is told apart by its process.
        apps.come_to(AgentApplication::Process(7), &mut conversation, &chat);
        assert!(shown(&chat).is_empty());
        apps.come_to(named("browser"), &mut conversation, &chat);
        assert_eq!(shown(&chat), ["open the first link", "done: open the first link"]);
    }

    #[test]
    fn only_the_conversations_used_last_are_kept_and_empty_ones_are_not() {
        let (chat, mut apps, mut conversation) = (Chat::default(), Apps::default(), Conversation::default());
        for n in 0..(MOST_KEPT + 2) {
            apps.come_to(named(&format!("app {n}")), &mut conversation, &chat);
            said(&chat, &mut conversation, &format!("task {n}"));
        }
        // Passing through applications nothing is said in takes no place.
        apps.come_to(named("passing"), &mut conversation, &chat);
        apps.come_to(named("passing too"), &mut conversation, &chat);
        assert_eq!(apps.kept.len(), MOST_KEPT);
        // The one used longest ago is gone: its application starts anew. A later one is there.
        apps.come_to(named("app 0"), &mut conversation, &chat);
        assert!(shown(&chat).is_empty());
        apps.come_to(named("app 5"), &mut conversation, &chat);
        assert_eq!(shown(&chat), ["task 5", "done: task 5"]);

        // One conversation for all: the one shown goes on, wherever the chat is opened next.
        apps.forget();
        apps.come_to(named("elsewhere"), &mut conversation, &chat);
        assert_eq!((shown(&chat).len(), conversation.messages.len(), apps.kept.len()), (2, 1, 0));
    }
}
