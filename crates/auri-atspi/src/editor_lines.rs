//! The line of the screen a place in an editor read as one is on.
//!
//! A paragraph of such an editor is laid out in lines by the browser, and
//! the pieces of one line may be objects of their own (a link, a run of bold
//! text; an online editor that fills a text box with its document gives
//! every line of the screen its own). The object that holds the place says
//! where its line begins and ends in it; the objects beside it are on the
//! same line where their characters stand at the same height. Where the
//! browser says neither, the paragraph is the line.

use super::text::{EditorText, Run};
use super::*;
use auri_ax::Rect;

/// Pieces of a line looked at at most on each side of the one that holds the place.
const MAX_BESIDE: usize = 24;

fn flat(run: &Run, node_offset: i32) -> i32 {
    (run.flat_start + node_offset - run.node_start).clamp(run.flat_start, run.flat_end)
}

impl AtspiProvider {
    /// The line `offset` of the text of the editor `root` is on, with the
    /// line break that ends it.
    pub(in crate::provider) async fn editor_line(&self, root: &NodeId, text: &EditorText, offset: i32) -> (i32, i32) {
        let paragraph = text.line_at(offset);
        self.screen_line(root, text, offset, paragraph).await.unwrap_or(paragraph)
    }

    async fn screen_line(&self, root: &NodeId, text: &EditorText, offset: i32, (first, last): (i32, i32)) -> Option<(i32, i32)> {
        let runs = text.text_runs(first, last);
        let at = runs.iter().position(|r| offset < r.flat_end).or_else(|| runs.len().checked_sub(1))?;
        let run = &runs[at];
        let node = self.node(&root.app, &run.path);
        let node_at = run.node_start + offset.clamp(run.flat_start, run.flat_end - 1) - run.flat_start;
        let (line_start, line_end) = self.line_in(&node, node_at).await?;
        let here = self.character_rect(&node, node_at).await.ok().filter(|r| r.height > 0)?;
        let (mut start, mut end) = (flat(run, line_start), flat(run, line_end));
        if start <= run.flat_start {
            let mut reached = at;
            for (i, before) in runs[..at].iter().enumerate().rev().take(MAX_BESIDE) {
                let (node, last_of_it) = (self.node(&root.app, &before.path), before.node_start + before.node_length - 1);
                if !self.on_line(&node, last_of_it, &here).await {
                    break;
                }
                let Some((line_start, _)) = self.line_in(&node, last_of_it).await else { break };
                (start, reached) = (flat(before, line_start), i);
                if start > before.flat_start {
                    break;
                }
            }
            // What stands before the first piece of the paragraph (a picture) is on its first line.
            if reached == 0 && start <= runs[0].flat_start {
                start = first;
            }
        }
        if end >= run.flat_end {
            let mut reached = at;
            for (i, after) in runs.iter().enumerate().skip(at + 1).take(MAX_BESIDE) {
                let node = self.node(&root.app, &after.path);
                if !self.on_line(&node, after.node_start, &here).await {
                    break;
                }
                let Some((_, line_end)) = self.line_in(&node, after.node_start).await else { break };
                (end, reached) = (flat(after, line_end), i);
                if end < after.flat_end {
                    break;
                }
            }
            // The line break that ends the paragraph ends its last line.
            if reached + 1 == runs.len() && end >= runs[reached].flat_end {
                end = last;
            }
        }
        Some((start.max(first), end.min(last).max(start)))
    }

    /// Where the line of the screen `offset` of the text of `node` is on begins and ends in it.
    async fn line_in(&self, node: &NodeId, offset: i32) -> Option<(i32, i32)> {
        let (_, start, end): (String, i32, i32) =
            self.caller.call(&node.app, &node.path, IFACE_TEXT, "GetStringAtOffset", &(offset, GRANULARITY_LINE)).await.ok()?;
        (start >= 0 && start <= offset && end > offset).then_some((start, end))
    }

    /// True when the character at `offset` of `node` stands at the height of `here`.
    async fn on_line(&self, node: &NodeId, offset: i32, here: &Rect) -> bool {
        let Ok(there) = self.character_rect(node, offset).await else { return false };
        there.height > 0 && ((there.y + there.height / 2) - (here.y + here.height / 2)).abs() * 2 < here.height.max(there.height)
    }
}
