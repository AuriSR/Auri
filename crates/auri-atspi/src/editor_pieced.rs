//! What a key changed in an editor read as one, without reading all of it.
//!
//! The object whose text changed is the one that reports it, and one that
//! comes or goes is a change of the text of the object around it. So where
//! the reports are of objects with nothing but text in them, those alone are
//! read again: a document of hundreds of paragraphs is thousands of
//! questions to its browser, and a word said of a key would wait for them.
//! All of it is read once the keys pause, for what a browser left out.

use super::*;

/// Objects read again alone at most; for more of them all of it is read.
const MAX_PIECES: usize = 8;

impl AtspiProvider {
    /// The text of the editor `root` put together from what is known of it
    /// and the objects that changed since. `None`: all of it is to be read.
    pub(super) async fn pieced_editor(&self, root: &NodeId) -> Option<EditorText> {
        let (known, changed) = {
            let e = self.editors();
            let known = e.current.as_ref().filter(|ed| ed.root == *root)?.text.clone()?;
            (known, e.changed.iter().map(|(_, path)| path.clone()).collect::<Vec<_>>())
        };
        if changed.is_empty() || changed.len() > MAX_PIECES || changed.iter().any(|path| !known.leaves.contains(path)) || known.len() >= MAX_CHARS {
            return None;
        }
        let texts = join_all(changed.iter().map(|path| self.caller.call::<_, String>(&root.app, path, IFACE_TEXT, "GetText", &(0i32, -1i32)))).await;
        let mut text = (*known).clone();
        for (path, now) in changed.iter().zip(texts) {
            if !text.replace(path, &now.ok()?) {
                return None;
            }
        }
        (text.len() < MAX_CHARS).then_some(text)
    }

    /// Where the caret is when one of the objects that `changed` has it: a
    /// key changes the text where the caret is. `None`: none of them has it.
    pub(super) async fn caret_where_changed(&self, root: &NodeId, text: &EditorText, changed: &[Arc<str>]) -> Option<i32> {
        for path in changed.iter().rev().filter(|path| text.leaves.contains(*path)) {
            let offset = self.int_property(&self.node(&root.app, path), "CaretOffset").await.ok();
            if let Some(found) = offset.filter(|at| *at >= 0).and_then(|at| text.offset_of(path, at)) {
                return Some(found);
            }
        }
        None
    }

    /// The followed editor was not read whole since some of its text was.
    pub(super) fn is_pieced_editor(&self) -> bool {
        self.followed_editor().is_some() && self.editors().pieced
    }

    /// Read all of the followed editor whose text was put together, and
    /// report what is not as it was taken for, as changes that came at `at`.
    pub(super) async fn editor_checked(&self, at: Instant) -> Vec<(EventKind, Instant)> {
        let Some(root) = self.followed_editor() else { return Vec::new() };
        let changes = self.editors().changes;
        let whole = self.keep_editor(&root, changes, None).await;
        let Some(text) = whole else { return Vec::new() };
        let told = |e: &Editors| e.current.as_ref().filter(|ed| ed.root == root).and_then(|ed| ed.told.clone());
        if told(&self.editors()).is_none_or(|old| old.chars() == text.chars()) {
            return Vec::new();
        }
        tracing::debug!("an editor of a page is not as its reports had it");
        let caret = self.editor_caret(&root, &text).await.ok();
        // Told only now: this is given up when a key is reported while the editor is asked.
        let old = self.editors().current.as_mut().filter(|ed| ed.root == root).and_then(|ed| ed.told.replace(text.clone()));
        let Some(old) = old else { return Vec::new() };
        let mut said = text_changes(&root, old.chars(), text.chars(), caret, at);
        said.extend(caret.map(|offset| (EventKind::CaretMoved { node: root, offset }, at)));
        said
    }
}
