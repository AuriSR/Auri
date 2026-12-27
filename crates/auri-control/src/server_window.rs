//! The requests of the windows of browse mode: the list of elements and
//! looking for text; and of the list of notifications. The server only checks them and hands them to the
//! state owner, which holds the page they are about.

use super::{params, result, Shared};
use auri_protocol::{method, ElementsAct, ElementsList, ErrorKind, FindRun, RpcError, ELEMENT_KINDS};
use serde_json::Value;
use std::time::Duration;

/// How long the state owner may take to list the elements of a page: it
/// names them within a budget of its own, and asks where they are.
const LIST_WAIT: Duration = Duration::from_secs(6);
/// How long the state owner may take over the other requests of the windows.
const WINDOW_WAIT: Duration = Duration::from_secs(2);
/// The longest text that may be looked for, in bytes. The state owner keeps
/// fewer characters of it than that.
const MAX_FIND_TEXT: usize = 4096;

impl Shared {
    pub(super) async fn browse_window(&self, name: &str, given: &Value) -> Result<Value, RpcError> {
        use crate::CoreRequest;
        match name {
            method::ELEMENTS_LIST => {
                let asked: ElementsList = params(given)?;
                if let Some(kind) = asked.kind.as_deref().filter(|k| !ELEMENT_KINDS.contains(k)) {
                    return Err(ErrorKind::InvalidParams.error(format!("no kind of element {kind:?}")));
                }
                let kind = asked.kind;
                result(self.ask(|reply| CoreRequest::ElementsList { kind, reply }, LIST_WAIT).await??)
            }
            method::ELEMENTS_ACT => {
                let act: ElementsAct = params(given)?;
                self.ask(|reply| CoreRequest::ElementsAct { act, reply }, WINDOW_WAIT).await??;
                Ok(Value::Null)
            }
            method::FIND_DESCRIBE => result(self.ask(CoreRequest::FindDescribe, WINDOW_WAIT).await?),
            method::FIND_RUN => {
                let run: FindRun = params(given)?;
                if run.text.len() > MAX_FIND_TEXT {
                    return Err(ErrorKind::TooLarge.error("the text to look for is too long"));
                }
                self.ask(|reply| CoreRequest::FindRun { run, reply }, WINDOW_WAIT).await??;
                Ok(Value::Null)
            }
            method::MESSAGE_DESCRIBE => match self.ask(CoreRequest::MessageDescribe, WINDOW_WAIT).await? {
                Some(message) => result(message),
                None => Err(ErrorKind::Unavailable.error("there is no message to show")),
            },
            method::MESSAGE_COPY => {
                let copy: auri_protocol::MessageCopy = params(given)?;
                if copy.text.chars().count() > auri_protocol::MAX_MESSAGE {
                    return Err(ErrorKind::TooLarge.error("the text to copy is longer than a message window shows"));
                }
                match self.ask(|reply| CoreRequest::MessageCopy { text: copy.text, reply }, WINDOW_WAIT).await? {
                    true => Ok(Value::Null),
                    false => Err(ErrorKind::Unavailable.error("the message could not be put on the clipboard")),
                }
            }
            method::NOTIFICATIONS_DESCRIBE => result(self.ask(CoreRequest::NotificationsDescribe, WINDOW_WAIT).await?),
            method::NOTIFICATIONS_CLEAR => {
                self.ask(CoreRequest::NotificationsClear, WINDOW_WAIT).await?;
                Ok(Value::Null)
            }
            _ => Err(ErrorKind::MethodNotFound.error(format!("no method {name:?}"))),
        }
    }
}
