//! What a notification of GNOME Shell offers to do ("Reply", "Install now").
//!
//! In the shell's list of notifications the buttons for it are hidden until the pointer opens the notification, and no
//! key reaches them, since what is inside something that takes the focus is passed over by Tab. They are there all the
//! same: a hidden button takes the focus when it is asked to, and Enter then presses it. GNOME Shell 51 gives its
//! buttons no action that could be carried out over the accessibility bus.

use super::document::raw;
use super::*;
use auri_ax::Pressed;

/// Levels below a notification its buttons are looked for (they lie four below it), objects looked through, and buttons.
const LEVELS: usize = 6;
const MOST: usize = 80;
const MOST_ACTIONS: usize = 12;
/// How often, and how long apart, a button is looked at until it has the focus it was given.
const LOOKS: usize = 6;
const LOOK_AGAIN: Duration = Duration::from_millis(25);

impl AtspiProvider {
    /// The buttons with a name inside a notification. Those that open it and close it have none.
    pub(super) async fn actions_of_notification(&self, notification: &NodeId) -> AxResult<Vec<(NodeId, String)>> {
        let mut level = self.children(notification).await?;
        let mut looked_at = level.len();
        let mut found = Vec::new();
        for _ in 0..LEVELS {
            let roles = join_all(level.iter().map(|node| self.raw_role(node))).await;
            let (buttons, others): (Vec<_>, Vec<_>) = level.into_iter().zip(roles).partition(|(_, role)| matches!(role, Ok(raw::PUSH_BUTTON)));
            let names = join_all(buttons.iter().map(|(button, _)| self.name(button))).await;
            found.extend(buttons.into_iter().zip(names).filter_map(|((button, _), name)| {
                let name = name.ok()?.trim().to_string();
                (!name.is_empty()).then_some((button, name))
            }));
            let below = join_all(others.iter().map(|(node, _)| self.children(node))).await;
            level = below.into_iter().filter_map(Result::ok).flatten().collect();
            looked_at += level.len();
            if level.is_empty() || looked_at > MOST {
                break;
            }
        }
        found.truncate(MOST_ACTIONS);
        Ok(found)
    }

    pub(super) async fn press_action(&self, action: &NodeId) -> AxResult<Pressed> {
        if self.do_action(action).await? {
            return Ok(Pressed::Done);
        }
        if self.take_focus(action).await? {
            for _ in 0..LOOKS {
                if self.live_states(action).await?.contains(State::Focused) {
                    return Ok(Pressed::WithEnter);
                }
                tokio::time::sleep(LOOK_AGAIN).await;
            }
        }
        Err(AxError::NotSupported)
    }
}
