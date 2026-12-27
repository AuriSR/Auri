//! A page the browser put back in its window as it was: going back to it (or
//! forward) shows what the browser kept of it. Chromium reports that such a
//! page has loaded and nothing more, no focus, though something in the page
//! may have it still (the link that was followed from it). Waited for, that
//! report would leave the user in a page that is not there any more, with
//! every key silent. So the page that took the place of the one being read
//! is come to by its load, as the Windows screen reader comes to a page
//! whose focus report it missed.

use super::*;

/// Documents that have loaded and wait to be looked at, at most.
const MAX_INSTEAD: usize = 32;

impl Pages {
    /// `document` has loaded while the reading is in another page of its
    /// application: when no focus report comes with the load, it is looked
    /// at whether it took that page's place. So is each that loads at about
    /// the same time: a frame of the page, a page in another tab.
    pub(super) fn loaded_instead(&mut self, document: NodeId) {
        self.instead.retain(|(d, _)| *d != document);
        if self.instead.len() >= MAX_INSTEAD {
            self.instead.remove(0);
        }
        self.instead.push((document, Tick::now() + LOAD_SETTLE));
    }

    /// Those that it is time to look at, in the order they loaded.
    pub(super) fn loaded_by(&mut self, now: Tick) -> Vec<NodeId> {
        let (due, later) = std::mem::take(&mut self.instead).into_iter().partition(|(_, at)| *at <= now);
        self.instead = later;
        let due: Vec<(NodeId, Tick)> = due;
        due.into_iter().map(|(document, _)| document).collect()
    }
}

impl<P: Provider> Core<P> {
    /// `document` loaded a moment ago and no focus came to it. When it is on
    /// screen in the window the user is in, and the page being read is in
    /// that window no more, focus is where the page has it, and the page is
    /// read from where the reading was in it before. A page that loads beside
    /// the one being read (another tab, a side bar, a frame) is left alone.
    pub(super) async fn came_back_to(&mut self, document: NodeId) {
        let Some(before) = self.browse.document.clone().filter(|d| *d != document) else { return };
        if self.queue.has_pending_focus() || self.tracker.window_left {
            return;
        }
        let (subject, above, above_before) =
            tokio::join!(self.provider.snapshot(&document), self.provider.ancestors(&document), self.provider.ancestors(&before));
        let (Ok(subject), Ok(above)) = (subject, above) else { return };
        let in_front = subject.states.contains(State::Showing) && Place::of(&subject, &above).page.as_ref() == Some(&document);
        // The application holds all of its windows.
        let of_window = |a: &&Snapshot| a.role() != Role::Application;
        let here = above.iter().filter(of_window).any(|a| a.node.as_ref().is_some_and(|n| self.tracker.chain.contains(n)));
        let left = match above_before {
            Ok(old) => !old.iter().filter(of_window).any(|a| above.iter().any(|b| b.node == a.node)),
            Err(e) => e == AxError::Gone,
        };
        if !in_front || !here || !left {
            return;
        }
        tracing::debug!(?document, ?before, "a page took the place of the one being read, without a focus report");
        let focused = self.provider.focused_within(&document).await.ok().flatten().unwrap_or_else(|| document.clone());
        self.on_focus(focused, Instant::now(), true).await;
        if self.browse.document.as_ref() != Some(&document) || !self.in_browse_mode() {
            return;
        }
        // The focus is where it was left, not where the user went now: where
        // the reading was comes before it.
        self.ask_address().await;
        if self.kept_for(&document).is_some() {
            self.browse.cursor = Some(document);
            self.browse.at = None;
        }
    }
}
