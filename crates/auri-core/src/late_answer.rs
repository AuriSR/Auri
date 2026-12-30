//! Focus in a program that was too slow to say what has it. Auri waits for
//! an answer only so long, and says that the program does not respond. A
//! program that was busy for a moment answers soon after and reports nothing
//! again: what has the focus is said then, when the user is still there.

use super::*;
use auri_ax::State;

/// How long after a program did not answer it is asked again, and again.
const ASKED_AGAIN: Duration = Duration::from_millis(500);
/// How long an answer is waited for.
const NEWS_FOR: Duration = Duration::from_secs(10);

/// The question asked beside the state owner. Dropped, it is no longer asked.
pub(super) struct Awaited(tokio::task::AbortHandle);

impl Drop for Awaited {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl<P: Provider> Core<P> {
    /// `node`, an object that got the focus or a window that became active,
    /// could not be read: `report` comes once more when it can, and it still
    /// has the state it was reported for. Only the newest is waited for.
    pub(super) fn await_answer(&mut self, node: &NodeId, report: fn(NodeId) -> EventKind) {
        let (provider, queue, node) = (self.provider.clone(), self.queue.clone(), node.clone());
        let wanted = if matches!(report(node.clone()), EventKind::WindowActivated(_)) { State::Active } else { State::Focused };
        let until = Tick::now() + NEWS_FOR;
        let task = tokio::spawn(async move {
            while Tick::now() < until {
                tokio::time::sleep(ASKED_AGAIN).await;
                match provider.snapshot(&node).await {
                    Err(AxError::Unresponsive) => {}
                    Ok(object) if object.states.contains(wanted) => return queue.push(AxEvent::now(report(node))),
                    _ => return,
                }
            }
        });
        self.awaited = Some(Awaited(task.abort_handle()));
    }
}
