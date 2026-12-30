//! The menus Chromium draws itself: the one of its window, and those that
//! come up over a page.
//!
//! Such a menu is a window of its own. The item the arrows came to says that
//! it is selected, and has the state of what has the focus, but no report
//! says that it took the focus (Chromium 159). It is passed on as if one had.

use super::document::raw;
use super::*;

impl AtspiProvider {
    /// True when the application on `bus` draws its menus as Chromium does. Asks nothing.
    pub(crate) fn draws_chromium_menus(&self, bus: &str) -> bool {
        self.known_application(bus).is_some_and(|a| a.toolkit == Toolkit::Chromium)
    }

    /// Whether `node` is an item of a menu, and has the focus.
    pub(crate) async fn is_focused_menu_item(&self, node: &NodeId) -> bool {
        matches!(self.raw_role(node).await, Ok(raw::MENU_ITEM | raw::CHECK_MENU_ITEM | raw::RADIO_MENU_ITEM))
            && self.live_states(node).await.is_ok_and(|states| states.contains(State::Focused))
    }
}
